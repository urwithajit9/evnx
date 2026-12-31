//! `evnx platform status --modal` (MODAL-F5): is what Modal holds what a push
//! would send now?
//!
//! Modal never gives a value back, so this compares the env file with evnx's
//! own record of the last push from this machine ([`pushes`]) and asks Modal
//! only which Secrets exist. A push from another machine, or a change made in
//! Modal's dashboard, is not seen.

use std::path::Path;

use anyhow::Result;
use colored::Colorize;
use serde::Serialize;

use crate::cli::PlatformStatusArgs;
use crate::core::pushes::{self, Drift};
use crate::core::secret::Vars;
use crate::core::targets::ModalSecret;
use crate::core::verdict::{Verdict, usage};
use crate::core::{Parser, config, modal};
use crate::utils::ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum State {
    InSync,
    /// The env file changed since the last push.
    Changed,
    /// It is in Modal, and this machine has no record of a push.
    NotRecorded,
    MissingInModal,
    /// Pushed from the process environment: there is no file to compare.
    NotCompared,
}

#[derive(Serialize)]
struct Row {
    secret: String,
    environment: Option<String>,
    state: State,
    pushed_at: Option<String>,
    /// The env file compared.
    file: Option<String>,
    #[serde(flatten)]
    drift: Drift,
    /// The `--env`, `--modal-env` and `--modal-profile` of the suggested push.
    #[serde(skip)]
    push_flags: String,
}

pub fn run(args: &PlatformStatusArgs) -> Result<Verdict> {
    let here = Path::new(".");
    let loaded = config::load(here)?;
    let mut secrets = loaded.config.targets.modal_secrets();
    if secrets.is_empty() {
        return Err(usage(
            "no Modal Secret in .evnx.toml. Add one:\n\n  [targets.modal]\n  \
             secret = \"my-app\"\n  include = [\"API_KEY\"]",
        ));
    }
    if let Some(name) = &args.target {
        let known: Vec<String> = secrets.iter().map(|s| s.secret.clone()).collect();
        secrets.retain(|s| s.secret == *name);
        if secrets.is_empty() {
            return Err(usage(format!(
                "--target {name:?} is not in [targets.modal], which has {}.",
                known.join(", ")
            )));
        }
    }
    for s in &mut secrets {
        s.environment = args.modal_env.clone().or(s.environment.take());
        s.profile = args.modal_profile.clone().or(s.profile.take());
    }
    // One environment and profile for them all, so one list.
    let there = modal::list(&secrets[0])?;

    let mut rows = Vec::new();
    for s in &secrets {
        rows.push(row(here, args, s, &there)?);
    }

    if args.output.resolved() == crate::cli::args::Format::Json {
        crate::core::json::emit(&serde_json::json!({ "secrets": rows }), 1, None)?;
    } else {
        rows.iter().for_each(print);
    }
    let fine = |r: &Row| matches!(r.state, State::InSync | State::NotCompared);
    Ok(if rows.iter().all(fine) {
        Verdict::Clean
    } else {
        Verdict::Findings
    })
}

fn row(here: &Path, args: &PlatformStatusArgs, s: &ModalSecret, there: &[String]) -> Result<Row> {
    let target = s.record_id();
    let (root, push) = pushes::last(here, &target)?;
    let mut out = Row {
        secret: s.secret.clone(),
        environment: s.environment.clone(),
        state: State::InSync,
        pushed_at: push.as_ref().map(|p| p.pushed_at.clone()),
        file: None,
        drift: Drift::default(),
        push_flags: String::new(),
    };
    out.push_flags = push_flags(s, None);
    if !there.contains(&s.secret) {
        out.state = State::MissingInModal;
        return Ok(out);
    }
    let Some(push) = push else {
        out.state = State::NotRecorded;
        return Ok(out);
    };
    // The file that was sent, unless another one is named.
    let path = match (&args.env, &push.source) {
        (Some(file), _) => Path::new(file).to_path_buf(),
        (None, Some(source)) => root.join(source),
        (None, None) => {
            out.state = State::NotCompared;
            return Ok(out);
        }
    };
    let file = match (&args.env, &push.source) {
        (Some(file), _) => Some(file.clone()),
        // Recorded from the project root: as recorded there, in full elsewhere.
        (None, Some(source)) if root.canonicalize().ok() == here.canonicalize().ok() => {
            Some(source.clone())
        }
        _ => Some(path.to_string_lossy().into_owned()),
    };
    out.push_flags = push_flags(s, file.as_deref());
    out.file = Some(crate::core::backups::name_in(&root, &path));
    let shown = path.to_string_lossy();
    if !path.is_file() {
        let found: Vec<String> = crate::core::env_name::available(here)
            .iter()
            .map(|n| {
                let file = format!(".env.{n}");
                format!(
                    "\n  evnx platform status --modal --env {}",
                    crate::core::shell::word(&file)
                )
            })
            .collect();
        let hint = if found.is_empty() {
            "\n\n  Name the file that exists with --env FILE.".to_string()
        } else {
            format!("\n\n  Name a file that exists:{}", found.concat())
        };
        return Err(crate::core::verdict::missing_file(format!(
            "{shown} not found.{hint}"
        )));
    }
    let now: Vars = Parser::default()
        .parse_file(&*shown)?
        .vars
        .into_iter()
        .filter(|(k, _)| s.holds(k))
        .collect();
    out.drift = pushes::drift(&target, &push, &now)?;
    if !out.drift.is_empty() {
        out.state = State::Changed;
    }
    Ok(out)
}

/// What a suggested push needs to reach the same Secret from the same file.
fn push_flags(s: &ModalSecret, file: Option<&str>) -> String {
    use crate::core::shell::word;
    let mut out = String::new();
    for (flag, value) in [
        ("--env", file),
        ("--modal-env", s.environment.as_deref()),
        ("--modal-profile", s.profile.as_deref()),
    ] {
        if let Some(v) = value {
            out.push_str(&format!(" {flag} {}", word(v)));
        }
    }
    out
}

fn print(r: &Row) {
    let name = match &r.environment {
        Some(e) => format!("{}@{e}", r.secret),
        None => r.secret.clone(),
    };
    // `2026-12-20T09:41:00Z`: the day is what a person looks for.
    let day = r.pushed_at.as_deref().map_or("", |t| &t[..t.len().min(10)]);
    let file = r.file.as_deref().unwrap_or(".env");
    match r.state {
        State::InSync => ui::success(format!("{name}: in sync with {file} since {day}")),
        State::NotCompared => ui::info(format!(
            "{name}: pushed on {day} from the process environment, so there is no file to compare"
        )),
        State::NotRecorded => println!(
            "{} {name}: in Modal, with no push recorded on this machine",
            "!".yellow()
        ),
        State::MissingInModal => println!("{} {name}: not in Modal", "✗".red()),
        State::Changed => {
            println!("{} {name}: {file} changed since {day}", "✗".red());
            for (what, names) in [
                ("changed", &r.drift.changed),
                ("not sent yet", &r.drift.not_sent),
                ("in Modal only", &r.drift.gone),
            ] {
                if !names.is_empty() {
                    println!("    {what}: {}", names.join(", "));
                }
            }
        }
    }
    if matches!(r.state, State::Changed | State::MissingInModal) {
        println!(
            "  →  evnx migrate --to modal --modal-secret {}{}{}",
            crate::core::shell::word(&r.secret),
            r.push_flags,
            if r.state == State::Changed {
                " --overwrite"
            } else {
                ""
            }
        );
    }
}
