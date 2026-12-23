//! `doctor`'s checks for a project that uses Modal: where its token is kept
//! (MODAL-F4), and with `--modal` the app file (MODAL-F6), whose rules are
//! [`crate::core::modal_app`]'s.

use std::path::{Path, PathBuf};

use anyhow::Result;

use super::runner::{DiagnosticCheck, Scope, details, env_files, report_fix};
use super::types::{CheckResult, Severity};
use crate::core::modal_app::{self, Finding, Level, RULES, Rule};
use crate::core::targets::Targets;
use crate::core::{Parser, config, env_name, gitignore, permissions, safe_write};

/// The Modal checks for this run. None in a project that does not use Modal:
/// a line about it in every other project would be noise.
pub(super) fn checks(root: &Path, scope: Scope) -> Vec<Box<dyn DiagnosticCheck>> {
    let mut out: Vec<Box<dyn DiagnosticCheck>> = Vec::new();
    if uses_modal(root) {
        out.push(Box::new(TokenCheck));
    }
    if scope == Scope::Modal {
        for rule in RULES {
            out.push(Box::new(AppCheck(rule)));
        }
    }
    out
}

/// An error when there is no Modal app to check, said once and not per rule.
pub(super) fn readable(root: &Path, targets: &Targets) -> Result<()> {
    if modal_app::apps(root, targets)?.is_empty() {
        anyhow::bail!(
            "no Modal app in {}: no *.py there imports modal. Name it with `app_file` under \
             [targets.modal] in .evnx.toml",
            root.display()
        );
    }
    Ok(())
}

fn uses_modal(root: &Path) -> bool {
    root.join(".modal.toml").exists()
        || config::load(root).is_ok_and(|c| c.config.targets.modal.is_some())
        || crate::commands::init::detect::modal_app(root).is_some()
        || !token_files(root).is_empty()
}

/// Env files, but not a CI one (`.env.ci`), with a value for MODAL_TOKEN_SECRET.
fn token_files(root: &Path) -> Vec<String> {
    env_files(root)
        .into_iter()
        .map(|f| f.name)
        .filter(|n| env_name::name_of(n) != Some("ci"))
        .filter(|n| {
            Parser::default()
                .parse_file(root.join(n).to_string_lossy().as_ref())
                .is_ok_and(|f| {
                    f.vars
                        .get("MODAL_TOKEN_SECRET")
                        .is_some_and(|v| !v.is_empty())
                })
        })
        .collect()
}

/// Where `modal` reads its token, by its own rule.
fn token_path() -> Option<PathBuf> {
    match std::env::var_os("MODAL_CONFIG_PATH").filter(|p| !p.is_empty()) {
        Some(p) => Some(p.into()),
        None => dirs::home_dir().map(|h| h.join(".modal.toml")),
    }
}

struct TokenCheck;

impl DiagnosticCheck for TokenCheck {
    fn name(&self) -> &'static str {
        "modal_token"
    }
    fn description(&self) -> &'static str {
        "Check where the Modal token is kept"
    }

    fn run(&self, root: &Path, _verbose: bool) -> Result<CheckResult> {
        let mut severity = Severity::Ok;
        let mut lines = Vec::new();
        let own = token_path();
        // shortcut: the project folder only; look in subfolders if a token
        // file is found in one (`evnx scan` reads them all).
        let here = root.join(".modal.toml");
        let is_own = own
            .as_deref()
            .is_some_and(|p| here.exists() && safe_write::same_file(p, &here));
        if here.exists() && !is_own {
            severity = Severity::Error;
            lines.push(if gitignore::is_tracked(root, ".modal.toml") {
                "✗ .modal.toml is tracked by git: revoke the token at \
                 https://modal.com/settings/tokens, then `git rm --cached .modal.toml`"
                    .into()
            } else {
                "✗ .modal.toml holds a token and is in the project: `modal` reads \
                 ~/.modal.toml, so move it there"
                    .into()
            });
        }
        if let Some(path) = own.filter(|p| p.is_file()) {
            let mode = permissions::mode(&path).filter(|_| permissions::MODES_APPLY);
            if let Some(mode) = mode.filter(|m| !permissions::is_private_mode(*m)) {
                if severity == Severity::Ok {
                    severity = Severity::Warning;
                }
                lines.push(format!(
                    "! {}: permissions {mode:o} (recommended: 600): {}",
                    path.display(),
                    permissions::chmod_hint(&path)
                ));
            }
        }
        for file in token_files(root) {
            if severity == Severity::Ok {
                severity = Severity::Info;
            }
            lines.push(format!(
                "· {file} has MODAL_TOKEN_SECRET: `modal setup` keeps it out of the project; \
                 CI reads it from .env.ci or its own secret store"
            ));
        }
        Ok(self.result(severity, details(lines)))
    }
}

/// One rule over every app file.
struct AppCheck(Rule);

fn found(root: &Path, rule: &str) -> Result<Vec<(String, Finding)>> {
    let cfg = config::load(root)?.config;
    let mut out = Vec::new();
    for app in modal_app::apps(root, &cfg.targets)? {
        let all = modal_app::check(&app, &cfg.targets, &cfg.vars);
        let own = all.into_iter().filter(|f| f.rule == rule);
        out.extend(own.map(|f| (app.name.clone(), f)));
    }
    Ok(out)
}

impl DiagnosticCheck for AppCheck {
    fn name(&self) -> &'static str {
        self.0.id
    }
    fn description(&self) -> &'static str {
        self.0.what
    }

    fn run(&self, root: &Path, _verbose: bool) -> Result<CheckResult> {
        let found = found(root, self.0.id)?;
        if found.is_empty() {
            return Ok(self.result(Severity::Ok, None));
        }
        let severity = match self.0.level {
            Level::Error => Severity::Error,
            Level::Warning => Severity::Warning,
            Level::Info => Severity::Info,
        };
        let mut lines: Vec<String> = found
            .iter()
            .map(|(file, f)| format!("{file}:{}: {}", f.line, f.message))
            .collect();
        lines.push(format!("→ {}", self.0.docs));
        let fix = self.0.id == "M003";
        Ok(CheckResult {
            fixable: fix,
            fix_action: if fix { Some(add_required_keys) } else { None },
            ..self.result(severity, details(lines))
        })
    }
}

fn add_required_keys(root: &Path, _verbose: bool) -> Result<bool> {
    let cfg = config::load(root)?.config;
    let mut changed = false;
    for app in modal_app::apps(root, &cfg.targets)? {
        let (text, lines) = modal_app::add_required_keys(&app, &cfg.targets, &cfg.vars);
        if lines.is_empty() {
            continue;
        }
        safe_write::write_shared(root.join(&app.name), text.as_bytes())?;
        for line in lines {
            report_fix(format!("{}:{line}: added required_keys", app.name));
        }
        changed = true;
    }
    Ok(changed)
}
