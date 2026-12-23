//! modal.rs — Migrate secrets to Modal Secrets (MODAL-F2)
//!
//! The second destination evnx uploads to itself, through the `modal` command
//! ([`crate::core::modal`]). A Modal Secret is one named set of variables:
//! it is created whole and replaced whole, so "exists" and "overwrite" are
//! about the Secret, not about each name.
//!
//! ```bash
//! evnx migrate --to modal                       # [targets.modal] in .evnx.toml
//! evnx migrate --to modal --modal-secret my-app --include 'LLM_KEY,HF_TOKEN'
//! ```
//!
//! With `--print-only` or `--output` it prints a script instead, like the
//! destinations that only print.

use anyhow::Result;
use colored::Colorize;
use std::collections::HashSet;

use super::super::destination::{
    DestinationKind, MigrationDestination, MigrationOptions, MigrationResult, Out,
};
use super::{ArgKind, resolve_arg};
use crate::commands::migrate::MigrateArgs;
use crate::commands::validate;
use crate::core::args::{self, Name};
use crate::core::secret::Vars;
use crate::core::targets::ModalSecret;
use crate::core::verdict::{NeedsConfirmation, stopped, usage};
use crate::core::{modal, pushes, shell};
use crate::utils::{prompt, term, ui};

pub struct ModalDestination {
    secrets: Vec<ModalSecret>,
    app_file: Option<String>,
    /// `--print-only` or `--output`: print a script, contact nothing.
    script: bool,
    /// The env file, for the record of the push; `None`: the environment.
    source: Option<std::path::PathBuf>,
    /// `--strip-prefix` or `--add-prefix`: the names sent are not the file's.
    renamed: bool,
}

/// The Secrets this run sends: the flags over `[targets.modal]`. Asks for a
/// name only when neither gives one (D-K3: no default).
pub fn resolve(args: &MigrateArgs) -> Result<Vec<ModalSecret>> {
    let configured = args.targets.modal_secrets();
    let mut out = match &args.modal_secret {
        None if !configured.is_empty() => configured,
        Some(name) if configured.iter().any(|s| s.secret == *name) => configured
            .into_iter()
            .filter(|s| s.secret == *name)
            .collect(),
        // ⚠️ A mistyped name would otherwise send the whole .env to a new Secret.
        Some(name) if !configured.is_empty() && args.include.is_none() => {
            let known: Vec<&str> = configured.iter().map(|s| s.secret.as_str()).collect();
            return Err(usage(format!(
                "--modal-secret {name:?} is not in [targets.modal], which has {}. \
                 To send to another Secret, say which variables with --include.",
                known.join(", ")
            )));
        }
        given => {
            let secret = resolve_arg(
                given.clone(),
                "--modal-secret",
                "Modal Secret name (or `secret` under [targets.modal] in .evnx.toml)",
                args.dry_run,
                ArgKind::Identifier,
            )?;
            let modal = args.targets.modal.clone().unwrap_or_default();
            vec![ModalSecret {
                secret,
                environment: modal.environment,
                profile: modal.profile,
                include: modal.include,
                exclude: modal.exclude,
            }]
        }
    };

    if out.len() > 1 {
        let one_only = [
            ("--include", args.include.is_some()),
            ("--exclude", args.exclude.is_some()),
            ("--strip-prefix", args.strip_prefix.is_some()),
            ("--add-prefix", args.add_prefix.is_some()),
        ];
        if let Some((flag, _)) = one_only.iter().find(|(_, given)| *given) {
            return Err(usage(format!(
                "{flag} is about one Secret, and [targets.modal] has {}. \
                 Say which one with --modal-secret.",
                out.len()
            )));
        }
    }
    let mut seen = HashSet::new();
    for s in &mut out {
        s.environment = args.modal_env.clone().or(s.environment.take());
        s.profile = args.modal_profile.clone().or(s.profile.take());
        s.include = args.include.clone().or(s.include.take());
        if let Some(more) = &args.exclude {
            s.exclude.get_or_insert_default().extend(more.clone());
        }
        super::check_unless_placeholder("--modal-secret", &s.secret, Name::ModalName)?;
        args::check_opt("--modal-env", s.environment.as_deref(), Name::ModalName)?;
        args::check_opt("--modal-profile", s.profile.as_deref(), Name::ModalName)?;
        if !seen.insert(s.secret.clone()) {
            return Err(usage(format!(
                "[targets.modal] names the Secret {} twice; the second would replace the first.",
                s.secret
            )));
        }
    }
    Ok(out)
}

/// What `evnx validate` would call an error in the variables about to be sent,
/// and the names `include` spells out that are not there. Empty: go ahead.
pub fn problems(args: &MigrateArgs, secrets: &[ModalSecret], raw: &Vars) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for s in secrets {
        for name in s.exact().filter(|n| !raw.contains_key(*n)) {
            out.push(format!(
                "{name} is in `include` for {}, and not in {}",
                s.secret, args.source_file
            ));
        }
    }
    let text = crate::core::parser::read_env_text(std::path::Path::new(&args.source_file))?;
    let input = validate::Input {
        doc: crate::core::Parser::default().parse_document(&text),
        template: Vars::default(),
        origin: args.source_file.clone(),
        spec: args.spec.clone(),
        surroundings: validate::Surroundings::of(&args.source_file),
    };
    let config = validate::types::ValidationConfig {
        strict: false,
        fix: false,
        rotate_weak_secrets: false,
        validate_formats: true,
        dry_run: true,
        ignore_issues: args.validate_ignore.iter().cloned().collect(),
    };
    let sent = |name: &str| raw.contains_key(name) && secrets.iter().any(|s| s.holds(name));
    out.extend(
        validate::validate(&input, &config)
            .result
            .issues
            .into_iter()
            .filter(|i| i.severity == validate::types::Severity::Error && sent(&i.variable))
            .map(|i| i.message),
    );
    Ok(out)
}

impl ModalDestination {
    pub fn new(args: &MigrateArgs) -> Result<Self> {
        Ok(Self {
            secrets: if args.modal.is_empty() {
                resolve(args)?
            } else {
                args.modal.clone()
            },
            app_file: args.targets.modal.as_ref().and_then(|m| m.app_file.clone()),
            script: args.print_only || args.output.is_some(),
            source: (args.from.as_deref() != Some("environment"))
                .then(|| args.source_file.clone().into()),
            renamed: args.strip_prefix.is_some() || args.add_prefix.is_some(),
        })
    }

    /// Each Secret with its own variables. With one Secret, all of them: the
    /// pipeline has filtered already, and may have renamed.
    fn parts(&self, vars: &Vars) -> Result<Vec<(&ModalSecret, Vars)>> {
        let mut out = Vec::new();
        for s in &self.secrets {
            let own: Vars = vars
                .iter()
                .filter(|(k, _)| self.secrets.len() == 1 || s.holds(k))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            if own.is_empty() {
                return Err(stopped(format!(
                    "no variable matches `include` for the Secret {}. Nothing was sent.",
                    s.secret
                )));
            }
            out.push((s, own));
        }
        Ok(out)
    }

    /// Record the push for `platform status --modal`. The Secret is sent
    /// already, so a record that cannot be written is a warning.
    fn remember(&self, s: &ModalSecret, vars: &Vars) {
        let here = std::path::Path::new(".");
        let done = if self.renamed {
            // Compared with the file, every name would look changed.
            pushes::forget(here, &s.record_id())
        } else {
            pushes::record(here, &s.record_id(), self.source.as_deref(), vars)
        };
        if let Err(e) = done {
            ui::warning(format!(
                "sent, but not recorded for `evnx platform status --modal`: {e:#}"
            ));
        }
    }

    /// Leave out, refuse or ask about the Secrets that exist already. Every
    /// answer is in before the first one is sent.
    fn settle<'a>(
        &self,
        parts: Vec<(&'a ModalSecret, Vars)>,
        opts: &MigrationOptions,
    ) -> Result<Vec<(&'a ModalSecret, Vars, bool)>> {
        if opts.overwrite {
            return Ok(parts.into_iter().map(|(s, v)| (s, v, true)).collect());
        }
        // One environment and profile for the whole run, so one list.
        let there = match parts.first() {
            Some((s, _)) => modal::list(s)?,
            None => Vec::new(),
        };
        let exists = |s: &ModalSecret| there.contains(&s.secret);
        if opts.skip_existing {
            let kept = parts.into_iter().filter(|(s, _)| !exists(s));
            return Ok(kept.map(|(s, v)| (s, v, false)).collect());
        }
        let taken: Vec<&str> = parts
            .iter()
            .filter(|(s, _)| exists(s))
            .map(|(s, _)| s.secret.as_str())
            .collect();
        if !taken.is_empty() && (opts.yes || !term::can_prompt()) {
            return Err(NeedsConfirmation {
                message: format!(
                    "{} already in Modal. Nothing was sent.\n\n  \
                     --overwrite      replaces it: Modal replaces the whole Secret, so a name \
                     not sent now is gone from it\n  \
                     --skip-existing  leaves it as it is",
                    match taken.as_slice() {
                        [one] => format!("the Secret {one} is"),
                        many => format!("the Secrets {} are", many.join(", ")),
                    }
                ),
                stopped: true,
            }
            .into());
        }
        for name in &taken {
            let yes = prompt::yes_no()
                .with_prompt(format!(
                    "Replace the Modal Secret {name}? A name not sent now is gone from it"
                ))
                .default(false)
                .interact_opt()?
                .unwrap_or(false);
            if !yes {
                println!("{} Cancelled. Nothing was sent.", "·".cyan());
                return Err(prompt::Declined.into());
            }
        }
        Ok(parts
            .into_iter()
            .map(|(s, v)| {
                let replace = exists(s);
                (s, v, replace)
            })
            .collect())
    }
}

/// The variables as the flat JSON object `modal secret create --from-json` reads.
fn json_of(vars: &Vars) -> Result<String> {
    let map: serde_json::Map<String, serde_json::Value> = vars
        .iter()
        .map(|(k, v)| (k.clone(), v.expose().into()))
        .collect();
    Ok(serde_json::to_string_pretty(&map)?)
}

/// `text` without any of the values: `modal`'s error is shown, and it is not
/// ours to vouch for.
fn redact(text: String, vars: &Vars) -> String {
    let mut values: Vec<&str> = vars.values().map(|v| v.expose()).collect();
    values.retain(|v| v.len() >= 4);
    values.sort_by_key(|v| std::cmp::Reverse(v.len()));
    values
        .into_iter()
        .fold(text, |t, v| t.replace(v, "<hidden>"))
}

/// A `sh` script that sends one Secret. In a subshell, so each one's file is
/// removed by its own trap. JSON escapes every newline in a value, so no line
/// of it can end the here-document.
fn script(s: &ModalSecret, vars: &Vars, replace: bool) -> Result<String> {
    let mut command = format!(
        "modal secret create {} --from-json \"$t\"",
        shell::word(&s.secret)
    );
    if replace {
        command.push_str(" --force");
    }
    for word in modal::scope(s) {
        command.push(' ');
        command.push_str(&shell::word(&word));
    }
    Ok(format!(
        "(\n\
         umask 077\n\
         t=$(mktemp) || exit 1\n\
         trap 'rm -f \"$t\"' EXIT\n\
         trap 'exit 130' INT\n\
         trap 'exit 143' TERM\n\
         cat > \"$t\" <<'EVNX_JSON'\n\
         {}\n\
         EVNX_JSON\n\
         {command}\n\
         )",
        json_of(vars)?
    ))
}

fn names(vars: &Vars) -> String {
    vars.keys().cloned().collect::<Vec<_>>().join(", ")
}

impl MigrationDestination for ModalDestination {
    fn name(&self) -> &str {
        "Modal"
    }

    fn kind(&self) -> DestinationKind {
        if self.script {
            DestinationKind::EmitsCommands
        } else {
            DestinationKind::Uploads
        }
    }

    fn migrate(&self, vars: &Vars, opts: &MigrationOptions) -> Result<MigrationResult> {
        let out = opts.out;
        let parts = self.parts(vars)?;
        out.status(format!("\n{} Modal migration", ui::glyph::INFO.cyan()));

        if opts.dry_run {
            for (s, vars) in &parts {
                out.result(format!("\n  Secret      : {}", s.secret));
                let environment = s.environment.as_deref().unwrap_or("Modal's active one");
                out.result(format!("  Environment : {environment}"));
                if let Some(p) = &s.profile {
                    out.result(format!("  Profile     : {p}"));
                }
                out.result(format!("  Variables   : {}", names(vars)));
            }
            return Ok(MigrationResult {
                skipped: vars.len(),
                ..Default::default()
            });
        }
        if self.script {
            out.heading(format!("\n{}\n", "Upload with:".bold()));
            for (s, vars) in &parts {
                out.command(script(s, vars, opts.overwrite)?);
            }
            return Ok(MigrationResult {
                uploaded: parts.len(),
                ..Default::default()
            });
        }

        let total = parts.iter().map(|(_, v)| v.len()).sum::<usize>();
        let mut result = MigrationResult::default();
        let mut tried = 0;
        for (s, vars, replace) in self.settle(parts, opts)? {
            tried += vars.len();
            match modal::create(s, &json_of(&vars)?, replace, |t| redact(t, &vars))? {
                None => {
                    result.uploaded += vars.len();
                    out.status(format!("  {} {}: {}", "✓".green(), s.label(), names(&vars)));
                    self.remember(s, &vars);
                }
                Some(said) => {
                    result.failed += 1;
                    result.errors.push(format!("{}: {said}", s.label()));
                }
            }
        }
        result.skipped = total - tried;
        Ok(result)
    }

    fn print_next_steps(&self, out: Out) {
        let app = self.app_file.as_deref().unwrap_or("<your app file>");
        let deploy = format!(
            "Deploy, so new containers read it: `modal deploy {app}`. \
             Running ones keep the old values."
        );
        if self.script {
            out.next_steps(&[out.run_step("Run the printed script.", ""), deploy]);
        } else {
            out.next_steps(&[deploy]);
        }
    }
}
