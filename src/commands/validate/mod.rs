//! Validate command: Check .env against .env.example
//!
//! # Module Structure
//! - `types.rs`: Shared data structures
//! - `checks.rs`: Pure validation functions (testable)
//! - `fixer.rs`: Auto-fix logic and file I/O
//! - `mod.rs`: Orchestration, CLI integration, output (this file)

pub mod checks;
pub mod fixer;
pub mod policy;
pub mod types;

use crate::core::secret::{Secret, Vars};
use std::collections::HashSet;
use std::path::Path;

use anyhow::{Context, Result};
use colored::Colorize;

use crate::core::verdict::Verdict;
use crate::core::{Parser, ParserConfig};
use crate::docs;
use crate::utils::string::pluralize;
use crate::utils::ui;
use crate::utils::ui::glyph;

use self::checks::*;
use self::fixer::*;
use self::policy::*;

// ─────────────────────────────────────────────────────────────
// Inputs
// ─────────────────────────────────────────────────────────────

/// Everything `evnx validate` was asked, after `.evnx.toml` has been merged in.
///
/// The lists that can come from both places arrive separately, so an unknown
/// value can be blamed on the one that holds it (I-038).
pub struct Options {
    /// The env file, already resolved from `--env`, `--env-name` or
    /// `[defaults] env_name`.
    pub env: String,
    /// `--input-format`: `dotenv` or `json`.
    pub input_format: InputFormat,
    pub example: String,
    pub strict: bool,
    pub fix: bool,
    /// `--fix --dry-run`: work the fixes out, write nothing.
    pub dry_run: bool,
    pub rotate_weak_secrets: bool,
    pub format: Format,
    pub exit_zero: bool,
    /// `--fail-on`.
    pub fail_on: Option<FailOn>,
    /// `[validate] fail_on`.
    pub fail_on_configured: Option<String>,
    pub verbose: bool,
    /// `--ignore`.
    pub ignore: Vec<String>,
    /// `[validate] ignore`.
    pub ignore_configured: Vec<String>,
    pub validate_formats: bool,
    pub spec: crate::core::spec::Spec,
}

use crate::cli::args::ValidateFormat as Format;

/// The lowest severity that fails the run (`--fail-on`, `[validate] fail_on`).
/// How `--env` is read (B2). Never inferred (D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum InputFormat {
    /// `.env` text
    Dotenv,
    /// A flat `{"KEY": "value"}` object
    Json,
}

/// How a finding names stdin, as `scan -` does.
const STDIN_LABEL: &str = "<stdin>";

use crate::core::envjson::document_from_json;

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum FailOn {
    /// Only errors fail the run
    Error,
    /// Warnings fail it too
    Warning,
}

fn parse_fail_on(value: &str) -> Result<FailOn> {
    crate::core::args::one_of(
        "level",
        value,
        &[("warning", FailOn::Warning), ("error", FailOn::Error)],
        &["warning", "error"],
    )
}

/// Issue types an earlier release emitted and this one no longer does.
const RETIRED_ISSUE_TYPES: &[&str] = &["expansion_order"];

/// The issue types in `list`, each one checked (I-038).
fn issue_types(list: &[String]) -> Result<Vec<&'static str>> {
    let mut accepted: Vec<(&str, &'static str)> = IssueType::ALL
        .iter()
        .map(|t| (t.as_str(), t.as_str()))
        .collect();
    let shown: Vec<&str> = accepted.iter().map(|(n, _)| *n).collect();
    // Retired, accepted and inert: 0.12.0's top-to-bottom warning (D10, B2 P0.7)
    // went when evnx itself switched to that order in 0.13.0. A `.evnx.toml`
    // that still ignores it must not turn every `validate` into an error.
    accepted.extend(RETIRED_ISSUE_TYPES.iter().map(|t| (*t, *t)));
    list.iter()
        .map(|t| crate::core::args::one_of("issue type", t, &accepted, &shown))
        .collect()
}

// ─────────────────────────────────────────────────────────────
// Facts about the file's surroundings
// ─────────────────────────────────────────────────────────────

/// The folder an env file path is in, as a path that can be joined to.
fn folder_of(env_path: &str) -> &Path {
    match Path::new(env_path).parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    }
}

/// Does `localhost` in this file mean a container's own loopback?
///
/// The env file's folder and each folder above it up to the repository root,
/// then the current directory (where it looked before), then `DOCKER_HOST`
/// (I-046). The file list is [`crate::core::project::DOCKER_FILES`], shared
/// with `doctor` (DEC-VA3).
fn has_docker_context(env_path: &str) -> bool {
    crate::core::project::docker_dir(folder_of(env_path)).is_some()
        || !crate::core::project::docker_files_in(Path::new(".")).is_empty()
        || std::env::var_os("DOCKER_HOST").is_some()
}

/// How git treats the env file, or `None` outside a repository (D-27).
///
/// ⚠️ Only inside a work tree. `gitignore::exposure` falls back to reading
/// `.gitignore` when git cannot answer, and without a repository there is no
/// `.gitignore` to read — every file would be "not ignored", in a folder where
/// nothing can commit it.
fn git_exposure(env_path: &str) -> Option<crate::core::gitignore::Exposure> {
    let dir = folder_of(env_path);
    let name = Path::new(env_path).file_name()?.to_str()?;
    crate::core::gitignore::in_work_tree(dir).then(|| crate::core::gitignore::exposure(dir, name))
}

/// The environments that exist beside the env file: its `.env.<name>`
/// siblings and the suggested names (I-042).
fn known_environments(env_path: &str) -> Vec<String> {
    let mut known: Vec<String> = crate::core::env_name::SUGGESTED
        .iter()
        .map(|s| s.to_string())
        .collect();
    for name in crate::core::env_name::available(folder_of(env_path)) {
        if !known.contains(&name) {
            known.push(name);
        }
    }
    known
}

// ─────────────────────────────────────────────────────────────
// The checks, with no IO
// ─────────────────────────────────────────────────────────────

/// Facts about where the env file lives, looked up once before any check:
/// `--fix` changes none of them.
pub struct Surroundings {
    /// `localhost` means a container's own loopback here.
    pub docker: bool,
    pub exposure: Option<crate::core::gitignore::Exposure>,
    pub known_environments: Vec<String>,
    /// The project's other `.env` readers (RM-04).
    pub readers: Vec<crate::core::dialect::Reader>,
    /// The folder's other environment files, for `partial_presence` (N14-12).
    /// Empty when the input is not an environment file beside others.
    pub environments: Vec<crate::core::presence::EnvNames>,
}

impl Surroundings {
    pub fn of(env_path: &str) -> Self {
        Surroundings {
            docker: has_docker_context(env_path),
            exposure: git_exposure(env_path),
            known_environments: known_environments(env_path),
            readers: crate::core::dialect::detect(folder_of(env_path)),
            environments: Path::new(env_path)
                .file_name()
                .and_then(|f| f.to_str())
                .filter(|f| crate::core::presence::is_environment_file(f))
                .map(|_| {
                    crate::core::presence::read_dir(folder_of(env_path), Some(Path::new(env_path)))
                })
                .unwrap_or_default(),
        }
    }
}

/// Everything [`validate`] reads (B2 P3).
pub struct Input {
    /// The env file, parsed; its variables are what the checks judge.
    pub doc: crate::core::parser::Document,
    /// The template's (`.env.example`'s) variables.
    pub template: Vars,
    /// Where the env file came from: each finding's location starts with it.
    pub origin: String,
    pub spec: crate::core::spec::Spec,
    pub surroundings: Surroundings,
}

/// What [`validate`] found, and what `--fix` would write.
pub struct Outcome {
    pub result: ValidationResult,
    /// The env file's variables after `--fix`, and the keys it changed. `None`
    /// when there is nothing to write, including every dry run.
    pub write: Option<(Vars, std::collections::BTreeSet<String>)>,
}

/// Every check, and `--fix`'s repairs worked out in memory, with no IO: the
/// caller reads the input, writes [`Outcome::write`], and renders the result.
pub fn validate(input: &Input, config: &ValidationConfig) -> Outcome {
    let env_path = input.origin.as_str();
    let env_label = crate::core::env_name::name_of(env_path);
    let spec = &input.spec;
    let s = &input.surroundings;

    // Resolved once, so the report and the repair cannot disagree about it.
    let weak_secret_policy = if config.rotate_weak_secrets {
        policy::WeakSecretPolicy::Rotate
    } else {
        policy::WeakSecretPolicy::PlaceholdersOnly
    };

    let known: Vec<&str> = s.known_environments.iter().map(String::as_str).collect();

    // ⚠️ A closure, so the checks can be run **again** after `--fix`.
    //
    // The summary used to count this first pass and never recount, so
    // `validate --fix` repaired every issue and then exited 1 — reporting the
    // problems it had just removed. `evnx validate --fix && deploy` therefore
    // never reached `deploy`, and the next plain `validate` exited 0.
    //
    // Recounting by re-running the same checks, rather than by subtracting the
    // fixes that were applied, is what keeps the two from drifting: a fix that
    // does not actually resolve its issue stays visible.
    let collect_issues = |vars: &Vars| -> Vec<Issue> {
        let mut issues = Vec::new();

        // ⚠️ The spec replaces the template as the source of requiredness when the
        // project declares one. Running both would report the same variable twice,
        // and would keep the behaviour the spec exists to fix: `.env.example` has no
        // way to say "optional", so every line in it counts as required.
        if spec.is_empty() {
            issues.extend(check_missing_variables(
                vars,
                &input.template,
                env_path,
                &config.ignore_issues,
            ));
            issues.extend(check_extra_variables(
                vars,
                &input.template,
                env_path,
                config.strict,
                &config.ignore_issues,
            ));
        } else {
            issues.extend(checks::check_spec_required(
                vars,
                spec,
                env_label,
                env_path,
                &config.ignore_issues,
            ));
            issues.extend(checks::check_spec_format(
                vars,
                spec,
                env_label,
                env_path,
                &config.ignore_issues,
            ));
            issues.extend(checks::check_spec_keys(spec, &config.ignore_issues));
            issues.extend(checks::check_environments(
                spec,
                env_label,
                &known,
                env_path,
                &config.ignore_issues,
            ));
            // With a contract, "declared" means declared in `[vars]` for this
            // environment — what `--help` has always said (I-039, I-043).
            issues.extend(checks::check_spec_extras(
                vars,
                spec,
                env_label,
                env_path,
                config.strict,
                &config.ignore_issues,
            ));
        }

        // Reads the document, not the parsed map: `insert` has already
        // discarded the evidence by the time `vars` exists.
        issues.extend(check_duplicate_keys(
            &input.doc,
            env_path,
            &config.ignore_issues,
        ));

        issues.extend(checks::check_shell_names(
            &input.doc,
            env_path,
            &config.ignore_issues,
        ));

        issues.extend(checks::check_forward_references(
            &input.doc,
            env_path,
            &config.ignore_issues,
        ));

        issues.extend(checks::check_partial_presence(
            &input.doc,
            vars,
            &s.environments,
            &input.template,
            spec,
            env_path,
            &config.ignore_issues,
        ));

        issues.extend(checks::check_nul_bytes(
            &input.doc,
            env_path,
            &config.ignore_issues,
        ));

        issues.extend(checks::check_lone_carriage_returns(
            &input.doc,
            env_path,
            &config.ignore_issues,
        ));

        issues.extend(checks::check_reader_mismatch(
            &input.doc,
            env_path,
            &s.readers,
            &config.ignore_issues,
        ));

        issues.extend(check_placeholders(
            vars,
            spec,
            env_label,
            env_path,
            &config.ignore_issues,
        ));

        issues.extend(check_boolean_trap(vars, env_path, &config.ignore_issues));

        issues.extend(check_weak_secret(
            vars,
            spec,
            env_path,
            &config.ignore_issues,
            weak_secret_policy,
        ));

        issues.extend(checks::check_public_secrets(
            vars,
            spec,
            env_path,
            &config.ignore_issues,
        ));

        issues.extend(check_localhost_docker(
            vars,
            env_path,
            s.docker,
            &config.ignore_issues,
        ));

        issues.extend(check_formats(
            vars,
            env_path,
            config.validate_formats,
            spec,
            &config.ignore_issues,
        ));

        issues.extend(checks::check_exposure(
            s.exposure,
            env_path,
            &config.ignore_issues,
        ));
        checks::one_finding_per_cause(issues)
    };

    let env_file_vars = input.doc.vars();
    let mut issues = collect_issues(&env_file_vars);

    // ─────────────────────────────────────────
    // Apply Fixes if Requested (Improvement #1)
    // ─────────────────────────────────────────
    let mut fixes_applied = Vec::new();
    let mut env_vars = env_file_vars.clone();
    let mut write = None;

    if config.fix && !issues.is_empty() {
        let mut fixes_to_apply = Vec::new();

        // Missing variables: a new secret where evnx may generate one
        // (DEC-VA6), the template's value where it may copy it (I-037, D-25),
        // a placeholder where it may do neither.
        for issue in &issues {
            if issue.issue_type == IssueType::MissingVariable && issue.auto_fixable {
                let action = match crate::core::generate::plan(&issue.variable, spec) {
                    Ok(how) => FixAction::AddSecret(how),
                    Err(_) => FixAction::AddMissing(policy::fill_for_missing(
                        &issue.variable,
                        input.template.get(&issue.variable).map(Secret::expose),
                    )),
                };
                fixes_to_apply.push((issue.variable.clone(), Secret::default(), action));
            }
        }

        // Placeholders
        for issue in &issues {
            if issue.issue_type == IssueType::PlaceholderValue && issue.auto_fixable {
                if let Some(val) = env_vars.get(&issue.variable) {
                    let action = suggest_fix(
                        &issue.variable,
                        val.expose(),
                        &IssueType::PlaceholderValue,
                        weak_secret_policy,
                        spec,
                    );
                    if !matches!(action, FixAction::Skip) {
                        fixes_to_apply.push((issue.variable.clone(), val.clone(), action));
                    }
                }
            }
        }

        // Boolean traps
        for issue in &issues {
            if issue.issue_type == IssueType::BooleanTrap && issue.auto_fixable {
                if let Some(val) = env_vars.get(&issue.variable) {
                    let action = suggest_fix(
                        &issue.variable,
                        val.expose(),
                        &IssueType::BooleanTrap,
                        weak_secret_policy,
                        spec,
                    );
                    if !matches!(action, FixAction::Skip) {
                        fixes_to_apply.push((issue.variable.clone(), val.clone(), action));
                    }
                }
            }
        }

        // Weak secrets
        //
        // ⚠️ This was `.find(...)` followed by `env_vars.get("SECRET_KEY")` —
        // the same hardcoded name N2 found in the *check*. So it repaired at
        // most one variable per run, and always looked up SECRET_KEY no matter
        // which variable the issue was actually about.
        for issue in &issues {
            if issue.issue_type == IssueType::WeakSecret && issue.auto_fixable {
                if let Some(val) = env_vars.get(&issue.variable) {
                    let action = suggest_fix(
                        &issue.variable,
                        val.expose(),
                        &IssueType::WeakSecret,
                        weak_secret_policy,
                        spec,
                    );
                    if !matches!(action, FixAction::Skip) {
                        fixes_to_apply.push((issue.variable.clone(), val.clone(), action));
                    }
                }
            }
        }

        // ⚠️ One repair per variable.
        //
        // `SECRET_KEY=CHANGE_ME` trips both the placeholder check and the
        // weak-secret check, and each queued its own fix. Both called
        // `generate_secure_secret()`, so **two different 256-bit secrets were
        // generated, both printed in the report, and only the second reached the
        // file**. A user who copied the first into a dashboard or a password
        // manager held a credential that appeared nowhere in their `.env`, and
        // would debug an authentication failure with no visible cause.
        //
        // It also reported "2 fixed" for one repaired variable, and burned two
        // CSPRNG draws for one value.
        //
        // First wins: the checks run in a fixed order, so this is deterministic.
        let mut already_fixed: Vec<String> = Vec::new();
        let fixes_to_apply: Vec<_> = fixes_to_apply
            .into_iter()
            .filter(|(key, _, _)| {
                if already_fixed.contains(key) {
                    false
                } else {
                    already_fixed.push(key.clone());
                    true
                }
            })
            .collect();

        // Apply all collected fixes
        for (key, old_val, action) in fixes_to_apply {
            if let Some(mut fix) = apply_fix(&key, old_val.expose(), &action, &mut env_vars) {
                // ⚠️ A dry run never shows a generated secret: the real run
                // makes a different one, and a value printed here would be
                // copied somewhere and match nothing.
                if config.dry_run
                    && matches!(
                        action,
                        FixAction::GenerateSecret(_) | FixAction::AddSecret(_)
                    )
                {
                    fix.new_shown = "(a new random secret)".to_string();
                    fix.placeholder = policy::is_placeholder(&fix.variable, &fix.new_shown);
                }
                fixes_applied.push(fix);
            }
        }

        // Written by the caller; everything here is decided without IO.
        if !fixes_applied.is_empty() && !config.dry_run {
            // ⚠️ Only the keys actually repaired. Passing the whole map is what
            // made `write_fixed_file` rewrite — and damage — every line in the
            // file; see the note on that function.
            let changed: std::collections::BTreeSet<String> =
                fixes_applied.iter().map(|f| f.variable.clone()).collect();
            // ⚠️ Recount against the file as it now stands, not as it arrived.
            // Everything below — the summary, the rendered output and the exit
            // code — reads `issues`, so without this `--fix` reports the very
            // problems it just repaired and exits 1.
            issues = collect_issues(&env_vars);
            write = Some((env_vars.clone(), changed));
        }
    }

    // ⚠️ I-037: a variable `--fix` could only add with a placeholder is not
    // fixed. It is listed apart, and is not counted as a repair.
    let (needs_input, fixed): (Vec<_>, Vec<_>) =
        fixes_applied.into_iter().partition(|f| f.placeholder);

    // ─────────────────────────────────────────
    // Build Result
    // ─────────────────────────────────────────
    let errors = issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .count();
    let warnings = issues
        .iter()
        .filter(|i| i.severity == Severity::Warning)
        .count();
    // No check reports a style finding; the count stays for the JSON's shape.
    let style = 0;

    // Counted on the file as it is now: before the fix for a dry run (nothing
    // was written), after it otherwise.
    let counted = if config.dry_run {
        &env_file_vars
    } else {
        &env_vars
    };
    let result = ValidationResult {
        status: if errors > 0 {
            "failed".to_string()
        } else {
            "passed".to_string()
        },
        dry_run: config.dry_run,
        // With a contract, "required" means what the contract says — not how
        // many lines the template happens to have.
        required_present: required_present(spec, counted, env_label, &input.template),
        required_total: required_total(spec, env_label, &input.template),
        issues,
        summary: Summary {
            errors,
            warnings,
            style,
            fixed_count: fixed.len(),
            needs_input: needs_input.len(),
        },
        fixed,
        needs_input,
    };

    Outcome { result, write }
}

// ─────────────────────────────────────────────────────────────
// Main Entry Point
// ─────────────────────────────────────────────────────────────

const EXAMPLE_HINT: &str = "validate compares .env against it, so it needs one. Create it with \
     `evnx sync` (from your .env) or `evnx init`, or point at another file \
     with --example.";

/// Run the validate command.
///
/// This function is called from `main.rs` after CLI args are parsed.
pub fn run(opts: Options) -> Result<Verdict> {
    let format = opts.format;

    // ⚠️ I-038: a typo in `--ignore placeholder_vlaue` used to suppress
    // nothing and say nothing. Both lists are checked, whichever is used.
    let mut ignore_issues: HashSet<String> = HashSet::new();
    for t in issue_types(&opts.ignore)? {
        ignore_issues.insert(t.to_string());
    }
    let configured = issue_types(&opts.ignore_configured)
        .with_context(|| format!("{} [validate] ignore", crate::core::config::PROJECT_FILE))?;
    for t in configured {
        ignore_issues.insert(t.to_string());
    }

    let input_format = opts.input_format;
    let stdin = opts.env == "-";
    if opts.fix && (stdin || input_format == InputFormat::Json) {
        anyhow::bail!(
            "--fix rewrites a .env file, and this input is not one. \
             Save it as a .env file and run --fix on that."
        );
    }

    let configured_fail_on = opts
        .fail_on_configured
        .as_deref()
        .map(parse_fail_on)
        .transpose()
        .with_context(|| format!("{} [validate] fail_on", crate::core::config::PROJECT_FILE))?;
    let fail_on = opts.fail_on.or(configured_fail_on).unwrap_or(FailOn::Error);

    // `--env` already carries the resolved path: `--env-name production` is
    // turned into `.env.production` before the command is called.
    let env_path = opts.env.clone();
    let example = opts.example.clone();

    // Build configuration
    let config = ValidationConfig {
        strict: opts.strict,
        fix: opts.fix,
        rotate_weak_secrets: opts.rotate_weak_secrets,
        validate_formats: opts.validate_formats,
        dry_run: opts.dry_run,
        ignore_issues,
    };

    // Parse files with progress indicator
    let parser = Parser::new(ParserConfig {
        strict: opts.strict,
        ..ParserConfig::default()
    });

    // FLD-6: with no `.env` but a `.env.<name>` here, that is what to say,
    // before the template — which is usually missing in that layout too.
    let plain_env = crate::core::env_name::name_of(&env_path).is_none();
    if !stdin && plain_env && !Path::new(&env_path).exists() {
        let dir = folder_of(&env_path);
        if crate::core::resolve::other_env_files(dir, None).is_some() {
            anyhow::bail!(
                "{}",
                crate::core::resolve::not_found(dir, &env_path, "validate")
            );
        }
    }

    // ⚠️ Inputs that are not there are an argument problem, said before the
    // banner (WP-10): a banner followed by "does not exist" reads as a run that
    // started and failed.
    if !stdin && !Path::new(&example).exists() {
        parser
            .parse_file_or_hint(&example, EXAMPLE_HINT)
            .map_err(|e| every_problem(e, &parser, &example))?;
    }
    if !stdin && input_format == InputFormat::Dotenv && !Path::new(&env_path).exists() {
        parser
            .parse_file_or_hint(&env_path, &Parser::missing_env_hint(&env_path))
            .map_err(|e| every_problem(e, &parser, &env_path))?;
    }

    // ─────────────────────────────────────────
    // UI: Header (only for pretty output)
    // ─────────────────────────────────────────
    if format == Format::Pretty {
        ui::print_header("evnx validate", Some("Check environment configuration"));
        if opts.verbose {
            ui::info("Running in verbose mode");
        }
    } else if opts.verbose {
        // Verbose for machine formats goes to stderr
        eprintln!(
            "[verbose] validate: env={}, example={}",
            opts.env, opts.example
        );
    }

    let pb = ui::spinner("Parsing configuration files...");

    let example_file = parser
        .parse_file_or_hint(&example, EXAMPLE_HINT)
        .map_err(|e| every_problem(e, &parser, &example))?;
    let origin = if stdin {
        STDIN_LABEL.to_string()
    } else {
        env_path.clone()
    };
    let doc = match input_format {
        InputFormat::Json => {
            let text = if stdin {
                crate::utils::term::read_piped("evnx validate --env -")?
            } else {
                crate::core::parser::read_env_text(Path::new(&env_path)).map_err(|e| match e {
                    e @ crate::core::parser::ParseError::Utf16 { .. } => {
                        crate::core::verdict::usage(e.to_string())
                    }
                    e => anyhow::Error::from(e).context(format!("could not read {env_path}")),
                })?
            };
            document_from_json(&text)
                .with_context(|| format!("Failed to read {origin} as --input-format json"))?
        }
        InputFormat::Dotenv if stdin => {
            let doc =
                parser.parse_document(&crate::utils::term::read_piped("evnx validate --env -")?);
            if !doc.is_clean() {
                return Err(listed_problems(doc.problems, &origin));
            }
            doc
        }
        InputFormat::Dotenv => {
            parser
                .parse_file_or_hint(&env_path, &Parser::missing_env_hint(&env_path))
                .map_err(|e| every_problem(e, &parser, &env_path))?;
            parser.parse_document(&std::fs::read_to_string(&env_path).unwrap_or_default())
        }
    };

    ui::finish_line(&pb, "Files parsed ✓");

    if opts.verbose {
        ui::info(format!(
            "Loaded {} variables from {} and {} from {}",
            example_file.vars.len(),
            example,
            doc.vars().len(),
            origin
        ));
    }

    let mut surroundings = Surroundings::of(&env_path);
    if stdin {
        // No file, so nothing git could commit.
        surroundings.exposure = None;
    }
    if stdin || input_format == InputFormat::Json {
        // Not a file among the others: nothing to compare it with.
        surroundings.environments.clear();
    } else if !ui::is_quiet() {
        // Backups are not environments (`env_name::available` leaves them
        // out); said once, because a plaintext copy is a second copy of the
        // secrets.
        // Not when git ignores every one: `evnx validate --fix` keeps a
        // `.env.bak` and has git ignore it, and that is already the advice.
        let backups = crate::core::backups::backups_of(Path::new(&env_path));
        let paths: Vec<std::path::PathBuf> = backups
            .iter()
            .map(|b| folder_of(&env_path).join(b))
            .collect();
        let exposed = crate::core::gitignore::exposures(&paths).iter().any(|v| {
            v.as_ref().map(|v| v.exposure) != Some(crate::core::gitignore::Exposure::Protected)
        });
        if exposed {
            let file = Path::new(&env_path)
                .file_name()
                .map_or(env_path.clone(), |f| f.to_string_lossy().into_owned());
            let (are, them) = if backups.len() == 1 {
                ("is a plaintext backup", "it")
            } else {
                ("are plaintext backups", "them")
            };
            ui::warning(format!(
                "{} {are} of {file}, left out of the comparison between env files: \
                 delete {them} or keep {them} git-ignored",
                backups.join(", ")
            ));
        }
    }
    let input = Input {
        doc,
        template: example_file.vars,
        origin: origin.clone(),
        spec: opts.spec,
        surroundings,
    };

    // A read-only file is the user's choice: `--fix` refuses it before any
    // fix is worked out, as `set` and `remove` do.
    if config.fix && !stdin && input_format != InputFormat::Json {
        crate::core::safe_write::refuse_read_only(&env_path, &env_path)?;
    }
    let pb = config.fix.then(|| ui::spinner("Applying auto-fixes..."));
    let Outcome { mut result, write } = validate(&input, &config);
    if stdin || input_format == InputFormat::Json {
        // `--fix` is refused for this input, so nothing here is "fixable with
        // --fix", in the text or in `auto_fixable`.
        for issue in &mut result.issues {
            issue.auto_fixable = false;
        }
    }
    if let Some(pb) = pb {
        let n = result.fixed.len() + result.needs_input.len();
        ui::finish_line(&pb, format!("Applied {n} fix(es) ✓"));
    }

    if let Some((env_vars, changed)) = write {
        let original = std::fs::read_to_string(&env_path).unwrap_or_default();
        let (backup, written) = write_fixed_file(&env_path, &env_vars, &original, &changed)?;
        if format == Format::Pretty {
            ui::success(format!(
                "Saved fixes to {env_path} — original kept at {}",
                backup.describe()
            ));
            ui::say(format!("  undo: {}", backup.undo()));
            crate::core::safe_write::report(&written);
            let targets = crate::core::config::load(Path::new("."))?.config.targets;
            let names = result.fixed.iter().map(|f| f.variable.as_str());
            let file = Some(env_path.as_str()).filter(|p| *p != ".env");
            for hint in targets.push_hints(names, ".", file, None) {
                ui::say(format!("  {hint}"));
            }
        }
    }

    // ─────────────────────────────────────────
    // Output (Improvement #6: UI integration)
    // ─────────────────────────────────────────
    crate::core::output::Out::new(crate::core::output::Mode::of(match format {
        Format::Json => "Json",
        Format::Github => "Github",
        Format::Pretty => "Pretty",
    }))
    .emit(&ValidateReport {
        result: &result,
        env_path: &env_path,
        origin: &origin,
    })?;

    // ─────────────────────────────────────────
    // Exit Code Handling
    // ─────────────────────────────────────────
    let fails =
        result.summary.errors > 0 || (fail_on == FailOn::Warning && result.summary.warnings > 0);

    if result.summary.errors == 0 && result.summary.warnings == 0 {
        if format == Format::Pretty {
            ui::success("All checks passed");
        }
    } else if !opts.exit_zero && fails {
        eprintln!("Validation failed: {}", failure_counts(&result, fail_on));
    }

    // ✅ Always print — eprintln never pollutes stdout, always before the verdict
    ui::print_docs_hint(&docs::VALIDATE);

    Ok(if !opts.exit_zero && fails {
        Verdict::Findings
    } else {
        Verdict::Clean
    })
}

// ─────────────────────────────────────────────────────────────
// Helper Functions
// ─────────────────────────────────────────────────────────────

/// Placeholder findings for variables listed under "Needs your input": the
/// pretty report shows them once, there, rather than again as fresh errors
/// (I-037). They stay in `issues` for the machine formats.
fn hidden_by_needs_input(result: &ValidationResult) -> HashSet<&str> {
    if result.dry_run {
        return HashSet::new();
    }
    result
        .needs_input
        .iter()
        .map(|f| f.variable.as_str())
        .filter(|v| {
            result
                .issues
                .iter()
                .any(|i| i.variable == *v && i.issue_type == IssueType::PlaceholderValue)
        })
        .collect()
}

/// `1 needs your input`, `2 need your input`.
fn need_input(n: usize) -> String {
    format!("{n} {} your input", if n == 1 { "needs" } else { "need" })
}

/// `2 errors`, `1 error, 2 need your input`, `1 warning` — what failed the run.
fn failure_counts(result: &ValidationResult, fail_on: FailOn) -> String {
    let hidden = hidden_by_needs_input(result).len();
    let mut parts = Vec::new();
    let shown_errors = result.summary.errors - hidden;
    if shown_errors > 0 {
        parts.push(pluralize(shown_errors, "error", "errors"));
    }
    if hidden > 0 {
        parts.push(need_input(hidden));
    }
    if fail_on == FailOn::Warning && result.summary.warnings > 0 {
        parts.push(pluralize(result.summary.warnings, "warning", "warnings"));
    }
    parts.join(", ")
}

// ─────────────────────────────────────────────────────────────
// Output Functions (UI Integration)
// ─────────────────────────────────────────────────────────────

/// One applied fix: `• NAME: "old" → new`, or for a value evnx generated
/// `• NAME: generated (64 chars), written to .env`. A generated value is never
/// printed; the file holds it.
fn print_fix(fix: &FixApplied, env_path: &str, dry_run: bool) {
    // Three states, not two: shown, withheld, and never existed.
    // Collapsing the middle one into "(new)" would say a credential was
    // added when it was in fact replaced.
    let old = match (&fix.old_value, fix.old_value_withheld) {
        (Some(v), _) => format!("\"{v}\""),
        (None, true) => "(previous value withheld — see the .env.bak)".to_string(),
        (None, false) => "(new)".to_string(),
    };
    if fix.generated {
        let line = if dry_run {
            format!("would generate ({} chars)", fix.new_length)
        } else {
            format!(
                "generated ({} chars), written to {env_path}",
                fix.new_length
            )
        };
        let was = match (&fix.old_value, fix.old_value_withheld) {
            (Some(v), _) => format!(" (was \"{v}\")"),
            (None, true) => " (previous value in the .env.bak)".to_string(),
            (None, false) => String::new(),
        };
        println!(
            "  • {}: {}{}",
            fix.variable.bold(),
            line.green(),
            was.dimmed()
        );
        return;
    }
    let new = if fix.new_shown.is_empty() {
        "(empty)".to_string()
    } else {
        fix.new_shown.clone()
    };
    println!(
        "  • {}: {} → {}",
        fix.variable.bold(),
        old.dimmed(),
        new.green()
    );
}

fn output_pretty(result: &ValidationResult, env_path: &str) -> Result<()> {
    // ⚠️ No "Preview:" heading. It was printed unconditionally, so a clean run
    // showed a section title with nothing beneath it — and once its emoji was
    // removed it rendered as a lone indented space.
    if result.fixed.is_empty() && result.needs_input.is_empty() && result.issues.is_empty() {
        // E6 (F09-b, 0.17.0): "All required variables present" was true of a
        // project that declares none, and told a new user nothing.
        if result.required_total == 0 {
            ui::success("No required variables declared yet: nothing to check");
        } else {
            ui::success("All required variables present");
        }
        return Ok(());
    }

    let hidden = hidden_by_needs_input(result);

    // A real run shows its fixes first: they already happened. A dry run
    // shows the file's findings first, then what `--fix` would do about them.
    if !result.dry_run {
        print_fixes(result, env_path, true);
    }

    // Show issues
    for issue in result.issues.iter().filter(|i| {
        !(hidden.contains(i.variable.as_str()) && i.issue_type == IssueType::PlaceholderValue)
    }) {
        let mark = match issue.severity {
            Severity::Error => glyph::FAIL.red(),
            Severity::Warning => glyph::WARN.yellow(),
        };

        // The location leads the detail line rather than trailing it behind a
        // 📍, so every issue's file:line sits in one column.
        println!("  {}  {}", mark, issue.message);
        println!("     {}", issue.location.dimmed());

        if let Some(suggestion) = &issue.suggestion {
            println!("     {}  {}", glyph::ARROW.dimmed(), suggestion.dimmed());
        }
        if issue.auto_fixable {
            println!(
                "     {}  {}",
                glyph::INFO.dimmed(),
                "fixable with --fix".dimmed()
            );
        }
        println!();
    }

    if result.dry_run {
        // Each finding above ends with its own blank line.
        print_fixes(result, env_path, result.issues.is_empty());
        println!(
            "  {}",
            format!(
                "Dry run — nothing was written: {env_path} is unchanged and no backup was made"
            )
            .dimmed()
        );
        println!();
    }

    // One line, only the non-zero counts — a three-line box around three numbers
    // of which two are usually zero is scaffolding, not information.
    let shown_errors = result.summary.errors - hidden.len();
    let mut parts = Vec::new();
    if shown_errors > 0 {
        parts.push(pluralize(shown_errors, "error", "errors").red().to_string());
    }
    if result.summary.warnings > 0 {
        parts.push(
            pluralize(result.summary.warnings, "warning", "warnings")
                .yellow()
                .to_string(),
        );
    }
    if !result.dry_run {
        if result.summary.fixed_count > 0 {
            parts.push(
                pluralize(result.summary.fixed_count, "fixed", "fixed")
                    .green()
                    .to_string(),
            );
        }
        if result.summary.needs_input > 0 {
            parts.push(need_input(result.summary.needs_input).yellow().to_string());
        }
    }
    if !parts.is_empty() {
        println!("  {}", parts.join("  ·  "));
    }

    // Next steps if there are errors. `--fix` is named only when a finding
    // above is one it fixes (RM-09): offering it for a format mismatch alone
    // sent people to a run that changed nothing.
    if shown_errors > 0 {
        let fixable = result.issues.iter().any(|i| {
            i.auto_fixable
                && !(hidden.contains(i.variable.as_str())
                    && i.issue_type == IssueType::PlaceholderValue)
        });
        // The quick-start run found five placeholders and never named the
        // command that asks for each one.
        let placeholders = result
            .issues
            .iter()
            .any(|i| i.issue_type == IssueType::PlaceholderValue);
        let fill = format!(
            "Fill in the placeholder values: {}",
            crate::commands::fill::command_for(None, env_path)
        );
        let mut steps = vec!["Review and fix the errors above"];
        if placeholders {
            steps.push(&fill);
        }
        if fixable {
            steps.push("Run with --fix to auto-correct common issues");
        }
        steps.push("Use --ignore issue_type to suppress specific warnings");
        ui::print_next_steps(&steps);
    } else if !hidden.is_empty() {
        let fill = format!(
            "Fill in the values listed under \"Needs your input\" — evnx cannot invent \
             them: {}",
            crate::commands::fill::command_for(None, env_path)
        );
        ui::print_next_steps(&[&fill, "Run evnx validate again"]);
    }

    Ok(())
}

/// "Fixed (n)" and "Needs your input (n)", or their dry-run forms.
/// `lead` puts a blank line before the first heading.
fn print_fixes(result: &ValidationResult, env_path: &str, lead: bool) {
    let (fixed, needs) = if result.dry_run {
        ("Would fix", "Would need your input")
    } else {
        ("Fixed", "Needs your input")
    };
    let mut lead = lead;
    let mut heading = |title: String| {
        if lead {
            println!();
        }
        lead = true;
        println!("{}:", title.bold());
    };
    if !result.fixed.is_empty() {
        heading(format!("{fixed} ({})", result.fixed.len()));
        for fix in &result.fixed {
            print_fix(fix, env_path, result.dry_run);
        }
    }
    if !result.needs_input.is_empty() {
        heading(format!("{needs} ({})", result.needs_input.len()));
        for fix in &result.needs_input {
            print_fix(fix, env_path, result.dry_run);
            // The placeholder finding is not printed again, but its advice
            // ("Get from Stripe Dashboard") is still worth having.
            if let Some(advice) = result
                .issues
                .iter()
                .find(|i| i.variable == fix.variable && i.issue_type == IssueType::PlaceholderValue)
                .and_then(|i| i.suggestion.as_deref())
            {
                println!("    {}  {}", glyph::ARROW.dimmed(), advice.dimmed());
            }
        }
        // ⚠️ Adding a missing key is half a repair: the key exists, the value
        // does not. Said once, under the list, rather than reported again as
        // "✗ B looks like a placeholder" (I-037).
        println!(
            "    {}",
            "evnx cannot invent these values: fill them in, then run validate again".dimmed()
        );
    }
    if !result.fixed.is_empty() || !result.needs_input.is_empty() {
        println!();
    }
}

/// A file that does not parse, with **every** problem in it, in line order.
///
/// The parser's error names only the first, so a file with three problems
/// was three runs to diagnose. One problem keeps the error as it was; more
/// are listed one per line under it. A file that is missing or unreadable
/// keeps its own error.
fn every_problem(err: anyhow::Error, parser: &Parser, path: &str) -> anyhow::Error {
    let Ok(content) = std::fs::read_to_string(path) else {
        return err;
    };
    let problems = parser.parse_document(&content).problems;
    if problems.len() < 2 {
        return err;
    }
    listed_problems(problems, path)
}

/// [`every_problem`]'s message, for problems already found: one keeps the
/// parser's error, more are listed one per line in line order.
fn listed_problems(mut problems: Vec<crate::core::parser::Problem>, path: &str) -> anyhow::Error {
    problems.sort_by_key(|p| p.span.line);
    if problems.len() == 1 {
        return anyhow::Error::from(problems.remove(0).error)
            .context(format!("Failed to parse {path}"));
    }
    let lines: Vec<String> = problems
        .iter()
        .map(|p| format!("  {}", p.describe()))
        .collect();
    anyhow::anyhow!(
        "Failed to parse {path}: {} problems\n{}",
        problems.len(),
        lines.join("\n")
    )
}

/// What `validate` prints at the end: the result, and the two names the text
/// and the annotations call the file by. Serialises as the result alone.
#[derive(Debug)]
struct ValidateReport<'a> {
    result: &'a ValidationResult,
    /// The path as the pretty output names it.
    env_path: &'a str,
    /// The path as annotations name it (`<stdin>` for stdin).
    origin: &'a str,
}

impl serde::Serialize for ValidateReport<'_> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        serde::Serialize::serialize(self.result, s)
    }
}

impl crate::core::output::Report for ValidateReport<'_> {
    fn text(&self, _out: &crate::core::output::Out) -> Result<()> {
        output_pretty(self.result, self.env_path)
    }

    fn github(&self) -> Option<Result<()>> {
        Some(output_github_actions(self.result, self.origin))
    }
}

/// Which line of `.env` assigns `key`, if any.
///
/// A *missing* variable has no line by definition, so those stay on line 1.
/// Everything else — a placeholder, a weak secret, a boolean trap — is about a
/// line that exists, and pointing at it is the whole value of an annotation.
///
/// The first assignment, read from the document: a line inside a multiline
/// value is not an assignment, however much it looks like one.
fn line_of(doc: &crate::core::parser::Document, key: &str) -> usize {
    doc.entries
        .iter()
        .find(|e| e.key == key)
        .map_or(1, |e| e.span.line)
}

/// ⚠️ **One annotation per finding, not two.**
///
/// The message and the suggestion were printed as separate annotations, both
/// anchored to `line=1`. GitHub caps annotations at 10 per step and 50 per run,
/// so five missing variables exhausted the step's budget and the rest were
/// dropped silently — on the command whose job is to list what is missing.
///
/// `%0A` is how a newline travels inside a workflow command; GitHub renders it
/// as a line break in the annotation body.
fn output_github_actions(result: &ValidationResult, env_path: &str) -> Result<()> {
    // Read again, not reused: `--fix` may have rewritten the file since.
    let content = std::fs::read_to_string(env_path).unwrap_or_default();
    let doc = crate::core::Parser::default().parse_document(&content);
    // GitHub matches `file=` against repository paths: `.env`, never the
    // `./.env` that names it in text (RM-32).
    let env_path = env_path.strip_prefix("./").unwrap_or(env_path);

    for issue in &result.issues {
        let level = match issue.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let body = match &issue.suggestion {
            Some(s) => format!("{}%0ASuggestion: {}", issue.message, s),
            None => issue.message.clone(),
        };
        println!(
            "::{} file={},line={}::{}",
            level,
            env_path,
            line_of(&doc, &issue.variable),
            body
        );
    }
    // Only completed repairs are "Fixed": a placeholder `--fix` added keeps its
    // `::error` above until someone fills it in (I-037).
    let verb = if result.dry_run { "Would fix" } else { "Fixed" };
    for fix in &result.fixed {
        println!(
            "::notice file={},line={}::{verb}: {} → {}",
            env_path,
            line_of(&doc, &fix.variable),
            fix.variable,
            fix.action
        );
    }
    Ok(())
}

// ─────────────────────────────────────────────────────────────
// Public Re-exports
// ─────────────────────────────────────────────────────────────

pub use types::{
    FixApplied, Issue, IssueType, Severity, Summary, ValidationConfig, ValidationResult,
};

/// How many required variables the contract declares for this environment.
///
/// Falls back to the template's length, which is what `validate` counted before
/// there was a spec to ask.
fn required_total(
    spec: &crate::core::spec::Spec,
    env_name: Option<&str>,
    example_vars: &Vars,
) -> usize {
    if spec.is_empty() {
        return example_vars.len();
    }
    spec.values()
        .filter(|v| v.is_required() && v.applies_to(env_name))
        .count()
}

/// How many of those are actually present.
///
/// ⚠️ I-034: without a contract this was `env_vars.len().min(example_vars.len())`
/// — any variables at all, declared or not — so a file missing two of eight
/// with one extra reported 7 of 8, and a file of extras alone reported them as
/// present requirements. It counts the declared names that are there.
fn required_present(
    spec: &crate::core::spec::Spec,
    env_vars: &Vars,
    env_name: Option<&str>,
    example_vars: &Vars,
) -> usize {
    if spec.is_empty() {
        return example_vars
            .keys()
            .filter(|k| env_vars.contains_key(*k))
            .count();
    }
    spec.iter()
        .filter(|(_, v)| v.is_required() && v.applies_to(env_name))
        .filter(|(k, _)| env_vars.contains_key(*k))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `validate` needs no file, folder or repository: everything arrives in
    /// the `Input` (B2 P3). `--fix` decides the write; a dry run decides none.
    #[test]
    fn p3_validate_runs_on_an_input_alone() {
        let input = Input {
            doc: Parser::default().parse_document("DEBUG=True\n"),
            template: [("DEBUG", ""), ("PORT", "8080")]
                .into_iter()
                .map(|(k, v)| (k.to_string(), (*v).into()))
                .collect(),
            origin: "stdin".to_string(),
            spec: Default::default(),
            surroundings: Surroundings {
                docker: false,
                exposure: None,
                known_environments: Vec::new(),
                readers: Vec::new(),
                environments: Vec::new(),
            },
        };
        let config = ValidationConfig::default();
        let found = validate(&input, &config).result;
        let types: Vec<IssueType> = found.issues.iter().map(|i| i.issue_type).collect();
        assert_eq!(types, [IssueType::MissingVariable, IssueType::BooleanTrap]);
        assert!(found.issues[0].location.starts_with("stdin"));

        let fix = ValidationConfig {
            fix: true,
            ..ValidationConfig::default()
        };
        let (vars, changed) = validate(&input, &fix).write.unwrap();
        assert_eq!(vars["DEBUG"], "true");
        assert_eq!(vars["PORT"], "8080");
        assert_eq!(changed.len(), 2);
        let dry = ValidationConfig {
            dry_run: true,
            ..fix
        };
        assert!(validate(&input, &dry).write.is_none());
    }

    /// The report holds names, counts and masked text, never a value: a canary
    /// under secret-looking names, replaced by `--fix`, shows in neither the
    /// report's `Debug` nor its JSON (WP-17).
    #[test]
    fn the_report_holds_no_value() {
        let canary = crate::core::output::canary::value();
        let text = format!(
            "SECRET_KEY={canary}\nDB_PASSWORD=changeme\nAPI_TOKEN={canary}\n\
             DATABASE_URL=postgres://app:{canary}@db:5432/app\nDEBUG=True\n"
        );
        let input = Input {
            doc: Parser::default().parse_document(&text),
            template: [
                "SECRET_KEY",
                "DB_PASSWORD",
                "API_TOKEN",
                "DATABASE_URL",
                "DEBUG",
                "NEW_SECRET_KEY",
            ]
            .into_iter()
            .map(|k| (k.to_string(), "".into()))
            .collect(),
            origin: ".env".to_string(),
            spec: Default::default(),
            surroundings: Surroundings {
                docker: false,
                exposure: None,
                known_environments: Vec::new(),
                readers: Vec::new(),
                environments: Vec::new(),
            },
        };
        let config = ValidationConfig {
            fix: true,
            rotate_weak_secrets: true,
            ..ValidationConfig::default()
        };
        let result = validate(&input, &config).result;
        assert!(
            !result.fixed.is_empty() && !result.issues.is_empty(),
            "the canary run must have something to report"
        );
        let report = ValidateReport {
            result: &result,
            env_path: ".env",
            origin: ".env",
        };
        crate::core::output::canary::assert_report_clean(&canary, &report);
    }
}
