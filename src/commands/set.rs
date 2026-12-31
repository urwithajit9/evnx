//! `evnx set`: change one variable in place.
//!
//! The file is edited by [`crate::core::env_set`]: one line changes, with its
//! position, comments, `export` prefix and quote style kept; a name that is not
//! there is appended. The write is [`safe_write::replace_all`], as `remove` and
//! `align` write: atomic, the file's mode kept, one `.bak` left beside it.
//!
//! # Where the value comes from
//!
//! 1. `NAME=VALUE` on the command line. For a secret-looking name this works
//!    and prints a warning (the shell keeps its history).
//! 2. `--from-file PATH` (or `-`): a file's text, several lines allowed
//!    (a certificate, a key); see [`crate::core::value_file`]. Its value is
//!    never printed, whatever the name: the run says its size.
//!    Standard input, when it is piped.
//! 3. `--generate`: a new random value, for a name evnx may invent one for
//!    ([`crate::core::generate::plan`]). Never printed.
//! 4. A prompt, when there is a terminal; a secret-looking name is typed with
//!    no echo.
//! 5. Otherwise nothing: exit 4, naming stdin.
//!
//! ⛔ A value is never printed on the command's own initiative when the name
//! looks secret or the value does ([`classify::holds_secret`]): not in the
//! `old → new` line, a warning, a message about the `.bak`, or `--json`.
//! `--json` carries no value at all.

use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Serialize;

use crate::core::generate::Generate;
use crate::core::{classify, config, env_name, env_set, resolve, safe_write};
use crate::utils::path::label;
use crate::utils::prompt::Declined;
use crate::utils::ui;

/// Everything `evnx set` takes.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// `NAME` or `NAME=VALUE`, as typed. `None` with `--fill`.
    pub assignment: Option<String>,
    /// `--fill`: ask for every empty or placeholder value ([`super::fill`]).
    pub fill: bool,
    /// `--only` (with `--fill`): glob patterns for the names to ask for.
    pub only: Vec<String>,
    pub dir: String,
    pub env: Option<String>,
    pub env_name: Option<String>,
    pub if_missing: bool,
    pub dry_run: bool,
    pub yes: bool,
    pub json: bool,
    /// `--from-file`: the value is a file's text (or stdin's).
    pub from_file: Option<crate::core::value_file::FromFile>,
    /// `--generate[=BYTES]`: a new random value.
    pub generate: Option<Option<u16>>,
}

/// What the run did to the name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    /// Appended: the name was not in the file.
    Added,
    /// Its value was replaced.
    Changed,
    /// It already held that value: nothing was written.
    Unchanged,
    /// `--if-missing`, and it is there: left as it is.
    Skipped,
}

/// `--format json`: names and statuses, never a value.
#[derive(Serialize)]
struct Report<'a> {
    dry_run: bool,
    file: &'a str,
    name: &'a str,
    status: Status,
    /// The name or the value looks like a credential, so no output shows it.
    secret: bool,
    /// `--generate` made the value. Left out otherwise.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    generated: bool,
    /// How many characters a generated value has.
    #[serde(skip_serializing_if = "Option::is_none")]
    length: Option<u16>,
    backup: Option<String>,
}

/// How `--generate` makes `name`'s value: the size typed, else the contract's,
/// else the default. A name evnx may not invent a value for is refused (exit 2).
pub fn plan_generate(
    name: &str,
    asked: Option<u16>,
    spec: &crate::core::spec::Spec,
) -> Result<Generate, crate::core::generate::Refusal> {
    let mut how = crate::core::generate::plan(name, spec);
    if let Some(bytes) = asked {
        // A format that only another size satisfies: judge the size typed.
        if !matches!(how, Err(crate::core::generate::Refusal::NotOurs)) {
            let typed = Generate { bytes };
            how = crate::core::generate::fits(name, spec, typed).map(|()| typed);
        }
    }
    how
}

/// The env file a command in `project` works on: `--env FILE` (relative to the
/// project folder), else `--env-name NAME`, else `[defaults] env_name`, else
/// `.env`. A missing file is the command's "not found", exit 2.
pub fn locate(
    project: &Path,
    env: Option<&str>,
    name: Option<&str>,
    command: &str,
) -> Result<PathBuf> {
    if !project.is_dir() {
        bail!("{} is not a folder (-C)", label(&project.to_string_lossy()));
    }
    let loaded = config::load(project)?;
    let path = match (env, name) {
        (Some(file), _) => {
            let p = Path::new(file);
            if p.is_absolute() || project == Path::new(".") {
                p.to_path_buf()
            } else {
                project.join(p)
            }
        }
        (None, Some(n)) => env_name::resolve(project, Some(n))?,
        (None, None) => match loaded.config.defaults.env_name.as_deref() {
            Some(n) => env_name::resolve(project, Some(n))?,
            None => env_name::resolve(project, None)?,
        },
    };
    if !path.is_file() {
        let shown = label(&path.to_string_lossy());
        if path.exists() {
            bail!("{shown} is not a file");
        }
        return Err(crate::core::verdict::missing_file(resolve::not_found(
            project, &shown, command,
        )));
    }
    Ok(path)
}

/// Read an env file as text.
pub fn read_text(path: &Path) -> Result<String> {
    let shown = label(&path.to_string_lossy());
    let bytes = std::fs::read(path).with_context(|| format!("reading {shown}"))?;
    String::from_utf8(bytes)
        .map_err(|_| anyhow::anyhow!("{shown} is not UTF-8 text, so nothing was changed"))
}

/// `NAME` and the value when `NAME=VALUE` was typed.
///
/// ⛔ Errors name the part before `=` only, and never an argument that has no
/// `=` and is not shaped like a name: someone who typed `evnx set 'TOKEN abc'`
/// has put a secret in it.
fn split(arg: &str) -> Result<(&str, Option<&str>)> {
    let (name, value) = match arg.split_once('=') {
        Some((n, v)) => (n, Some(v)),
        None => (arg, None),
    };
    if name.is_empty() {
        bail!("give the name to set: evnx set NAME=VALUE");
    }
    if env_set::check_name(name).is_err() {
        if value.is_none() && name.chars().any(char::is_whitespace) {
            bail!(
                "that is not a variable name: names hold letters, digits, _ . - [ and ] \
                 (to set a value, write NAME=VALUE with no spaces around the =)"
            );
        }
        bail!(
            "'{name}' is not a variable name: names hold letters, digits, _ . - [ and ] \
             (for example PORT or DATABASE_URL)"
        );
    }
    Ok((name, value))
}

/// The value, from standard input or a prompt.
fn ask_for_value(name: &str, secret: bool, flags: &str) -> Result<String> {
    use std::io::IsTerminal as _;
    let stdin_piped = !std::io::stdin().is_terminal();
    if stdin_piped {
        let mut text = String::new();
        std::io::stdin()
            .lock()
            .read_to_string(&mut text)
            .context("reading the value from stdin (it must be UTF-8 text)")?;
        // One line ending is the end of the command that wrote it, not part
        // of the value.
        if let Some(t) = text.strip_suffix('\n') {
            text = t.strip_suffix('\r').unwrap_or(t).to_string();
        }
        if !text.is_empty() {
            return Ok(text);
        }
    } else if crate::utils::term::can_prompt() {
        let prompt = format!("Value for {name}");
        let typed = if secret {
            dialoguer::Password::new()
                .with_prompt(prompt)
                .interact()
                .context("reading the value")?
        } else {
            dialoguer::Input::<String>::new()
                .with_prompt(prompt)
                .interact_text()
                .context("reading the value")?
        };
        return Ok(typed);
    }
    Err(crate::core::verdict::stopped_needs_yes(format!(
        "{name} has no value, and there is no terminal to ask for one.\n\n\
         \x20 Pipe it in:        printf %s \"$VALUE\" | evnx set {name}{flags}\n\
         \x20 Or give it here:   evnx set {name}=VALUE{flags}"
    )))
}

/// `value` on one line, for `old → new`.
fn shown(value: &str) -> String {
    if value.is_empty() {
        return "(empty)".to_string();
    }
    value.replace('\r', "\\r").replace('\n', "\\n")
}

/// Run `evnx set`.
pub fn run(opts: Options) -> Result<()> {
    if opts.fill {
        return super::fill::run(opts);
    }
    if !opts.only.is_empty() {
        return Err(crate::core::verdict::usage(
            "--only narrows --fill: evnx set --fill --only 'DB_*'",
        ));
    }
    let assignment = opts.assignment.clone().unwrap_or_default();
    let (name, given) = split(&assignment)?;
    if opts.from_file.is_some() && given.is_some() {
        return Err(crate::core::verdict::usage(
            "--from-file and NAME=value both give the value. Use one: \
             evnx set NAME --from-file PATH",
        ));
    }
    if opts.generate.is_some() && given.is_some() {
        return Err(crate::core::verdict::usage(
            "--generate and NAME=value both give the value. Use one: \
             evnx set NAME --generate",
        ));
    }
    if opts.json {
        ui::set_quiet(true);
    }
    let project = Path::new(&opts.dir);
    let path = locate(
        project,
        opts.env.as_deref(),
        opts.env_name.as_deref(),
        "set",
    )?;
    let file = label(&path.to_string_lossy());
    // Refused before anything is read or asked: the answer is about the name.
    let generate = match opts.generate {
        None => None,
        Some(asked) => {
            let contract = config::load(project)?.config.vars;
            Some(
                plan_generate(name, asked, &contract)
                    .map_err(|r| crate::core::verdict::usage(r.explain(name)))?,
            )
        }
    };
    let original = read_text(&path)?;
    let meta = std::fs::metadata(&path).with_context(|| format!("reading {file}"))?;
    if meta.permissions().readonly() && !opts.dry_run {
        bail!("{file} is read-only, so nothing was changed");
    }

    let secret_name = classify::is_sensitive_key(name);
    let now = env_set::current(&original, name, &file)?;

    // ── --if-missing: a name that is there is left alone, and no value is
    //    asked for.
    if opts.if_missing && now.is_some() {
        let secret = secret_name
            || now
                .as_ref()
                .is_some_and(|c| classify::holds_secret(name, &c.value));
        return finish(
            &opts,
            &file,
            name,
            Status::Skipped,
            secret,
            None,
            &format!("{name} is already set in {file}; left as it is."),
        );
    }

    // ── The value.
    let mut size = None;
    let value = match given {
        None if generate.is_some() => {
            let how = generate.expect("checked");
            size = Some(format!("generated, {}", how.describe()));
            how.value().expose().to_string()
        }
        None if opts.from_file.is_some() => {
            let file = opts.from_file.as_ref().expect("checked");
            let v = file.read()?;
            if let Some(warning) = crate::core::value_file::exposure_warning(&file.source) {
                ui::warning(warning);
            }
            size = Some(crate::core::value_file::describe(&v));
            v.expose().to_string()
        }
        Some(v) => {
            if secret_name {
                ui::warning(
                    "The value is on the command line, so your shell history has it. \
                     Next time leave it off and type it when asked, or pipe it in: \
                     printf %s \"$VALUE\" | evnx set NAME",
                );
            }
            v.to_string()
        }
        None => ask_for_value(name, secret_name, &env_flag(&opts))?,
    };
    // A value from a file is never shown, whatever it looks like.
    let secret = secret_name
        || size.is_some()
        || classify::holds_secret(name, &value)
        || now
            .as_ref()
            .is_some_and(|c| classify::holds_secret(name, &c.value));

    // ── The edit, in memory.
    let edit = env_set::set(&original, name, &value, &file)?;
    if !edit.changed(&original) {
        return finish(
            &opts,
            &file,
            name,
            Status::Unchanged,
            secret,
            None,
            &format!("{name} in {file} already holds that value; nothing to change."),
        );
    }
    if edit.assignments > 1 {
        ui::warning(format!(
            "{name} is assigned {} times in {file}; the last one (line {}) is the one that counts, and the one changed.",
            edit.assignments, edit.line
        ));
    }
    let hidden = match &size {
        Some(s) if generate.is_some() => s.clone(),
        Some(s) => format!("value hidden; {s}"),
        None => "value hidden".to_string(),
    };
    // Before anything is written, a change is only proposed (T17-3).
    let line = |done: bool| match (&edit.old, secret) {
        (Some(_), true) if done => format!("{name}  changed ({hidden})"),
        (Some(_), true) => format!("{name}  would change ({hidden})"),
        (Some(old), false) => format!("{name}  {} → {}", shown(old), shown(&value)),
        (None, true) => format!("{name}  added ({hidden})"),
        (None, false) => format!("{name}  added: {}", shown(&value)),
    };
    let status = if edit.added {
        Status::Added
    } else {
        Status::Changed
    };

    let length = generate.map(|g| g.bytes * 2);

    // ── Dry run.
    if opts.dry_run {
        if opts.json {
            return print_json(&opts, &file, name, status, secret, length, None);
        }
        println!("Dry run: nothing was written.");
        println!("  {file}: {}", line(false));
        return Ok(());
    }

    // ── Ask, when a value is about to be replaced (as `remove` and `add` ask
    //    before they write).
    //    A generated value over nothing, or over a placeholder, loses nothing.
    let loses_nothing = generate.is_some()
        && now
            .as_ref()
            .is_none_or(|c| super::fill::needs_value(name, &c.value.clone().into()));
    if !edit.added && !opts.yes && !loses_nothing {
        if opts.json {
            return Err(crate::core::verdict::stopped_needs_yes(
                "--json never asks, and this would replace a value: add --yes (or --dry-run).",
            ));
        }
        println!("  {file}: {}", line(false));
        let question = format!("Replace {name} in {file}?");
        // With the file: without it, the command to copy changes the default one.
        // The value is repeated only when it was typed as an argument and is
        // not a secret.
        use crate::core::shell::word;
        let what = match (&opts.from_file, generate) {
            (Some(f), _) => {
                (f.source != "-").then(|| format!("{} --from-file {}", word(name), word(&f.source)))
            }
            // With the size: without it the copied command makes another one.
            (None, Some(g)) => Some(format!("{} --generate={}", word(name), g.bytes)),
            (None, None) => (given.is_some() && !secret).then(|| word(&format!("{name}={value}"))),
        };
        let example = what.map_or_else(
            || {
                format!(
                    "printf %s \"$VALUE\" | evnx set {}{} --yes",
                    word(name),
                    env_flag(&opts)
                )
            },
            |w| format!("evnx set {w}{} --yes", env_flag(&opts)),
        );
        if !crate::utils::prompt::confirm(&question, false, &example)? {
            println!("  Cancelled; nothing was changed.");
            return Err(Declined.into());
        }
    }

    // ── Write.
    let files = [safe_write::Replacement {
        path: &path,
        label: &file,
        original: original.as_bytes(),
        content: edit.text.as_bytes(),
        private: true,
        backup: true,
    }];
    let backups = safe_write::replace_all(&files, &mut |_, _| {})?;
    let kept = backups.into_iter().next().flatten();
    let backup = kept.as_ref().map(|b| label(&b.path.to_string_lossy()));

    if opts.json {
        return print_json(&opts, &file, name, status, secret, length, backup);
    }
    ui::success(format!("{file}: {}", line(true)));
    if let Some(b) = &kept {
        ui::say(format!(
            "  backup {}   undo: {}",
            label(&b.path.to_string_lossy()),
            b.undo()
        ));
    }
    for hint in config::load(project)?.config.targets.push_hints(
        std::iter::once(name),
        &opts.dir,
        opts.env.as_deref(),
        opts.env_name.as_deref(),
    ) {
        ui::say(format!("  {hint}"));
    }
    if generate.is_some() {
        ui::say(format!(
            "  to read it: evnx get {}{} --reveal",
            crate::core::shell::word(name),
            env_flag(&opts)
        ));
    }
    Ok(())
}

/// ` --dir D --env F` / ` --env-name N` as typed, for a command that has to
/// read the same file.
fn env_flag(opts: &Options) -> String {
    crate::core::shell::context(&opts.dir, opts.env.as_deref(), opts.env_name.as_deref())
}

/// Report a run that wrote nothing: `--if-missing` skipped, or no change.
fn finish(
    opts: &Options,
    file: &str,
    name: &str,
    status: Status,
    secret: bool,
    backup: Option<String>,
    message: &str,
) -> Result<()> {
    if opts.json {
        return print_json(opts, file, name, status, secret, None, backup);
    }
    ui::say(message);
    Ok(())
}

fn print_json(
    opts: &Options,
    file: &str,
    name: &str,
    status: Status,
    secret: bool,
    length: Option<u16>,
    backup: Option<String>,
) -> Result<()> {
    let report = Report {
        dry_run: opts.dry_run,
        file,
        name,
        status,
        secret,
        generated: length.is_some(),
        length,
        backup,
    };
    crate::core::json::emit(&report, 1, None)
}
