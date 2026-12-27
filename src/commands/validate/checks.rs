//! Pure validation check functions
//!
//! All functions in this module are side-effect free and return
//! collections of issues. They do not modify files or print output.

use crate::core::secret::Vars;
use regex::Regex;
use std::sync::LazyLock;
// use serde_json::value::Index;
use indexmap::IndexMap;
use std::collections::HashSet;

use super::policy::is_placeholder;
use super::types::{Issue, IssueType, Severity};

// ─────────────────────────────────────────────────────────────
// Regex Patterns for Format Validation
// ─────────────────────────────────────────────────────────────

pub static PORT_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d{1,5}$").expect("Port regex is valid"));
pub static EMAIL_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$").expect("Email regex is valid")
});

/// A finding's `path:line`. Line 0 is input with no lines (JSON): `path:—`.
fn at(path: &str, line: usize) -> String {
    if line == 0 {
        format!("{path}:—")
    } else {
        format!("{path}:{line}")
    }
}

// ─────────────────────────────────────────────────────────────
// Helper Predicates
// ─────────────────────────────────────────────────────────────

/// `name` chooses the length floor; `value` is what gets judged.
///
/// ⚠️ The floor is **not** one number. 32 characters is the right bar for a
/// framework signing key — Django's `SECRET_KEY`, Flask's, NextAuth's — and it
/// is what this check was written for. Applied to every credential-shaped
/// variable it is simply wrong: an AWS access key **ID** is 20 characters by
/// specification, so `AWS_KEY=AKIA4OZRMFJ3VREALKEY` came back "too weak or
/// predictable", which is both false and noisy. Below 16 characters nothing is
/// a serious credential, so that is the general bar.
pub fn is_weak_secret_key(name: &str, key: &str) -> bool {
    let floor = if is_signing_key(name) { 32 } else { 16 };
    if key.len() < floor {
        return true;
    }

    // ⚠️ A weak word is evidence only when it makes up a meaningful part of
    // the value. `abcd` inside a 62-character SendGrid key is a coincidence,
    // not a weakness — and the advice attached to the finding ("Run: openssl
    // rand -hex 32") tells you to replace a working credential with a random
    // string, which is the one piece of actively harmful guidance evnx could
    // give.
    //
    // This replaced a charset heuristic that exempted values which were
    // uniformly hex or base64. That was fragile in two ways, both found within
    // a day: its separator set knew `+/=-_` but not `.`, so dotted provider
    // tokens (SendGrid, JWT, Auth0, Firebase) fell through; and it required a
    // digit, so a real key that happened to have none fell through as well.
    // Length ratio needs neither charset nor separator knowledge.
    //
    //   "abcd"     in a 62-char token   →  4 * 5 <  62  → not weak
    //   "password" in "password1234password1234password1234" (36) → 40 >= 36 → weak
    //   "secret"   in "supersecretvalue" (16)                     → 30 >= 16 → weak
    //
    // It also subsumes what the charset rule was added for: no weak word is
    // longer than 8 characters, so none can ever reach a fifth of a generated
    // 64-character secret.
    let weak = [
        "secret", "password", "dev", "test", "1234", "abcd", "changeme", "example",
    ];
    let lower = key.to_lowercase();
    weak.iter()
        .any(|w| lower.contains(w) && w.len() * 5 >= key.len())
}

/// Is this a framework signing key, where 32 characters is the documented bar?
fn is_signing_key(name: &str) -> bool {
    let upper = name.to_uppercase();
    upper == "SECRET_KEY" || upper.ends_with("_SECRET_KEY") || upper == "NEXTAUTH_SECRET"
}

pub fn validate_url(value: &str) -> bool {
    // One definition, shared with `[vars] format = "url"`. See the note on
    // `core::spec::is_url` for why this is not a regex here any more.
    crate::core::spec::is_url(value)
}

/// Validate that a value is a valid port number (1-65535)
pub fn validate_port(value: &str) -> bool {
    // Check regex format first (1-5 digits)
    if !PORT_REGEX.is_match(value) {
        return false;
    }

    // Parse and validate range: ports must be 1-65535 (0 is invalid)
    // value.parse::<u16>().map_or(false, |port| port >= 1)
    value.parse::<u16>().is_ok_and(|port| port >= 1)
}

pub fn validate_email(value: &str) -> bool {
    EMAIL_REGEX.is_match(value)
}

// ─────────────────────────────────────────────────────────────
// Validation Check Functions
// Each returns Vec<Issue> for the specific check
// ─────────────────────────────────────────────────────────────

/// Check 1: Missing required variables
pub fn check_missing_variables(
    env_vars: &Vars,
    example_vars: &Vars,
    env_path: &str,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    if ignore.contains(IssueType::MissingVariable.as_str()) {
        return Vec::new();
    }

    // ⚠️ Iterate the **IndexMap**, not a HashSet difference.
    //
    // `HashSet::difference` yields hash order, and Rust seeds its hasher
    // randomly per process — so this reported the same missing variables in a
    // different order on every run. Five consecutive runs over the same file
    // produced five orderings. That makes the output undiffable, breaks any
    // golden-file test that covers more than one finding, and makes a human ask
    // what changed when nothing did.
    //
    // `example_vars` is an IndexMap and already holds the order the variables
    // appear in `.env.example` — which is also the order the reader is looking
    // at while they fix them.
    let env_keys: HashSet<_> = env_vars.keys().collect();

    example_vars
        .iter()
        .filter(|(key, _)| !env_keys.contains(key))
        .map(|(key, template_value)| Issue {
            severity: Severity::Error,
            issue_type: IssueType::MissingVariable,
            variable: key.to_string(),
            message: format!("Missing required variable: {}", key),
            location: env_path.to_string(),
            // ⚠️ I-036: `.env.example` cannot say "optional", and an empty
            // template value is the usual sign of one. The way to say it is
            // the contract — but a lone `[vars.X]` would switch the whole
            // project to the contract and stop every other template line
            // counting as required, so the hint starts from `spec init`.
            suggestion: under_its_old_name(key, env_vars).or(Some(
                if template_value.expose().trim().is_empty() {
                    format!(
                        "{}. If it is optional: run `evnx spec init`, \
                     then set `required = false` under [vars.{}] in .evnx.toml",
                        add_to(key, env_path),
                        crate::core::spec::toml_key(key)
                    )
                } else {
                    add_to(key, env_path)
                },
            )),
            auto_fixable: true,
        })
        .collect()
}

/// Lines the project's other readers read differently from evnx (RM-04).
/// Names the readers both ways and never prints a value.
pub fn check_reader_mismatch(
    doc: &crate::core::parser::Document,
    env_path: &str,
    readers: &[crate::core::dialect::Reader],
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    if ignore.contains(IssueType::ReaderMismatch.as_str()) {
        return Vec::new();
    }
    crate::core::dialect::mismatches(doc, readers)
        .into_iter()
        .map(|m| {
            let agree = if m.agree.is_empty() {
                "evnx reads".to_string()
            } else {
                format!("{} read", crate::core::dialect::names_with_evnx(&m.agree))
            };
            Issue {
                severity: Severity::Warning,
                issue_type: IssueType::ReaderMismatch,
                variable: m.key.clone(),
                message: format!(
                    "{} (line {}): {} {}, while {agree} it as written",
                    m.key,
                    m.line,
                    crate::core::dialect::names(&m.differ),
                    m.effect
                ),
                location: at(env_path, m.line),
                suggestion: Some(m.fix.to_string()),
                auto_fixable: false,
            }
        })
        .collect()
}

/// Bare `$NAME` references to a variable assigned only below them (D10). Kept
/// as written since 0.13.0, where 0.12.0 substituted the value from below, so
/// the value changed with no error. Names the variables, never a value.
pub fn check_forward_references(
    doc: &crate::core::parser::Document,
    env_path: &str,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    if ignore.contains(IssueType::ForwardReference.as_str()) {
        return Vec::new();
    }
    let key_at = |line: usize| {
        doc.entries
            .iter()
            .find(|e| e.span.line == line)
            .map(|e| e.key.clone())
            .unwrap_or_default()
    };
    doc.forward_references()
        .into_iter()
        .map(|(line, name, assigned)| Issue {
            severity: Severity::Warning,
            issue_type: IssueType::ForwardReference,
            variable: key_at(line),
            message: format!(
                "${name} on line {line} names {name}, which is assigned below it on line {assigned}. \
                 evnx expands top to bottom, so it keeps the text ${name}; Docker Compose reads it as empty"
            ),
            location: at(env_path, line),
            suggestion: Some(format!(
                "Move {name} above line {line}, or write ${{{name}}} so a missing value is an error"
            )),
            auto_fixable: false,
        })
        .collect()
}

/// Names a shell cannot `export` (D12). Since 0.13.0 the parser reads them, as
/// Docker Compose does; a process receives them, a shell does not.
pub fn check_shell_names(
    doc: &crate::core::parser::Document,
    env_path: &str,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    if ignore.contains(IssueType::NotShellName.as_str()) {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    doc.entries
        .iter()
        .filter(|e| !crate::core::parser::is_valid_key(&e.key) && seen.insert(e.key.clone()))
        .map(|e| Issue {
            severity: Severity::Warning,
            issue_type: IssueType::NotShellName,
            variable: e.key.clone(),
            message: format!(
                "A shell cannot export {} (line {}): Docker Compose, `evnx run` and Kubernetes \
                 pass it to a process, but `source`, `export` and `evnx convert --to shell` cannot",
                e.key, e.span.line
            ),
            location: at(env_path, e.span.line),
            suggestion: Some(
                "Keep it if only a process reads it. If a shell must, rename it with letters, \
                 digits and _, not starting with a digit"
                    .to_string(),
            ),
            auto_fixable: false,
        })
        .collect()
}

/// A name some environment files hold and others lack (N14-12).
///
/// `siblings` are the folder's other environment files, read by
/// [`Surroundings::of`](super::Surroundings::of); with none there is nothing to
/// compare, so a project with one env file sees no change. A warning, never
/// fixable: whether the name belongs everywhere is the author's call. With a
/// contract, a file is expected to lack a name declared optional or limited to
/// other environments. What `missing_variable` already reports for the checked
/// file is not repeated.
pub fn check_partial_presence(
    doc: &crate::core::parser::Document,
    vars: &Vars,
    siblings: &[crate::core::presence::EnvNames],
    template: &Vars,
    spec: &crate::core::spec::Spec,
    env_path: &str,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    use crate::core::presence::{EnvNames, partial};
    if ignore.contains(IssueType::PartialPresence.as_str()) || siblings.is_empty() {
        return Vec::new();
    }
    let file = std::path::Path::new(env_path)
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or(env_path);
    let me = EnvNames::new(file, vars.keys().cloned());
    let mut files = vec![me];
    files.extend(siblings.iter().cloned());
    let reported_as_missing = |f: &EnvNames, name: &str| {
        f.file == file
            && match spec.get(name) {
                Some(v) => v.is_required() && v.applies_to(f.environment.as_deref()),
                None => spec.is_empty() && template.contains_key(name),
            }
    };
    partial(&files, spec, &reported_as_missing)
        .into_iter()
        .map(|p| {
            let here = p.present_in.iter().any(|f| f == file);
            let line = doc
                .entries
                .iter()
                .find(|e| e.key == p.name)
                .map_or(0, |e| e.span.line);
            Issue {
                severity: Severity::Warning,
                issue_type: IssueType::PartialPresence,
                variable: p.name.clone(),
                message: format!(
                    "{} is in {} but not in {}",
                    p.name,
                    p.present_in.join(", "),
                    p.absent_from.join(", ")
                ),
                location: at(env_path, line),
                suggestion: Some(if here {
                    format!(
                        "Add {} to {}, or remove it everywhere with `evnx remove {} --all`",
                        p.name,
                        p.absent_from.join(", "),
                        p.name
                    )
                } else {
                    format!(
                        "Add {} to {file}, or remove it everywhere with `evnx remove {} --all` if it is stale",
                        p.name, p.name
                    )
                }),
                auto_fixable: false,
            }
        })
        .collect()
}

/// Values holding a NUL byte (B2 P0.6). An error: the file parses, but `exec`
/// refuses such an environment and Docker will not start the container.
pub fn check_nul_bytes(
    doc: &crate::core::parser::Document,
    env_path: &str,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    if ignore.contains(IssueType::NulByte.as_str()) {
        return Vec::new();
    }
    doc.nul_bytes()
        .map(|e| Issue {
            severity: Severity::Error,
            issue_type: IssueType::NulByte,
            variable: e.key.clone(),
            message: format!(
                "{} (line {}): a NUL byte inside the value. No process can receive it",
                e.key, e.span.line
            ),
            location: at(env_path, e.span.line),
            suggestion: Some(
                "Remove the NUL byte. It usually comes from a file saved as UTF-16, or a binary paste"
                    .to_string(),
            ),
            auto_fixable: false,
        })
        .collect()
}

/// Values holding a carriage return that ends no CRLF line (B2 P0.5). Always
/// checked, whatever the readers: the file is one variable to evnx and two to
/// python-dotenv and Node dotenv. Never prints the value.
pub fn check_lone_carriage_returns(
    doc: &crate::core::parser::Document,
    env_path: &str,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    if ignore.contains(IssueType::LoneCarriageReturn.as_str()) {
        return Vec::new();
    }
    doc.lone_carriage_returns()
        .map(|e| Issue {
            severity: Severity::Warning,
            issue_type: IssueType::LoneCarriageReturn,
            variable: e.key.clone(),
            message: format!(
                "{} (line {}): a carriage return inside the value. evnx and Docker Compose keep it; \
                 python-dotenv and Node dotenv end the line there and read what follows as another variable",
                e.key, e.span.line
            ),
            location: at(env_path, e.span.line),
            suggestion: Some(
                "Save the file with LF line endings. A carriage return on its own is the \
                 line ending of classic Mac OS, or a paste from one"
                    .to_string(),
            ),
            auto_fixable: false,
        })
        .collect()
}

/// Check: the same key assigned twice in one file.
///
/// ⚠️ **The parser cannot report this and never could.** It builds an
/// `IndexMap`, and `insert` overwrites — so `API_KEY=first` followed by
/// `API_KEY=second` silently becomes `second`, and the first value is gone
/// before any check sees the file. Neither `validate` nor `doctor` said a word.
///
/// Last-wins is a defensible parsing rule and is what dotenv implementations
/// generally do; evnx keeps it. What is not defensible is silence. A key written
/// twice in a `.env` is almost always a merge artefact or a copy-paste, and the
/// value the author expects is usually the first one.
///
/// This reads the document's entries rather than the parsed map, because by the
/// time there is a map the evidence is gone. Entries, not raw lines: a line
/// inside a multiline value is value text, so `A=1` there is not an assignment.
pub fn check_duplicate_keys(
    doc: &crate::core::parser::Document,
    env_path: &str,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    if ignore.contains(IssueType::DuplicateKey.as_str()) {
        return Vec::new();
    }

    // key -> the line numbers it is assigned on, in file order.
    let mut seen: IndexMap<&str, Vec<usize>> = IndexMap::new();
    for e in &doc.entries {
        seen.entry(e.key.as_str()).or_default().push(e.span.line);
    }

    seen.into_iter()
        .filter(|(_, lines)| lines.len() > 1)
        .map(|(key, lines)| {
            let last = *lines.last().expect("filtered on len > 1");
            let places = lines
                .iter()
                .map(|l| l.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            // Since 0.13.0 a reference between two assignments reads the
            // earlier one (D10), so removing it would change that value.
            let readers = doc.read_before_last(key);
            let (message, suggestion) = if readers.is_empty() {
                (
                    format!(
                        "{key} is assigned {} times (lines {places}) — only line {last} takes effect",
                        lines.len()
                    ),
                    format!(
                        "Remove the earlier assignments of {key}, or rename them if they were meant to differ"
                    ),
                )
            } else {
                let at = readers
                    .iter()
                    .map(|l| l.to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                (
                    format!(
                        "{key} is assigned {} times (lines {places}) — line {last} is its final value, \
                         and {} {at} {} an earlier one",
                        lines.len(),
                        if readers.len() == 1 { "line" } else { "lines" },
                        if readers.len() == 1 { "reads" } else { "read" },
                    ),
                    format!(
                        "evnx expands top to bottom, so removing an earlier {key} changes line {at}. \
                         Rename it if the two were meant to differ"
                    ),
                )
            };
            Issue {
                severity: Severity::Warning,
                issue_type: IssueType::DuplicateKey,
                variable: key.to_string(),
                message,
                location: env_path.to_string(),
                suggestion: Some(suggestion),
                auto_fixable: false,
            }
        })
        .collect()
}

/// Check 2: Extra variables (strict mode only)
pub fn check_extra_variables(
    env_vars: &Vars,
    example_vars: &Vars,
    env_path: &str,
    strict: bool,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    if !strict || ignore.contains(IssueType::ExtraVariable.as_str()) {
        return Vec::new();
    }

    // Ordered for the same reason as `check_missing_variables` above.
    let example_keys: HashSet<_> = example_vars.keys().collect();

    env_vars
        .keys()
        .filter(|key| !example_keys.contains(key))
        .map(|key| Issue {
            severity: Severity::Warning,
            issue_type: IssueType::ExtraVariable,
            variable: key.to_string(),
            message: format!("Extra variable not in .env.example: {}", key),
            location: env_path.to_string(),
            suggestion: Some(format!(
                "Add {} to .env.example or remove from {}",
                key, env_path
            )),
            auto_fixable: false,
        })
        .collect()
}

/// Check 2, with a contract: variables present but not declared **for this
/// environment** (I-039, I-043). Strict mode only, like the template version.
///
/// ⚠️ `--help` says the measure is `[vars]` when the project has a contract,
/// and the template is not consulted for anything else then — but this kept
/// comparing with `.env.example` and saying so, and suggested adding the name
/// to a file the contract had replaced.
///
/// A variable whose `environments` exclude this file is extra here too: it was
/// declared "production only", and that has to mean it is not wanted anywhere
/// else (the same reading `VarSpec::applies_to` gives requiredness).
pub fn check_spec_extras(
    env_vars: &Vars,
    spec: &Spec,
    env_name: Option<&str>,
    env_path: &str,
    strict: bool,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    if !strict || ignore.contains(IssueType::ExtraVariable.as_str()) {
        return Vec::new();
    }
    let extra = |key: &str, message: String, suggestion: String| Issue {
        severity: Severity::Warning,
        issue_type: IssueType::ExtraVariable,
        variable: key.to_string(),
        message,
        location: env_path.to_string(),
        suggestion: Some(suggestion),
        auto_fixable: false,
    };
    let mut out = Vec::new();
    for key in env_vars.keys() {
        match spec.get(key) {
            None => out.push(extra(
                key,
                format!("Extra variable not declared in [vars]: {key}"),
                format!(
                    "Declare it as [vars.{}] in .evnx.toml, or remove it from {env_path}",
                    crate::core::spec::toml_key(key)
                ),
            )),
            Some(declared) if !declared.applies_to(env_name) => {
                let only = declared
                    .environments
                    .as_deref()
                    .unwrap_or_default()
                    .join(", ");
                out.push(extra(
                    key,
                    format!("{key} is declared for {only} only, but set in {env_path}"),
                    match env_name {
                        Some(env) => format!(
                            "Remove it from {env_path}, or add \"{env}\" to `environments` in [vars.{}]", crate::core::spec::toml_key(key)
                        ),
                        None => format!("Remove it from {env_path}"),
                    },
                ));
            }
            Some(_) => {}
        }
    }
    out
}

/// One problem, one finding (I-035).
///
/// `SECRET_KEY=changeme` is a placeholder *and* "too weak": two findings for
/// one cause, and the weak-secret advice (rotate at the provider) is wrong for
/// a value nobody has filled in. The placeholder finding is the actionable one
/// and stays; the weak one is for a **real** value that is weak.
///
/// ⚠️ Done here, on the report, rather than by skipping placeholders inside
/// the weak check — so `--ignore placeholder_value` still leaves `changeme`
/// caught as weak.
pub fn one_finding_per_cause(mut issues: Vec<Issue>) -> Vec<Issue> {
    let placeholders: HashSet<String> = issues
        .iter()
        .filter(|i| i.issue_type == IssueType::PlaceholderValue)
        .map(|i| i.variable.clone())
        .collect();
    issues
        .retain(|i| !(i.issue_type == IssueType::WeakSecret && placeholders.contains(&i.variable)));
    issues
}

/// The env file and git (D-27, DEC-VA1): `exposure` is
/// [`crate::core::gitignore::exposure`] of the file, `None` outside a
/// repository.
///
/// Not covered by `.gitignore` is a **warning**: nothing has leaked yet, and a
/// CI job that writes `.env` into a checkout must not start failing on it.
/// Already **tracked** is an **error**: the values are in the history, and
/// only `git rm --cached` plus rotating them helps — the same words `doctor`
/// uses.
pub fn check_exposure(
    exposure: Option<crate::core::gitignore::Exposure>,
    env_path: &str,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    use crate::core::gitignore::Exposure;
    let (ty, severity, message, suggestion) = match exposure {
        Some(Exposure::Unignored) => (
            IssueType::EnvNotIgnored,
            Severity::Warning,
            format!("{env_path} is not covered by .gitignore — `git add .` would commit it"),
            "Add it to .gitignore (`evnx doctor --fix` adds `.env*` and keeps `.env.example`)"
                .to_string(),
        ),
        Some(Exposure::Tracked) => (
            IssueType::EnvTracked,
            Severity::Error,
            format!("{env_path} is tracked by git: its values are in the repository history"),
            format!(
                "git rm --cached {env_path}, commit, then rotate every secret it held \
                 (`evnx scan .` lists them)"
            ),
        ),
        Some(Exposure::Protected) | None => return Vec::new(),
    };
    if ignore.contains(ty.as_str()) {
        return Vec::new();
    }
    vec![Issue {
        severity,
        issue_type: ty,
        variable: String::new(),
        message,
        location: env_path.to_string(),
        suggestion: Some(suggestion),
        auto_fixable: false,
    }]
}

/// Names in the contract's `environments` lists that match nothing (I-042):
/// [`crate::core::spec::environment_problems`] as findings. Warnings — the
/// contract is still read — but the requirement they describe is not applied.
pub fn check_environments(
    spec: &Spec,
    env_name: Option<&str>,
    known: &[&str],
    env_path: &str,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    use crate::core::spec::EnvNameProblem;
    if ignore.contains(IssueType::UnknownEnvironment.as_str()) {
        return Vec::new();
    }
    let who = |vars: &[String]| match vars {
        [one] => format!("[vars.{}]", crate::core::spec::toml_key(one)),
        [first, rest @ ..] => format!(
            "[vars.{}] and {} more",
            crate::core::spec::toml_key(first),
            rest.len()
        ),
        [] => "[vars]".to_string(),
    };
    crate::core::spec::environment_problems(spec, env_name, known)
        .into_iter()
        .map(|p| match p {
            EnvNameProblem::Unknown { name, vars, meant } => Issue {
                severity: Severity::Warning,
                issue_type: IssueType::UnknownEnvironment,
                variable: vars[0].clone(),
                message: match &meant {
                    Some(m) => format!(
                        "{} lists environment '{name}' — did you mean '{m}'?",
                        who(&vars)
                    ),
                    None => format!(
                        "{} lists environment '{name}', which no .env.{name} file or common name matches",
                        who(&vars)
                    ),
                },
                location: crate::core::config::PROJECT_FILE.to_string(),
                suggestion: Some(format!(
                    "Correct it in `environments`: as written, '{name}' matches no file, so \
                     the requirement is checked nowhere under that name"
                )),
                auto_fixable: false,
            },
            EnvNameProblem::NearMiss {
                file_env,
                listed,
                vars,
            } => Issue {
                severity: Severity::Warning,
                issue_type: IssueType::UnknownEnvironment,
                variable: vars[0].clone(),
                message: format!(
                    "{env_path} is not '{listed}': {} limited to '{listed}' {} not checked in it",
                    crate::utils::string::pluralize(vars.len(), "variable", "variables"),
                    if vars.len() == 1 { "is" } else { "are" }
                ),
                location: env_path.to_string(),
                suggestion: Some(format!(
                    "Rename the file .env.{listed}, or add \"{file_env}\" to `environments` in {}",
                    who(&vars)
                )),
                auto_fixable: false,
            },
        })
        .collect()
}

/// The command that puts a new secret in `name`, for the file being checked.
fn generate_hint(name: &str, env_path: &str) -> String {
    use crate::core::shell::word;
    if env_path.starts_with('<') {
        // Standard input: there is no file for `set` to write.
        return "Run: openssl rand -hex 32".to_string();
    }
    let file = env_path.strip_prefix("./").unwrap_or(env_path);
    let env = if file == ".env" {
        String::new()
    } else {
        format!(" --env {}", word(file))
    };
    format!("Run: evnx set {} --generate{env}", word(name))
}

/// Check 3: Placeholder values
///
/// An empty value of a variable the contract does not require here
/// (`required = false`, or `environments` without this one) is unset, not a
/// placeholder: there is nothing to replace.
/// The password of a URL that still carries a template's sample one
/// (`postgresql://user:password@localhost/db`).
///
/// 0.16.2 (E2c, E2e): the catalogue's connection strings show `user:password@`
/// so they are marked secret, and `DATABASE_URL` is the one PostgreSQL name
/// required. A `.env` copied from the template then held a required URL with
/// a sample password that no check named (N1).
fn sample_url_password(value: &str) -> Option<&str> {
    let range = crate::core::classify::url_password(value.trim())?;
    let password = &value.trim()[range];
    const SAMPLES: &[&str] = &["password", "pass", "passwd", "changeme", "secret", "pwd"];
    SAMPLES
        .contains(&password.to_ascii_lowercase().as_str())
        .then_some(password)
}

pub fn check_placeholders(
    env_vars: &Vars,
    spec: &crate::core::spec::Spec,
    env_label: Option<&str>,
    env_path: &str,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    if ignore.contains(IssueType::PlaceholderValue.as_str()) {
        return Vec::new();
    }
    let optional = |k: &str| {
        spec.get(k)
            .is_some_and(|v| !v.is_required() || !v.applies_to(env_label))
    };

    env_vars
        .iter()
        .map(|(k, v)| (k, v.expose()))
        .filter(|(k, v)| !(v.is_empty() && optional(k)))
        .filter(|(k, v)| is_placeholder(k, v))
        .map(|(key, _value): (&String, &str)| {
            // E2h (owner, 2026-12-13): a placeholder in a name the contract
            // does not require here is a warning. A fresh
            // `init --blueprint t3_modern` gave 23 errors, almost all
            // optional Stripe, S3 and Clerk names, so the first command
            // after init failed. Required names still fail.
            let severity = if optional(key) {
                Severity::Warning
            } else {
                Severity::Error
            };
            let suggestion = match key.as_str() {
                k if crate::core::generate::plan(k, spec).is_ok() => {
                    Some(generate_hint(k, env_path))
                }
                k if k.contains("AWS") => Some("Get from AWS Console".to_string()),
                k if k.contains("STRIPE") => Some("Get from Stripe Dashboard".to_string()),
                _ => None,
            };

            Issue {
                severity,
                issue_type: IssueType::PlaceholderValue,
                variable: key.clone(),
                // E6 (F10-e, 0.16.2): an empty value is empty; "placeholder"
                // suggested the user had typed something wrong.
                message: if _value.trim().is_empty() {
                    format!("{key} is empty")
                } else {
                    format!("{key} looks like a placeholder")
                },
                location: env_path.to_string(),
                suggestion,
                // ⚠️ Ask the fixer rather than asserting. A placeholder in
                // `DB_NAME` has no value evnx can supply, and claiming
                // "fixable with --fix" for it sends the user to a command that
                // will leave the line as it found it.
                auto_fixable: super::policy::suggest_fix(
                    key,
                    _value,
                    &IssueType::PlaceholderValue,
                    // A placeholder is not a credential, so the weak-secret
                    // policy has nothing to say about it either way.
                    super::policy::WeakSecretPolicy::PlaceholdersOnly,
                    spec,
                )
                .is_actionable(),
            }
        })
        .chain(
            env_vars
                .iter()
                .filter_map(|(k, v)| sample_url_password(v.expose()).map(|_| k))
                .map(|key| Issue {
                    severity: if optional(key) {
                        Severity::Warning
                    } else {
                        Severity::Error
                    },
                    issue_type: IssueType::PlaceholderValue,
                    variable: key.clone(),
                    message: format!("{key} still has the sample password in its URL"),
                    location: env_path.to_string(),
                    suggestion: Some("Put the real user and password in the URL".to_string()),
                    // Never: the rest of the URL is real, and --fix would
                    // replace all of it.
                    auto_fixable: false,
                }),
        )
        .collect()
}

/// Check 4: Boolean string trap
pub fn check_boolean_trap(env_vars: &Vars, env_path: &str, ignore: &HashSet<String>) -> Vec<Issue> {
    if ignore.contains(IssueType::BooleanTrap.as_str()) {
        return Vec::new();
    }

    env_vars
        .iter()
        .map(|(k, v)| (k, v.expose()))
        .filter(|(_, v)| *v == "False" || *v == "True")
        .map(|(key, value)| Issue {
            severity: Severity::Warning,
            issue_type: IssueType::BooleanTrap,
            variable: key.clone(),
            message: format!("{} is set to \"{}\" (string, not boolean)", key, value),
            location: env_path.to_string(),
            // ⚠️ I-261: this said "Use true or 0" for `True` — the opposite
            // value in its second spelling.
            suggestion: Some(if value == "False" {
                "Use false or 0 for proper boolean handling".to_string()
            } else {
                "Use true or 1 for proper boolean handling".to_string()
            }),
            auto_fixable: true,
        })
        .collect()
}

/// F14-5: a secret-shaped value under a browser-exposed prefix.
///
/// The bundler inlines `VITE_*`, `NEXT_PUBLIC_*` and the rest into the client
/// bundle, so the value is readable by anyone who loads the site. An error, and
/// judged on the **value** only (a provider key, a private key, a password in a
/// URL): a public-by-design key such as an analytics id or a publishable key is
/// not secret-shaped, and a name that merely says `KEY` is not enough to fail.
///
/// A **name** that looks secret under such a prefix (`NEXT_PUBLIC_API_SECRET`,
/// `PUBLIC_DB_PASSWORD`) is a warning whatever the value, placeholders and weak
/// values included: the variable is wired to ship to the browser, so the real
/// value will too. A name that gets the error is not warned about as well.
///
/// DOGF-1/2: who decides "is this a secret", in order: the contract's
/// `secret`, then the value, then the name.
///
/// * `secret = true`: any real value is the error, publishable shape or not.
/// * `secret = false`: no finding, except a strong secret shape, which is a
///   `contract_secret_mismatch` warning rather than silence.
/// * Undeclared: a value public by design (`sb_publishable_…`, an `anon` JWT,
///   a Sentry DSN, see `heuristic::is_public_by_design`) is no finding at all.
pub fn check_public_secrets(
    env_vars: &Vars,
    spec: &crate::core::spec::Spec,
    env_path: &str,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    use crate::core::classify::{is_secret_shaped, url_password};
    use crate::core::secretscan::heuristic::is_public_by_design;
    let skip_value = ignore.contains(IssueType::PublicSecret.as_str());
    let skip_name = ignore.contains(IssueType::PublicSecretName.as_str());
    let skip_mismatch = ignore.contains(IssueType::ContractSecretMismatch.as_str());
    if skip_value && skip_name && skip_mismatch {
        return Vec::new();
    }
    env_vars
        .iter()
        .map(|(k, v)| (k, v.expose()))
        .filter_map(|(name, value)| {
            let (prefix, tool) = crate::core::secretscan::rules::public_prefix(name)?;
            let real = !value.trim().is_empty() && !is_placeholder(name, value);
            let public = is_public_by_design(name, value);
            let strong = real
                && !public
                && (is_secret_shaped(value) || url_password(value).is_some());
            let issue = |severity, issue_type, message: String, suggestion: &str| Issue {
                severity,
                issue_type,
                variable: name.clone(),
                message,
                location: env_path.to_string(),
                suggestion: Some(suggestion.to_string()),
                auto_fixable: false,
            };
            let declared = spec.get(name).and_then(|v| v.secret);
            if declared == Some(false) {
                return (strong && !skip_mismatch).then(|| {
                    issue(
                        Severity::Warning,
                        IssueType::ContractSecretMismatch,
                        format!(
                            "{name} is declared `secret = false`, but its value looks like                              a secret key, and {tool} ships it in the browser bundle"
                        ),
                        "Check the value: if it is a secret key, rotate it and keep it on                          the server; if it is public, keep `secret = false`",
                    )
                });
            }
            if real && (strong || declared == Some(true)) {
                if skip_value {
                    return None;
                }
                let message = if declared == Some(true) {
                    format!(
                        "{name} is declared `secret = true` in the contract, but sits under                          {prefix}, which {tool} ships in the browser bundle — anyone who                          loads the site can read it"
                    )
                } else if names_a_public_value(name) {
                    format!(
                        "{name} looks like a secret key under a publishable name, and                          {prefix} makes {tool} ship it in the browser bundle — anyone who                          loads the site can read it"
                    )
                } else {
                    format!(
                        "{name} holds a secret under {prefix}, which {tool} ships in the                          browser bundle — anyone who loads the site can read it"
                    )
                };
                return Some(issue(
                    Severity::Error,
                    IssueType::PublicSecret,
                    message,
                    "Rotate the value where it is issued, and read it on the server                      under a name without the public prefix",
                ));
            }
            if skip_name || public || !secret_like_public_name(name, prefix) {
                return None;
            }
            Some(issue(
                Severity::Warning,
                IssueType::PublicSecretName,
                format!(
                    "{name} is named like a secret under {prefix}, which {tool} ships in                      the browser bundle — whatever value it gets, anyone who loads the                      site can read it"
                ),
                "Keep the secret on the server under a name without the public                  prefix; a value meant to be public is better named without                  SECRET, PASSWORD, PRIVATE, TOKEN or KEY",
            ))
        })
        .collect()
}

/// A name that says its value is meant to be public: `…_PUBLISHABLE_KEY`,
/// `…_ANON_KEY`, `…_PUBLIC_KEY`. A secret-shaped value there is a mix-up worth
/// naming (`sb_secret_…` pasted into the publishable slot).
fn names_a_public_value(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.contains("PUBLISHABLE") || upper.contains("ANON") || upper.ends_with("PUBLIC_KEY")
}

/// The part of `name` after a browser-exposed `prefix` reads like a secret:
/// validate's strict secret-name rule (`_SECRET`, `_KEY`, `_PASSWORD`,
/// `_TOKEN`, …), or the words PASSWORD, SECRET, PRIVATE or TOKEN anywhere.
/// Names that are public by design are left out: a publishable or public key
/// (already ignored by the name rule), a Supabase anon key, a reCAPTCHA site
/// key. So are names whose last segment says what kind of value it is rather
/// than a secret: `REACT_APP_TOKEN_URL`, `VITE_OIDC_TOKEN_ENDPOINT`,
/// `EXPO_PUBLIC_PRIVATE_MODE`.
fn secret_like_public_name(name: &str, prefix: &str) -> bool {
    use crate::core::classify::{Strictness, is_secret_name};
    let upper = name.to_uppercase();
    let rest = upper.strip_prefix(prefix).unwrap_or(&upper);
    if ["ANON_KEY", "SITE_KEY"].iter().any(|p| rest.ends_with(p)) {
        return false;
    }
    let last = rest.rsplit('_').next().unwrap_or(rest);
    if rest.contains('_') && ["URL", "URI", "ENDPOINT", "MODE", "ENABLED"].contains(&last) {
        return false;
    }
    is_secret_name(rest, Strictness::Strict)
        || ["PASSWORD", "SECRET", "PRIVATE", "TOKEN"]
            .iter()
            .any(|w| rest.contains(w))
}

/// Check 5: Weak SECRET_KEY
pub fn check_weak_secret(
    env_vars: &Vars,
    spec: &crate::core::spec::Spec,
    env_path: &str,
    ignore: &HashSet<String>,
    weak_secrets: super::policy::WeakSecretPolicy,
) -> Vec<Issue> {
    if ignore.contains(IssueType::WeakSecret.as_str()) {
        return Vec::new();
    }

    // ⚠️ Every secret-shaped key, not the literal `SECRET_KEY`. This was
    // `env_vars.get("SECRET_KEY")` — one hardcoded lookup — so `JWT_SECRET=123`,
    // `SESSION_SECRET=weak` and `DB_PASSWORD=dev` all validated clean while the
    // identically-worthless `SECRET_KEY=123` was an error (N2, 2026-09-24).
    // `is_weak_secret_key` always took any key; only the call site was narrow.
    env_vars
        .iter()
        .map(|(k, v)| (k, v.expose()))
        .filter(|(name, _)| {
            crate::core::classify::is_secret_name(name, crate::core::classify::Strictness::Strict)
        })
        .filter(|(name, value)| is_weak_secret_key(name, value))
        .map(|(name, value)| Issue {
            severity: Severity::Error,
            issue_type: IssueType::WeakSecret,
            variable: name.clone(),
            message: format!("{name} is too weak or predictable"),
            location: env_path.to_string(),
            // ⚠️ Two different sentences, because there are two different
            // actions. When the value is a placeholder — or the person has
            // asked for rotation outright — `--fix` will do it and the advice
            // is the one-liner. When there is a *real credential* behind it and
            // nobody asked, the action is to rotate it **where it is issued**
            // first; a new value evnx invents that the provider does not have
            // is an outage, not a repair. `--fix` deliberately declines that
            // case — see `policy::suggest_fix`.
            //
            // ⚠️ I-260: and a key someone else issues gets neither the
            // one-liner nor the flag — `--fix` will not generate it under any
            // flag (DEC-VA5), so naming either sends the person to a dead end.
            suggestion: Some(
                match (
                    crate::core::generate::plan(name, spec).is_ok(),
                    is_placeholder(name, value),
                ) {
                    (true, placeholder)
                        if placeholder
                            || weak_secrets == super::policy::WeakSecretPolicy::Rotate =>
                    {
                        generate_hint(name, env_path)
                    }
                    (true, _) => format!(
                        "Rotate {name} where it is issued, then replace it here. \
                         `--fix` will not: it cannot tell a real credential from an \
                         unfilled placeholder. Pass --fix --rotate-weak-secrets if \
                         nothing else holds this value"
                    ),
                    (false, true) => {
                        format!("Get {name} from where it is issued — evnx cannot invent it")
                    }
                    (false, false) => {
                        format!("Rotate {name} where it is issued, then replace it here")
                    }
                },
            ),
            // ⛔ Not `true`. This said `true` for every finding while
            // `suggest_fix` returned an unconditional `GenerateSecret`, so the
            // report advertised `--fix` over working credentials and `--fix`
            // obliged. The two must agree, so ask the fixer rather than
            // asserting — the same shape `check_placeholders` already uses.
            auto_fixable: super::policy::suggest_fix(
                name,
                value,
                &IssueType::WeakSecret,
                weak_secrets,
                spec,
            )
            .is_actionable(),
        })
        .collect()
}

/// Check 6: localhost in Docker context
pub fn check_localhost_docker(
    env_vars: &Vars,
    env_path: &str,
    has_docker: bool,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    if !has_docker || ignore.contains(IssueType::LocalhostInDocker.as_str()) {
        return Vec::new();
    }

    env_vars
        .iter()
        .map(|(k, v)| (k, v.expose()))
        .filter(|(k, v)| {
            (v.contains("localhost") || v.contains("127.0.0.1"))
                && (k.contains("URL") || k.contains("HOST") || k.contains("ADDR"))
        })
        .map(|(key, _)| Issue {
            severity: Severity::Warning,
            issue_type: IssueType::LocalhostInDocker,
            variable: key.clone(),
            message: format!("{} uses localhost/127.0.0.1", key),
            location: env_path.to_string(),
            suggestion: Some("In Docker, use service name instead (e.g., db:5432)".to_string()),
            auto_fixable: false,
        })
        .collect()
}

/// Check 7: Format validation (URL, port, email), by the variable's name.
///
/// On by default, and always a warning: a name heuristic must not fail a build
/// at the default `--fail-on error`. A name declared in `[vars]` is skipped,
/// because its declared `format` is authoritative (and is checked whether or
/// not this runs).
pub fn check_formats(
    env_vars: &Vars,
    env_path: &str,
    validate: bool,
    spec: &Spec,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    if !validate {
        return Vec::new();
    }

    let mut issues = Vec::new();

    for (key, value) in env_vars.iter().map(|(k, v)| (k, v.expose())) {
        if spec.get(key).is_some() {
            continue;
        }
        let key_upper = key.to_uppercase();

        // URL validation
        if (key_upper.contains("URL")
            || key_upper.contains("URI")
            || key_upper.contains("ENDPOINT"))
            && !value.is_empty()
            && !ignore.contains(IssueType::InvalidUrl.as_str())
            && !validate_url(value)
        {
            issues.push(Issue {
                severity: Severity::Warning,
                issue_type: IssueType::InvalidUrl,
                variable: key.clone(),
                message: format!("{} does not appear to be a valid URL", key),
                location: env_path.to_string(),
                suggestion: Some("Expected format: https://example.com/path".to_string()),
                auto_fixable: false,
            });
        }

        // Port validation
        if key_upper.contains("PORT")
            && !value.is_empty()
            && !ignore.contains(IssueType::InvalidPort.as_str())
            && !validate_port(value)
        {
            issues.push(Issue {
                severity: Severity::Warning,
                issue_type: IssueType::InvalidPort,
                variable: key.clone(),
                message: format!("{} is not a valid port number (1-65535)", key),
                location: env_path.to_string(),
                suggestion: Some("Expected format: 8080".to_string()),
                auto_fixable: false,
            });
        }

        // Email validation
        if (key_upper.contains("EMAIL") || key_upper.contains("MAIL"))
            && !value.is_empty()
            && !ignore.contains(IssueType::InvalidEmail.as_str())
            && !validate_email(value)
        {
            issues.push(Issue {
                severity: Severity::Warning,
                issue_type: IssueType::InvalidEmail,
                variable: key.clone(),
                message: format!("{} does not appear to be a valid email", key),
                location: env_path.to_string(),
                suggestion: Some("Expected format: user@example.com".to_string()),
                auto_fixable: false,
            });
        }
    }

    issues
}

// ─────────────────────────────────────────────────────────────
// Tests for Pure Functions
// ─────────────────────────────────────────────────────────────

/// "Add KEY=<value> to ./.env". Input that is no file (`<stdin>`) has nowhere
/// to add it to, so the target is left out rather than named as `<stdin>`.
/// The old name of `key` when the file still has it: evnx's catalogue wrote
/// `HF_API_TOKEN` until 0.16.2, and no Hugging Face tool reads that.
fn under_its_old_name(key: &str, env_vars: &Vars) -> Option<String> {
    (key == "HF_TOKEN" && env_vars.contains_key("HF_API_TOKEN")).then(|| {
        "HF_API_TOKEN is here, and Hugging Face tools read HF_TOKEN: \
         evnx rename HF_API_TOKEN HF_TOKEN --all"
            .to_string()
    })
}

fn add_to(key: &str, env_path: &str) -> String {
    if env_path.starts_with('<') {
        format!("Add {key}=<value>")
    } else {
        format!("Add {key}=<value> to {env_path}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_placeholder() {
        assert!(is_placeholder("", "YOUR_KEY_HERE"));
        assert!(is_placeholder("", "changeme"));
        assert!(!is_placeholder("", "sk_live_abc123"));
        assert!(is_placeholder("", "")); // empty is placeholder
    }

    /// ⛔ **Real values that `--fix` overwrote.**
    ///
    /// Every pattern was a substring test, and `--fix` acts on this verdict by
    /// replacing the value. These three were all destroyed:
    ///
    /// ```text
    /// DB_PASSWORD=Tr0ub4dor<3horse          → random hex        (matched `<`)
    /// DATABASE_URL=postgres://u:pw@db/todos → https://example.com (matched `todo`)
    /// MAIL_FROM=ops@acme.example.corp       → user@example.com    (matched `example`)
    /// ```
    #[test]
    fn a_real_value_is_not_a_placeholder() {
        for value in [
            "Tr0ub4dor<3horse",             // a passphrase, as every guide suggests
            "postgres://u:pw@db/todos",     // a to-do app's database
            "ops@acme.example.corp",        // a real sender under a real domain
            "example.internal.corp",        // a real internal host
            "postgres://u:p@db/example_db", // a database literally called example_db
            "a<b",                          // a comparison in a value
            "2>&1",                         // shell redirection
            "my_todo_list_key",             // `todo` in the middle
            "Sup3rS3cretPassw0rd",
        ] {
            assert!(
                !is_placeholder("", value),
                "{value:?} is a real value and was called a placeholder"
            );
        }
    }

    /// The complement: everything a template or generator actually writes must
    /// still be caught, or `validate` stops doing its job.
    #[test]
    fn a_genuine_placeholder_is_still_detected() {
        for value in [
            "",
            "   ",
            "your_api_key_value", // what `evnx init` emits
            "YOUR_KEY_HERE",
            "your-secret",
            "CHANGE_ME",
            "changeme",
            "replace_me_please",
            "<replace-with-token>",
            "<>",
            "placeholder",
            "TODO",
            "tbd",
            "FIXME",
            "xxx",
            "xxxxxxxx",
            "example",
            "none",
            "null",
            // RFC 2606 reserved documentation domains: a host nobody owns.
            "https://api.example.com/v1",
            "https://example.org",
            "postgres://u:p@db.example.net:5432/app",
        ] {
            assert!(
                is_placeholder("", value),
                "{value:?} is a placeholder and was not detected"
            );
        }
    }

    /// ⚠️ `<` and `>` only count when they wrap the **whole** value. A template
    /// marks a hole as `<name>`; a passphrase just contains a bracket.
    #[test]
    fn brackets_count_only_when_they_wrap_the_whole_value() {
        assert!(is_placeholder("", "<your-key>"));
        assert!(!is_placeholder("", "<partial"));
        assert!(!is_placeholder("", "trailing>"));
        assert!(!is_placeholder("", "a<b>c"));
        assert!(!is_placeholder("", "<"));
    }

    #[test]
    fn test_is_weak_secret_key() {
        assert!(is_weak_secret_key("SECRET_KEY", "short"));
        assert!(is_weak_secret_key(
            "SECRET_KEY",
            "this-is-a-test-secret-key"
        ));
        // A signing key holds itself to 32; every other credential to 16, so an
        // AWS access key ID at its specified 20 characters is not weak.
        assert!(!is_weak_secret_key("AWS_KEY", "AKIA4OZRMFJ3VREALKEY"));
        assert!(is_weak_secret_key("SECRET_KEY", "AKIA4OZRMFJ3VREALKEY"));
        assert!(is_weak_secret_key("AWS_KEY", "short"));

        // A long provider token is not weak because it happens to contain a
        // word from the list. Separator and digits must both be irrelevant —
        // the first attempt at this keyed on charset and needed a digit, so a
        // real SendGrid key (which has none) still came back weak.
        for sep in ["", ".", "-", "_", "/", "+", "="] {
            for tail in [
                "1234WxYzZzYyXxWwVvUuTtSsRrQq",
                "WxYzZzYyXxWwVvUuTtSsRrQqPpOo",
            ] {
                let value = format!("SG{sep}abcdEfGhIjKlMnOpQrStUv{tail}");
                assert!(
                    !is_weak_secret_key("SENDGRID_API_KEY", &value),
                    "separator {sep:?} / tail {tail:?} must not change the verdict"
                );
            }
        }
        // …but a weak word that dominates a short value still counts.
        assert!(is_weak_secret_key("DB_PASSWORD", "supersecretvalue"));
        assert!(is_weak_secret_key(
            "SECRET_KEY",
            "password1234password1234password1234"
        ));
        assert!(!is_weak_secret_key(
            "SECRET_KEY",
            "a7b9c4d1e8f2g5h3i6j0k9l8m7n6o5p4q3r2s1t0"
        ));
    }

    #[test]
    fn test_validate_url() {
        assert!(validate_url("https://example.com"));
        assert!(validate_url("http://localhost:8080/path"));

        // ⚠️ These are the reason this changed. Every one is a value evnx
        // itself writes or a user will certainly have, and every one was
        // rejected as "not a valid URL" before 2026-09-24.
        assert!(validate_url("postgresql://user:pw@localhost:5432/db"));
        assert!(validate_url("redis://localhost:6379"));
        assert!(validate_url("amqp://guest@localhost"));
        assert!(validate_url("mongodb+srv://cluster.example.net/db"));
        assert!(validate_url("s3://bucket/key"));
        // ⚠️ This line used to assert `!validate_url(...)`, pinning the bug.
        assert!(validate_url("ftp://example.com"));

        assert!(!validate_url("not-a-url"));
        assert!(!validate_url("://no-scheme"));
        assert!(!validate_url("http://"), "an empty authority is not a URL");
        assert!(!validate_url("1http://x"), "a scheme starts with a letter");
        assert!(!validate_url("http://has space/x"));
    }

    #[test]
    fn test_validate_port() {
        // Valid ports
        assert!(validate_port("1"));
        assert!(validate_port("80"));
        assert!(validate_port("443"));
        assert!(validate_port("8080"));
        assert!(validate_port("65535"));

        // Invalid ports
        assert!(!validate_port("0")); // port 0 is reserved
        assert!(!validate_port("65536")); // exceeds u16::MAX
        assert!(!validate_port("abc")); // non-numeric
        assert!(!validate_port("")); // empty
        assert!(!validate_port("12.34")); // decimal
        assert!(!validate_port("-1")); // negative (regex fails)
        assert!(!validate_port("999999")); // too many digits (regex fails)
    }

    #[test]
    fn test_check_missing_variables() {
        let mut env = Vars::new();
        env.insert("DB_URL".to_string(), "postgres://localhost".into());

        let mut example = Vars::new();
        example.insert("DB_URL".to_string(), "".into());
        example.insert("API_KEY".to_string(), "".into());

        let issues = check_missing_variables(&env, &example, ".env", &HashSet::new());
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].variable, "API_KEY");
        assert_eq!(issues[0].severity, Severity::Error);
    }

    #[test]
    fn test_check_boolean_trap() {
        let mut env = Vars::new();
        env.insert("DEBUG".to_string(), "True".into());

        let issues = check_boolean_trap(&env, ".env", &HashSet::new());
        assert_eq!(issues.len(), 1);
        assert!(issues[0].message.contains("string, not boolean"));
    }

    /// I-261: the advice for `True` named `0`, which is false.
    #[test]
    fn t_i261_the_boolean_advice_keeps_the_value() {
        for (value, advice) in [
            ("True", "Use true or 1 for proper boolean handling"),
            ("False", "Use false or 0 for proper boolean handling"),
        ] {
            let mut env = Vars::new();
            env.insert("DEBUG".to_string(), value.into());
            let issues = check_boolean_trap(&env, ".env", &HashSet::new());
            assert_eq!(issues[0].suggestion.as_deref(), Some(advice), "{value}");
        }
    }
}

// ─────────────────────────────────────────────────────────────
// Spec-aware checks — slice 3 of Proposal D
//
// ⚠️ These run **instead of** `check_missing_variables` when the project
// declares a `[vars]` contract, not alongside it. Both answer "what is
// required", and the template's answer is the one the spec exists to replace:
// `.env.example` cannot say optional, so every line in it counts.
// ─────────────────────────────────────────────────────────────

use crate::core::spec::Spec;

/// Variables the spec declares required, applicable to this environment, and
/// absent from the file being checked.
pub fn check_spec_required(
    env_vars: &Vars,
    spec: &Spec,
    env_name: Option<&str>,
    env_path: &str,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    if ignore.contains(IssueType::MissingVariable.as_str()) {
        return Vec::new();
    }

    crate::core::spec::missing_required(spec, |k| env_vars.contains_key(k), env_name)
        .into_iter()
        .map(|key| Issue {
            severity: Severity::Error,
            issue_type: IssueType::MissingVariable,
            variable: key.to_string(),
            message: format!("Missing required variable: {key}"),
            location: env_path.to_string(),
            suggestion: under_its_old_name(key, env_vars).or(Some(
                match spec.get(key).and_then(|v| v.description.as_deref()) {
                    // The spec already says what the variable is for, so the
                    // suggestion can say it too rather than repeating the name.
                    Some(d) => format!("{} — {d}", add_to(key, env_path)),
                    None => add_to(key, env_path),
                },
            )),
            auto_fixable: true,
        })
        .collect()
}

/// The variable an unquoted `[vars.a.b.c]` meant: `a.b.c`, when the unknown
/// key `b` is a table that leads, one table at a time, to `[vars.X]` keys.
fn dotted_name(name: &str, key: &str, declared: &crate::core::spec::VarSpec) -> Option<String> {
    let mut path = format!("{name}.{key}");
    let mut table = declared.extra.get(key)?.as_table()?;
    loop {
        if table
            .keys()
            .any(|k| crate::core::spec::VarSpec::KEYS.contains(&k.as_str()))
        {
            return Some(path);
        }
        let (k, v) = table.iter().next().filter(|_| table.len() == 1)?;
        path = format!("{path}.{k}");
        table = v.as_table()?;
    }
}

/// Keys under `[vars.X]` that evnx does not understand (I-187, DEC-SP5).
///
/// ⚠️ An error, not a warning. `[vars.OPT] requird = false` leaves OPT
/// required and `[vars.SEC] secrett = true` leaves SEC undeclared, so the
/// contract `validate` is checking is not the one its author wrote. Every other
/// command warns about the same key when it loads the config.
pub fn check_spec_keys(spec: &Spec, ignore: &HashSet<String>) -> Vec<Issue> {
    if ignore.contains(IssueType::UnknownSpecKey.as_str()) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (name, declared) in spec {
        for key in declared.unknown_keys() {
            out.push(Issue {
                severity: Severity::Error,
                issue_type: IssueType::UnknownSpecKey,
                variable: name.clone(),
                message: format!(
                    "Unknown key `{key}` in [vars.{}] — evnx ignores it",
                    crate::core::spec::toml_key(name)
                ),
                location: crate::core::config::PROJECT_FILE.to_string(),
                suggestion: Some(
                    match (
                        dotted_name(name, key, declared),
                        crate::core::spec::known_key_like(key),
                    ) {
                        // D12: `[vars.spring.datasource.url]` is nested tables in
                        // TOML, not one variable whose name has dots.
                        (Some(full), _) => format!(
                            "TOML reads the dots in [vars.{full}] as nested tables. To declare the \
                         variable {full}, quote its name: [vars.{}]",
                            crate::core::spec::toml_key(&full)
                        ),
                        (None, Some(k)) => format!("Did you mean `{k}`?"),
                        (None, None) => format!(
                            "Remove it; [vars.{}] understands {}",
                            crate::core::spec::toml_key(name),
                            crate::core::spec::VarSpec::KEYS.join(", ")
                        ),
                    },
                ),
                auto_fixable: false,
            });
        }
    }
    out
}

/// Values that do not match the format their `[vars]` entry declares.
///
/// ⚠️ An empty value is not reported here. It is either a missing variable —
/// which `check_spec_required` already covers — or a deliberate blank, and
/// reporting the same fact twice under two names makes a report harder to act
/// on, not more thorough.
pub fn check_spec_format(
    env_vars: &Vars,
    spec: &Spec,
    env_name: Option<&str>,
    env_path: &str,
    ignore: &HashSet<String>,
) -> Vec<Issue> {
    if ignore.contains(IssueType::FormatMismatch.as_str()) {
        return Vec::new();
    }

    let mut out = Vec::new();
    for (key, value) in env_vars {
        let Some(declared) = spec.get(key) else {
            continue;
        };
        if !declared.applies_to(env_name) {
            continue;
        }
        let Some(format) = &declared.format else {
            continue;
        };
        let value = value.expose().trim();
        if value.is_empty() || format.matches(value) {
            continue;
        }

        out.push(Issue {
            severity: Severity::Error,
            issue_type: IssueType::FormatMismatch,
            variable: key.clone(),
            message: format!("{key} is not {}", format.describe()),
            location: env_path.to_string(),
            suggestion: Some(format!(
                "Fix the value, or relax `format` in [vars.{}]",
                crate::core::spec::toml_key(key)
            )),
            // ⚠️ Not auto-fixable, and must not become so. evnx knows the value
            // is wrong; it has no idea what the right one is.
            auto_fixable: false,
        });
    }
    out
}

#[cfg(test)]
mod spec_check_tests {
    use super::*;
    use crate::core::secret::Vars;
    use crate::core::spec::Spec;

    fn spec(src: &str) -> Spec {
        #[derive(serde::Deserialize)]
        struct W {
            #[serde(default)]
            vars: Spec,
        }
        toml::from_str::<W>(src).expect("valid spec").vars
    }

    fn env(pairs: &[(&str, &str)]) -> Vars {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), (*v).into()))
            .collect()
    }

    #[test]
    fn an_optional_variable_is_not_reported_missing() {
        let s = spec("[vars.NEEDED]\n[vars.OPTIONAL]\nrequired = false\n");
        let issues = check_spec_required(&env(&[]), &s, None, ".env", &HashSet::new());
        let names: Vec<&str> = issues.iter().map(|i| i.variable.as_str()).collect();
        assert_eq!(names, ["NEEDED"]);
    }

    #[test]
    fn a_production_only_variable_is_ignored_in_staging() {
        let s = spec("[vars.PROD_KEY]\nenvironments = [\"production\"]\n");
        assert!(
            check_spec_required(
                &env(&[]),
                &s,
                Some("staging"),
                ".env.staging",
                &HashSet::new()
            )
            .is_empty()
        );
        assert_eq!(
            check_spec_required(
                &env(&[]),
                &s,
                Some("production"),
                ".env.production",
                &HashSet::new()
            )
            .len(),
            1
        );
    }

    #[test]
    fn a_description_reaches_the_suggestion() {
        let s = spec("[vars.DATABASE_URL]\ndescription = \"Primary Postgres\"\n");
        let issues = check_spec_required(&env(&[]), &s, None, ".env", &HashSet::new());
        assert!(
            issues[0]
                .suggestion
                .as_ref()
                .unwrap()
                .contains("Primary Postgres")
        );
    }

    #[test]
    fn a_value_that_does_not_match_its_format_is_reported() {
        let s = spec("[vars.PORT]\nformat = \"port\"\n[vars.DATABASE_URL]\nformat = \"url\"\n");
        let issues = check_spec_format(
            &env(&[("PORT", "not-a-port"), ("DATABASE_URL", "postgres://h/d")]),
            &s,
            None,
            ".env",
            &HashSet::new(),
        );
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].variable, "PORT");
        assert!(
            issues[0].message.contains("port between"),
            "{}",
            issues[0].message
        );
    }

    /// Already reported as missing; saying it twice under a second name makes
    /// the report harder to act on.
    #[test]
    fn an_empty_value_is_not_also_a_format_error() {
        let s = spec("[vars.PORT]\nformat = \"port\"\n");
        assert!(
            check_spec_format(&env(&[("PORT", "")]), &s, None, ".env", &HashSet::new()).is_empty()
        );
        assert!(
            check_spec_format(&env(&[("PORT", "   ")]), &s, None, ".env", &HashSet::new())
                .is_empty()
        );
    }

    /// evnx knows the value is wrong and has no idea what the right one is.
    #[test]
    fn a_format_mismatch_is_never_auto_fixable() {
        let s = spec("[vars.PORT]\nformat = \"port\"\n");
        let issues = check_spec_format(&env(&[("PORT", "x")]), &s, None, ".env", &HashSet::new());
        assert!(!issues[0].auto_fixable);
    }

    #[test]
    fn a_variable_absent_from_the_spec_is_left_alone() {
        let s = spec("[vars.KNOWN]\nformat = \"int\"\n");
        assert!(
            check_spec_format(
                &env(&[("UNDECLARED", "anything at all")]),
                &s,
                None,
                ".env",
                &HashSet::new()
            )
            .is_empty()
        );
    }

    #[test]
    fn both_checks_honour_ignore() {
        let s = spec("[vars.PORT]\nformat = \"port\"\n");
        let ig: HashSet<String> = ["missing_variable", "format_mismatch"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(check_spec_required(&env(&[]), &s, None, ".env", &ig).is_empty());
        assert!(check_spec_format(&env(&[("PORT", "x")]), &s, None, ".env", &ig).is_empty());
    }
}
