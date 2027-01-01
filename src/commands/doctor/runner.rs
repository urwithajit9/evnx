//! Doctor command - diagnose and fix environment setup issues
//!
//! This module provides comprehensive diagnostics for project environment configuration,
//! including validation of `.env` files, Git configuration, project structure detection,
//! and security best practices.
//!
//! # Features
//! - 🔍 Multi-format output (text/JSON) for human and CI/CD consumption
//! - 🔧 Auto-fix mode for common issues (.gitignore, permissions)
//! - 🐍 Broad project detection (Python, Node, Rust, Go, Poetry, Pipenv)
//! - 🔐 Cross-platform permission checks with Windows fallbacks
//! - 🧪 `.env` syntax validation with helpful error messages
//!
//! # Environment Variables
//! - `EVNX_OUTPUT_JSON=1` - Output results as JSON (for CI/CD)
//! - `EVNX_AUTO_FIX=1` - Attempt to auto-fix detected issues
//!
//! # Usage
//! ```bash
//! evnx doctor                    # Check current directory
//! evnx doctor -C ./my-app   # Check specific project
//! evnx doctor --verbose         # Show detailed diagnostics
//! EVNX_OUTPUT_JSON=1 evnx doctor | jq '.summary.errors'  # CI/CD integration
//! ```

use anyhow::{Result, anyhow};
use chrono::Utc;
use colored::*;
use std::fs;
use std::path::{Path, PathBuf};

// Import existing UI utilities from project
use super::types::*;
use crate::core::env_name::{self, FileKind};
use crate::core::verdict::{self, Verdict};
use crate::core::{gitignore, permissions};
use crate::docs;
use crate::utils::string::pluralize;
use crate::utils::ui;
use crate::utils::ui::glyph;

// ─────────────────────────────────────────────────────────────
// Main Entry Point
// ─────────────────────────────────────────────────────────────

/// Run the doctor diagnostic checks
///
/// # Arguments
/// * `path` - Project directory to analyze (defaults to "." from CLI)
/// * `verbose` - Enable detailed output when true
/// * `skip_without_env` - With no env file, say so and exit 0 (a pre-commit
///   hook on a fresh clone, DEC-D17)
///
/// # Returns
/// * `Ok(())` on success, `Err` on IO or parsing failures
///
/// # Exit codes
///
/// | code | meaning |
/// |------|---------|
/// | 0 | healthy — no errors, and no warnings under `--strict` |
/// | 1 | problems found |
/// | 2 | doctor could not run, or a check could not finish |
///
/// ⚠️ **2 is not a louder 1**, the same distinction `scan` and `sync --check`
/// make. A directory that cannot be read and a directory that is merely unhealthy
/// are different answers, and a CI step that treats them alike will one day pass
/// because the checkout was empty.
///
/// Warnings exit 0 unless `--strict` is given. A missing `.env.example` is worth
/// saying and is not worth failing a build that never asked about it.
///
/// # Environment Variables
/// * `EVNX_OUTPUT_JSON=1` - Same as `--format json`, kept because it shipped first
///
/// `EVNX_AUTO_FIX` is no longer read: it warns once and repairs nothing.
pub fn run(
    path: String,
    verbose: bool,
    fix: bool,
    strict: bool,
    json: Option<bool>,
    skip_without_env: bool,
) -> Result<Verdict> {
    run_checks(
        path,
        verbose,
        fix,
        strict,
        json,
        skip_without_env,
        Scope::Project,
    )
}

/// `doctor --all`: the doctor checks, then `validate`, `sync --check` and
/// `scan`, as one report with one verdict. `--fix` repairs what `doctor --fix`
/// does and nothing else.
pub fn run_all(
    path: String,
    verbose: bool,
    fix: bool,
    strict: bool,
    json: Option<bool>,
    skip_without_env: bool,
) -> Result<Verdict> {
    run_checks(
        path,
        verbose,
        fix,
        strict,
        json,
        skip_without_env,
        Scope::All,
    )
}

/// `doctor --modal`: the doctor checks, and those on the Modal app
/// ([`crate::core::modal_app`]).
pub fn run_modal(
    path: String,
    verbose: bool,
    fix: bool,
    strict: bool,
    json: Option<bool>,
    skip_without_env: bool,
) -> Result<Verdict> {
    run_checks(
        path,
        verbose,
        fix,
        strict,
        json,
        skip_without_env,
        Scope::Modal,
    )
}

/// What one run looks at.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    Project,
    /// And the Modal app.
    Modal,
    /// And `validate`, `sync --check` and `scan`.
    All,
}

fn run_checks(
    path: String,
    verbose: bool,
    fix: bool,
    strict: bool,
    json: Option<bool>,
    skip_without_env: bool,
    scope: Scope,
) -> Result<Verdict> {
    let project_root = PathBuf::from(&path);

    // ⚠️ Checked before anything else. Diagnosing a directory that is not there
    // would otherwise report "no .env file" — a finding about the project rather
    // than about the path, which is the shape of fail-open `scan` just had fixed.
    if !project_root.is_dir() {
        return Err(no_verdict(format!(
            "{} is not a directory evnx can read",
            project_root.display()
        )));
    }

    // ⚠️ Precedence, not "either wins" — unlike `fix` below. A format is a
    // choice between two answers rather than a guard, so an explicit
    // `--format pretty` must be able to override `EVNX_OUTPUT_JSON=1` exported
    // by a CI image. `Option` is what makes "asked for pretty" distinguishable
    // from "did not ask": `main` passes `None` when neither `--format` nor
    // `--json` was typed.
    let json_output = match json {
        Some(json) => json,
        None => std::env::var("EVNX_OUTPUT_JSON")
            .map(|v| matches!(v.to_lowercase().as_str(), "1" | "true" | "json"))
            .unwrap_or(false),
    };

    // `EVNX_AUTO_FIX` is gone: said once, and nothing is repaired because of it.
    auto_fix_variable_warning();
    let auto_fix = fix;

    // `doctor PATH` reads PATH's own `.evnx.toml`, as the other commands read
    // the one governing where they run (I-294). A malformed one is no verdict,
    // as it is for every command.
    let config = match crate::core::config::load(&project_root) {
        Ok(loaded) => loaded.config,
        Err(e) => return Err(no_verdict(format!("{e:#}"))),
    };
    // The template by the one rule (WP-5): `[defaults] env_name`'s own
    // (`.env.prod.example`) when there is one.
    let template = {
        use crate::core::resolve::{Flags, Need, TemplateFrom, resolve};
        match resolve(&project_root, Flags::default(), &config, Need::MayCreate) {
            Ok(r) => Template {
                configured: r.template_from != TemplateFrom::Project,
                name: r.template,
            },
            Err(_) => Template::of(&project_root, &config),
        }
    };

    // No env file is a verdict of its own (I-162, DEC-D8), decided before any
    // check: a folder with nothing in it was "healthy", exit 0, so a CI step
    // pointed at the wrong checkout passed.
    if env_files(&project_root).is_empty() {
        if skip_without_env {
            verdict::skipped_as(
                &format!("no env file in {}", project_root.display()),
                json_output.then_some(1),
            )?;
            return Ok(Verdict::Clean);
        }
        if !template.exists(&project_root)
            && templates_in(&project_root).is_empty()
            && crate::core::resolve::environment_templates(&project_root).is_empty()
            && !is_a_project(&project_root)
        {
            return Err(no_verdict(format!(
                "{} has no env file, no .env.example and no project files: nothing to \
                 diagnose here",
                project_root.display()
            )));
        }
    }

    if scope == Scope::All {
        return super::all::run(
            &project_root,
            &config,
            &template,
            verbose,
            auto_fix,
            strict,
            json_output,
        );
    }

    if scope == Scope::Modal {
        super::modal::readable(&project_root, &config.targets)
            .map_err(|e| no_verdict(format!("{e:#}")))?;
    }

    let result = if json_output {
        run_json(&project_root, &template, verbose, auto_fix, strict, scope)
    } else {
        run_text(&project_root, &template, verbose, auto_fix, strict, scope)
    };

    // ✅ Always print — eprintln never pollutes stdout. After a clean run only,
    // as before: a run that ended in problems or an error used to exit first.
    if matches!(result, Ok(Verdict::Clean)) {
        ui::print_docs_hint(&docs::DOCTOR);
    }

    result
}

/// Doctor examined nothing: an error (exit 2) whose report says so.
fn no_verdict(message: String) -> anyhow::Error {
    verdict::footed(
        Some(message),
        "No verdict: doctor examined nothing. This is not a clean result.",
    )
}

/// Drop a detail line's marker when it only repeats the check's own severity.
///
/// ⚠️ Applied once, before either renderer sees the result — so the terminal and
/// the JSON agree, and `details` is prose in both.
///
/// Detail lines are per-item: `env_file` emits one per `.env*` file, so a line
/// whose marker *differs* from the check's is saying something the check-level
/// severity does not, and keeps it. A line that repeats it is saying the same
/// thing twice — in the terminal that rendered as `✗` on two consecutive lines,
/// and in the JSON it put a presentation glyph inside a machine-readable field
/// whose `severity` sibling already carried the answer.
fn normalise_details(result: &mut CheckResult) {
    let own = format!("{} ", result.severity.icon());
    if let Some(details) = &result.details {
        let cleaned: Vec<&str> = details
            .lines()
            .map(|line| line.strip_prefix(&own).unwrap_or(line))
            .collect();
        result.details = Some(cleaned.join("\n"));
    }
}

/// Whether the report should be treated as a failure.
///
/// Split out so text and JSON modes cannot drift apart on the one thing CI reads.
fn is_failure(summary: &Summary, strict: bool) -> bool {
    summary.errors > 0 || (strict && summary.warnings > 0)
}

/// Run every check, in order, and hand each result to `each` as it completes.
///
/// ⚠️ One loop for both renderers (I-169). `run_text` and `run_json` each had
/// their own copy; every change to how a check runs or is fixed had to be made
/// twice, and a check that could not run (I-163) would have been a third.
pub(super) fn build_report(
    project_root: &Path,
    template: &Template,
    verbose: bool,
    auto_fix: bool,
    scope: Scope,
    mut each: impl FnMut(&CheckResult),
) -> DiagnosticReport {
    let mut report = DiagnosticReport {
        project_path: project_root.to_string_lossy().to_string(),
        checks: Vec::new(),
        summary: Summary::new(),
        timestamp: Utc::now().to_rfc3339(),
    };
    let mut checks = get_all_checks(template);
    checks.extend(super::modal::checks(project_root, scope));
    for check in checks {
        let mut result = run_check(check.as_ref(), project_root, verbose, auto_fix);
        normalise_details(&mut result);
        report.summary.add(&result);
        each(&result);
        report.checks.push(result);
    }
    report
}

/// The report's verdict: an error (2) when a check could not run (DEC-D9),
/// `Findings` on problems, otherwise `Clean`.
pub(super) fn finish(report: &DiagnosticReport, strict: bool) -> Result<Verdict> {
    let not_run = report.checks.iter().filter(|c| !c.ran).count();
    if not_run > 0 {
        return Err(verdict::footed(
            None,
            format!(
                "No complete verdict: {} could not run. This is not a clean result.",
                pluralize(not_run, "check", "checks")
            ),
        ));
    }
    Ok(if is_failure(&report.summary, strict) {
        Verdict::Findings
    } else {
        Verdict::Clean
    })
}

/// `EVNX_AUTO_FIX` was read until 0.15: it made every `doctor` a repair run. It
/// is no longer read. A CI image that still exports it gets this one line, on
/// stderr (so `--format json` keeps stdout as JSON), and no repair; hidden by
/// `-q`. Pass `--fix` to repair.
pub(super) fn auto_fix_variable_warning() {
    if std::env::var_os("EVNX_AUTO_FIX").is_some() && !ui::is_quiet() {
        eprintln!(
            "{} EVNX_AUTO_FIX is no longer read; pass --fix",
            glyph::WARN.yellow()
        );
    }
}

// ─────────────────────────────────────────────────────────────
// Text Output Mode (uses existing ui:: functions)
// ─────────────────────────────────────────────────────────────

pub(super) fn run_text(
    project_root: &Path,
    template: &Template,
    verbose: bool,
    auto_fix: bool,
    strict: bool,
    scope: Scope,
) -> Result<Verdict> {
    // Use existing UI header function (requires subtitle param)
    ui::print_header("evnx doctor", Some("Diagnosing environment setup"));

    if verbose {
        ui::info(format!("Project path: {}", project_root.display()));
    }
    // `-q` (I-164, decided: hides the report): checks run as usual, but nothing
    // prints until the end, and then only if something needs attention. A
    // healthy project prints nothing; findings still print (G1).
    let quiet = ui::is_quiet();
    if !quiet {
        println!();
    }

    // Print each result as it completes, using existing UI utilities
    let report = build_report(project_root, template, verbose, auto_fix, scope, |result| {
        if !quiet {
            print_check_result_text(result, verbose);
        }
    });

    if quiet {
        // No errors and no warnings cannot be a failure, even under `--strict`.
        if report.summary.errors == 0 && report.summary.warnings == 0 {
            return Ok(Verdict::Clean);
        }
        println!();
        for result in &report.checks {
            print_check_result_text(result, verbose);
        }
    }

    // Print summary
    print_summary_text(&report.summary);

    // Print recommendations if needed
    if report.summary.errors > 0 || (verbose && report.summary.warnings > 0) {
        print_recommendations_text(&report.checks, auto_fix);
    }

    // With `--all` the three commands it names were run.
    if !quiet && scope != Scope::All {
        print_not_examined_text();
    }

    finish(&report, strict)
}

// ─────────────────────────────────────────────────────────────
// JSON Output Mode (for CI/CD integration)
// ─────────────────────────────────────────────────────────────

fn run_json(
    project_root: &Path,
    template: &Template,
    verbose: bool,
    auto_fix: bool,
    strict: bool,
    scope: Scope,
) -> Result<Verdict> {
    let report = build_report(project_root, template, verbose, auto_fix, scope, |_| {});

    // Output JSON to stdout (machine-readable for CI/CD)
    crate::core::json::emit(&report, 1, None)?;

    finish(&report, strict)
}

// ─────────────────────────────────────────────────────────────
// Check Definition and Execution
// ─────────────────────────────────────────────────────────────

/// Trait for individual diagnostic checks
pub(super) trait DiagnosticCheck: Send + Sync {
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn run(&self, project_root: &Path, verbose: bool) -> Result<CheckResult>;

    /// This check's result, with nothing to fix. The description is always
    /// the check's own (I-166).
    fn result(&self, severity: Severity, details: Option<String>) -> CheckResult {
        CheckResult {
            name: self.name().to_string(),
            description: self.description().to_string(),
            severity,
            details,
            fixable: false,
            fixed: false,
            ran: true,
            fix_action: None,
        }
    }
}

/// `lines` as a check's `details`: one per line, `None` when there are none.
pub(super) fn details(lines: Vec<String>) -> Option<String> {
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// Run `check`; under `--fix`, apply its fix and **run it again** (DEC-D1).
///
/// ⚠️ A fix used to count as done when the fix function returned `true`, and the
/// check was then shown as ✓ with exit 0. `.gitignore` reading `.env*` then
/// `!.env` was "fixed" that way while git still committed `.env` (I-156). Now
/// the check is the judge: still failing after the fix means "not fixed",
/// exit 1, and doctor stops offering `--fix` for it.
///
/// ⚠️ A check that fails to run is a result, not an abort (I-163, DEC-D9). A
/// directory named `requirements.txt` used to stop the whole run at the second
/// check with `Error: Is a directory (os error 21)`: no check name, no path,
/// no summary. A fix that fails is a result too — "not fixed", with why.
fn run_check(
    check: &dyn DiagnosticCheck,
    project_root: &Path,
    verbose: bool,
    auto_fix: bool,
) -> CheckResult {
    let result = match check.run(project_root, verbose) {
        Ok(result) => result,
        Err(e) => return could_not_run(check, &e),
    };
    let fix_fn = match result.fix_action {
        Some(f) if auto_fix && result.fixable && !result.fixed => f,
        _ => return result,
    };
    let outcome = fix_fn(project_root, verbose);
    let mut after = match check.run(project_root, verbose) {
        Ok(after) => after,
        Err(e) => return could_not_run(check, &e),
    };
    let changed = matches!(outcome, Ok(true));
    if after.fixable || after.severity == Severity::Error {
        after.fixable = false;
        let note = match &outcome {
            Err(e) => format!("--fix could not change this: {e:#}"),
            Ok(true) => "--fix changed what it could; the problem above remains".into(),
            Ok(false) => "--fix could not change this; the problem above remains".into(),
        };
        after.details = Some(match after.details.take() {
            Some(d) => format!("{d}\n! not fixed: {note}"),
            None => format!("! not fixed: {note}"),
        });
    } else if changed {
        after.fixed = true;
    }
    after
}

/// The result of a check that stopped before it could answer (DEC-D9).
fn could_not_run(check: &dyn DiagnosticCheck, error: &anyhow::Error) -> CheckResult {
    CheckResult {
        ran: false,
        ..check.result(Severity::Error, Some(format!("could not run: {error:#}")))
    }
}

/// One "Fixed:" line per change (DEC-D1). On stderr, so `--format json` keeps
/// stdout as JSON; hidden by `-q` like other success lines.
pub(super) fn report_fix(line: String) {
    if !ui::is_quiet() {
        eprintln!("{} Fixed: {line}", ui::glyph::OK.green());
    }
}

fn get_all_checks(template: &Template) -> Vec<Box<dyn DiagnosticCheck>> {
    vec![
        Box::new(EnvFileCheck {
            template: template.clone(),
        }),
        Box::new(EnvExampleCheck {
            template: template.clone(),
        }),
        Box::new(ProjectStructureCheck),
        Box::new(DockerCheck),
        Box::new(AgentCheck),
        Box::new(PermissionCheck),
        Box::new(SectionsCheck),
    ]
}

// ─────────────────────────────────────────────────────────────
// Individual Check Implementations
// ─────────────────────────────────────────────────────────────

/// Check: .env file existence, gitignore status, and syntax
struct EnvFileCheck {
    template: Template,
}

impl DiagnosticCheck for EnvFileCheck {
    fn name(&self) -> &'static str {
        "env_file"
    }
    fn description(&self) -> &'static str {
        "Validate .env file existence, security, and syntax"
    }

    fn run(&self, project_root: &Path, verbose: bool) -> Result<CheckResult> {
        // ⚠️ Every env file, not only `.env`.
        //
        // This check looked at `.env` alone, so a project with `.env.production`
        // sitting unignored got a green tick — evnx actively reported that the
        // setup was fine while the file holding production credentials was
        // committable. Reporting "healthy" over a real exposure is worse than
        // saying nothing.
        let env_files = env_files(project_root);

        if env_files.is_empty() {
            // DEC-D8: beside a template, a missing `.env` is the project not
            // set up — an error. Without one it is only worth saying.
            let template = &self.template.name;
            let nested = nested_env_lines(project_root);
            return Ok(match self.template.exists(project_root) {
                true => self.result(
                    Severity::Error,
                    details(
                        [
                            vec![
                                format!(
                                    ".env not found, though {template} is here: this project expects one"
                                ),
                                format!(
                                    "→ create it from the template: {}",
                                    create_from_template(project_root)
                                ),
                            ],
                            nested,
                        ]
                        .concat(),
                    ),
                ),
                false => self.result(
                    Severity::Warning,
                    details(
                        [
                            vec![format!(
                                ".env not found, and there is no {template} to create it from"
                            )],
                            nested,
                        ]
                        .concat(),
                    ),
                ),
            });
        }

        let mut lines = Vec::new();
        let mut severity = Severity::Ok;

        // Fixable only when a file is merely unignored: `--fix` edits
        // `.gitignore` and never runs git (DEC-D2), so a tracked file is not
        // something it can repair.
        let mut fixable = false;
        // Outside a repository there is no commit to make: "git would commit
        // it (security risk)" was an error about a repository that does not
        // exist. Said once, as information, like the template's tracking.
        if let Some(why) = gitignore::git_failure(project_root) {
            return Ok(CheckResult {
                ran: false,
                ..self.result(
                    Severity::Error,
                    Some(format!(
                        "could not run: whether git tracks or ignores the env files was not \
                         checked: {why}"
                    )),
                )
            });
        }
        let in_repo = gitignore::in_work_tree(project_root);
        let mut unchecked: Vec<String> = Vec::new();
        for file in &env_files {
            let name = &file.name;
            // A plaintext copy exposes what the file it copies does (DEC-D18).
            let copy = if file.copy {
                ": a plaintext copy of an env file"
            } else {
                ""
            };
            if let Some(target) = &file.link {
                lines.push(format!("· {name} is a symlink to {}", target.display()));
            }
            // ⓘ Git is asked about the name in the project, never a symlink's
            // target: git tracks and ignores the link itself.
            match gitignore::exposure(project_root, name) {
                gitignore::Exposure::Tracked => {
                    // ⚠️ I-157: this said "NOT in .gitignore", which is false
                    // when .gitignore covers it, and sent the user to the one
                    // place that cannot help. The values are already in git.
                    severity = Severity::Error;
                    lines.push(format!(
                        "✗ {name} is tracked by git: its values are in the repository history{copy}"
                    ));
                    lines.push(format!(
                        "→ git rm --cached {name}, commit, then rotate every secret it held \
                         (`evnx scan .` lists them)"
                    ));
                }
                gitignore::Exposure::Unignored if !in_repo => {
                    unchecked.push(name.clone());
                }
                gitignore::Exposure::Unignored => {
                    severity = Severity::Error;
                    fixable = true;
                    // Git's own answer (`git check-ignore`: every
                    // `.gitignore`, `.git/info/exclude`, a global excludes
                    // file), not whether one `.gitignore` names it, which is
                    // what "NOT in .gitignore" claimed.
                    lines.push(format!(
                        "✗ {name} is not ignored: git would commit it (security risk){copy}"
                    ));
                }
                gitignore::Exposure::Protected => {
                    if verbose {
                        lines.push(format!("✓ {name} is properly ignored by git"));
                    }
                }
            }

            // A copy is not loaded by anything, so its syntax is no one's
            // problem; structured files are not dotenv at all (DEC-D19).
            if file.copy || env_name::is_structured(name) {
                continue;
            }
            // DEC-D7: the verdict `validate` gives — a file the parser rejects,
            // or cannot read, is an error, not a warning that exits 0 (I-161).
            match read_text(&project_root.join(name), name) {
                Err(why) => {
                    severity = Severity::Error;
                    lines.push(format!("✗ {why}"));
                }
                Ok(content) => {
                    let doc = crate::core::Parser::default().parse_document(&content);
                    match syntax_problems(&doc) {
                        problems if problems.is_empty() => {
                            if verbose {
                                lines.push(format!("✓ {name} syntax is valid"));
                            }
                            // B2 P0.6: parses, but no process can receive it.
                            let nul: Vec<&str> = doc.nul_bytes().map(|e| e.key.as_str()).collect();
                            if !nul.is_empty() {
                                severity = Severity::Error;
                                lines.push(format!(
                                    "✗ {name}: a NUL byte inside {} — no process can receive it",
                                    nul.join(", ")
                                ));
                            }
                            // B2 P0.5: whatever the readers, a lone CR splits
                            // a variable in two for python-dotenv and Node.
                            let cr: Vec<&str> = doc
                                .lone_carriage_returns()
                                .map(|e| e.key.as_str())
                                .collect();
                            if !cr.is_empty() {
                                if severity == Severity::Ok {
                                    severity = Severity::Warning;
                                }
                                lines.push(format!(
                                    "! {name}: a carriage return inside {} — python-dotenv and Node dotenv \
                                     end the line there — run `evnx validate`",
                                    cr.join(", ")
                                ));
                            }
                            // RM-04: one line naming the readers, so a wrong
                            // detection is visible; `validate` lists the lines.
                            let readers = crate::core::dialect::detect(project_root);
                            let found = crate::core::dialect::mismatches(&doc, &readers);
                            if !found.is_empty() {
                                if severity == Severity::Ok {
                                    severity = Severity::Warning;
                                }
                                lines.push(format!(
                                "! {name} is read by {}; {} read differently — run `evnx validate`",
                                crate::core::dialect::names_with_evnx(&readers),
                                // One line can be two cases (`${A}$$`).
                                crate::utils::string::pluralize(
                                    found.iter().map(|m| m.line).collect::<std::collections::HashSet<_>>().len(),
                                    "line is",
                                    "lines are"
                                )
                            ));
                            }
                        }
                        problems => {
                            severity = Severity::Error;
                            lines.push(format!("✗ {name}: {}", problems.join("; ")));
                        }
                    }
                }
            }
        }

        if !unchecked.is_empty() {
            lines.insert(
                0,
                format!(
                    "· Not a git repository: whether git would commit {} was not checked",
                    crate::utils::string::name_list(&unchecked)
                ),
            );
            if severity == Severity::Ok {
                severity = Severity::Info;
            }
        }
        let nested = nested_env_lines(project_root);
        if severity == Severity::Ok && !nested.is_empty() {
            severity = Severity::Info;
        }
        lines.extend(nested);

        Ok(CheckResult {
            fixable,
            fix_action: Some(fix_env_gitignore),
            ..self.result(severity, details(lines))
        })
    }
}

/// The info lines for env files in subfolders (I-331): a monorepo's
/// `apps/web/.env` is not what doctor checks, and saying so beats a green tick
/// that reads as "all env files are fine". Dependency, build and hidden folders
/// are skipped, as `init` skips them. Empty when there are none.
fn nested_env_lines(project_root: &Path) -> Vec<String> {
    let nested = crate::commands::init::shared::nested_env_files(project_root, |name| {
        env_name::kind(name) == FileKind::Env
    });
    let Some(first) = nested.first() else {
        return Vec::new();
    };
    let dir = first.rsplit_once('/').map_or(".", |(dir, _)| dir);
    let names = crate::utils::string::name_list(&nested);
    vec![
        format!("· also in subfolders, not checked here: {names}"),
        format!("→ check one with: evnx doctor {dir}"),
    ]
}

/// One env file doctor checks: in the project folder, by name.
pub(super) struct EnvFile {
    pub(super) name: String,
    /// A plaintext copy (`.env.bak`, `.env.backup`, …), not the file itself
    /// (DEC-D5). An `evnx backup` is ciphertext and never listed.
    copy: bool,
    /// Where the name points, as the link says, when it is a symlink (DEC-D6).
    link: Option<PathBuf>,
}

impl EnvFile {
    /// The file as a finding names it: a symlink says where it points.
    fn label(&self) -> String {
        match &self.link {
            Some(target) => format!("{} (symlink to {})", self.name, target.display()),
            None => self.name.clone(),
        }
    }
}

/// Every env file in `project_root` that holds, or may hold, real values
/// (`core::env_name::kind`), in name order.
///
/// ⚠️ **By the shared classifier, not `starts_with(".env")`** (I-173, DEC-D3):
/// that took `.envrc` — a direnv script teams commit on purpose — for an env
/// file, reported it unignored as a security error, and its `layout python`
/// line as invalid syntax.
///
/// ⚠️ **Copies are read** (I-160, DEC-D5): every name containing `.backup` was
/// skipped because evnx's backups are ciphertext, so `cp .env .env.backup` was
/// never checked. Now an `evnx backup` is recognised by its content.
///
/// ⚠️ **Symlinks are listed** (I-159, DEC-D6). Only regular files were, so a
/// symlinked `.env` was "not found" here while the permission check followed
/// the link — and `--fix` chmod'ed a target outside the project.
pub(super) fn env_files(project_root: &Path) -> Vec<EnvFile> {
    let Ok(entries) = fs::read_dir(project_root) else {
        return Vec::new();
    };

    let mut files: Vec<EnvFile> = entries
        .filter_map(|e| e.ok())
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let kind = env_name::kind(&name);
            if !matches!(kind, FileKind::Env | FileKind::Copy) {
                return None;
            }
            let path = entry.path();
            let link = match entry.file_type().ok()? {
                t if t.is_symlink() => Some(fs::read_link(&path).ok()?),
                t if t.is_file() => None,
                // A directory named `.env` (a Python virtualenv) is not one.
                _ => return None,
            };
            if path.is_dir() {
                return None;
            }
            let copy = kind == FileKind::Copy;
            if copy && is_ciphertext(&path) {
                return None;
            }
            Some(EnvFile { name, copy, link })
        })
        .collect();

    files.sort_by(|a, b| a.name.cmp(&b.name));
    files
}

/// Whether `path` holds an `evnx backup`. A file that cannot be read cannot
/// be shown to be ciphertext, so it is checked like a plaintext copy.
fn is_ciphertext(path: &Path) -> bool {
    fs::read_to_string(path)
        .map(|content| crate::core::envfile::is_evnx_backup(&content))
        .unwrap_or(false)
}

// The template rule (I-294) moved to `core::config::Template` in 0.10.16
// (R-init, DQ-28), so `init` and `add` write to the template doctor checks.
use crate::core::config::{Template, templates_in};

/// Whether `project_root` shows a project: a known project type or a Docker
/// file. A folder with neither, and no env file or template, has nothing for
/// doctor to diagnose (DEC-D8).
fn is_a_project(project_root: &Path) -> bool {
    !detect_project_types(project_root).is_empty()
        || !crate::core::project::docker_files_in(project_root).is_empty()
}

/// The command that sets `project_root` up from its template, `.env` first.
fn create_from_template(project_root: &Path) -> String {
    // ⚠️ `init`, not `sync --direction reverse`: sync copies the names into a
    // new `.env` and stops, while `init --yes` keeps the template as it is,
    // writes `.env` from it, and adds the `.gitignore` lines and the contract
    // a set-up project has. It finds the template by the same rule doctor
    // does (`[defaults] example`, else `.env.example`, `.env.sample`,
    // `.env.template`), so the template needs no flag.
    let mut cmd = String::from("evnx init --yes");
    if project_root != Path::new(".") {
        cmd.push_str(&format!(
            " --dir {}",
            crate::core::shell::word(&project_root.to_string_lossy())
        ));
    }
    cmd
}

/// What `doctor --fix` adds for plaintext backups of env files git would
/// commit: `.env.bak`, `.env.bak-<date>`, `.env.production.bak.2`.
const BACKUP_ENTRY: &str = ".env*.bak*";

fn fix_env_gitignore(project_root: &Path, _verbose: bool) -> Result<bool> {
    let gitignore_path = project_root.join(".gitignore");

    // Mirrors what `evnx init` writes — one pattern covering every env file, with
    // the committable template family carved back out — through the one
    // `.gitignore` writer (A-28).
    //
    // ⚠️ This asked `git check-ignore ".env*"` — the pattern as a *file name* —
    // so it decided what to add from the wrong question. It now adds the lines
    // the file lacks, and `run_check` asks git again about the real files. A
    // later `!.env` is the user's line and is reported, never edited (G8).
    let mut entries: Vec<&str> = gitignore::ENV_ENTRIES.to_vec();
    // A backup git would commit (`.env.bak-20261120`): one pattern for every
    // such copy, in the same block, and the copies owner-only.
    let backups: Vec<EnvFile> = env_files(project_root)
        .into_iter()
        .filter(|f| {
            f.copy
                && f.link.is_none()
                && crate::core::backups::is_backup_name(&f.name)
                && gitignore::exposure(project_root, &f.name) == gitignore::Exposure::Unignored
        })
        .collect();
    if !backups.is_empty() {
        entries.push(BACKUP_ENTRY);
    }
    let added = gitignore::append_entries(&gitignore_path, &entries)?;
    if !added.is_empty() {
        report_fix(format!(".gitignore: added {}", added.join(", ")));
    }
    // Mode 600 is the permission check's fix, which runs after this one. It
    // is skipped where there are no modes (Windows), so the ACL is set here.
    let mut restricted = false;
    if !permissions::MODES_APPLY {
        for file in &backups {
            let path = project_root.join(&file.name);
            if permissions::owner_only(&path, permissions::AclFailure::Warn)? {
                report_fix(format!("{}: owner-only", file.name));
                restricted = true;
            }
        }
    }
    Ok(!added.is_empty() || restricted)
}

/// Check: .env.example existence and Git tracking
///
/// ⓘ `name` and `description` say `.env.example` whatever the template is:
/// they are what `--format json` consumers match on (I-166). `details` names
/// the real file.
struct EnvExampleCheck {
    template: Template,
}

impl DiagnosticCheck for EnvExampleCheck {
    fn name(&self) -> &'static str {
        "env_example"
    }
    fn description(&self) -> &'static str {
        "Check .env.example exists and is Git-tracked"
    }

    fn run(&self, project_root: &Path, verbose: bool) -> Result<CheckResult> {
        let name = &self.template.name;

        if !self.template.exists(project_root) {
            return Ok(self.result(
                Severity::Warning,
                Some(if self.template.configured {
                    format!(
                        "{name} not found - [defaults] example in .evnx.toml names it as the \
                         template"
                    )
                } else {
                    format!("{name} not found - consider creating a template")
                }),
            ));
        }

        if let Some(why) = gitignore::git_failure(project_root) {
            return Ok(CheckResult {
                ran: false,
                ..self.result(
                    Severity::Error,
                    Some(format!(
                        "could not run: whether {name} is tracked was not checked: {why}"
                    )),
                )
            });
        }

        // Outside a repository nothing can be tracked, and "run: git add" was
        // advice for a repository that does not exist.
        if !gitignore::in_work_tree(project_root) {
            return Ok(self.result(
                Severity::Info,
                Some(format!(
                    "Not a git repository: whether {name} is tracked was not checked"
                )),
            ));
        }

        if !gitignore::is_tracked(project_root, name) {
            // ⚠️ Not `fixable`. It was, with a `fix_action` that only printed
            // advice and returned `Ok(false)` — so the summary counted a fix
            // that could never happen. Harmless while auto-fix was an
            // undocumented environment variable; a lie once `--fix` is a flag
            // someone runs expecting the count to go down.
            //
            // Staging a file is also not doctor's call. `git add` puts
            // content in the next commit, and a tool that does that
            // unasked is one you stop trusting near a repository.
            Ok(self.result(
                Severity::Warning,
                Some(format!(
                    "{name} is not tracked in Git — run: git add {}",
                    crate::core::shell::word(name)
                )),
            ))
        } else {
            Ok(self.result(
                Severity::Ok,
                verbose.then(|| format!("✓ {name} is tracked in Git")),
            ))
        }
    }
}

/// Check: Project type detection and dependency validation
struct ProjectStructureCheck;

impl DiagnosticCheck for ProjectStructureCheck {
    fn name(&self) -> &'static str {
        "project_structure"
    }
    fn description(&self) -> &'static str {
        "Detect project type and validate dependencies"
    }

    fn run(&self, project_root: &Path, verbose: bool) -> Result<CheckResult> {
        let detected = detect_project_types(project_root);
        let mut lines = Vec::new();
        let mut severity = Severity::Info;
        // Whether a line below is only a remark about how the project loads
        // `.env`: it makes the result Info, never a warning, so it cannot
        // change the exit code, `--strict` included.
        let mut remarks = false;

        for project_type in detected.iter().map(String::as_str) {
            if project_type.starts_with("Python") {
                lines.push(format!("✓ Detected Python project ({})", project_type));
                if project_type.contains("requirements") {
                    if !check_requirements_txt_has_dotenv(project_root)? {
                        lines.push(format!(
                            "· No library that loads .env found in requirements.txt \
                             ({}); fine if the platform, Docker `env_file` or `evnx run` \
                             supplies the variables",
                            PYTHON_ENV_LOADERS.join(", ")
                        ));
                        remarks = true;
                    } else if verbose {
                        lines.push("✓ A library that loads .env is listed".into());
                    }
                } else if verbose && !check_python_manifest_has_dotenv(project_root)? {
                    lines.push(format!(
                        "· Consider adding a library that loads .env ({}), unless the \
                         app gets its variables another way",
                        PYTHON_ENV_LOADERS.join(", ")
                    ));
                }
            } else if project_type == "Node.js" {
                lines.push("✓ Detected Node.js project".into());
                if verbose && !check_package_json_has_dotenv(project_root)? {
                    lines.push(
                        "· No .env loader found (dotenv, a framework that loads it, or \
                         node --env-file)"
                            .into(),
                    );
                }
            } else if project_type == "Rust" {
                lines.push("✓ Detected Rust project".into());
                if verbose && !check_cargo_has_dotenv(project_root)? {
                    lines.push("· Consider adding 'dotenvy' crate".into());
                }
            } else {
                lines.push(format!("✓ Detected {} project", project_type));
            }
            severity = Severity::Ok;
        }
        if detected.is_empty() {
            lines.push("· No recognized project configuration".into());
            if verbose {
                lines.push("Supported: requirements.txt, pyproject.toml, Pipfile, poetry.lock, package.json, Cargo.toml, go.mod, composer.json".into());
            }
        }

        if remarks {
            severity = Severity::Info;
        }

        Ok(self.result(severity, details(lines)))
    }
}

/// Check: Docker configuration presence
struct DockerCheck;

impl DiagnosticCheck for DockerCheck {
    fn name(&self) -> &'static str {
        "docker_config"
    }
    fn description(&self) -> &'static str {
        "Check for Docker configuration files"
    }

    fn run(&self, project_root: &Path, verbose: bool) -> Result<CheckResult> {
        // One list with `validate` (DEC-VA3), which adds Compose v2's
        // `compose.yaml` / `compose.yml` (I-257).
        let found = crate::core::project::docker_files_in(project_root);

        if found.is_empty() {
            return Ok(self.result(
                Severity::Info,
                Some("No Docker configuration detected".into()),
            ));
        }
        // RM-22: `COPY . .` puts `.env` in an image layer, and `.gitignore`
        // does not apply to the build context; only `.dockerignore` does.
        if project_root.join("Dockerfile").exists() && !dockerignore_excludes_env(project_root) {
            let why = if project_root.join(".dockerignore").exists() {
                ".dockerignore does not exclude .env*"
            } else {
                "Dockerfile with no .dockerignore"
            };
            return Ok(CheckResult {
                fixable: true,
                fix_action: Some(fix_dockerignore),
                ..self.result(
                    Severity::Warning,
                    details(vec![
                        format!("! {why}: a `COPY . .` copies .env into the image"),
                        "→ evnx doctor --fix adds .env* to .dockerignore".into(),
                    ]),
                )
            });
        }
        Ok(self.result(
            Severity::Ok,
            verbose.then(|| format!("Found: {}", found.join(", "))),
        ))
    }
}

/// Whether `.dockerignore` keeps `.env` out of the build context.
///
/// shortcut: matches whole lines that cover `.env` at the context root
/// (`.env*`, `.env`, `**/.env*`, `*`, …) and a later `!.env` re-include; it does
/// not evaluate Docker's full pattern rules. Upgrade if a real file is misjudged.
fn dockerignore_excludes_env(project_root: &Path) -> bool {
    ignore_file_excludes_env(&project_root.join(".dockerignore"))
}

/// Whether the gitignore-syntax file at `path` excludes `.env`: the rule
/// `.dockerignore` and the agents' ignore files share (see above).
fn ignore_file_excludes_env(path: &Path) -> bool {
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    let mut excluded = false;
    for line in text.lines().map(str::trim) {
        match line.strip_prefix('/').unwrap_or(line) {
            ".env*" | ".env" | "**/.env*" | "**/.env" | "*" => excluded = true,
            "!.env" | "!.env*" => excluded = false,
            _ => {}
        }
    }
    excluded
}

fn fix_dockerignore(project_root: &Path, _verbose: bool) -> Result<bool> {
    // The same entries `.gitignore` gets, through the same writer: `.env*`,
    // with the committable templates carved back out.
    let added =
        gitignore::append_entries(&project_root.join(".dockerignore"), gitignore::ENV_ENTRIES)?;
    if !added.is_empty() {
        report_fix(format!(".dockerignore: added {}", added.join(", ")));
    }
    Ok(!added.is_empty())
}

/// Check: can an AI coding agent read `.env`? (RM-25)
///
/// Only for an agent whose own configuration is already in the project; none
/// is created for a tool the project does not use. Formats checked against
/// each vendor's docs on 2026-10-27:
///
/// - Claude Code reads any file unless `permissions.deny` in
///   `.claude/settings.json` (or `settings.local.json`) blocks it, `.gitignore`
///   or not.
/// - Cursor, Gemini CLI and Windsurf honour `.gitignore` by default, and
///   Aider's repo map comes from git; each also has its own gitignore-syntax
///   file. `.env` is reachable when neither excludes it.
/// - Copilot's content exclusion is an organisation setting: not checkable here.
///
/// ⚠️ This is about accidental exposure. An agent allowed to run shell
/// commands can read anything the process can; no ignore file stops that.
struct AgentCheck;

/// An agent that reads gitignore-syntax ignore files: its name, the files
/// that show the project uses it, and its own ignore file.
struct IgnoreAgent {
    name: &'static str,
    markers: &'static [&'static str],
    ignore_file: &'static str,
}

const IGNORE_AGENTS: &[IgnoreAgent] = &[
    IgnoreAgent {
        name: "Cursor",
        markers: &[".cursor", ".cursorrules", ".cursorignore"],
        ignore_file: ".cursorignore",
    },
    IgnoreAgent {
        name: "Aider",
        markers: &[".aider.conf.yml", ".aiderignore", ".aider.chat.history.md"],
        ignore_file: ".aiderignore",
    },
    IgnoreAgent {
        name: "Gemini CLI",
        markers: &[".gemini", "GEMINI.md", ".geminiignore"],
        ignore_file: ".geminiignore",
    },
    IgnoreAgent {
        name: "Windsurf",
        markers: &[".windsurf", ".windsurfrules", ".codeiumignore"],
        ignore_file: ".codeiumignore",
    },
];

const CLAUDE_MARKERS: &[&str] = &[".claude", "CLAUDE.md"];
const CLAUDE_FILES: &[&str] = &[".claude/settings.json", ".claude/settings.local.json"];

fn uses(project_root: &Path, markers: &[&str]) -> bool {
    markers.iter().any(|m| project_root.join(m).exists())
}

impl IgnoreAgent {
    /// `.env` is out of this agent's reach: ignored by git, or by its own file.
    fn excludes_env(&self, project_root: &Path) -> bool {
        gitignore::env_file_is_protected(project_root, ".env")
            || ignore_file_excludes_env(&project_root.join(self.ignore_file))
    }
}

/// Whether Claude Code's `permissions.deny` covers `.env` and `.env.*`.
///
/// shortcut: recognises the spellings the docs use (`Read(./.env)`,
/// `Read(./.env.*)`) and the one-rule forms `Read(./.env*)` and
/// `Read(**/.env*)`; it does not evaluate Claude Code's full path matching.
/// Upgrade if a real settings file is misjudged.
fn claude_denies_env(project_root: &Path) -> Result<bool> {
    let mut rules: Vec<String> = Vec::new();
    for file in CLAUDE_FILES {
        let path = project_root.join(file);
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let json: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| anyhow::anyhow!("{file} is not valid JSON: {e}"))?;
        if let Some(deny) = json.pointer("/permissions/deny").and_then(|d| d.as_array()) {
            rules.extend(deny.iter().filter_map(|r| r.as_str()).map(|r| {
                r.replace(' ', "")
                    .trim_start_matches("Read(")
                    .trim_end_matches(')')
                    .trim_start_matches("./")
                    .trim_start_matches("**/")
                    .to_string()
            }));
        }
    }
    let has = |p: &str| rules.iter().any(|r| r == p);
    Ok(has(".env*") || (has(".env") && has(".env.*")))
}

impl DiagnosticCheck for AgentCheck {
    fn name(&self) -> &'static str {
        "ai_agents"
    }
    fn description(&self) -> &'static str {
        "AI coding agents and .env"
    }

    fn run(&self, project_root: &Path, _verbose: bool) -> Result<CheckResult> {
        let mut lines = Vec::new();
        let mut reachable = false;
        let mut fixable = false;

        if uses(project_root, CLAUDE_MARKERS) {
            if claude_denies_env(project_root)? {
                lines.push("✓ Claude Code: permissions.deny covers .env".to_string());
            } else {
                reachable = true;
                lines.push(
                    "! Claude Code can read .env: add to permissions.deny in \
                     .claude/settings.json:"
                        .to_string(),
                );
                lines.push(r#"    "Read(./.env)", "Read(./.env.*)""#.to_string());
            }
        }
        for agent in IGNORE_AGENTS {
            if !uses(project_root, agent.markers) {
                continue;
            }
            if agent.excludes_env(project_root) {
                lines.push(format!(
                    "✓ {}: .env is excluded (.gitignore or {})",
                    agent.name, agent.ignore_file
                ));
            } else {
                reachable = true;
                fixable = true;
                lines.push(format!(
                    "! {} can read .env: neither .gitignore nor {} excludes it",
                    agent.name, agent.ignore_file
                ));
            }
        }
        if project_root
            .join(".github/copilot-instructions.md")
            .exists()
        {
            lines.push(
                "· Copilot: content exclusion is an organisation setting; it cannot be \
                 checked from the repository"
                    .to_string(),
            );
        }

        // Three states, not two: nothing found is not a pass. An agent may be
        // set up only in the user's home directory, or be one this list does
        // not know, so the report says that nothing was checked.
        if lines.is_empty() {
            return Ok(self.result(
                Severity::Info,
                Some(
                    "No agent configuration found in this project, so nothing was \
                     checked. An agent set up outside the project can read .env."
                        .into(),
                ),
            ));
        }
        if !reachable {
            return Ok(self.result(Severity::Ok, details(lines)));
        }
        if fixable {
            lines.push("→ evnx doctor --fix adds .env* to each agent's ignore file".into());
        }
        lines.push("  (an agent allowed to run shell commands can still read it)".to_string());
        Ok(CheckResult {
            fixable,
            fix_action: fixable.then_some(fix_agent_ignores as FixFn),
            ..self.result(Severity::Warning, details(lines))
        })
    }
}

/// Add `.env*` to the ignore file of each agent that can read `.env`. Claude
/// Code's settings are JSON the team owns: printed, never rewritten.
fn fix_agent_ignores(project_root: &Path, _verbose: bool) -> Result<bool> {
    let mut changed = false;
    for agent in IGNORE_AGENTS {
        if !uses(project_root, agent.markers) || agent.excludes_env(project_root) {
            continue;
        }
        let added = gitignore::append_entries(
            &project_root.join(agent.ignore_file),
            gitignore::ENV_ENTRIES,
        )?;
        if !added.is_empty() {
            report_fix(format!("{}: added {}", agent.ignore_file, added.join(", ")));
            changed = true;
        }
    }
    Ok(changed)
}

/// Check: File permissions for sensitive files (Unix only)
/// Check: evnx sections with no variable left in them (WP-7). `add` wrote a
/// `# ── Stripe ──` header (and, before 0.14.2, an `# Added by evnx … on
/// <date>` line); `remove` before 0.14.2 left them behind when the last
/// variable went. `--fix` clears them, by the rule `remove` now applies.
struct SectionsCheck;

impl DiagnosticCheck for SectionsCheck {
    fn name(&self) -> &'static str {
        "empty_sections"
    }
    fn description(&self) -> &'static str {
        "Check env files and templates for empty evnx sections"
    }

    fn run(&self, project_root: &Path, _verbose: bool) -> Result<CheckResult> {
        let mut lines = Vec::new();
        for (label, _, gone) in files_with_empty_sections(project_root) {
            lines.push(format!(
                "! {label}: {} (an evnx header with no variable under it)",
                crate::utils::string::count(gone, "empty section")
            ));
        }
        if lines.is_empty() {
            return Ok(self.result(Severity::Ok, None));
        }
        Ok(CheckResult {
            fixable: true,
            fix_action: Some(fix_empty_sections),
            ..self.result(Severity::Info, details(lines))
        })
    }
}

/// The env files and templates in `project_root` that hold an empty evnx
/// section: label, the text without them, and how many.
fn files_with_empty_sections(project_root: &Path) -> Vec<(String, PathBuf, usize)> {
    let mut names: Vec<String> = env_files(project_root)
        .into_iter()
        .filter(|f| f.link.is_none())
        .map(|f| f.name)
        .collect();
    names.extend(crate::core::resolve::environment_templates(project_root));
    for suffix in crate::core::env_name::TEMPLATE_SUFFIXES {
        names.push(format!(".env.{suffix}"));
    }
    names.sort();
    names.dedup();
    let mut out = Vec::new();
    for name in names {
        let path = project_root.join(&name);
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        if let Some((_, gone)) = crate::commands::remove::edit::without_empty_sections(&text) {
            out.push((name, path, gone));
        }
    }
    out
}

fn fix_empty_sections(project_root: &Path, _verbose: bool) -> Result<bool> {
    let mut changed = false;
    for (label, path, gone) in files_with_empty_sections(project_root) {
        let text = fs::read_to_string(&path)?;
        let Some((tidy, _)) = crate::commands::remove::edit::without_empty_sections(&text) else {
            continue;
        };
        // Only comment and blank lines go; the file keeps its mode.
        let written = if crate::core::env_name::kind(&label) == crate::core::env_name::FileKind::Env
        {
            crate::core::safe_write::write_private(&path, tidy.as_bytes())
        } else {
            crate::core::safe_write::write_shared(&path, tidy.as_bytes())
        }?;
        crate::core::safe_write::report(&written);
        report_fix(format!(
            "{label}: removed {}",
            crate::utils::string::count(gone, "empty section")
        ));
        changed = true;
    }
    Ok(changed)
}

struct PermissionCheck;

impl DiagnosticCheck for PermissionCheck {
    fn name(&self) -> &'static str {
        "file_permissions"
    }
    fn description(&self) -> &'static str {
        "Check file permissions for sensitive files"
    }

    /// Every env file and plaintext copy, each named (I-158, DEC-D4); private
    /// means `core::permissions`' rule — no group or other bits — so 700
    /// passes (I-170). A template is never checked: it is meant to be shared.
    fn run(&self, project_root: &Path, verbose: bool) -> Result<CheckResult> {
        let files = env_files(project_root);

        // ⚠️ The reason goes in `details`. It replaced the description, so the
        // JSON `description` changed with the state and the line had no
        // check name (I-166).
        if files.is_empty() {
            return Ok(self.result(Severity::Info, Some("Skipped: no env file to check".into())));
        }
        if !permissions::MODES_APPLY {
            return Ok(self.result(
                Severity::Info,
                Some(
                    "Skipped: Windows platform — permission checks need a Unix-like system".into(),
                ),
            ));
        }

        let root = fs::canonicalize(project_root).ok();
        let mut lines = Vec::new();
        let mut severity = Severity::Ok;
        let mut fixable = false;
        for file in &files {
            let path = project_root.join(&file.name);
            let label = file.label();
            match permissions::mode(&path) {
                None => {
                    severity = Severity::Warning;
                    lines.push(format!("! {label}: could not read its permissions"));
                }
                Some(mode) if permissions::is_private_mode(mode) => {
                    if verbose {
                        lines.push(format!("✓ {label}: permissions {mode:o} (private)"));
                    }
                }
                Some(mode) => {
                    severity = Severity::Warning;
                    lines.push(format!(
                        "! {label}: permissions {mode:o} (recommended: 600)"
                    ));
                    // DEC-D6: a target outside the project is not doctor's to
                    // change; it says what to run instead.
                    if inside(root.as_deref(), &path) {
                        fixable = true;
                    } else {
                        lines.push(format!(
                            "→ the target is outside the project, so --fix leaves it: {}",
                            permissions::chmod_hint(&link_target(project_root, file))
                        ));
                    }
                }
            }
        }

        Ok(CheckResult {
            fixable,
            fix_action: Some(fix_file_permissions),
            ..self.result(severity, details(lines))
        })
    }
}

/// Whether `path`, followed through any symlink, is inside `root` (canonical).
fn inside(root: Option<&Path>, path: &Path) -> bool {
    match (root, fs::canonicalize(path)) {
        (Some(root), Ok(real)) => real.starts_with(root),
        _ => false,
    }
}

/// A symlinked env file's target, as a person would type it from where they
/// ran doctor: the link as written, joined to the project folder if relative.
fn link_target(project_root: &Path, file: &EnvFile) -> PathBuf {
    match &file.link {
        Some(target) if target.is_absolute() || project_root == Path::new(".") => target.clone(),
        Some(target) => project_root.join(target),
        None => project_root.join(&file.name),
    }
}

fn fix_file_permissions(project_root: &Path, _verbose: bool) -> Result<bool> {
    let root = fs::canonicalize(project_root).ok();
    let mut changed = false;
    let mut failed = Vec::new();
    for file in env_files(project_root) {
        let path = project_root.join(&file.name);
        let Some(mode) = permissions::mode(&path) else {
            continue;
        };
        if permissions::is_private_mode(mode) || !inside(root.as_deref(), &path) {
            continue;
        }
        match permissions::make_private(&path) {
            Ok(_) => {
                report_fix(format!("{} mode {mode:o} → 600", file.label()));
                changed = true;
            }
            Err(e) => failed.push(format!("{e:#}")),
        }
    }
    if !failed.is_empty() {
        return Err(anyhow!(failed.join("; ")));
    }
    Ok(changed)
}

// ─────────────────────────────────────────────────────────────
// Helper Functions
// ─────────────────────────────────────────────────────────────

/// `err` as a person reads it: the message without its `(os error N)`.
fn io_cause(err: &std::io::Error) -> String {
    let text = err.to_string();
    match err.raw_os_error() {
        Some(code) => text
            .strip_suffix(&format!(" (os error {code})"))
            .unwrap_or(&text)
            .to_string(),
        None => text,
    }
}

/// `file` in the project as text, or why not as `<cause> (<file>)` — the shape
/// a check that could not run reports (DEC-D9).
fn read_project_file(project_root: &Path, file: &str) -> Result<String> {
    fs::read_to_string(project_root.join(file)).map_err(|e| anyhow!("{} ({file})", io_cause(&e)))
}

/// An env file's text, or a sentence saying why it cannot be read (DEC-D7):
/// a permission problem and a file that is not UTF-8 are different answers.
fn read_text(path: &Path, name: &str) -> std::result::Result<String, String> {
    let bytes =
        fs::read(path).map_err(|e| format!("{name} could not be read: {}", io_cause(&e)))?;
    String::from_utf8(bytes).map_err(|e| format!("{name} is not valid UTF-8: {}", e.utf8_error()))
}

/// Every problem the parser finds in `doc`, as messages, in line order.
///
/// ⚠️ **This is the parser's verdict, not a second one.** It used to be a
/// regex plus its own multiline tracking, kept in step with the parser by a
/// test, and it drifted three times: `export` lines reported as invalid, every
/// continuation line of a PEM reported as invalid (B6), and an unclosed quote
/// called clean. It also passed lines the parser refuses (`P="a"junk`, a
/// `${NOPE}` that is never defined), so `doctor` said a file was fine that
/// `validate` failed on. Reading [`Document::problems`] makes that impossible.
///
/// ⚠️ All problems, not the first: a file with three is one `doctor` run.
///
/// ⓘ No snippet of the line, as there used to be. A line without `=` is
/// sometimes a pasted secret, and this printed its first 50 characters.
///
/// [`Document::problems`]: crate::core::parser::Document::problems
fn syntax_problems(doc: &crate::core::parser::Document) -> Vec<String> {
    let mut problems: Vec<_> = doc.problems.iter().collect();
    problems.sort_by_key(|p| p.span.line);
    problems.iter().map(|p| p.describe()).collect()
}

/// Every project type `project_root` holds, Python first (RM-23). A folder
/// with `requirements.txt` beside `package.json` is both, and reporting only
/// the first match skipped the other's checks.
fn detect_project_types(project_root: &Path) -> Vec<String> {
    let mut found: Vec<String> = python_type(project_root).into_iter().collect();
    for (file, name) in [
        ("package.json", "Node.js"),
        ("Cargo.toml", "Rust"),
        ("go.mod", "Go"),
        ("composer.json", "PHP"),
    ] {
        if project_root.join(file).exists() {
            found.push(name.to_string());
        }
    }
    found
}

/// The one Python flavour, by the manifest that defines it (priority order).
fn python_type(project_root: &Path) -> Option<String> {
    if project_root.join("poetry.lock").exists()
        || (project_root.join("pyproject.toml").exists()
            && fs::read_to_string(project_root.join("pyproject.toml"))
                .ok()?
                .contains("[tool.poetry]"))
    {
        return Some("Python (Poetry)".to_string());
    }
    if project_root.join("Pipfile").exists() {
        return Some("Python (Pipenv)".to_string());
    }
    if project_root.join("pyproject.toml").exists() {
        return Some("Python (pyproject)".to_string());
    }
    if project_root.join("requirements.txt").exists() {
        return Some("Python (requirements)".to_string());
    }
    None
}

/// Libraries that read `.env` for a Python project. Any one is enough: a
/// project that loads it through `pydantic-settings` needs no `python-dotenv`.
const PYTHON_ENV_LOADERS: &[&str] = &[
    "python-dotenv",
    "pydantic-settings",
    "django-environ",
    "environs",
    "python-decouple",
    "dynaconf",
];

/// The package a requirements line names, lower-cased with `_` and `.` as `-`
/// (PEP 503), without extras, version, marker or URL.
fn requirement_name(line: &str) -> String {
    line.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
        .replace(['_', '.'], "-")
}

fn is_python_env_loader(package: &str) -> bool {
    PYTHON_ENV_LOADERS.contains(&package) || package == "dotenv"
}

fn check_requirements_txt_has_dotenv(project_root: &Path) -> Result<bool> {
    let content = read_project_file(project_root, "requirements.txt")?;
    Ok(content
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .any(|line| is_python_env_loader(&requirement_name(line))))
}

/// Whether the Python project's manifest lists a dotenv loader (I-175).
///
/// ⛔ Reads the file that defines the type, and only one that exists. This
/// read `pyproject.toml` unconditionally — and before checking `--verbose`,
/// though only verbose output used the answer — so every Pipenv project
/// (`Pipfile`, no `pyproject.toml`) and every `poetry.lock`-only one aborted
/// the whole run: "No such file or directory", exit 2, no verdict. A lock file
/// alone names no direct dependencies, so it is not read: no manifest, no
/// finding.
fn check_python_manifest_has_dotenv(project_root: &Path) -> Result<bool> {
    let mut found = false;
    for manifest in ["pyproject.toml", "Pipfile"] {
        if !project_root.join(manifest).is_file() {
            continue;
        }
        let content = read_project_file(project_root, manifest)?.to_ascii_lowercase();
        found |= PYTHON_ENV_LOADERS
            .iter()
            .any(|name| content.contains(name) || content.contains(&name.replace('-', "_")));
    }
    Ok(found)
}

/// Dependencies that load `.env` themselves: dotenv packages, and the
/// frameworks and config modules that read it at start-up.
const NODE_ENV_LOADERS: &[&str] = &[
    "dotenv",
    "dotenv-cli",
    "dotenv-expand",
    "@dotenvx/dotenvx",
    "env-cmd",
    "@nestjs/config",
    "next",
    "nuxt",
    "vite",
    "@sveltejs/kit",
    "astro",
    "@remix-run/dev",
    "gatsby",
    "expo",
];

fn check_package_json_has_dotenv(project_root: &Path) -> Result<bool> {
    let content = read_project_file(project_root, "package.json")?;
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) else {
        return Ok(false);
    };
    let in_deps = ["dependencies", "devDependencies"].iter().any(|section| {
        json.get(section)
            .and_then(|d| d.as_object())
            .is_some_and(|deps| NODE_ENV_LOADERS.iter().any(|name| deps.contains_key(*name)))
    });
    // Node's own loader: `node --env-file=.env` in a script.
    let in_scripts = json
        .get("scripts")
        .and_then(|s| s.as_object())
        .is_some_and(|scripts| {
            scripts
                .values()
                .filter_map(|v| v.as_str())
                .any(|cmd| cmd.contains("--env-file"))
        });
    Ok(in_deps || in_scripts)
}

fn check_cargo_has_dotenv(project_root: &Path) -> Result<bool> {
    let content = read_project_file(project_root, "Cargo.toml")?;
    Ok(content.contains("dotenvy") || content.contains("dotenv"))
}

// ─────────────────────────────────────────────────────────────
// Output Formatting (Text Mode) - Uses EXISTING ui:: functions
// ─────────────────────────────────────────────────────────────

/// Print a check result using existing UI utilities
///
/// Since ui.rs doesn't have print_check_item, we use direct println with colored output
fn print_check_result_text(result: &CheckResult, verbose: bool) {
    // ⚠️ `description`, not `name`. `name` is the struct key — `env_file`,
    // `project_structure`, `docker_config` — and printing it asked the reader to
    // know evnx's internals to read evnx's report. The human string was on the
    // same struct the whole time; only the JSON wants the key.
    println!(
        "  {}  {}",
        result.severity.colored_icon(),
        result.description.bold()
    );

    if verbose || result.severity != Severity::Ok {
        if let Some(ref details) = result.details {
            // Markers that repeat the check's own severity were already
            // dropped by `normalise_details`, so this only prints.
            for line in details.lines() {
                println!("     {}", line.dimmed());
            }
        }
    }
    println!();
}

fn print_summary_text(summary: &Summary) {
    // One line, only what is non-zero. A "Summary:" heading over two numbers and
    // an "Overall health:" line restating those same two numbers is three lines
    // of scaffolding around one fact.
    let mut parts = Vec::new();
    if summary.errors > 0 {
        parts.push(
            pluralize(summary.errors, "error", "errors")
                .red()
                .to_string(),
        );
    }
    if summary.warnings > 0 {
        parts.push(
            pluralize(summary.warnings, "warning", "warnings")
                .yellow()
                .to_string(),
        );
    }
    if summary.passed > 0 {
        parts.push(
            pluralize(summary.passed, "check passed", "checks passed")
                .green()
                .to_string(),
        );
    }

    if parts.is_empty() {
        println!("  {}  nothing to report", glyph::INFO.dimmed());
    } else {
        println!("  {}", parts.join("  ·  "));
    }
}

/// What `doctor` does not look at, and the command that does: it checks where
/// the files are and who can read them, not what is in them. Printed at the
/// end of every text report, so a clean report is not read as "the values are
/// right".
fn print_not_examined_text() {
    println!();
    println!("  {}", "Not examined here:".bold());
    for (what, command) in NOT_EXAMINED {
        println!("    {what:<28} {}", command.dimmed());
    }
}

const NOT_EXAMINED: &[(&str, &str)] = &[
    ("values and required names", "evnx validate"),
    ("template drift", "evnx sync --check"),
    ("secrets in the project", "evnx scan"),
];

fn print_recommendations_text(checks: &[CheckResult], auto_fix_enabled: bool) {
    let fixable: Vec<_> = checks.iter().filter(|c| c.fixable && !c.fixed).collect();

    if !fixable.is_empty() {
        println!();
        if auto_fix_enabled {
            // `--fix` ran and these are what it could not repair.
            println!(
                "  {}  {}",
                glyph::WARN.yellow(),
                "--fix could not repair these:".bold()
            );
        } else {
            println!(
                "  {}  {} {}",
                glyph::ARROW.dimmed(),
                pluralize(fixable.len(), "issue", "issues").bold(),
                "evnx doctor --fix can repair:".bold()
            );
        }
        for check in fixable {
            // The description, again — not `env_file (Validate .env file …)`,
            // which put the struct key first and the readable half in brackets.
            println!("     {}  {}", glyph::INFO.dimmed(), check.description);
        }
    }
}

// ─────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn problems(content: &str) -> Vec<String> {
        syntax_problems(&crate::core::Parser::default().parse_document(content))
    }

    #[test]
    fn test_validate_env_syntax_valid() {
        assert!(problems("FOO=bar\n# comment\nEMPTY=\n").is_empty());
    }

    /// The parser's wording, and never the line's text.
    #[test]
    fn test_validate_env_syntax_invalid() {
        assert_eq!(
            problems("INVALID LINE\n"),
            ["Line 1: Invalid format: missing '=' separator"]
        );
    }

    /// Every problem, in line order: lines the old regex passed are reported
    /// too, so `doctor` and `validate` cannot disagree about a file.
    #[test]
    fn b1_every_parser_problem_is_reported_in_line_order() {
        let found = problems("A=\"x\"junk\nB=${NOPE}\nno separator\nC=1\n");
        let lines: Vec<&str> = found.iter().map(|m| &m[..7]).collect();
        assert_eq!(lines, ["Line 1:", "Line 2:", "Line 3:"], "{found:?}");
        assert!(found[1].contains("${NOPE} is not defined"), "{found:?}");
    }

    /// DEC-D9: the cause, without the OS's error number, then the file.
    #[test]
    fn t_i163_a_project_file_that_cannot_be_read_names_itself() {
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join("requirements.txt")).unwrap();
        let err = read_project_file(dir.path(), "requirements.txt").unwrap_err();
        let text = err.to_string();
        assert!(text.ends_with(" (requirements.txt)"), "{text}");
        assert!(!text.contains("os error"), "{text}");
    }

    /// RM-22: missing, incomplete and correct `.dockerignore`, and `--fix` twice.
    #[test]
    fn rm22_dockerignore_is_judged_and_fixed_once() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        assert!(!dockerignore_excludes_env(root), "missing");
        fs::write(root.join(".dockerignore"), "node_modules\n").unwrap();
        assert!(!dockerignore_excludes_env(root), "incomplete");
        fs::write(root.join(".dockerignore"), "node_modules\n/.env\n").unwrap();
        assert!(dockerignore_excludes_env(root), "a rooted .env counts");
        fs::write(root.join(".dockerignore"), ".env*\n!.env\n").unwrap();
        assert!(!dockerignore_excludes_env(root), "re-included");

        fs::write(root.join(".dockerignore"), "node_modules\n").unwrap();
        assert!(fix_dockerignore(root, false).unwrap());
        assert!(dockerignore_excludes_env(root));
        assert!(!fix_dockerignore(root, false).unwrap(), "idempotent");
        let text = fs::read_to_string(root.join(".dockerignore")).unwrap();
        assert!(text.starts_with("node_modules\n"), "{text}");
        assert!(text.contains("!.env*.example"), "{text}");
    }

    #[test]
    fn test_detect_project_type() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("requirements.txt"), "flask\n").unwrap();
        assert_eq!(
            detect_project_types(dir.path()),
            vec!["Python (requirements)".to_string()]
        );
        // RM-23: a second manifest adds a type rather than being ignored.
        fs::write(dir.path().join("package.json"), "{}\n").unwrap();
        assert_eq!(
            detect_project_types(dir.path()),
            vec!["Python (requirements)".to_string(), "Node.js".to_string()]
        );
    }

    #[test]
    fn test_fallback_gitignore_check() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(".gitignore"), ".env\n").unwrap();
        assert!(gitignore::fallback_gitignore_check(dir.path(), ".env"));
        assert!(!gitignore::fallback_gitignore_check(
            dir.path(),
            ".env.local"
        ));
    }

    #[test]
    fn test_severity_serialization() {
        // Test JSON serialization for CI/CD integration
        let severity = Severity::Warning;
        let json = serde_json::to_string(&severity).unwrap();
        assert_eq!(json, r#""warning""#);

        let parsed: Severity = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, Severity::Warning);
    }
}

#[cfg(test)]
mod env_file_coverage_tests {
    use super::*;
    use tempfile::TempDir;

    fn names(dir: &std::path::Path) -> Vec<String> {
        env_files(dir).into_iter().map(|f| f.name).collect()
    }

    #[test]
    fn picks_up_every_secret_bearing_env_file() {
        let dir = TempDir::new().unwrap();
        for n in [
            ".env",
            ".env.local",
            ".env.production",
            ".env.staging",
            ".env.test",
            ".env.prod",
        ] {
            fs::write(dir.path().join(n), "A=1\n").unwrap();
        }

        let found = names(dir.path());
        assert_eq!(found.len(), 6, "{found:?}");
        assert!(found.contains(&".env.production".to_string()));
        assert!(found.contains(&".env.prod".to_string()));
    }

    /// The template family is meant to be committed, so "not gitignored" is the
    /// correct state for it — flagging it would train people to ignore the check.
    #[test]
    fn leaves_out_the_template_family() {
        let dir = TempDir::new().unwrap();
        for n in [".env", ".env.example", ".env.sample", ".env.template"] {
            fs::write(dir.path().join(n), "A=1\n").unwrap();
        }

        assert_eq!(names(dir.path()), [".env"]);
    }

    /// I-160, DEC-D5 (T-038: this test used to lock the opposite). A
    /// plaintext copy is listed, as a copy; an `evnx backup` is not.
    #[test]
    fn t_i160_reads_plaintext_copies_and_leaves_out_evnx_backups() {
        use base64::{Engine as _, engine::general_purpose};
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(".env"), "A=1\n").unwrap();
        fs::write(dir.path().join(".env.backup"), "A=1\n").unwrap();
        let blob = general_purpose::STANDARD.encode([1u8; 120]);
        fs::write(dir.path().join(".env.production.backup"), blob).unwrap();

        let files = env_files(dir.path());
        assert_eq!(
            files
                .iter()
                .map(|f| (f.name.as_str(), f.copy))
                .collect::<Vec<_>>(),
            [(".env", false), (".env.backup", true)]
        );
    }

    /// I-173: names that only start with `.env`.
    #[test]
    fn t_i173_leaves_out_lookalikes() {
        let dir = TempDir::new().unwrap();
        for n in [".env", ".envrc", ".environment", ".env-notes.md"] {
            fs::write(dir.path().join(n), "A=1\n").unwrap();
        }
        assert_eq!(names(dir.path()), [".env"]);
    }

    #[test]
    fn ignores_directories_and_unrelated_files() {
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join(".envoy")).unwrap();
        fs::create_dir(dir.path().join(".env.d")).unwrap();
        fs::write(dir.path().join("README.md"), "x").unwrap();
        fs::write(dir.path().join(".env"), "A=1\n").unwrap();

        assert_eq!(names(dir.path()), [".env"]);
    }

    /// I-159: a symlink is listed with where it points.
    #[cfg(unix)]
    #[test]
    fn t_i159_lists_a_symlink_with_its_target() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("real.env"), "A=1\n").unwrap();
        std::os::unix::fs::symlink("real.env", dir.path().join(".env")).unwrap();

        let files = env_files(dir.path());
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].label(), ".env (symlink to real.env)");
    }
}

#[cfg(test)]
mod fallback_gitignore_tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn with_gitignore(body: &str) -> TempDir {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(".gitignore"), body).unwrap();
        dir
    }

    #[test]
    fn understands_the_pattern_evnx_writes() {
        let dir = with_gitignore(".env*\n!.env.example\n!.env.sample\n!.env.template\n");

        for ignored in [".env", ".env.local", ".env.production", ".env.prod"] {
            assert!(
                gitignore::fallback_gitignore_check(dir.path(), ignored),
                "{ignored} should be ignored"
            );
        }
        for committable in [".env.example", ".env.sample", ".env.template"] {
            assert!(
                !gitignore::fallback_gitignore_check(dir.path(), committable),
                "{committable} must stay committable"
            );
        }
    }

    #[test]
    fn still_handles_plain_and_rooted_names() {
        let dir = with_gitignore("node_modules/\n.env\n/secrets.txt\n");
        assert!(gitignore::fallback_gitignore_check(dir.path(), ".env"));
        assert!(gitignore::fallback_gitignore_check(
            dir.path(),
            "secrets.txt"
        ));
        assert!(!gitignore::fallback_gitignore_check(
            dir.path(),
            ".env.production"
        ));
    }

    /// Last match wins, so a negation cannot be undone by an earlier rule but
    /// can be by a later one.
    #[test]
    fn later_rules_win() {
        let dir = with_gitignore("!.env.example\n.env*\n");
        assert!(
            gitignore::fallback_gitignore_check(dir.path(), ".env.example"),
            "a negation before the pattern does not survive it"
        );
    }

    #[test]
    fn comments_and_blanks_are_skipped() {
        let dir = with_gitignore("# .env\n\n   \n");
        assert!(
            !gitignore::fallback_gitignore_check(dir.path(), ".env"),
            "a commented mention protects nothing"
        );
    }
}
