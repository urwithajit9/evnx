//! Static checks on a Modal app file (MODAL-F6): `doctor --modal`, and the
//! `required_keys` comparison in `spec check`.
//!
//! Not a Python parser. [`App`] holds a copy of the file, byte for byte as
//! long, in which comments and the text of strings are blank; what an f-string
//! computes stays. A regex over that copy cannot match prose, a match's offset
//! is the file's, and brackets can be counted. What these checks cannot follow
//! (a value passed through a function, an app split over modules) they do not
//! report.
//!
//! ⛔ A finding names variables and lines, never a string's text: M005 is about
//! a secret in the file.

use regex::Regex;
use std::collections::BTreeSet;
use std::ops::Range;
use std::path::Path;
use std::sync::LazyLock;

use anyhow::{Context, Result};

use super::classify;
use super::secretscan::Confidence;
use super::secretscan::patternset::PatternSet;
use super::secretscan::rules::builtin_rules;
use super::spec::Spec;
use super::targets::{ModalSecret, Targets};

/// How much a finding matters, as `doctor` counts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
    Info,
}

/// One check: its id is stable, and what `--format json` names.
#[derive(Debug, Clone, Copy)]
pub struct Rule {
    pub id: &'static str,
    pub level: Level,
    pub what: &'static str,
    pub docs: &'static str,
}

const SECRETS: &str = "https://modal.com/docs/guide/secrets";
const TIMEOUTS: &str = "https://modal.com/docs/guide/webhook-timeouts";

pub const RULES: [Rule; 9] = [
    Rule {
        id: "M001",
        level: Level::Warning,
        what: "Modal: containers get the settings the app reads",
        docs: "https://modal.com/docs/guide/images",
    },
    Rule {
        id: "M002",
        level: Level::Warning,
        what: "Modal: the app does not send a whole .env",
        docs: SECRETS,
    },
    Rule {
        id: "M003",
        level: Level::Warning,
        what: "Modal: Secret.from_name says its required_keys",
        docs: SECRETS,
    },
    Rule {
        id: "M004",
        level: Level::Warning,
        what: "Modal: required_keys and [targets.modal] agree",
        docs: SECRETS,
    },
    Rule {
        id: "M005",
        level: Level::Error,
        what: "Modal: no secret written in the app file",
        docs: SECRETS,
    },
    Rule {
        id: "M006",
        level: Level::Info,
        what: "Modal: web endpoints ask who is calling",
        docs: "https://modal.com/docs/guide/webhook-proxy-auth",
    },
    Rule {
        id: "M007",
        level: Level::Error,
        what: "Modal: no secret on a subprocess command line",
        docs: SECRETS,
    },
    Rule {
        id: "M008",
        level: Level::Info,
        what: "Modal: GPU functions stop soon after the last call",
        docs: "https://modal.com/docs/guide/cold-start",
    },
    Rule {
        id: "M009",
        level: Level::Warning,
        what: "Modal: HTTP clients follow Modal's redirects",
        docs: TIMEOUTS,
    },
];

/// One thing found. `line` is 1-based.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub rule: &'static str,
    pub line: usize,
    pub message: String,
}

/// A string literal: where its first quote is, and its text.
struct Literal {
    quote: usize,
    body: Range<usize>,
    /// Holds no `{…}` of an f-string.
    plain: bool,
}

/// A statement: `[start, end)`, its indent, both in the masked copy.
struct Statement {
    start: usize,
    end: usize,
    indent: usize,
}

struct Call {
    at: usize,
    args: Range<usize>,
}

/// A Python file, read for these checks.
pub struct App {
    /// As output shows it.
    pub name: String,
    text: String,
    code: String,
    literals: Vec<Literal>,
    statements: Vec<Statement>,
}

/// Splits `text` into code and string literals.
struct Lexer<'a> {
    src: &'a [u8],
    out: Vec<u8>,
    literals: Vec<Literal>,
}

impl Lexer<'_> {
    /// Copy code from `i`; with `in_braces`, up to the `}` that ends an
    /// f-string's expression.
    fn code(&mut self, mut i: usize, in_braces: bool) -> usize {
        let mut depth = 0usize;
        while i < self.src.len() {
            match self.src[i] {
                b'#' if !in_braces => {
                    while i < self.src.len() && self.src[i] != b'\n' {
                        i += 1;
                    }
                    continue;
                }
                b'\'' | b'"' => {
                    i = self.string(i);
                    continue;
                }
                b'}' if in_braces && depth == 0 => return i,
                c => {
                    match c {
                        b'(' | b'[' | b'{' => depth += 1,
                        b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                    self.out[i] = if c.is_ascii() { c } else { b'_' };
                }
            }
            i += 1;
        }
        i
    }

    /// The string whose first quote is at `i`; the offset after it.
    fn string(&mut self, i: usize) -> usize {
        let q = self.src[i];
        let triple = self.src[i..].starts_with(&[q, q, q]);
        let width = if triple { 3 } else { 1 };
        let prefix = self.src[..i]
            .iter()
            .rev()
            .take_while(|c| c.is_ascii_alphanumeric() || **c == b'_')
            .take(3)
            .collect::<Vec<_>>();
        let formatted = prefix.len() <= 2 && prefix.iter().any(|c| matches!(c, b'f' | b'F'));
        let start = i + width;
        let mut plain = true;
        let mut j = start;
        while j < self.src.len() {
            let c = self.src[j];
            if c == b'\\' {
                j += 2;
            } else if c == q && (!triple || self.src[j..].starts_with(&[q, q, q])) {
                break;
            } else if c == b'\n' && !triple {
                // Unterminated: the line's end is the string's.
                break;
            } else if formatted && c == b'{' {
                if self.src.get(j + 1) == Some(&b'{') {
                    j += 2;
                } else {
                    plain = false;
                    j = self.code(j + 1, true) + 1;
                }
            } else {
                j += 1;
            }
        }
        let end = j.min(self.src.len());
        self.out[i] = b'"';
        let after = (end + width).min(self.src.len());
        if after > end && self.src[end] == q {
            self.out[after - 1] = b'"';
        }
        self.literals.push(Literal {
            quote: i,
            body: start.min(end)..end,
            plain,
        });
        after.max(i + 1)
    }
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a valid pattern")
}

static ENV_READ: LazyLock<Regex> =
    LazyLock::new(|| re(r#"\b(?:os\.)?(?:environ\s*\[\s*|environ\.get\(\s*|getenv\(\s*)(")"#));
static ASSIGN: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\s*([A-Za-z_]\w*)\s*(?::[^=]+)?\+?=([^=]|$)"));
static GROW: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\s*([A-Za-z_]\w*)\.(?:append|extend|insert|update)\("));

impl App {
    pub fn read(root: &Path, name: &str) -> Result<App> {
        let path = root.join(name);
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("reading the Modal app {}", path.display()))?;
        Ok(App::parse(name, text))
    }

    pub fn parse(name: &str, text: String) -> App {
        let blank = |c: &u8| if *c == b'\n' { b'\n' } else { b' ' };
        let mut lexer = Lexer {
            src: text.as_bytes(),
            out: text.as_bytes().iter().map(blank).collect(),
            literals: Vec::new(),
        };
        lexer.code(0, false);
        let Lexer {
            mut out,
            mut literals,
            ..
        } = lexer;
        literals.sort_by_key(|l| l.quote);
        // A line break inside a string does not end a statement.
        for l in &literals {
            for c in &mut out[l.body.clone()] {
                if *c == b'\n' {
                    *c = b' ';
                }
            }
        }
        let code = String::from_utf8(out).expect("only ASCII was written");
        App {
            name: name.to_string(),
            statements: statements(&code),
            text,
            code,
            literals,
        }
    }

    fn line(&self, at: usize) -> usize {
        self.text.as_bytes()[..at]
            .iter()
            .filter(|c| **c == b'\n')
            .count()
            + 1
    }

    fn found(&self, rule: &'static str, at: usize, message: String) -> Finding {
        Finding {
            rule,
            line: self.line(at),
            message,
        }
    }

    /// The text of the literal whose quote is at `quote`.
    fn literal(&self, quote: usize) -> Option<&str> {
        let i = self
            .literals
            .binary_search_by_key(&quote, |l| l.quote)
            .ok()?;
        let l = &self.literals[i];
        l.plain.then(|| &self.text[l.body.clone()])
    }

    fn literals_in(&self, range: &Range<usize>) -> Vec<&str> {
        self.literals
            .iter()
            .filter(|l| l.plain && range.contains(&l.quote))
            .map(|l| &self.text[l.body.clone()])
            .collect()
    }

    /// Every call whose name `pattern` matches; it must end at the `(`.
    fn calls(&self, pattern: &str) -> Vec<Call> {
        re(&format!("{pattern}\\("))
            .find_iter(&self.code)
            .map(|m| Call {
                at: m.start(),
                args: m.end()..close(&self.code, m.end()),
            })
            .collect()
    }

    /// The value given to `name=` in a call.
    fn keyword(&self, call: &Call, name: &str) -> Option<Range<usize>> {
        arguments(&self.code, &call.args).into_iter().find_map(|a| {
            let (key, value) = self.code[a.clone()].split_once('=')?;
            (key.trim() == name && !value.starts_with('=')).then(|| a.start + key.len() + 1..a.end)
        })
    }

    fn env_reads(&self) -> Vec<(usize, &str)> {
        ENV_READ
            .captures_iter(&self.code)
            .filter_map(|c| {
                let quote = c.get(1)?.start();
                Some((c.get(0)?.start(), self.literal(quote)?))
            })
            .collect()
    }

    fn statement(&self, at: usize) -> usize {
        self.statements
            .partition_point(|s| s.start <= at)
            .saturating_sub(1)
    }

    /// The `def` around statement `i`, when there is one.
    fn function(&self, i: usize) -> Option<usize> {
        let mut indent = self.statements[i].indent;
        for j in (0..i).rev() {
            let s = &self.statements[j];
            if s.indent < indent {
                indent = s.indent;
                let text = self.code[s.start..s.end].trim_start();
                if text.starts_with("def ") || text.starts_with("async def ") {
                    return Some(j);
                }
            }
        }
        None
    }

    /// Whether statement `i` is code that runs in a container: in a function,
    /// and not one that `modal run` runs on the caller's machine.
    fn runs_remotely(&self, i: usize) -> bool {
        let Some(def) = self.function(i) else {
            return false;
        };
        let decorators = self.statements[..def]
            .iter()
            .rev()
            .map(|s| self.code[s.start..s.end].trim_start())
            .take_while(|t| t.starts_with('@'));
        !decorators
            .into_iter()
            .any(|t| t.contains("local_entrypoint"))
    }

    /// The name statement `i` assigns or adds to, and where its value starts.
    fn target(&self, i: usize) -> Option<(&str, usize)> {
        let s = &self.statements[i];
        let text = &self.code[s.start..s.end];
        if let Some(c) = ASSIGN.captures(text) {
            return Some((c.get(1)?.as_str(), s.start + c.get(2)?.start()));
        }
        let c = GROW.captures(text)?;
        Some((c.get(1)?.as_str(), s.start + c.get(0)?.end()))
    }
}

fn mentions(code: &str, name: &str) -> bool {
    re(&format!(r"\b{name}\b")).is_match(code)
}

/// The offset of the bracket that closes the one before `from`.
fn close(code: &str, from: usize) -> usize {
    let mut depth = 0usize;
    for (i, c) in code.bytes().enumerate().skip(from) {
        match c {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' if depth == 0 => return i,
            b')' | b']' | b'}' => depth -= 1,
            _ => {}
        }
    }
    code.len()
}

/// A call's arguments: `range` split at its own commas.
fn arguments(code: &str, range: &Range<usize>) -> Vec<Range<usize>> {
    let (mut out, mut depth, mut start) = (Vec::new(), 0usize, range.start);
    for i in range.clone() {
        match code.as_bytes()[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                out.push(start..i);
                start = i + 1;
            }
            _ => {}
        }
    }
    if !code[start..range.end].trim().is_empty() {
        out.push(start..range.end);
    }
    out
}

fn statements(code: &str) -> Vec<Statement> {
    let (mut out, mut depth, mut start) = (Vec::new(), 0usize, 0usize);
    let bytes = code.as_bytes();
    let mut push = |start: usize, end: usize| {
        let text = &code[start..end];
        if !text.trim().is_empty() {
            out.push(Statement {
                start,
                end,
                indent: text.len() - text.trim_start().len(),
            });
        }
    };
    for (i, c) in bytes.iter().enumerate() {
        match c {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b'\n' if depth == 0 && (i == 0 || bytes[i - 1] != b'\\') => {
                push(start, i);
                start = i + 1;
            }
            _ => {}
        }
    }
    push(start, code.len());
    out
}

/// `5 * 60` or `300`, in seconds; `None` for anything else.
fn seconds(expression: &str) -> Option<u64> {
    expression
        .split('*')
        .map(|n| n.trim().replace('_', "").parse::<u64>().ok())
        .try_fold(1u64, |all, n| all.checked_mul(n?))
}

/// The apps of the project in `root`: `app_file`, or every `*.py` in the
/// folder that imports `modal`.
pub fn apps(root: &Path, targets: &Targets) -> Result<Vec<App>> {
    if let Some(name) = targets.modal.as_ref().and_then(|m| m.app_file.as_deref()) {
        return Ok(vec![App::read(root, name)?]);
    }
    let mut names: Vec<String> = std::fs::read_dir(root)
        .with_context(|| format!("reading {}", root.display()))?
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".py"))
        .collect();
    names.sort();
    let imports = re(r"(?m)^\s*(?:import|from)\s+modal\b");
    Ok(names
        .iter()
        .filter_map(|n| App::read(root, n).ok())
        .filter(|a| imports.is_match(&a.code))
        .collect())
}

/// The keys `secret` holds that code can name: `include`, and what `[vars]`
/// says a pattern or no `include` at all stands for.
fn holds<'a>(secret: &'a ModalSecret, spec: &'a Spec) -> Vec<&'a str> {
    secret.names(spec.keys().map(String::as_str))
}

/// Every finding in `app`, by line.
pub fn check(app: &App, targets: &Targets, spec: &Spec) -> Vec<Finding> {
    let secrets = targets.modal_secrets();
    let mut out = deploy_time_settings(app, &secrets, spec);
    out.extend(secret_calls(app, &secrets, spec));
    out.extend(written_secrets(app));
    out.extend(open_endpoints(app));
    out.extend(secrets_in_arguments(app, spec));
    out.extend(idle_gpus(app));
    out.extend(redirects(app));
    out.sort_by_key(|f| (f.line, f.rule));
    out.dedup();
    out
}

/// M001. A container imports the file again, without the deployer's
/// environment: a setting its code uses is the default there, and
/// `os.environ["X"]` stops the import. A setting that only shapes the image or
/// a decorator was used on the deployer's machine and is fine.
fn deploy_time_settings(app: &App, secrets: &[ModalSecret], spec: &Spec) -> Vec<Finding> {
    // `Image.env({"MODEL": …})` is the fix: the container has the value.
    let passed: BTreeSet<&str> = app
        .calls(r"\.env")
        .iter()
        .flat_map(|c| app.literals_in(&c.args))
        .collect();
    let used_remotely = |name: &str| {
        app.statements
            .iter()
            .enumerate()
            .any(|(i, s)| app.runs_remotely(i) && mentions(&app.code[s.start..s.end], name))
    };
    let mut out = Vec::new();
    for (at, key) in app.env_reads() {
        let i = app.statement(at);
        if app.function(i).is_some()
            || passed.contains(key)
            || key.starts_with("MODAL_")
            || secrets.iter().any(|s| holds(s, spec).contains(&key))
        {
            continue;
        }
        // Not under an `if`, which may be `if modal.is_local():`.
        let no_default = app.statements[i].indent == 0
            && re(r"^(?:os\.)?environ\s*\[").is_match(&app.code[at..]);
        let what = if no_default {
            "so the import fails there"
        } else if app.target(i).is_some_and(|(name, _)| used_remotely(name)) {
            "so code there gets the default"
        } else {
            continue;
        };
        out.push(app.found(
            "M001",
            at,
            format!(
                "{key} is read when the file is imported, and a container imports it without your \
                 environment, {what}. Pass it on: image.env({{\"{key}\": …}}), or put it in the Secret"
            ),
        ));
    }
    out
}

/// `modal.Secret.from_name("X", …)`: the Secret, its call, its `required_keys`.
fn named_secrets(app: &App) -> Vec<(&str, Call)> {
    app.calls(r"\bSecret\.from_name")
        .into_iter()
        .filter_map(|call| {
            let first = arguments(&app.code, &call.args).into_iter().next()?;
            let quote = first.start + app.code[first].find('"')?;
            Some((app.literal(quote)?, call))
        })
        .collect()
}

/// M002, M003, M004.
fn secret_calls(app: &App, secrets: &[ModalSecret], spec: &Spec) -> Vec<Finding> {
    let mut out: Vec<Finding> = app
        .calls(r"\bSecret\.from_dotenv")
        .iter()
        .map(|c| {
            app.found(
                "M002",
                c.at,
                "Secret.from_dotenv sends every variable of your .env. Use \
                 modal.Secret.from_name(…) and evnx migrate --to modal"
                    .into(),
            )
        })
        .collect();
    for (name, call) in named_secrets(app) {
        let Some(secret) = secrets.iter().find(|s| s.secret == name) else {
            continue;
        };
        let held = holds(secret, spec);
        if held.is_empty() {
            continue;
        }
        let Some(value) = app.keyword(&call, "required_keys") else {
            out.push(app.found(
                "M003",
                call.at,
                format!(
                    "the Secret {name} is used without required_keys, so a missing name shows only \
                     at run time. Add required_keys={}",
                    python_list(&held)
                ),
            ));
            continue;
        };
        // A list built elsewhere cannot be compared.
        if !app.code[value.clone()].trim_start().starts_with('[') {
            continue;
        }
        let asked: BTreeSet<&str> = app.literals_in(&value).into_iter().collect();
        let held: BTreeSet<&str> = held.into_iter().collect();
        let missing: Vec<&str> = asked.difference(&held).copied().collect();
        let extra: Vec<&str> = held.difference(&asked).copied().collect();
        if missing.is_empty() && extra.is_empty() {
            continue;
        }
        let mut why = Vec::new();
        if !missing.is_empty() {
            why.push(format!("evnx does not send {}", missing.join(", ")));
        }
        if !extra.is_empty() {
            why.push(format!("required_keys leaves out {}", extra.join(", ")));
        }
        out.push(app.found(
            "M004",
            call.at,
            format!(
                "required_keys for {name} and [targets.modal] differ: {}",
                why.join("; ")
            ),
        ));
    }
    out
}

/// Variable names hold no quote or backslash, so a Python literal is `"NAME"`.
pub fn python_list(names: &[&str]) -> String {
    let quoted: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    format!("[{}]", quoted.join(", "))
}

/// The file with `required_keys` added to every [M003](RULES) call that fits on
/// one line, and the lines changed.
pub fn add_required_keys(app: &App, targets: &Targets, spec: &Spec) -> (String, Vec<usize>) {
    let secrets = targets.modal_secrets();
    let (mut text, mut lines) = (app.text.clone(), Vec::new());
    for (name, call) in named_secrets(app).into_iter().rev() {
        let Some(secret) = secrets.iter().find(|s| s.secret == name) else {
            continue;
        };
        let held = holds(secret, spec);
        let one_line = !app.text[call.at..call.args.end].contains('\n');
        if held.is_empty() || !one_line || app.keyword(&call, "required_keys").is_some() {
            continue;
        }
        let args = app.code[call.args.clone()].trim_end();
        let comma = if args.ends_with(',') { " " } else { ", " };
        text.insert_str(
            call.args.start + args.len(),
            &format!("{comma}required_keys={}", python_list(&held)),
        );
        lines.push(app.line(call.at));
    }
    lines.reverse();
    (text, lines)
}

/// M005.
fn written_secrets(app: &App) -> Vec<Finding> {
    static FORMATS: LazyLock<PatternSet> =
        LazyLock::new(|| PatternSet::compile(&builtin_rules()).expect("the built-in rules"));
    static NAME: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)(?:^|_)(?:key|token|secret|password)$"));
    let mut out = Vec::new();
    for l in app.literals.iter().filter(|l| l.plain) {
        let text = &app.text[l.body.clone()];
        // Low confidence is a token's id, which is not the credential.
        let known = FORMATS
            .find_all(text)
            .into_iter()
            .find(|m| m.confidence != Confidence::Low && !classify::is_stand_in(&m.value));
        if let Some(m) = known {
            out.push(app.found(
                "M005",
                l.quote,
                format!(
                    "this string is a {}. Revoke it, then read the new one from a Modal Secret",
                    m.name
                ),
            ));
            continue;
        }
        let assigned = app.target(app.statement(l.quote)).filter(|(name, value)| {
            NAME.is_match(name) && app.code[*value..l.quote].trim().is_empty()
        });
        if let Some((name, _)) = assigned {
            let random = text.len() >= 16
                && !text.contains(char::is_whitespace)
                && super::secretscan::heuristic::calculate_entropy(text) >= 3.5
                && !classify::is_stand_in(text);
            if random {
                out.push(app.found(
                    "M005",
                    l.quote,
                    format!("{name} is written in the file. Read it from a Modal Secret"),
                ));
            }
        }
    }
    out
}

/// M006. Information: some endpoints are public on purpose.
fn open_endpoints(app: &App) -> Vec<Finding> {
    static CHECKS: LazyLock<Regex> = LazyLock::new(|| {
        re(r"\b(?:Depends|Security|HTTPBearer|APIKeyHeader|compare_digest)\b|\bheaders\b")
    });
    if CHECKS.is_match(&app.code) {
        return Vec::new();
    }
    app.calls(r"@(?:modal\.)?(?:web_server|asgi_app|wsgi_app|fastapi_endpoint|web_endpoint)")
        .iter()
        .filter(|c| {
            app.keyword(c, "requires_proxy_auth")
                .is_none_or(|v| app.code[v].trim() != "True")
        })
        .map(|c| {
            app.found(
                "M006",
                c.at,
                "anyone who has the URL can call this endpoint: no requires_proxy_auth=True, and \
                 no check of a header or token in this file"
                    .into(),
            )
        })
        .collect()
}

/// M007. Servers such as vLLM print their arguments when they start, so a key
/// on the command line ends up in Modal's logs.
fn secrets_in_arguments(app: &App, spec: &Spec) -> Vec<Finding> {
    let secret = |key: &str| {
        spec.get(key)
            .and_then(|v| v.secret)
            .unwrap_or_else(|| classify::is_sensitive_key(key))
    };
    let reads: Vec<(usize, &str)> = app
        .env_reads()
        .into_iter()
        .filter(|(_, k)| secret(k))
        .collect();
    // Names whose value was built from such a read, to a fixed point.
    let mut tainted: Vec<(&str, &str)> = Vec::new();
    loop {
        let before = tainted.len();
        for i in 0..app.statements.len() {
            let Some((name, value)) = app.target(i) else {
                continue;
            };
            if tainted.iter().any(|(n, _)| *n == name) {
                continue;
            }
            let range = value..app.statements[i].end;
            // `child["KEY"] = …` and `dict(os.environ, KEY=…)` are environments.
            if let Some(key) = origin(app, &range, &reads, &tainted) {
                tainted.push((name, key));
            }
        }
        if tainted.len() == before {
            break;
        }
    }
    let mut out = Vec::new();
    for call in app.calls(
        r"\b(?:subprocess\.(?:Popen|run|call|check_call|check_output)|os\.(?:system|popen|execvp?|spawnvp?)|create_subprocess_(?:exec|shell))",
    ) {
        for a in arguments(&app.code, &call.args) {
            let words = &app.code[a.clone()];
            let environment = ["env", "input", "stdin"]
                .iter()
                .any(|k| re(&format!(r"^\s*{k}\s*=")).is_match(words));
            if environment {
                continue;
            }
            if let Some(key) = origin(app, &a, &reads, &tainted) {
                out.push(app.found(
                    "M007",
                    call.at,
                    format!(
                        "{key} is passed on a command line, and servers such as vLLM print their \
                         arguments to the log. Pass it in env= instead"
                    ),
                ));
                break;
            }
        }
    }
    out
}

/// The secret variable that `range` reads, or that a name in it came from.
fn origin<'a>(
    app: &App,
    range: &Range<usize>,
    reads: &[(usize, &'a str)],
    tainted: &[(&str, &'a str)],
) -> Option<&'a str> {
    let direct = reads.iter().find(|(at, _)| range.contains(at));
    direct.map(|(_, k)| *k).or_else(|| {
        let code = &app.code[range.clone()];
        let from = tainted.iter().find(|(name, _)| mentions(code, name));
        from.map(|(_, k)| *k)
    })
}

/// M008. No price: Modal's changes, and a binary's would not.
fn idle_gpus(app: &App) -> Vec<Finding> {
    app.calls(r"@\w+\.(?:function|cls)")
        .iter()
        .filter_map(|c| {
            app.keyword(c, "gpu")?;
            let window = app.keyword(c, "scaledown_window")?;
            let idle = seconds(&app.code[window]).filter(|s| *s > 300)?;
            Some(app.found(
                "M008",
                c.at,
                format!(
                    "the GPU stays up, and is billed, for {} minutes after the last call \
                     (scaledown_window). Prices: https://modal.com/pricing",
                    idle / 60
                ),
            ))
        })
        .collect()
}

/// M009. After 150 seconds a Modal web endpoint answers 303 with the result's
/// address, and `httpx` does not follow it unless told.
fn redirects(app: &App) -> Vec<Finding> {
    let calls_modal =
        app.text.contains(".modal.run") || re(r"\bget_web_url\b|\bweb_url\b").is_match(&app.code);
    if !calls_modal {
        return Vec::new();
    }
    let is = |c: &Call, name: &str, value: &str| {
        app.keyword(c, name)
            .is_some_and(|v| app.code[v].trim() == value)
    };
    let httpx = app
        .calls(r"\bhttpx\.(?:Client|AsyncClient|get|post|put|patch|delete|request|stream)")
        .into_iter()
        .filter(|c| !is(c, "follow_redirects", "True"))
        .map(|c| (c, "follow_redirects=True"));
    let requests = app
        .calls(r"\brequests\.(?:get|post|put|patch|delete|request)")
        .into_iter()
        .filter(|c| is(c, "allow_redirects", "False"))
        .map(|c| (c, "allow_redirects=True"));
    httpx
        .chain(requests)
        .map(|(c, fix)| {
            app.found(
                "M009",
                c.at,
                format!(
                    "after 150 s Modal answers 303 with the result's address, and this client does \
                     not follow it: a cold start looks like an error. Add {fix}"
                ),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets(include: &str) -> Targets {
        #[derive(serde::Deserialize)]
        struct W {
            targets: Targets,
        }
        toml::from_str::<W>(&format!(
            "[targets.modal]\nsecret = \"app\"\ninclude = {include}\n"
        ))
        .unwrap()
        .targets
    }

    /// `(rule, line)` of what `code` gets, with the Secret `app` holding LLM_KEY.
    fn got(code: &str) -> Vec<(&'static str, usize)> {
        let app = App::parse("modal_app.py", code.to_string());
        check(&app, &targets("[\"LLM_KEY\"]"), &Spec::default())
            .into_iter()
            .map(|f| (f.rule, f.line))
            .collect()
    }

    #[test]
    fn modal_f6_strings_and_comments_are_not_code() {
        let prose = "# Secret.from_dotenv()\nDOC = \"\"\"\nmodal.Secret.from_dotenv()\n\"\"\"\n\
                     X = 'it\\'s Secret.from_dotenv('\nÜ = 1\n";
        assert_eq!(got(prose), []);
        assert_eq!(
            got(&format!("{prose}s = Secret.from_dotenv()\n")),
            [("M002", 7)]
        );
        // Unfinished input ends; it does not panic.
        for bad in ["f\"{", "\"", "'''x", "f(", "f\"{a", "x = f'{b[\"", "\\"] {
            got(bad);
        }
    }

    #[test]
    fn modal_f6_m001_settings_read_at_import() {
        let used = "import os, modal\nMODEL = os.environ.get(\"MODEL\", \"a\")\n\
                    GPU = os.getenv('GPU')\nLOCAL = os.environ[\"WHO\"]\n\
                    app = modal.App(os.environ[\"NAME\"])\n\
                    @app.function(gpu=GPU)\ndef f():\n    return MODEL\n\
                    @app.local_entrypoint()\ndef main():\n    print(LOCAL)\n";
        assert_eq!(got(used), [("M001", 2), ("M001", 4), ("M001", 5)]);
        // Passed through the image, held by the Secret, or read in the container.
        let fine = "MODEL = os.environ.get(\"MODEL\")\n\
                    image = modal.Image.debian_slim().env({\"MODEL\": MODEL})\n\
                    KEY = os.environ[\"LLM_KEY\"]\n\
                    @app.function(image=image)\ndef f():\n    use(MODEL, KEY, os.environ[\"X\"])\n";
        assert_eq!(got(fine), []);
    }

    #[test]
    fn modal_f6_m003_m004_required_keys() {
        assert_eq!(got("s = modal.Secret.from_name(\"app\")\n"), [("M003", 1)]);
        assert_eq!(got("s = modal.Secret.from_name(\"other\")\n"), []);
        assert_eq!(
            got("s = modal.Secret.from_name(\"app\", required_keys=[\"LLM_KEY\"])\n"),
            []
        );
        assert_eq!(
            got("s = Secret.from_name(\"app\", required_keys=KEYS)\n"),
            []
        );
        let app = App::parse(
            "a.py",
            "s = Secret.from_name(\"app\", required_keys=[\"OLD\"])\n".into(),
        );
        let found = check(&app, &targets("[\"LLM_KEY\"]"), &Spec::default());
        assert!(found[0].message.contains("does not send OLD"));
        assert!(found[0].message.contains("leaves out LLM_KEY"));
    }

    #[test]
    fn modal_f6_m003_the_fix_edits_one_line_calls_only() {
        let code = "a = [modal.Secret.from_name(\"app\")]\nb = modal.Secret.from_name('app', )\n\
                    c = modal.Secret.from_name(\n    \"app\",\n)\n";
        let app = App::parse("a.py", code.into());
        let (text, lines) = add_required_keys(&app, &targets("[\"LLM_KEY\"]"), &Spec::default());
        assert_eq!(lines, [1, 2]);
        assert_eq!(
            text,
            "a = [modal.Secret.from_name(\"app\", required_keys=[\"LLM_KEY\"])]\n\
             b = modal.Secret.from_name('app', required_keys=[\"LLM_KEY\"] )\n\
             c = modal.Secret.from_name(\n    \"app\",\n)\n"
        );
        assert_eq!(got(&text), [("M003", 3)]);
    }

    #[test]
    fn modal_f6_m005_a_secret_in_the_file_is_not_repeated() {
        let token = ["hf_", "sIfsmWQfkVfugoVmUnqAUMSaSqSjRMNqXJ"].concat();
        let app = App::parse(
            "a.py",
            format!(
                "headers = {{\"a\": \"Bearer {token}\"}}\nAPI_KEY = \"q8Zr2LmX0vTn5KcY7b\"\n\
                 TOKEN = \"your-token-goes-here\"\nMAX_TOKENS = \"q8Zr2LmX0vTn5KcY7b\"\n"
            ),
        );
        let found = check(&app, &Targets::default(), &Spec::default());
        let lines: Vec<_> = found.iter().map(|f| (f.rule, f.line)).collect();
        assert_eq!(lines, [("M005", 1), ("M005", 2)]);
        for f in &found {
            assert!(!f.message.contains("q8Zr") && !f.message.contains("sIfs"));
        }
    }

    #[test]
    fn modal_f6_m006_open_endpoints() {
        let open = "@app.function()\n@modal.web_server(8000)\ndef serve():\n    pass\n";
        assert_eq!(got(open), [("M006", 2)]);
        assert_eq!(
            got(&open.replace("(8000)", "(8000, requires_proxy_auth=True)")),
            []
        );
        assert_eq!(got(&format!("{open}    Depends(token)\n")), []);
    }

    #[test]
    fn modal_f6_m007_a_key_on_a_command_line() {
        for leak in [
            "subprocess.Popen([\"vllm\", \"--api-key\", os.environ[\"X_KEY\"]])\n",
            "subprocess.run(f\"vllm --api-key {os.environ['X_KEY']}\", shell=True)\n",
            "k = os.environ[\"X_KEY\"]\ncmd = [\"vllm\"]\ncmd += [\"--api-key\", k]\nsubprocess.Popen(cmd)\n",
            "cmd = [\"vllm\"]\ncmd.append(os.getenv(\"X_KEY\"))\nsubprocess.Popen(cmd)\n",
        ] {
            let found = got(leak);
            assert!(found.iter().any(|f| f.0 == "M007"), "{leak}: {found:?}");
        }
        let fine = "e = {**os.environ, \"VLLM_API_KEY\": os.environ[\"X_KEY\"]}\n\
                    subprocess.Popen([\"vllm\", os.environ[\"PORT\"]], env=e)\n";
        assert!(got(fine).iter().all(|f| f.0 != "M007"));
    }

    #[test]
    fn modal_f6_m008_m009() {
        let f =
            |w: &str| format!("@app.function(gpu=\"L40S\", scaledown_window={w})\ndef f(): pass\n");
        assert_eq!(got(&f("10 * 60")), [("M008", 1)]);
        assert_eq!(got(&f("300")), []);
        assert_eq!(got(&f("WINDOW")), []);
        assert_eq!(
            got("@app.function(scaledown_window=900)\ndef f(): pass\n"),
            []
        );

        let url = "U = \"https://x--serve.modal.run\"\n";
        assert_eq!(got(&format!("{url}httpx.Client()\n")), [("M009", 2)]);
        assert_eq!(
            got(&format!("{url}httpx.get(U, follow_redirects=True)\n")),
            []
        );
        assert_eq!(got(&format!("{url}requests.get(U)\n")), []);
        assert_eq!(got("httpx.get(\"https://example.com\")\n"), []);
    }
}
