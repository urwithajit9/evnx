use anyhow::{Context, Result};
use colored::*;
use std::fs;
use std::path::{Path, PathBuf};

use crate::core::config::{Config, Template};
use crate::schema::models::{VarCollection, VarMetadata, VarSource};
use crate::utils::string::pluralize;
use crate::utils::ui;

/// Entries `init` adds to `.gitignore`, in this order — the negations must
/// follow the pattern they carve out of.
///
/// ⚠️ This used to be `.env`, `.env.local`, `.env.*.local` — the Next.js
/// convention, which assumes `.env.production` holds *non-secret defaults* and
/// so leaves it committable. For a secrets tool that assumption is backwards.
/// Verified before the change: a fresh `evnx init`, then `git check-ignore`:
///
/// ```text
/// .env             ignored
/// .env.local       ignored
/// .env.production  NOT IGNORED   ← and `evnx doctor` reported ✓
/// .env.staging     NOT IGNORED
/// .env.test        NOT IGNORED
/// ```
///
/// Ignoring `.env*` wholesale and exempting the template family is both safer
/// and more durable: it covers `.env.prod`, `.env.dev` and whatever else a
/// project invents, rather than only the names evnx happens to know.
use crate::core::gitignore::ENV_ENTRIES as GITIGNORE_ENTRIES;

/// The folder init writes to, and what governs it (R-init).
///
/// ⚠️ Every path used to be `path.join(".env.example")`, whatever the project
/// named its template (I-295), and nothing read the target's `.evnx.toml`
/// (I-298). The template is now [`Template::of`] the target and its config,
/// the rule doctor follows, and the config is the one `main` loaded for the
/// target ([`target_config`]).
pub struct Target {
    pub root: PathBuf,
    pub config: Config,
    pub template: Template,
    pub verbose: bool,
    /// `--env-name`, as given (RM-17).
    pub env_name: Option<String>,
    /// The env file init writes: `.env`, or `.env.<name>` from `--env-name`
    /// or `[defaults] env_name`.
    pub env_file: String,
    /// `--here`: this folder's own `.evnx.toml`, whatever is above (WP-5).
    pub here: bool,
    /// `--no-contract`: no `[vars]` written (INIT-4).
    pub no_contract: bool,
    /// The `evnx add …` command that adds what this run was asked for to a
    /// template it may not replace, set by the mode before it writes (E1b,
    /// F14-b). `None` for Blank, which has nothing to add.
    pub add_hint: std::cell::RefCell<Option<String>>,
}

impl Target {
    pub fn new(root: &Path, config: Config, verbose: bool) -> Result<Target> {
        let mut target = Target {
            root: root.to_path_buf(),
            config,
            template: Template::default(),
            verbose,
            env_name: None,
            env_file: String::new(),
            here: false,
            no_contract: false,
            add_hint: std::cell::RefCell::new(None),
        };
        target.resolve()?;
        Ok(target)
    }

    /// `--env-name NAME`: write `.env.NAME`, with its own template when it has
    /// one (FLD-4). `None` keeps the config's choice.
    pub fn with_env_name(mut self, name: Option<String>) -> Result<Target> {
        if name.is_some() {
            self.env_name = name;
            self.resolve()?;
        }
        Ok(self)
    }

    /// The env file and template by the one rule (`core::resolve`, WP-5).
    fn resolve(&mut self) -> Result<()> {
        use crate::core::resolve::{Flags, Need, TemplateFrom, resolve};
        let flags = Flags {
            env: None,
            env_name: self.env_name.as_deref(),
            example: None,
        };
        let r = resolve(&self.root, flags, &self.config, Need::MayCreate)?;
        self.template = Template {
            configured: r.template_from != TemplateFrom::Project,
            name: r.template,
        };
        self.env_file = r.env;
        Ok(())
    }

    pub fn template_path(&self) -> PathBuf {
        self.template.path(&self.root)
    }

    /// The template as a person names it: `.env.example`, `.env.sample`, …
    pub fn template_name(&self) -> &str {
        &self.template.name
    }

    /// The confirmation question: every file a yes writes (F15-b). It said
    /// "Generate .env files with these variables?", and a yes also wrote
    /// `.gitignore` and `.evnx.toml`.
    pub fn write_question(&self) -> String {
        let mut files = vec![self.template_name().to_string(), self.env_file.clone()];
        files.push(".gitignore".to_string());
        if !self.no_contract {
            files.push(".evnx.toml".to_string());
        }
        let last = files.pop().unwrap_or_default();
        format!("Write {} and {last}?", files.join(", "))
    }

    /// Say which `evnx add` commands add this run's variables to a kept
    /// template: `kind` is `service` or `blueprint`, one command per id. Each
    /// carries `--dir` and `--env-name` when this run had them, so it acts on
    /// the same files.
    pub fn hint_add(&self, kind: &str, ids: &[String]) {
        let mut extra = String::new();
        if self.root != Path::new(".") && !self.root.as_os_str().is_empty() {
            extra.push_str(&format!(" --dir {}", self.root.display()));
        }
        if let Some(name) = &self.env_name {
            extra.push_str(&format!(" --env-name {name}"));
        }
        let line = ids
            .iter()
            .map(|id| format!("evnx add {kind} {id}{extra}"))
            .collect::<Vec<_>>()
            .join(" && ");
        self.add_hint.replace(Some(line));
    }
}

/// How to treat an existing template.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WriteOptions {
    /// Non-interactive: no prompts may be issued.
    pub yes: bool,
    /// Overwrite an existing template without asking.
    pub force: bool,
    /// `--dry-run`: say what would be written, write nothing (IN-16).
    pub dry_run: bool,
    /// `--json`: the result as one document on stdout (IN-16).
    pub json: bool,
}

impl WriteOptions {
    /// What `--yes` and `--force` say, and nothing else.
    pub fn new(yes: bool, force: bool) -> WriteOptions {
        WriteOptions {
            yes,
            force,
            dry_run: false,
            json: false,
        }
    }
}

/// Write `.env.example` and `.env`, then make sure `.gitignore` covers them.
///
/// # Why `.env.example` is guarded
///
/// `.env` has always been written only when absent, but `.env.example` was
/// written unconditionally — so `evnx init` silently replaced a committed,
/// hand-maintained template with generated content and reported success. That is
/// the one file in this pair that is *meant* to be in version control, which
/// makes it the one most likely to hold work worth keeping.
///
/// The rule now: an existing `.env.example` is overwritten only on an explicit
/// answer. Under `--yes` there is nobody to ask, so the command stops rather than
/// guessing — `--force` is how a script says it meant it.
pub fn write_env_files(
    output_path: &Path,
    example_content: &str,
    template_content: &str,
    opts: WriteOptions,
) -> Result<()> {
    // Public signature kept: this is reachable as library API. Files only, as
    // before: the template the folder uses, `.env`, `.gitignore`; no contract.
    let target = Target::new(output_path, Config::default(), false)?;
    write_files(
        &target,
        &VarCollection::default(),
        example_content,
        template_content,
        opts,
    )
    .map(|(_, talk)| talk())
}

/// What a write did, so the caller can say so truthfully.
///
/// ⚠️ All three used to be `Ok(())`, and every caller printed "✓ Created
/// .env.example" and "Next steps: Edit .env" afterwards — after an abort, and
/// after the user had chosen to keep their own template, when no `.env` existed
/// (I-013, N-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// `.env.example` was written (and `.env`, if it was missing).
    Written,
    /// The user kept their existing `.env.example`; only `.gitignore` was updated.
    KeptExisting,
    /// The user said No to replacing the template: nothing was written (E1b).
    KeptNothingWritten,
    /// Esc in the Blueprint list or an Architect step: back to the mode menu
    /// (E5, F37-a). Nothing was written.
    Back,
    /// The user cancelled; nothing was written.
    Aborted,
    /// `--dry-run`: the plan was printed; nothing was written.
    DryRun,
}

// Moved to `utils::prompt` in 0.10.2 so `add` shares it; re-exported so
// init's call sites read as before.
pub(crate) use crate::utils::prompt::yes_no;

/// Whether init may ask: stdin and stderr are terminals, and this is not a CI
/// job (DQ-30).
///
/// ⚠️ Stdin alone was the test, so `evnx init 2>log` at a terminal reached a
/// menu dialoguer could not draw — it draws on stderr — and failed with "IO
/// error: not a terminal: not a terminal" (I-299; sync's I-280). And under
/// `CI=1` a runner that happened to have a terminal showed the menu; CI now
/// gets the same refusal, naming the flags, as no terminal at all.
pub fn can_ask() -> bool {
    crate::utils::term::can_prompt() && !crate::utils::term::ci()
}

/// Stop before a confirmation that cannot be asked ([`can_ask`]), naming the
/// same command with `--yes`.
pub fn require_terminal(example: &str) -> anyhow::Result<()> {
    // E4 (F15-a): one closing line for every exit 4, the one T07/T08 end
    // with: "evnx stopped before making changes (exit 4)". These two ended
    // "No verdict: a question needed an answer…", which read like validate's
    // verdict language and did not say nothing was written.
    if crate::utils::term::ci() {
        return Err(crate::core::verdict::stopped_needs_yes(format!(
            "{CI_REASON}.\n\nAdd --yes to write without asking:\n  {example}"
        )));
    }
    if !can_ask() {
        return Err(crate::core::verdict::stopped_needs_yes(format!(
            "there is no terminal to ask on.\n\nAdd --yes to write without asking:\n  {example}"
        )));
    }
    Ok(())
}

/// The reason init gives for not asking when `CI` is set (I-303).
const CI_REASON: &str = "CI is set, so init does not ask";

/// The reason for a refusal's first line: `CI` when it is set, else the
/// caller's own words for the missing terminal.
///
/// ⚠️ Under `CI=true` at a real terminal the refusal said "there is no
/// terminal to show the menu on": DQ-30 refuses on `CI` alone, so that was not
/// the reason, and someone at a terminal was told they had none (I-303).
pub(crate) fn no_question_reason(no_terminal: &str) -> &str {
    if crate::utils::term::ci() {
        CI_REASON
    } else {
        no_terminal
    }
}

/// The `.evnx.toml` governing the folder init writes to (I-298).
///
/// ⚠️ `main` loads the working folder's config, and with `-p` that is not the
/// target's: a malformed or bare `evnx.toml` beside the files init was about
/// to write was never read, and they were written. Loaded here before
/// anything is written; an error stops the run (exit 2, "did not run"). When
/// it is a different file from the one `main` announced, it is announced too,
/// with its warnings.
pub fn target_config(path: &Path, announced: Option<&Path>) -> Result<crate::core::config::Loaded> {
    let loaded = crate::core::config::load(path)?;
    if let Some(source) = &loaded.source {
        let same = announced.is_some_and(|a| crate::core::safe_write::same_file(a, source));
        if !same {
            let quiet = crate::utils::ui::is_quiet();
            crate::utils::ui::config_banner(source, &loaded.config.security_overrides(), quiet);
            for warning in &loaded.warnings {
                crate::utils::ui::config_warning(warning, quiet);
            }
        }
    }
    Ok(loaded)
}

/// Ctrl+C during init (F05-a, owner 2026-12-14): the line Esc and `q` print,
/// then exit 130, the shell's code for an interrupt.
///
/// ⚠️ dialoguer leaves SIGINT to the default handler: the process died
/// mid-menu, with the menu left on screen and the cursor hidden, and no word
/// that nothing was written. Once a file has been written the line says so
/// instead. Installed once; a second call (tests, a library caller) is a no-op.
pub fn handle_interrupt() {
    crate::utils::term::exit_on_interrupt(|| {
        if crate::core::safe_write::anything_written() {
            "Interrupted. Some files were already written."
        } else {
            "Aborted. Nothing was written."
        }
    });
}

/// Print the one line every cancel path shares, and say so in the type.
///
/// stderr, with the rest of what init says to a person (F07-a): on stdout it
/// reached a script, and in a pipe arrived after the "Docs:" line.
pub fn aborted() -> Outcome {
    eprintln!("{}", "Aborted. Nothing was written.".yellow());
    Outcome::Aborted
}

/// Write the files, say what was written (`report`, the caller's own line),
/// then keep the contract and say what init left alone ([`finish`]).
pub(crate) fn write(
    target: &Target,
    vars: &VarCollection,
    example_content: &str,
    env_content: &str,
    opts: WriteOptions,
    report: &dyn Fn(),
) -> Result<Outcome> {
    // Worked out before any write, from the state the writes will see: printed
    // instead of writing (--dry-run), or as the result (--json). Neither asks,
    // so an existing template is refused here exactly as under --yes.
    let planned = if opts.dry_run || opts.json {
        if target.template_path().exists() && !opts.force {
            return Err(refusal(target));
        }
        Some(super::report::plan_write(target, vars)?)
    } else {
        None
    };
    if opts.dry_run {
        emit(planned.as_ref(), opts, &target.root)?;
        return Ok(Outcome::DryRun);
    }
    let (outcome, talk) = write_files(target, vars, example_content, env_content, opts)?;
    match outcome {
        // GEN-7: the template first, then `.env` made from it. It was the
        // other way round: ".env from template", then "Created .env.example".
        Outcome::Written => finish(target, vars, vars, || {
            report();
            talk();
        })?,
        Outcome::KeptExisting => finish(
            target,
            &VarCollection::default(),
            &template_vars(target)?,
            || {},
        )?,
        Outcome::Aborted | Outcome::DryRun | Outcome::KeptNothingWritten | Outcome::Back => {}
    }
    emit(planned.as_ref(), opts, &target.root)?;
    Ok(outcome)
}

/// Print a plan the way the flags ask: the dry-run listing, the JSON
/// document, or nothing.
pub(crate) fn emit(
    planned: Option<&super::report::Planned>,
    opts: WriteOptions,
    root: &Path,
) -> Result<()> {
    let Some(p) = planned else { return Ok(()) };
    // A real run without `--json` says nothing here: its lines came as it worked.
    if opts.json || opts.dry_run {
        let mode = if opts.json {
            crate::core::output::Mode::Json
        } else {
            crate::core::output::Mode::Text
        };
        crate::core::output::Out::new(mode).emit(&super::report::InitReport::new(
            p,
            opts.dry_run,
            root,
        ))?;
    }
    Ok(())
}

/// The error for a template that would be overwritten with nobody to ask.
///
/// ⚠️ It named `--force` and removing the file, both of which lose what is
/// there. The way to add a stack's variables to a template you keep is
/// `evnx add`, and the refusal did not say so (I-302).
///
/// ⚠️ It said "it is a tracked file" whatever git said, and named `evnx add
/// blueprint <id> or evnx add service <id>` rather than the command for what
/// was asked (F14-b, F21-b). It now says tracked only when git tracks it, and
/// gives the exact command when the mode set one ([`Target::hint_add`]).
fn refusal(target: &Target) -> anyhow::Error {
    let example_path = target.template_path();
    let name = target.template_name();
    let why = if crate::core::gitignore::is_tracked(&target.root, name) {
        "it is tracked in git and may be hand-maintained"
    } else {
        "it may be hand-maintained"
    };
    let add = target
        .add_hint
        .borrow()
        .clone()
        .unwrap_or_else(|| "evnx add service <id>  (or: evnx add blueprint <id>)".to_string());
    crate::core::verdict::stopped(format!(
        "{} already exists.\n\n\
         Refusing to overwrite it without being asked to: {why}.\n\n\
         To add the variables to it, keeping what is there:\n  {add}\n\
         To replace it:\n  the same command with --force",
        example_path.display()
    ))
}

/// After the files: the `.evnx.toml` contract (IN-15), then `say` (the
/// caller's own lines), the contract's line, and the notices for what init
/// does not write (DQ-32, DQ-33). The contract is written before `say` prints
/// anything (RM-03).
///
/// `written` are the names this run introduced, recorded into a `[vars]` that
/// already exists (DQ-17); `whole` is everything the template now declares,
/// for a contract that is created or gains its first `[vars]` (DQ-18, DQ-27).
pub(crate) fn finish(
    target: &Target,
    written: &VarCollection,
    whole: &VarCollection,
    say: impl FnOnce(),
) -> Result<()> {
    let done = keep(target, written, whole);
    say();
    done();
    Ok(())
}

/// Write the contract now; the returned closure prints its line and the
/// notices. For a caller whose own writes and lines come in between.
pub(crate) fn keep<'a>(
    target: &'a Target,
    written: &VarCollection,
    whole: &VarCollection,
) -> impl FnOnce() + 'a + use<'a> {
    let recorded = super::contract::record(target, written, whole);
    let defaulted = default_to_set(target).map(|name| {
        let done = super::adopt::set_default(target, &name);
        (name, done)
    });
    move || {
        recorded();
        match defaulted {
            Some((name, Ok(config))) => ui::success(format!(
                "{} sets [defaults] env_name = \"{name}\": validate, sync and diff read {}",
                ui::short_path(&config),
                target.env_file
            )),
            Some((_, Err(e))) => ui::warning(format!(
                "could not set [defaults] env_name: {e:#}; pass --env-name to later commands"
            )),
            None => {}
        }
        notices(target);
    }
}

/// The `[defaults] env_name` an `--env-name` run records (E1d), if any.
///
/// ⚠️ `init --env-name staging` wrote `.env.staging` and nothing else, so the
/// next step it printed, `evnx validate`, looked for `.env` and failed
/// ("./.env not found", exit 2; F28-a). Adoption already recorded the name.
/// Now a run that names an environment records it too, when the project has
/// no default yet and no plain `.env` (one that has `.env` keeps reading it;
/// its next steps name `--env-name` instead).
pub(crate) fn default_to_set(target: &Target) -> Option<String> {
    let name = target.env_name.as_deref()?;
    let name = crate::core::env_name::file_name(Some(name))
        .ok()?
        .trim_start_matches(".env.")
        .to_string();
    if target.config.defaults.env_name.is_some() || target.root.join(".env").exists() {
        return None;
    }
    // Set already on disk (adoption writes it first, then keeps the contract).
    let on_disk = crate::core::config::find(&target.root)
        .filter(|p| !target.here || p.parent() == std::path::absolute(&target.root).ok().as_deref())
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|t| t.parse::<toml_edit::DocumentMut>().ok())
        .is_some_and(|d| d.get("defaults").and_then(|t| t.get("env_name")).is_some());
    (!on_disk).then_some(name)
}

/// The template's own variables, for a contract made from a template init
/// kept rather than wrote: its value the sample, required unless the
/// template gives a default (WP-6 Q3, [`infer::required`]) — what `spec init`
/// reads from a template.
///
/// [`infer::required`]: crate::commands::spec::infer::required
pub(crate) fn template_vars(target: &Target) -> Result<VarCollection> {
    let mut vars = VarCollection::default();
    let Some(map) = crate::commands::add::shared::read_assignments(&target.template_path())? else {
        return Ok(vars);
    };
    let comments = comments_above(&target.template_path());
    let optional = crate::commands::spec::hints::optional_by_comment(
        &fs::read_to_string(target.template_path()).unwrap_or_default(),
    );
    for (name, value) in map {
        let required = !optional.contains_key(&name)
            && crate::commands::spec::infer::required(&name, value.expose());
        let description = comments.get(&name).cloned();
        vars.vars.insert(
            name,
            VarMetadata {
                example_value: value.expose().to_string(),
                description,
                category: None,
                required,
                source: VarSource::BlueprintOverride,
            },
        );
    }
    Ok(vars)
}

/// The comment directly above each assignment in the template at `path`,
/// as its description (E5, F10-b): `# Stripe secret key (from the
/// dashboard)` above `STRIPE_SECRET_KEY=` becomes its `[vars]` description
/// instead of `# description = ""`.
///
/// One or more `# ` lines with no blank line between them and the name.
/// A section heading (`# ── … ──`) and evnx's own markers (`(required)`,
/// `Generated by evnx`) are not descriptions.
fn comments_above(path: &Path) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let Ok(text) = fs::read_to_string(path) else {
        return out;
    };
    let mut pending: Vec<String> = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if let Some(c) = t.strip_prefix('#') {
            let c = c.trim();
            let ours = c.contains("──")
                || c.starts_with("Generated by evnx")
                || c.is_empty()
                || c.contains('=');
            if ours {
                pending.clear();
            } else {
                let c = c
                    .trim_end_matches("(required)")
                    .trim_end_matches("(required - must be set)")
                    .trim();
                if !c.is_empty() {
                    pending.push(c.to_string());
                }
            }
            continue;
        }
        if t.is_empty() {
            pending.clear();
            continue;
        }
        let name = t
            .trim_start_matches("export ")
            .split('=')
            .next()
            .unwrap_or("")
            .trim();
        if !pending.is_empty() && !name.is_empty() {
            out.insert(name.to_string(), pending.join(" "));
        }
        pending.clear();
    }
    out
}

/// INIT-1: a value in the kept template that looks like a live credential
/// (`sk_live_…`, a private key, a URL with a password). A template is
/// committed, so such a key has already leaked; `init` is the first command
/// a new contributor runs, so it says so. Names only, never values.
pub(crate) fn warn_template_secrets(target: &Target) {
    let Ok(Some(map)) = crate::commands::add::shared::read_assignments(&target.template_path())
    else {
        return;
    };
    let names: Vec<&str> = map
        .iter()
        // `user:password@localhost` is evnx's own sample, as `scan` knows (N-20).
        .filter(|(_, v)| {
            crate::core::classify::is_secret_shaped(v.expose())
                && !crate::core::placeholder::is_url_placeholder(v.expose())
        })
        .map(|(n, _)| n.as_str())
        .collect();
    if names.is_empty() {
        return;
    }
    let template = target.template_name();
    ui::warning(format!(
        "{template} holds what looks like a real credential: {}. A template is committed, \
         so if it is live, rotate it where it is issued and put a placeholder here.",
        names.join(", ")
    ));
}

/// The kept template's names that the existing env file does not have, with
/// the command that adds them: `init` leaves the env file as it is.
pub(crate) fn say_names_env_lacks(target: &Target, env: &str) {
    let (Ok(Some(template)), Ok(Some(have))) = (
        crate::commands::add::shared::read_assignments(&target.template_path()),
        crate::commands::add::shared::read_assignments(&target.root.join(env)),
    ) else {
        return;
    };
    let lacking: Vec<&str> = template
        .keys()
        .filter(|n| !have.contains_key(*n))
        .map(String::as_str)
        .collect();
    if lacking.is_empty() {
        return;
    }
    let shown = crate::utils::string::name_list(&lacking);
    ui::info(format!(
        "{env} lacks {}: {shown}. init does not add them; run `evnx sync --direction reverse`",
        crate::utils::string::count(lacking.len(), "name"),
    ));
}

/// `init --yes` with no stack named, in a folder that has its template: a
/// fresh clone (DQ-31). Keep the template, create `.env` from it when there
/// is none, keep the contract; nothing is generated.
///
/// ⚠️ This refused with exit 2 ("refusing to overwrite"), so the one command a
/// teammate or a CI job runs after cloning failed, and there was no
/// non-interactive way to get `.env` from the template except `cp`.
pub(crate) fn set_up_from_template(target: &Target, opts: WriteOptions) -> Result<Outcome> {
    let name = target.template_name();
    let planned = if opts.dry_run || opts.json {
        Some(super::report::plan_keep(target, &template_vars(target)?)?)
    } else {
        None
    };
    if opts.dry_run {
        emit(planned.as_ref(), opts, &target.root)?;
        return Ok(Outcome::DryRun);
    }
    let outcome = set_up(target, name)?;
    emit(planned.as_ref(), opts, &target.root)?;
    Ok(outcome)
}

fn set_up(target: &Target, name: &str) -> Result<Outcome> {
    let env = target.env_file.as_str();
    warn_template_secrets(target);
    if target.root.join(env).exists() {
        let gitignore_line = update_gitignore(&target.root)?;
        finish(
            target,
            &VarCollection::default(),
            &template_vars(target)?,
            || {
                if let Some(line) = gitignore_line {
                    ui::say(line);
                }
                // E1a (F35-a): a ✓ beside "{env} can be committed" read as
                // all clear. The line now says set up only when git ignores it.
                let exposure = crate::core::gitignore::exposure(&target.root, env);
                if exposure == crate::core::gitignore::Exposure::Protected {
                    ui::success(format!(
                        "already set up: {name} and {env} are here, and neither was changed"
                    ));
                } else {
                    ui::warning(format!(
                        "{name} and {env} are here, but {env} is not protected: \
                         a commit can include it"
                    ));
                }
                say_names_env_lacks(target, env);
                warn_if_env_is_still_committable(&target.root, env);
            },
        )?;
        return Ok(Outcome::KeptExisting);
    }
    let done = keep(target, &VarCollection::default(), &template_vars(target)?);
    ui::info(format!("{name} is the project's template: kept as it is"));
    env_from_template(&target.root, &target.template, env, false)?;
    warn_if_env_is_still_committable(&target.root, env);
    done();
    Ok(Outcome::Written)
}

/// The env files init does not write, and a direnv `.envrc` its `.gitignore`
/// rule now hides (I-296, DQ-32, DQ-33). Said, never acted on.
///
/// ⚠️ init writes `.env` only. With `[defaults] env_name = "local"` every
/// reading command reads `.env.local`, and `validate` right after init exited 2
/// (".env.local does not exist"); beside `.env.production` and the rest, every
/// new name was missing there. `--env-name` for init is MEC-2 (0.11.0); until
/// then the run says which files it left unchanged and how to check one.
pub(crate) fn notices(target: &Target) {
    for (warning, line) in notices_of(target) {
        if warning {
            ui::warning(line);
        } else {
            ui::info(line);
        }
    }
}

/// The notices as text, for `--dry-run` and `--json`.
pub(crate) fn notice_lines(target: &Target) -> Vec<String> {
    notices_of(target)
        .into_iter()
        .map(|(_, line)| line)
        .collect()
}

/// Each notice, and whether it is a warning (shown under `-q`).
fn notices_of(target: &Target) -> Vec<(bool, String)> {
    let root = &target.root;
    let mut out = Vec::new();
    // Only when `--env-name` chose another file: init itself writes the one
    // `[defaults] env_name` names (RM-17).
    if let Some(name) = &target.config.defaults.env_name {
        if target.env_file != format!(".env.{name}") {
            out.push((
                true,
                format!(
                    ".evnx.toml sets env_name = \"{name}\": validate, sync and diff read \
                     .env.{name}, not the {} init wrote",
                    target.env_file
                ),
            ));
        }
    }
    // The other environments: not the one this run wrote.
    let others: Vec<String> = crate::core::env_name::available(root)
        .into_iter()
        .filter(|n| format!(".env.{n}") != target.env_file)
        .collect();
    if let Some(first) = others.first() {
        let files: Vec<String> = others.iter().map(|n| format!(".env.{n}")).collect();
        out.push((
            false,
            format!(
                "not changed: {} — check one with: evnx validate --env-name {first}",
                files.join(", ")
            ),
        ));
    }
    if others.iter().any(|n| n == "local") {
        out.push((
            false,
            ".env.local is read before .env by Next.js and Vite: a value there wins".to_string(),
        ));
    }
    // I-331: in a monorepo the subfolder's file is invisible from here, and the
    // one at this level is what every later command run here reads.
    let nested = nested_env_files(root, |n| n == target.env_file);
    if let Some(first) = nested.first() {
        let dir = first
            .rsplit_once('/')
            .map_or(".", |(dir, _)| dir)
            .to_string();
        out.push((
            true,
            format!(
                "{} {}: commands run here read {}, not that one — to set up that folder \
                 instead: evnx init --dir {dir}",
                nested.join(", "),
                if nested.len() == 1 {
                    "also exists"
                } else {
                    "also exist"
                },
                target.env_file
            ),
        ));
    }
    // Ignored now, or once this run adds `.env*`: the same line before and
    // after the write, so a dry run lists it too.
    let envrc_ignored = || {
        crate::core::gitignore::env_file_is_protected(root, ".envrc")
            || super::report::gitignore_pending(root)
                .iter()
                .any(|e| e == ".env*")
    };
    if root.join(".envrc").is_file()
        && !crate::core::gitignore::is_tracked(root, ".envrc")
        && envrc_ignored()
    {
        out.push((
            false,
            ".envrc is ignored by the .env* rule in .gitignore; to commit it, add !.envrc there"
                .to_string(),
        ));
    }
    out
}

/// Files named as `wanted` says, in subfolders of `root`, at most three levels
/// down, as `a/b/.env`.
/// Dependency, build and hidden folders are skipped, as `--from-source` skips
/// them.
pub(crate) fn nested_env_files(root: &Path, wanted: impl Fn(&str) -> bool) -> Vec<String> {
    let mut found: Vec<String> = walkdir::WalkDir::new(root)
        // Not `min_depth`: `filter_entry` never sees the levels it skips.
        .max_depth(4)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            e.depth() == 0
                || !e.file_type().is_dir()
                || !(super::source::SKIP_DIRS.contains(&name.as_ref()) || name.starts_with('.'))
        })
        .filter_map(Result::ok)
        .filter(|e| {
            e.depth() >= 2 && e.file_type().is_file() && wanted(&e.file_name().to_string_lossy())
        })
        .filter_map(|e| {
            let rel = e.path().strip_prefix(root).ok()?;
            Some(rel.to_string_lossy().replace('\\', "/"))
        })
        .collect();
    found.sort();
    found
}

/// [`write_env_files`], returning what happened.
///
/// # Order: protect first, write second, talk last
///
/// ⚠️ This used to write `.env`, then **print** "Created .env from template",
/// then update `.gitignore`. When stdout was a closed pipe (`evnx init … | head`)
/// that print panicked, and `.gitignore` was never written: a `.env` was left on
/// disk that git would commit. Measured on 0.10.0 with `| head -n 3`: 4 to 33%
/// of runs, depending on timing (I-008).
///
/// Now `.gitignore` is updated before any env file exists, and nothing is
/// printed until every write has finished. The lines printed, and their order,
/// are the same as before. A failed print can only lose a message, never a rule.
pub(crate) fn write_files(
    target: &Target,
    vars: &VarCollection,
    example_content: &str,
    template_content: &str,
    opts: WriteOptions,
) -> Result<(Outcome, Talk)> {
    let output_path = target.root.as_path();
    crate::core::safe_write::create_dirs(output_path)?;

    let example_path = target.template_path();
    let name = target.template_name();

    // Questions before writes: a refusal or a cancel leaves nothing behind.
    if example_path.exists() && !opts.force {
        if opts.yes {
            return Err(refusal(target));
        }

        let overwrite = yes_no()
            .with_prompt(format!("{} exists. Overwrite it?", example_path.display()))
            .default(false)
            .interact_opt()
            .with_context(|| format!("could not ask whether to overwrite {name}"))?;

        match overwrite {
            None => return Ok((aborted(), Box::new(|| {}))),
            Some(false) => {
                // E1b (owner decision 2026-12-13): No keeps the template and
                // writes nothing, as `--yes` does, and says how to add what
                // was asked for.
                //
                // ⚠️ It went on to write `.gitignore` and a contract for the
                // kept template, exited 0, and never said the components the
                // user had just confirmed were not added (F17-f, F17-g).
                ui::say(format!("Kept {name}. Nothing was written.").yellow());
                if let Some(add) = target.add_hint.borrow().as_deref() {
                    ui::say(format!("  To add these variables to it:  {}", add.cyan()));
                }
                return Ok((Outcome::KeptNothingWritten, Box::new(|| {})));
            }
            Some(true) => {}
        }
    }

    // 1. Protect.
    let gitignore_line = update_gitignore(output_path)?;

    // 2. Write. ⚠️ `trim_start`, not `trim`. The trailing newline is not
    // decoration: without it the next line appended to this file fuses onto the
    // final comment —
    //
    //   # Generated by evnx v0.5.0 on 2026-09-24 02:08APPENDED_VAR=x
    //
    // — and dotenv reads the whole thing as a comment, so the variable silently
    // disappears. `evnx add` is immune because its writer trims and re-adds the
    // newline; a hand edit or another tool is not.
    let example = crate::core::safe_write::write_shared(
        &example_path,
        format!("{}\n", example_content.trim_start().trim_end()).as_bytes(),
    )
    .with_context(|| format!("Failed to write: {}", example_path.display()))?;

    // `.env` holds real values, so it is never replaced. It is created, or
    // given the names the new template has and it lacks (DQ-29).
    let env_path = output_path.join(&target.env_file);
    let created_env = !env_path.exists();
    let mut caught_up = 0;
    if created_env {
        create_env(&env_path, template_content.as_bytes())?;
    } else {
        caught_up = catch_up_env(&env_path, vars)?;
    }

    // 3. Talk, in the order these lines have always appeared — returned, not
    // printed, so the caller can write the contract first (RM-03).
    let root = output_path.to_path_buf();
    let env = target.env_file.clone();
    let template = target.template_name().to_string();
    let talk: Talk = Box::new(move || {
        crate::core::safe_write::report(&example);
        if created_env {
            crate::utils::ui::say(format!("{} Created {env} from {template}", "✓".green()));
        }
        if caught_up > 0 {
            crate::utils::ui::say(format!(
                "{} Added {} to {env}; the values already there are kept",
                "✓".green(),
                pluralize(caught_up, "variable", "variables")
            ));
        }
        if let Some(line) = gitignore_line {
            crate::utils::ui::say(line);
        }
        warn_if_env_is_still_committable(&root, &env);
    });

    Ok((Outcome::Written, talk))
}

/// What [`write_files`] has to say about its writes, printed when the caller
/// has finished writing.
pub(crate) type Talk = Box<dyn FnOnce()>;

/// Append to an existing `.env` the names in `vars` it does not have, with
/// the template's placeholders, through add's writer. Returns how many.
///
/// ⚠️ A project with a `.env` and no template got a 10-variable template while
/// `.env` kept its 2, and nothing said so; "Next steps" told the user to
/// replace placeholders that were not there (I-297). A name `.env` has is
/// never touched, so no placeholder lands below a real value (N-11).
fn catch_up_env(env_path: &Path, vars: &VarCollection) -> Result<usize> {
    if vars.vars.is_empty() {
        return Ok(0);
    }
    let have = crate::commands::add::shared::read_assignments(env_path)?.unwrap_or_default();
    let mut missing = VarCollection::default();
    for (name, meta) in &vars.vars {
        if !have.contains_key(name) {
            missing.vars.insert(name.clone(), meta.clone());
        }
    }
    if missing.vars.is_empty() {
        return Ok(0);
    }
    let addition = crate::schema::formatter::format_addition_from(&missing, "evnx init")?;
    let existing = crate::commands::add::shared::read(env_path)?;
    // The file as it was, so `undo` reverts this change and only this one.
    crate::core::safe_write::backup(env_path, existing.as_bytes())?;
    crate::commands::add::shared::append_block(env_path, &existing, &addition)?;
    Ok(missing.vars.len())
}

/// Every new `.env` that init or add creates comes through here: 0600 on Unix,
/// atomic (I-237, DQ-16, core::safe_write). It used to take the umask's mode
/// (644), and `evnx doctor` then warned about the file init had just made.
fn create_env(path: &Path, bytes: &[u8]) -> Result<()> {
    let w = crate::core::safe_write::write_private(path, bytes)
        .with_context(|| format!("Failed to write: {}", path.display()))?;
    crate::core::safe_write::report(&w);
    Ok(())
}

/// Create `.env` from the project's template: a byte copy, the same as
/// `cp .env.example .env` (DQ-4a). Returns whether it was created.
///
/// Used where a template exists but `.env` does not: after the user keeps their
/// own template, and after `--from-source` appends to one (N-06). `ask` puts the
/// question first (`Create .env from your .env.example? [Y/n]`, default yes);
/// without it, as under `--yes`, the file is created (DQ-14).
///
/// ⚠️ Never replaces an existing `.env`, and updates `.gitignore` before the
/// file exists, for the same reason as [`write_files`] (I-008).
/// Esc at the question creates nothing and is not an error: the template the
/// user chose to keep stays as it was.
pub(crate) fn env_from_template(
    output_path: &Path,
    template: &Template,
    env_file: &str,
    ask: bool,
) -> Result<bool> {
    let example_path = template.path(output_path);
    let env_path = output_path.join(env_file);
    if env_path.exists() || !example_path.exists() {
        return Ok(false);
    }

    if ask {
        let create = yes_no()
            .with_prompt(format!("Create {env_file} from your {}?", template.name))
            .default(true)
            .interact_opt()
            .with_context(|| format!("could not ask whether to create {env_file}"))?;
        if create != Some(true) {
            return Ok(false);
        }
    }

    let gitignore_line = update_gitignore(output_path)?;
    let mut bytes = fs::read(&example_path)
        .with_context(|| format!("Failed to read: {}", example_path.display()))?;
    // A byte copy, except the template's "Set in CI, not here" block: those
    // names are CI secrets, and `.env` is not where they go (E2a).
    if let Ok(text) = std::str::from_utf8(&bytes) {
        if text.contains(crate::schema::formatter::CI_HEADING) {
            bytes = crate::schema::formatter::without_ci_block(text).into_bytes();
        }
    }
    create_env(&env_path, &bytes)?;

    if let Some(line) = gitignore_line {
        crate::utils::ui::say(line);
    }
    crate::utils::ui::say(format!(
        "{} Created {env_file} from {}",
        "✓".green(),
        template.name
    ));
    Ok(true)
}

/// Say so when `.gitignore` has the rules but a later line undoes them.
///
/// ⚠️ `update_gitignore` checks that each rule is *present*, line by line. A
/// `.gitignore` reading `.env*` … `!.env` has them all, so nothing is added and
/// nothing is said, yet git does not ignore `.env` (N-03). This asks git (or,
/// with no repository, the same gitignore logic `add` and `doctor` use) whether
/// `.env` is actually ignored. It warns and never edits: the negation is the
/// user's line, and may be deliberate. A warning, so `-q` does not hide it.
fn warn_if_env_is_still_committable(output_path: &Path, env_file: &str) {
    // The shared wording (E6): a tracked `.env` is told `git rm --cached`.
    crate::utils::protect::warn_if_exposed(output_path, env_file);
}

/// Ensure `.gitignore` actually ignores the env files. Returns the line to print,
/// if anything was added; printing is the caller's job, after its writes.
///
/// ⚠️ This used to test `content.contains(".env\n")`, which a **comment** satisfies.
/// A `.gitignore` reading `# Remember: never commit .env` was therefore treated as
/// already protecting `.env`: nothing was written, nothing was printed, and
/// `git check-ignore .env` reported the file unignored — while `init`'s closing
/// banner told the user never to commit it. `check_ignored` compares whole lines
/// and skips comments, which is the distinction that was missing.
pub(crate) fn update_gitignore(output_path: &Path) -> Result<Option<String>> {
    let gitignore_path = output_path.join(".gitignore");
    let existed = gitignore_path.exists();
    // The one `.gitignore` writer (A-28), shared with `add` and `doctor --fix`.
    let added = crate::core::gitignore::append_entries(&gitignore_path, GITIGNORE_ENTRIES)?;

    if added.is_empty() {
        return Ok(None);
    }
    let what = added.join(", ");
    Ok(Some(if existed {
        format!("{} Added {} to .gitignore", "✓".green(), what)
    } else {
        format!("{} Created .gitignore with {}", "✓".green(), what)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn opts(yes: bool, force: bool) -> WriteOptions {
        WriteOptions::new(yes, force)
    }

    /// I-008: `.gitignore` is written before any env file, so a failure (or a
    /// panic on a closed stdout) partway through can never leave `.env`
    /// unprotected. Forced here by making `.env.example` impossible to write.
    #[test]
    fn gitignore_is_written_before_any_env_file() {
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join(".env.example")).unwrap(); // a directory

        let err = write_env_files(dir.path(), "A=1", "A=\n", opts(true, true))
            .expect_err("writing over a directory must fail");
        assert!(err.to_string().contains(".env.example"), "{err}");

        let gitignore = fs::read_to_string(dir.path().join(".gitignore"))
            .expect(".gitignore must already exist when the env write fails");
        assert!(gitignore.lines().any(|l| l.trim() == ".env"), "{gitignore}");
        assert!(!dir.path().join(".env").exists());
    }

    #[test]
    fn the_outcome_says_what_happened() {
        let dir = TempDir::new().unwrap();
        let outcome = write_files(
            &Target::new(dir.path(), Config::default(), false).unwrap(),
            &VarCollection::default(),
            "A=1",
            "A=\n",
            opts(true, false),
        )
        .unwrap()
        .0;
        assert_eq!(outcome, Outcome::Written);
    }

    #[test]
    fn under_yes_an_existing_example_is_not_clobbered() {
        let dir = TempDir::new().unwrap();
        let example = dir.path().join(".env.example");
        fs::write(&example, "MY_CAREFULLY_WRITTEN_TEMPLATE=1\n").unwrap();

        let err = write_env_files(dir.path(), "GENERATED=1", "GENERATED=\n", opts(true, false))
            .expect_err("must refuse rather than overwrite");

        assert!(err.to_string().contains("--force"), "{err}");
        assert_eq!(
            fs::read_to_string(&example).unwrap(),
            "MY_CAREFULLY_WRITTEN_TEMPLATE=1\n",
            "the original template must survive"
        );
    }

    #[test]
    fn force_overwrites_the_example() {
        let dir = TempDir::new().unwrap();
        let example = dir.path().join(".env.example");
        fs::write(&example, "OLD=1\n").unwrap();

        write_env_files(dir.path(), "GENERATED=1", "GENERATED=\n", opts(true, true)).unwrap();

        // ⚠️ Changed 2026-09-24. This asserted `"GENERATED=1"` — no trailing
        // newline — and so pinned the bug it was meant to guard against: the
        // file `init` wrote could not be appended to, because the next line
        // fused onto its last one.
        assert_eq!(fs::read_to_string(&example).unwrap(), "GENERATED=1\n");
    }

    #[test]
    fn an_existing_env_is_never_replaced() {
        let dir = TempDir::new().unwrap();
        let env = dir.path().join(".env");
        fs::write(&env, "REAL_SECRET=keepme\n").unwrap();

        write_env_files(dir.path(), "GENERATED=1", "GENERATED=\n", opts(true, true)).unwrap();

        assert_eq!(fs::read_to_string(&env).unwrap(), "REAL_SECRET=keepme\n");
    }

    /// A `.gitignore` that only *mentions* `.env` in a comment protects nothing.
    #[test]
    fn a_commented_mention_does_not_count_as_ignored() {
        let dir = TempDir::new().unwrap();
        let gitignore = dir.path().join(".gitignore");
        fs::write(&gitignore, "# Remember: never commit .env\nnode_modules/\n").unwrap();

        write_env_files(dir.path(), "A=1", "A=\n", opts(true, false)).unwrap();

        let content = fs::read_to_string(&gitignore).unwrap();
        assert!(
            content
                .lines()
                .any(|l| l.trim() == ".env" && !l.trim_start().starts_with('#')),
            "`.env` must be present as a real rule, not only inside a comment:\n{content}"
        );
        assert!(
            content.contains("# Remember: never commit .env"),
            "the user's own comment must survive"
        );
    }

    #[test]
    fn gitignore_updates_are_idempotent() {
        let dir = TempDir::new().unwrap();
        write_env_files(dir.path(), "A=1", "A=\n", opts(true, false)).unwrap();
        let first = fs::read_to_string(dir.path().join(".gitignore")).unwrap();

        write_env_files(dir.path(), "A=1", "A=\n", opts(true, true)).unwrap();
        let second = fs::read_to_string(dir.path().join(".gitignore")).unwrap();

        assert_eq!(first, second, "a second run must not duplicate entries");
        assert_eq!(
            first.lines().filter(|l| l.trim() == ".env").count(),
            1,
            "the rule must appear exactly once:\n{first}"
        );
    }
}
