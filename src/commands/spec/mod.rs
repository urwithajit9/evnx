//! `evnx spec` — generate the variable contract.
//!
//! Slice 2 of the spec-first work. Slice 1 taught `.evnx.toml` to *read*
//! `[vars.*]`; this writes a first one, because the proposal's own objection to
//! spec-first was that it "asks the user to write a file before getting value".
//!
//! Nothing has to be written by hand: a project already states most of its
//! contract, in `.env.example` (which names are expected), in `.env` (what the
//! values look like), and in evnx's component catalogue (what a known variable
//! is for).

pub mod hints;
pub mod infer;
pub mod set;
pub mod writeback;

use crate::core::secret::{Secret, Vars};
use anyhow::{Context, Result, bail};
use std::path::Path;

use crate::core::Parser;
use crate::core::config;
use crate::core::modal_app;
use crate::core::spec::{Format, VarSpec};
use crate::docs;
use crate::schema::component;
use crate::schema::models::VarSource;
use crate::utils::ui;

/// `evnx spec check` (RM-41): the contract against the template, and `.env`
/// when there is one. Read-only. `env_named` makes a missing `env` an error
/// rather than a skip. `contract` is the text of `.evnx.toml` when hints are
/// on; its commented suggestions are the only ones the note counts.
pub fn check(
    cfg: &config::Config,
    contract: Option<&str>,
    example: &str,
    env: &str,
    env_named: bool,
    json: bool,
    verbose: bool,
) -> Result<crate::core::verdict::Verdict> {
    let (spec, targets) = (&cfg.vars, &cfg.targets);
    use crate::core::verdict::{self, Verdict};
    use colored::Colorize;

    if spec.is_empty() {
        if json {
            print_check_json(&serde_json::json!({
                "checked": false,
                "reason": "no [vars] in .evnx.toml",
                "ok": true,
            }))?;
        } else {
            verdict::skipped("no [vars] in .evnx.toml");
        }
        return Ok(Verdict::Clean);
    }
    let keys = |path: &str| -> Result<Vars> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {path}"))?;
        Parser::new(Default::default())
            .parse_content(&text)
            .map_err(|e| anyhow::anyhow!("{path} does not parse: {e}"))
    };

    let template = keys(example)?;
    // A template documents every environment; a variable limited to some
    // (`environments = [...]`) may live in their own templates instead.
    let not_in_template: Vec<&str> = spec
        .iter()
        .filter(|(name, v)| v.environments.is_none() && !template.contains_key(*name))
        .map(|(name, _)| name.as_str())
        .collect();
    let undeclared: Vec<&str> = template
        .keys()
        .filter(|k| !spec.contains_key(*k))
        .map(String::as_str)
        .collect();

    let env_vars = if Path::new(env).exists() || env_named {
        Some(keys(env)?)
    } else {
        None
    };
    let env_label = env;
    let missing_from_env = env_vars.as_ref().map(|vars| {
        crate::core::spec::missing_required(
            spec,
            |k| vars.contains_key(k),
            crate::core::env_name::name_of(env),
        )
    });

    // The declared formats, by the check `validate` runs for the same
    // declaration (`check_spec_format`): the contract says what a value looks
    // like, and `.env` is the file whose values are real. A value is never
    // printed, only the name and the format it breaks.
    let format_issues = env_vars
        .as_ref()
        .map(|vars| {
            crate::commands::validate::checks::check_spec_format(
                vars,
                spec,
                crate::core::env_name::name_of(env),
                env,
                &std::collections::HashSet::new(),
            )
        })
        .unwrap_or_default();

    // N14-12: a name some environment files hold and others lack. A warning:
    // it does not change the verdict. The contract excuses a file from a name
    // it declares optional or limited to other environments.
    let folder = match Path::new(env).parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let env_file = Path::new(env).file_name().and_then(|f| f.to_str());
    let in_env_files = crate::core::presence::read_dir(folder, None);
    let already = |f: &crate::core::presence::EnvNames, name: &str| {
        Some(f.file.as_str()) == env_file
            && missing_from_env.as_ref().is_some_and(|m| m.contains(&name))
    };
    let partial = crate::core::presence::partial(&in_env_files, spec, &already);

    // A field a hint suggested and the contract still leaves out: a note,
    // never a problem (the exit code does not change). Only a commented line
    // with a value under the variable's own table counts, so a contract
    // written by hand or with hints off is never asked to uncomment a line it
    // does not have, and a format the sample now fails is not reported.
    let pending = contract.map(hints::pending).unwrap_or_default();
    let suggested: Vec<(&str, Vec<&str>)> = spec
        .iter()
        .filter_map(|(name, v)| {
            let hinted = pending.get(name.as_str())?;
            let sample = env_vars
                .as_ref()
                .and_then(|vars| vars.get(name))
                .or_else(|| template.get(name))
                .map(Secret::expose)
                .unwrap_or("");
            let mut fields = Vec::new();
            if v.format.is_none()
                && hinted.contains(&"format")
                && hints::format_still_suggested(name, sample)
            {
                fields.push("format");
            }
            if v.description.is_none() && hinted.contains(&"description") {
                fields.push("description");
            }
            (!fields.is_empty()).then_some((name.as_str(), fields))
        })
        .collect();

    let target_notes = target_notes(spec, targets, crate::core::env_name::name_of(env));

    let problems = not_in_template.len()
        + undeclared.len()
        + missing_from_env.as_ref().map_or(0, Vec::len)
        + format_issues.len();

    // SPEC-3: names only, as everywhere else in evnx's JSON.
    if json {
        print_check_json(&serde_json::json!({
            "checked": true,
            "ok": problems == 0,
            "template": example,
            "env": env_vars.is_some().then_some(env),
            "declared": spec.len(),
            "not_in_template": not_in_template,
            "undeclared": undeclared,
            "missing_from_env": missing_from_env,
            "format": format_issues
                .iter()
                .map(|i| serde_json::json!({ "name": i.variable, "message": i.message }))
                .collect::<Vec<_>>(),
            "suggested": suggested
                .iter()
                .map(|(name, fields)| serde_json::json!({ "name": name, "fields": fields }))
                .collect::<Vec<_>>(),
            "partial_presence": partial
                .iter()
                .map(|p| serde_json::json!({
                    "name": p.name,
                    "present_in": p.present_in,
                    "absent_from": p.absent_from,
                }))
                .collect::<Vec<_>>(),
            "targets": target_notes,
        }))?;
        return Ok(if problems == 0 {
            Verdict::Clean
        } else {
            Verdict::Findings
        });
    }

    let report = |title: String, names: &[&str]| {
        if !names.is_empty() {
            println!(
                "  {} {title}: {}",
                "✗".red(),
                crate::utils::string::name_list(names)
            );
        }
    };
    report(
        format!("declared in [vars], missing from {example}"),
        &not_in_template,
    );
    report(format!("in {example}, not declared in [vars]"), &undeclared);
    if let Some(missing) = &missing_from_env {
        report(
            format!("required by [vars], missing from {env_label}"),
            missing,
        );
    }
    for issue in &format_issues {
        println!("  {} {} (in {env_label})", "✗".red(), issue.message);
    }

    if problems == 0 {
        if env_vars.is_some() {
            crate::say!(
                "  {} {example} and {env_label}: names and formats agree with [vars] ({} declared)",
                "✓".green(),
                spec.len()
            );
        } else {
            crate::say!(
                "  {} {example}: names agree with [vars] ({} declared); values were not checked",
                "✓".green(),
                spec.len()
            );
        }
    }
    if !suggested.is_empty() {
        let count = suggested.len();
        let noun = if count == 1 {
            "variable has"
        } else {
            "variables have"
        };
        if verbose {
            let list: Vec<String> = suggested
                .iter()
                .map(|(name, fields)| format!("{name} ({})", fields.join(", ")))
                .collect();
            crate::say!(
                "  · {count} {noun} a suggested field still commented out: {}",
                list.join(", ")
            );
        } else {
            crate::say!("  · {count} {noun} a suggested field still commented out (-v lists them)");
        }
    }
    for p in &partial {
        ui::warning(format!(
            "{} is in {} but not in {} (partial_presence)",
            p.name,
            p.present_in.join(", "),
            p.absent_from.join(", ")
        ));
    }
    for note in &target_notes {
        ui::warning(note);
    }
    if env_vars.is_none() && !ui::is_quiet() {
        eprintln!("· {env_label} not found, so only the template was checked");
    }
    Ok(if problems == 0 {
        Verdict::Clean
    } else {
        Verdict::Findings
    })
}

/// Where `[targets.modal]` and `[vars]` disagree. Warnings: a target is about
/// the deploy, not about whether this project's files agree.
fn target_notes(
    spec: &crate::core::spec::Spec,
    targets: &crate::core::targets::Targets,
    env: Option<&str>,
) -> Vec<String> {
    let secrets = targets.modal_secrets();
    let mut out = Vec::new();
    for s in &secrets {
        for name in s.exact() {
            match spec.get(name) {
                None => out.push(format!(
                    "{name} goes to the Modal Secret {} and is not declared in [vars]",
                    s.secret
                )),
                Some(v) if v.secret != Some(true) => out.push(format!(
                    "{name} goes to the Modal Secret {} and [vars] does not say `secret = true`: \
                     evnx spec set {name} secret=true",
                    s.secret
                )),
                Some(_) => {}
            }
        }
    }
    if !secrets.is_empty() {
        for (name, v) in spec {
            // A browser variable is built in, not deployed as a secret.
            let deployed = v.secret == Some(true)
                && v.applies_to(env)
                && infer::browser_prefix(&name.to_uppercase()).is_none();
            if deployed && !secrets.iter().any(|s| s.holds(name)) {
                out.push(format!(
                    "{name} is a secret that no target in [targets] sends"
                ));
            }
        }
    }
    // M004, where there is an app file to read; `doctor --modal` has the rest.
    if targets.modal.as_ref().is_some_and(|m| m.app_file.is_some()) {
        for app in modal_app::apps(Path::new("."), targets).unwrap_or_default() {
            let found = modal_app::check(&app, targets, spec);
            let differ = found.iter().filter(|f| f.rule == "M004");
            out.extend(differ.map(|f| format!("{}:{}: {}", app.name, f.line, f.message)));
        }
    }
    out
}

/// `spec export --modal-required-keys`: the names one Modal Secret holds, as a
/// Python list for `modal.Secret.from_name(…, required_keys=[…])`.
pub fn export_modal_keys(
    spec: &crate::core::spec::Spec,
    targets: &crate::core::targets::Targets,
    target: Option<&str>,
) -> Result<()> {
    let secrets = targets.modal_secrets();
    let found = match target {
        Some(t) => secrets.iter().find(|s| s.secret == t),
        None => secrets.first(),
    };
    let Some(s) = found else {
        return Err(crate::core::verdict::usage(match target {
            Some(t) if !secrets.is_empty() => format!(
                "--target {t:?} is not in [targets.modal], which has {}.",
                secrets
                    .iter()
                    .map(|s| s.secret.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            _ => "no Modal Secret in .evnx.toml. Add one:\n\n  [targets.modal]\n  \
                  secret = \"my-app\"\n  include = [\"API_KEY\"]"
                .to_string(),
        }));
    };
    let names = s.names(spec.keys().map(String::as_str));
    if names.is_empty() {
        bail!(
            "the Modal Secret {} holds no name: neither `include` nor [vars] gives one",
            s.secret
        );
    }
    println!("{}", modal_app::python_list(&names));
    Ok(())
}

/// The commented `[targets.modal]` for a project set up with Modal, with the
/// secrets it just declared. A comment, because the Secret's name is the
/// user's to choose (D-K3). `None` when there is one, or the project has no Modal.
pub(crate) fn modal_stub(
    text: &str,
    vars: &crate::schema::models::VarCollection,
) -> Option<String> {
    let modal = vars.ci_secrets.iter().any(|n| n == "MODAL_TOKEN_ID");
    if !modal || text.contains("[targets.modal]") {
        return None;
    }
    let mut names: Vec<&str> = vars
        .vars
        .iter()
        .filter(|(n, m)| infer::is_secret(n, &m.example_value))
        .map(|(n, _)| n.as_str())
        .collect();
    names.sort_unstable();
    Some(format!(
        "\n# ── Modal ───────────────────────────────────────────────────────────\n\
         # What `evnx migrate --to modal` sends. Name the Secret and uncomment.\n\
         # [targets.modal]\n\
         # secret = \"my-app\"\n\
         # include = {}\n\
         # app_file = \"modal_app.py\"\n",
        modal_app::python_list(&names)
    ))
}

/// `spec check --format json`: one document on stdout.
fn print_check_json(doc: &serde_json::Value) -> Result<()> {
    crate::core::json::emit(doc, 1, None)
}

/// Where the variables come from.
pub enum Source {
    /// `--with django,postgresql`: the component catalogue.
    Components(Vec<String>),
    /// The project's own files.
    Project(Inputs),
}

/// The project's files, resolved the way `validate` resolves them: `--env`,
/// `--env-name`, `[defaults] env_name`; `--example`, `[defaults] example`
/// (I-189, DEC-SP2).
pub struct Inputs {
    /// The environment file with the sample values.
    pub env: String,
    /// What named `env`, when something did. ⚠️ A named file that does not exist
    /// is an error, not an empty file (I-182, DEC-SP8); the default `.env` may
    /// be absent. A name (`--env-name`) was already checked when it resolved.
    pub env_named_by: Option<&'static str>,
    /// The template that decides membership.
    pub example: String,
    /// What named `example`: `--example` or `[defaults] example`.
    pub example_named_by: Option<&'static str>,
}

/// Where a generated entry came from, for the comment above it.
enum Origin {
    /// Named by the component catalogue.
    Component(String),
    /// Seen in the project's own files.
    Project,
    /// In the environment file but not in the template (I-183, DEC-SP9).
    OnlyIn(String),
}

struct Entry {
    name: String,
    spec: VarSpec,
    origin: Origin,
    /// The commented-out suggestions under the table, when hints are on.
    hints: hints::Hints,
}

pub fn run(
    source: Source,
    stdout: bool,
    merge: bool,
    force: bool,
    with_hints: bool,
    verbose: bool,
) -> Result<()> {
    // ⛔ I-178, DEC-SP3. `--force` appended a second `[vars]` "to be merged by
    // hand"; with any repeated name TOML refuses the file, and every command
    // that reads the config exited 2 until someone did. The flag stays hidden
    // so that a script still using it gets this, not "unexpected argument".
    if force {
        bail!(
            "--force was removed: it appended a second [vars] section that TOML refuses to read.\n\
             \x20 Use --merge to add only the variables .evnx.toml does not declare yet;\n\
             \x20 existing entries are kept as they are."
        );
    }

    // Read before the banner (WP-10): a file that is not there is said first.
    let (entries, left_out) = match source {
        Source::Components(ids) => from_components(&ids)?,
        Source::Project(inputs) => from_project(&inputs)?,
    };

    ui::print_header("evnx spec", Some("Generate the variable contract"));

    // ⚠️ Exit 2, not 0 (I-186, DEC-SP8): `spec init --with "$X" && git add
    // .evnx.toml` must not carry on with no file.
    if entries.is_empty() {
        bail!(
            "nothing to write: --with named no variables.\n\
             \x20 Name components (--with django,postgresql), or leave out --with to read\n\
             \x20 .env.example and .env."
        );
    }

    // I-180, DEC-SP4: a guessed format the project's own value fails is left
    // out, and said, so the first `validate` after this stays green. On
    // stderr: with `--stdout`, stdout is TOML only (DEC-SP1).
    for (name, format) in &left_out {
        ui::warning(format!(
            "{name}: left out `format = \"{}\"` — the sample value is not {}",
            format_name(format),
            format.describe()
        ));
    }

    if stdout {
        print!("{}", render(&entries, GENERATED, with_hints, with_hints));
        return Ok(());
    }

    // ⚠️ The project's one `.evnx.toml` — the one in force, else a new one at
    // the git root — never `./.evnx.toml` beside a config loaded from above
    // (I-177, DEC-SP2).
    let path = config::project_file(Path::new("."));
    let shown = ui::short_path(&path);
    let written = write_into(&path, &entries, merge, with_hints)?;

    if written == 0 {
        ui::success(format!(
            "every variable is already declared in [vars] — {shown} unchanged"
        ));
        return Ok(());
    }
    if merge && written < entries.len() {
        ui::success(format!(
            "added {written} variable(s) to {shown}; {} already declared, kept as they are",
            entries.len() - written
        ));
    } else {
        ui::success(format!("wrote {written} variable(s) to {shown}"));
    }
    if verbose {
        for e in &entries {
            if let Origin::Component(c) = &e.origin {
                println!("  {}  ({c})", e.name);
            }
        }
    }
    // ⚠️ Said plainly, because everything above is inference. A generated
    // `format` that is wrong turns a working project red on the next `validate`.
    ui::print_next_steps(&[
        "Read the generated entries — every field is a guess from your files",
        "Mark optional variables with `required = false`",
        "Commit .evnx.toml; it holds the contract",
    ]);
    ui::print_docs_hint(&docs::SPEC);
    Ok(())
}

/// Formats left out because the sample failed them, by variable.
type LeftOut = Vec<(String, Format)>;

/// The entry for `name` from a sample value, and the format left out if any.
fn entry(
    name: &str,
    sample: &str,
    required: bool,
    description: Option<String>,
) -> (VarSpec, Option<Format>) {
    let g = infer::guess(name, sample);
    let spec = VarSpec {
        required: Some(required),
        secret: g.secret.then_some(true),
        format: g.format,
        description,
        ..Default::default()
    };
    (spec, g.left_out)
}

/// Build entries from the component catalogue — `--with django,postgres`.
///
/// This is the higher-quality source: `VarMetadata` already carries `required`
/// and `description`, so nothing has to be guessed except the format.
fn from_components(ids: &[String]) -> Result<(Vec<Entry>, LeftOut)> {
    from_collection(&component::resolve(ids)?)
}

/// Entries for a resolved set of variables: [`from_components`]' half after
/// the catalogue lookup, shared with `init`'s contract (IN-15).
fn from_collection(
    collection: &crate::schema::models::VarCollection,
) -> Result<(Vec<Entry>, LeftOut)> {
    // The catalogue has no order of its own; alphabetical, as before.
    let mut names: Vec<&String> = collection.vars.keys().collect();
    names.sort();

    let mut out = Vec::new();
    let mut left_out = Vec::new();
    for name in names {
        let meta = &collection.vars[name];
        let (spec, dropped) = entry(
            name,
            &meta.example_value,
            meta.required,
            meta.description.clone(),
        );
        if let Some(f) = dropped {
            left_out.push((name.clone(), f));
        }
        let hints = hints::Hints {
            description: None,
            format: hints::suggested_format(name, &meta.example_value),
            required: None,
        };
        // ⚠️ From `meta.source`, not `component::declaring`. The resolver records
        // which of the components *the user named* contributed this variable;
        // `declaring` searches the whole catalogue and returns the first match,
        // which labelled DATABASE_URL "from NestJS" in a Django project.
        let origin = match &meta.source {
            VarSource::Framework(id) | VarSource::Service(id) | VarSource::Infrastructure(id) => {
                component::find(id)?
                    .map(|c| Origin::Component(c.display_name))
                    .unwrap_or_else(|| Origin::Component(id.clone()))
            }
            VarSource::BlueprintOverride => Origin::Project,
        };
        out.push(Entry {
            name: name.clone(),
            spec,
            origin,
            hints,
        });
    }
    Ok((out, left_out))
}

/// Build entries from `.env.example` (which names) and `.env` (what they look
/// like).
///
/// ⚠️ `.env.example` decides membership and `required`. Without a contract,
/// `validate` treats every template line as required; a generated contract
/// relaxes the lines that already give a default (`PORT=8080`,
/// `DEBUG=false`: WP-6 Q3, SPEC-2), because code reading them works with no
/// one setting them. Empty values and placeholders stay required.
///
/// The template's order is kept, so its grouping survives; a name only in the
/// environment file follows, `required = false`, with a comment saying so —
/// it used to be dropped without a word (I-183, DEC-SP9).
fn from_project(inputs: &Inputs) -> Result<(Vec<Entry>, LeftOut)> {
    let template = read(&inputs.example, inputs.example_named_by)?;
    let actual = read(&inputs.env, inputs.env_named_by)?;

    if template.is_empty() && actual.is_empty() {
        bail!(
            "found no variables in {} or {}.\n\
             \x20 Run `evnx init` first, or name the files with --env and --example.",
            inputs.example,
            inputs.env
        );
    }

    // Names from the template when there is one; otherwise from `.env`.
    let (names, extras): (Vec<&String>, Vec<&String>) = if template.is_empty() {
        (actual.keys().collect(), Vec::new())
    } else {
        (
            template.keys().collect(),
            actual
                .keys()
                .filter(|k| !template.contains_key(*k))
                .collect(),
        )
    };

    let mut out = Vec::new();
    let mut left_out = Vec::new();
    let only_in = Path::new(&inputs.env)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| inputs.env.clone());

    // From the template: required unless it gives a default (WP-6 Q3). From
    // the env file alone, with no template to say otherwise: required, as
    // before. Only in the env file beside a template: optional (DEC-SP9).
    let from_template = !template.is_empty();
    // The comment right above a template line is its description, offered
    // as a hint (never as a real field: a comment is not a contract).
    let template_text = std::fs::read_to_string(&inputs.example).unwrap_or_default();
    let comments = hints::template_comments(&template_text);
    let optional = hints::optional_by_comment(&template_text);
    let template_file = Path::new(&inputs.example)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| inputs.example.clone());
    for (name, required, extra) in names
        .into_iter()
        .map(|n| {
            let required = !from_template
                || (!optional.contains_key(n.as_str())
                    && infer::required(n, template.get(n).map(Secret::expose).unwrap_or("")));
            (n, required, false)
        })
        .chain(extras.into_iter().map(|n| (n, false, true)))
    {
        // A real value says more than a template placeholder, so prefer it.
        let sample = actual
            .get(name)
            .or_else(|| template.get(name))
            .map(Secret::expose)
            .unwrap_or("");
        let (spec, dropped) = entry(name, sample, required, None);
        if let Some(f) = dropped {
            left_out.push((name.clone(), f));
        }
        let hints = hints::Hints {
            description: comments.get(name.as_str()).map(|c| {
                (
                    c.clone(),
                    format!("from the comment above it in {template_file}"),
                )
            }),
            format: hints::suggested_format(name, sample),
            required: optional.get(name.as_str()).cloned(),
        };
        // ⚠️ No `# from <component>` comment here, deliberately.
        // `component::declaring` returns the **first** component in the
        // catalogue that declares a name, and common names like DATABASE_URL and
        // PORT are declared by many. Attributing one of them to whichever
        // framework happened to be iterated first produced comments like
        // "# from NestJS" in an Express project. When the user names the
        // components with --with, the attribution is real; here it is a guess
        // dressed as a fact.
        out.push(Entry {
            name: name.clone(),
            spec,
            // ⚠️ Where the name came from, not `required`: a template name
            // with a default (`PORT=8000`) is optional too, and was commented
            // "only in .env" although the template has it.
            origin: if extra {
                Origin::OnlyIn(only_in.clone())
            } else {
                Origin::Project
            },
            hints,
        });
    }
    Ok((out, left_out))
}

/// The variables in `path`, in file order. A file nobody named may be absent
/// and reads as empty; a named one must exist (I-182, DEC-SP8).
fn read(path: &str, named_by: Option<&str>) -> Result<Vars> {
    let parser = Parser::default();
    match named_by {
        Some(by) => Ok(parser
            .parse_file_or_hint(path, &format!("{path} was named by {by}; check the path."))?
            .vars),
        None if Path::new(path).exists() => Ok(parser
            .parse_file(path)
            .map_err(|e| crate::core::parser::with_bare_name_hint(path, e))?
            .vars),
        None => Ok(Default::default()),
    }
}

/// Render the `[vars]` block.
///
/// Hand-written rather than serialized so the output carries comments and a
/// stable field order. A spec is read by people.
const GENERATED: &str = "\n# ── Variable contract ───────────────────────────────────────────────\n\
     # Generated by `evnx spec init`. Every field below is inferred from this\n\
     # project's files — review it, then commit it.\n";

const MERGED: &str = "\n# Added by `evnx spec init --merge` — inferred from this project's\n\
     # files; review, then commit.\n";

fn render<'a>(
    entries: impl IntoIterator<Item = &'a Entry>,
    header: &str,
    with_hints: bool,
    help: bool,
) -> String {
    let mut s = String::from(header);
    if with_hints && help {
        s.push_str("#\n");
        s.push_str(hints::FIELDS_HELP);
    }
    for e in entries {
        let comment = match &e.origin {
            Origin::Component(c) => Some(format!("from {c}")),
            Origin::OnlyIn(file) => Some(format!("only in {file}")),
            Origin::Project => None,
        };
        s.push_str(&render_entry(
            &e.name,
            &e.spec,
            comment.as_deref(),
            with_hints.then_some(&e.hints),
        ));
    }
    s
}

/// One `[vars.NAME]` table — the one renderer, for `spec init` and the
/// writeback `add` uses. Field order: comment, description, required, format,
/// secret.
pub(crate) fn render_entry(
    name: &str,
    spec: &VarSpec,
    comment: Option<&str>,
    hints: Option<&hints::Hints>,
) -> String {
    let mut s = format!("\n[vars.{}]\n", crate::core::spec::toml_key(name));
    if let Some(c) = comment {
        s.push_str(&format!("# {c}\n"));
    }
    if let Some(d) = &spec.description {
        s.push_str(&format!("description = {}\n", toml_string(d)));
    }
    let required = spec.required.unwrap_or(true);
    match hints.and_then(|h| h.required.as_deref()) {
        Some(why) if !required => s.push_str(&format!(
            "required = false  # inferred: \"{}\" comment above\n",
            why.replace('"', "'")
        )),
        _ => s.push_str(&format!("required = {required}\n")),
    }
    if let Some(f) = &spec.format {
        s.push_str(&format!(
            "format = {}\n",
            toml_string(&hints::format_value(f))
        ));
    }
    match crate::commands::spec::infer::browser_prefix(&name.to_ascii_uppercase()) {
        Some(p) if spec.secret == Some(true) && hints.is_some() => s.push_str(&format!(
            "secret = true  # a secret under {p} ships to the browser: move it server-side\n"
        )),
        _ if spec.secret == Some(true) => s.push_str("secret = true\n"),
        _ => {}
    }
    if let Some(h) = hints {
        s.push_str(&hints::render(spec, h, toml_string));
    }
    s
}

fn format_name(f: &Format) -> String {
    match f {
        Format::Url => "url".into(),
        Format::Int => "int".into(),
        Format::Port => "port".into(),
        Format::Bool => "bool".into(),
        Format::Email => "email".into(),
        Format::Pattern(re) => re.as_str().to_string(),
    }
}

/// A TOML basic string, escaped.
fn toml_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Append entries to the project's `.evnx.toml`, creating it if it is not
/// there. Returns how many were written.
///
/// ⚠️ Appends rather than rewrites, so every other section, and every comment,
/// survives byte for byte.
///
/// Into a file that already has `[vars]`: refused, unless `merge` — then only
/// the names not yet declared are added (I-178, DEC-SP3).
///
/// ⛔ Nothing is written that does not parse: [`config::save`] checks, and a
/// failure leaves the file as it was (I-179).
fn write_into(path: &Path, entries: &[Entry], merge: bool, with_hints: bool) -> Result<usize> {
    write_into_with(path, entries, merge, GENERATED, MERGED, with_hints)
}

/// [`write_into`] with the comment block the caller's entries go under.
fn write_into_with(
    path: &Path,
    entries: &[Entry],
    merge: bool,
    generated: &str,
    merged: &str,
    with_hints: bool,
) -> Result<usize> {
    let existing = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e).with_context(|| format!("Failed to read {}", path.display())),
    };

    let parsed: toml::Table = existing.parse().with_context(|| {
        format!(
            "{} does not parse; fix it before adding to it — nothing was written",
            path.display()
        )
    })?;
    let declared: Vec<String> = parsed
        .get("vars")
        .and_then(toml::Value::as_table)
        .map(|t| t.keys().cloned().collect())
        .unwrap_or_default();

    let has_vars = config::has_vars_section(&existing);
    if has_vars && !merge {
        return Err(crate::core::verdict::stopped(format!(
            "{} already has a [vars] section.\n\
             \x20 Pass --merge to add only the variables it does not declare yet;\n\
             \x20 existing entries are kept as they are.",
            ui::short_path(path)
        )));
    }

    let new: Vec<&Entry> = entries
        .iter()
        .filter(|e| !declared.contains(&e.name))
        .collect();
    if new.is_empty() {
        return Ok(0);
    }

    let mut out = existing;
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    // The fields block once per file, not once per run that adds to it.
    let help = !hints::has_fields_help(&out);
    out.push_str(&render(
        new.iter().copied(),
        if has_vars { merged } else { generated },
        with_hints,
        help,
    ));

    let written = config::save(path, &out)?;
    // A symlinked config is written through to its target, and said (DEC-SP13).
    crate::core::safe_write::report(&written);
    Ok(new.len())
}

/// The comment above the `[vars]` entries `evnx init` writes.
const INIT_GENERATED: &str = "\n# ── Variable contract ───────────────────────────────────────────────\n\
     # Written by `evnx init` for the variables it set up: `evnx validate`\n\
     # checks the project against it. Review it, then commit it.\n";

/// `[vars]` for the variables `init` set up, written into the `.evnx.toml` at
/// `path` — created when it does not exist, appended to when it has no
/// `[vars]` yet (IN-15, DQ-18, DQ-27). Returns the names written.
///
/// ⚠️ The same entries `spec init --with` writes (catalogue `required` and
/// `description`, a format only when the sample fits, `secret` by the strict
/// name rule) through the same writer, so the contract does not depend on
/// which command made it. With nothing to declare, an empty `[vars]` is
/// written: the project has a contract, and `evnx add` records into it.
/// A file that already has `[vars]` is `writeback::record`'s, not this.
pub(crate) fn contract_into(
    path: &Path,
    vars: &crate::schema::models::VarCollection,
) -> Result<Declared> {
    let (entries, left_out) = from_collection(vars)?;
    for (name, format) in &left_out {
        ui::warning(format!(
            "{name}: left out `format = \"{}\"` in [vars] — the sample value is not {}",
            format_name(format),
            format.describe()
        ));
    }
    if entries.is_empty() {
        let existing = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e).with_context(|| format!("Failed to read {}", path.display())),
        };
        if config::has_vars_section(&existing) {
            return Ok(Declared::default());
        }
        let mut out = existing;
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(INIT_GENERATED);
        out.push_str("\n[vars]\n");
        out.push_str(&modal_stub(&out, vars).unwrap_or_default());
        let written = config::save(path, &out)?;
        crate::core::safe_write::report(&written);
        return Ok(Declared::default());
    }
    let declared = Declared {
        names: entries.iter().map(|e| e.name.clone()).collect(),
        secret: entries
            .iter()
            .filter(|e| e.spec.secret == Some(true))
            .count(),
        with_format: entries.iter().filter(|e| e.spec.format.is_some()).count(),
    };
    let with_hints = hints::enabled(path.parent().unwrap_or(Path::new(".")));
    write_into_with(path, &entries, true, INIT_GENERATED, MERGED, with_hints)?;
    let text = std::fs::read_to_string(path)?;
    if let Some(stub) = modal_stub(&text, vars) {
        config::save(path, &(text + &stub))?;
    }
    Ok(declared)
}

/// What [`contract_into`] declared: the names, and how many of them it marked
/// secret or gave a format, so `init` can say what it guessed.
#[derive(Debug, Default)]
pub(crate) struct Declared {
    pub names: Vec<String>,
    pub secret: usize,
    pub with_format: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_are_escaped_so_a_description_cannot_break_the_file() {
        assert_eq!(toml_string(r#"say "hi""#), r#""say \"hi\"""#);
        assert_eq!(toml_string("a\\b"), r#""a\\b""#);
        assert_eq!(toml_string("line\nbreak"), r#""line\nbreak""#);
    }

    #[test]
    fn rendered_output_parses_back_as_a_spec() {
        let e = [
            Entry {
                name: "DATABASE_URL".to_string(),
                spec: VarSpec {
                    required: Some(true),
                    secret: Some(true),
                    format: Some(Format::Url),
                    description: Some(r#"Postgres "primary""#.into()),
                    ..Default::default()
                },
                origin: Origin::Component("PostgreSQL".into()),
                hints: Default::default(),
            },
            Entry {
                name: "MAX_RETRIES".to_string(),
                spec: VarSpec {
                    required: Some(false),
                    format: Some(Format::Int),
                    ..Default::default()
                },
                origin: Origin::OnlyIn(".env".into()),
                hints: Default::default(),
            },
        ];

        let rendered = render(&e, GENERATED, true, true);

        #[derive(serde::Deserialize)]
        struct W {
            vars: crate::core::spec::Spec,
        }
        let back: W = toml::from_str(&rendered)
            .unwrap_or_else(|err| panic!("rendered output does not parse: {err}\n{rendered}"));

        assert_eq!(back.vars["DATABASE_URL"].format, Some(Format::Url));
        assert_eq!(back.vars["DATABASE_URL"].secret, Some(true));
        assert_eq!(
            back.vars["DATABASE_URL"].description.as_deref(),
            Some(r#"Postgres "primary""#)
        );
        assert!(!back.vars["MAX_RETRIES"].is_required());
        // `secret` is left unstated rather than written as false — see core::spec.
        assert_eq!(back.vars["MAX_RETRIES"].secret, None);
        assert!(
            rendered.contains("[vars.MAX_RETRIES]\n# only in .env\n"),
            "{rendered}"
        );
    }

    #[derive(serde::Deserialize)]
    struct Back {
        vars: crate::core::spec::Spec,
    }

    fn api_url_entry() -> Entry {
        Entry {
            name: "API_URL".to_string(),
            spec: VarSpec {
                required: Some(true),
                ..Default::default()
            },
            origin: Origin::Project,
            hints: hints::Hints {
                description: Some((
                    "Where the API lives".into(),
                    "from the comment above it".into(),
                )),
                format: hints::suggested_format("API_URL", ""),
                required: None,
            },
        }
    }

    #[test]
    fn hints_are_comments_and_change_nothing_left_as_they_are() {
        let rendered = render(&[api_url_entry()], GENERATED, true, true);
        let back: Back = toml::from_str(&rendered).unwrap();
        let v = &back.vars["API_URL"];
        assert_eq!(
            (v.format.as_ref(), v.secret, v.description.as_deref()),
            (None, None, None)
        );
        assert!(v.environments.is_none());
        assert!(rendered.contains(hints::FIELDS_HELP), "{rendered}");
        for line in [
            "# description = \"Where the API lives\"",
            "# format = \"url\"",
            "# secret = true",
            "# environments = [\"production\"]",
        ] {
            assert!(rendered.contains(line), "{line} missing:\n{rendered}");
        }
    }

    #[test]
    fn every_suggestion_uncommented_means_what_its_note_says() {
        let rendered = render(&[api_url_entry()], GENERATED, true, true);
        let uncommented: String = rendered
            .lines()
            .map(|l| match l.strip_prefix("# ") {
                Some(rest)
                    if ["description =", "format =", "secret =", "environments ="]
                        .iter()
                        .any(|k| rest.starts_with(k)) =>
                {
                    rest.split("  #").next().unwrap().trim_end().to_string()
                }
                _ => l.to_string(),
            })
            .collect::<Vec<_>>()
            .join("\n");
        let back: Back =
            toml::from_str(&uncommented).unwrap_or_else(|e| panic!("{e}\n{uncommented}"));
        let v = &back.vars["API_URL"];
        assert_eq!(v.format, Some(Format::Url));
        assert_eq!(v.secret, Some(true));
        assert_eq!(v.description.as_deref(), Some("Where the API lives"));
        // Never `[]`: an empty list would make the variable apply nowhere.
        assert_eq!(
            v.environments.as_deref(),
            Some(&["production".to_string()][..])
        );
    }

    #[test]
    fn with_nothing_to_suggest_the_format_line_does_not_parse_if_uncommented() {
        let mut e = api_url_entry();
        e.hints.format = None;
        let rendered = render(&[e], GENERATED, true, true);
        let line = rendered
            .lines()
            .find(|l| l.starts_with("# format ="))
            .expect("a format line");
        let bare = line
            .strip_prefix("# ")
            .unwrap()
            .split("  #")
            .next()
            .unwrap();
        assert!(toml::from_str::<toml::Table>(bare).is_err(), "{bare}");
    }

    #[test]
    fn no_hints_writes_only_the_real_fields() {
        let rendered = render(&[api_url_entry()], GENERATED, false, false);
        assert!(!rendered.contains("# format"), "{rendered}");
        assert!(!rendered.contains(hints::FIELDS_HELP), "{rendered}");
    }

    #[test]
    fn real_fields_get_no_hint() {
        let mut e = api_url_entry();
        e.spec.format = Some(Format::Url);
        e.spec.secret = Some(true);
        e.spec.description = Some("set".into());
        let rendered = render(&[e], GENERATED, true, true);
        assert!(!rendered.contains("# format ="), "{rendered}");
        assert!(!rendered.contains("# secret ="), "{rendered}");
        assert!(!rendered.contains("# description ="), "{rendered}");
        assert!(rendered.contains("# environments = "), "{rendered}");
    }
}
