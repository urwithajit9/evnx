//! Interactive project setup — generates .env.example.
//!
//! Implements breadth-first selection:
//! 1. Choose mode: Blank / Blueprint / Architect
//! 2. If Blueprint: select pre-combined stack
//! 3. If Architect: step through language → framework → services → infra
//! 4. Generate .env.example and .env with deduplicated, categorized variables

use crate::{
    docs,
    utils::ui::{print_docs_hint, print_header, print_next_steps},
};
use anyhow::Result;
use colored::*;
use dialoguer::Select;
use std::path::Path;

mod adopt;
mod architect;
mod blank;
mod blueprint;
pub(crate) mod components;
mod contract;
pub(crate) mod detect;
mod report;
pub(crate) mod shared;
mod source;
pub(crate) use source::SKIP_DIRS;

pub use shared::{WriteOptions, target_config, write_env_files};

/// What `evnx init` was asked for.
pub struct InitOptions {
    pub path: String,
    pub yes: bool,
    pub force: bool,
    pub blueprint: Option<String>,
    pub with: Vec<String>,
    pub list_components: bool,
    /// `--list-blueprints` (E5).
    pub list_blueprints: bool,
    pub detect_flag: bool,
    pub from_source: bool,
    pub verbose: bool,
    pub config: crate::core::config::Config,
    pub dry_run: bool,
    pub json: bool,
    pub env_name: Option<String>,
    pub here: bool,
    pub no_contract: bool,
}

/// Main entry point for `evnx init`
///
/// # `--yes` means Blank
///
/// It used to mean Blueprint, on the reasoning that a populated template is the
/// friendlier default. Two things make that wrong for a non-interactive run.
/// It picked `blueprints[0]` out of a `HashMap`, so the stack it chose changed on
/// every invocation — six runs in one empty directory produced Laravel, Next.js,
/// Laravel, Go, Rust and MERN. And even made deterministic, guessing *someone
/// else's* stack in a Python project is a worse failure than writing nothing:
/// `--yes` is the flag a CI script reaches for, and the only defensible default
/// for a tool that has not been told the stack is an empty scaffold.
///
/// A blueprint is still available non-interactively — by name:
/// `evnx init --yes --blueprint t3_modern`.
pub fn run(options: InitOptions) -> Result<()> {
    shared::handle_interrupt();
    let InitOptions {
        path,
        yes,
        force,
        blueprint,
        with,
        list_components,
        list_blueprints,
        detect_flag,
        from_source,
        verbose,
        config,
        dry_run,
        json,
        env_name,
        here,
        no_contract,
    } = options;
    // ⚠️ Before the header and before any project is touched. Listing is a
    // question about evnx, not about this directory — it has to work with no
    // project, no prompt and no side effects, because it is what the "unknown
    // component" error tells people to run.
    if list_components {
        return components::list(json);
    }
    if list_blueprints {
        return self::blueprint::list(json);
    }

    // `--json` never asks, as for `add`: a question would land in the middle
    // of the document a script is about to parse (IN-16).
    if json && !yes && !dry_run {
        return Err(crate::core::verdict::usage(
            "--json needs --yes or --dry-run: it never asks.",
        ));
    }
    if json {
        // Headers, hints and result lines would share stdout with the JSON.
        crate::utils::ui::set_quiet(true);
    }
    // No confirmation under --dry-run or --json: the plan is printed instead
    // of asked about. A menu still asks under --dry-run when nothing was named.
    let no_questions = yes || json;

    // Before anything else reads the folder or the name (E1j, E1h).
    check_folder(Path::new(&path))?;
    check_env_name(Path::new(&path), env_name.as_deref())?;

    // Source scanning answers a different question from the rest of `init`: not
    // "what stack is this?" but "what does this code read?". It runs before the
    // mode selection because it replaces it entirely.
    // The folder init writes to: its template (DQ-28) and the config `main`
    // loaded for it (I-298).
    crate::core::resolve::confirm_new_env_name(
        Path::new(&path),
        env_name.as_deref(),
        yes,
        dry_run,
        json,
    )?;
    let mut target =
        shared::Target::new(Path::new(&path), config, verbose)?.with_env_name(env_name)?;
    target.here = here;
    target.no_contract = no_contract;

    // Said before the banner: a stack or component that does not exist is an
    // argument problem, not a run that started and failed (WP-10).
    // F12-a, F12-b: `T3_MODERN` and `T3 Turbo` mean `t3_modern`.
    let blueprint = blueprint.map(|b| {
        crate::schema::loader::resolve_blueprint(&b)
            .map(str::to_string)
            .unwrap_or(b)
    });
    check_choices(&with, blueprint.as_deref())?;
    // `--with nextjs,` and `--with " nextjs"`: the names, without the empty
    // items and the spaces, so "from 1 component" counts what was named.
    let with: Vec<String> = with
        .iter()
        .map(|w| w.trim().to_string())
        .filter(|w| !w.is_empty())
        .collect();

    if from_source {
        print_init_header(&target.root);
        let opts = WriteOptions {
            yes: yes || dry_run || json,
            force,
            dry_run,
            json,
        };
        return components::handle_from_source(&target, opts, verbose);
    }

    if verbose {
        println!("{}", "Running init in verbose mode".dimmed());
    }

    print_init_header(&target.root);

    // `--detect` accepts the proposal without asking, which is the same
    // no-prompt contract `--yes` carries everywhere else.
    let opts = WriteOptions {
        yes: yes || detect_flag || dry_run || json,
        force,
        dry_run,
        json,
    };

    // FLD-10: named env files and no default among them. Adoption comes
    // first, before detection proposes a stack over the top of them; only
    // when nothing else was asked for.
    if with.is_empty() && blueprint.is_none() && !detect_flag {
        let found = adopt::Found::in_dir(&target.root);
        if adopt::applies(&target, &found) {
            let choice = if no_questions || dry_run {
                adopt::Choice::Adopt
            } else if !shared::can_ask() {
                return Err(crate::core::verdict::stopped_needs_yes(format!(
                    "{}.\n\n\
                     This project already has env files. To record them in .evnx.toml \
                     (no env file is changed):\n  \
                     evnx init --yes\n\
                     To see what that writes first:\n  \
                     evnx init --dry-run",
                    shared::no_question_reason("there is no terminal to ask on")
                )));
            } else {
                adopt::ask(&target, &found)?
            };
            match choice {
                adopt::Choice::Adopt => {
                    adopt::handle(&target, opts, &found)?;
                    print_docs_hint(&docs::INIT);
                    return Ok(());
                }
                adopt::Choice::Nothing => {
                    shared::aborted();
                    print_docs_hint(&docs::INIT);
                    return Ok(());
                }
                adopt::Choice::Generate => {}
            }
        }
    }

    // ⚠️ Detection runs before the menu, and only when nothing was asked for
    // explicitly. `--with`, `--blueprint` and `--yes` all say what the user
    // wants; proposing something else over the top of that would be worse than
    // not detecting at all.
    //
    // Nothing detected falls through to exactly the menu that was there before,
    // so a project evnx cannot read is no worse off than it was.
    let detected = if with.is_empty() && blueprint.is_none() && (!no_questions || detect_flag) {
        detect::detect(&target.root).unwrap_or_default()
    } else {
        Vec::new()
    };

    // An explicit --with or --blueprint selects the mode; nothing left to ask.
    let mode = if !with.is_empty() {
        Mode::Components
    } else if blueprint.is_some() {
        Mode::Blueprint
    } else if detect_flag || !detected.is_empty() {
        Mode::Detected
    } else if no_questions {
        Mode::Blank
    } else {
        // ⚠️ Check before drawing the menu. dialoguer cannot run without a
        // terminal and says only "IO error: not a terminal" (twice, once from
        // each layer), which tells a CI job or an agent nothing about what to do
        // instead. The detected and from-source paths already refuse this way;
        // this was the one door that did not (I-014). Exit code 4 (D3). "A
        // terminal" means stdin and stderr, outside CI (I-299, DQ-30).
        if !shared::can_ask() {
            // E1c: under `--dry-run` every suggestion keeps `--dry-run`. They
            // dropped it, so copying one from a preview wrote files (F26-a).
            let dry = if dry_run { " --dry-run" } else { "" };
            let rows = [
                (format!("evnx init --yes{dry}"), "blank files"),
                (
                    format!("evnx init --yes{dry} --blueprint <id>"),
                    "a named stack (evnx init --list-blueprints)",
                ),
                (
                    format!("evnx init --yes{dry} --with <a,b,c>"),
                    "components (evnx init --list-components)",
                ),
                (
                    format!("evnx init --detect{dry}"),
                    "what the project's manifests declare",
                ),
                (
                    format!("evnx init --from-source{dry}"),
                    "the variables the code reads",
                ),
            ];
            let width = rows.iter().map(|(c, _)| c.len()).max().unwrap_or(0) + 4;
            let lines: Vec<String> = rows
                .iter()
                .map(|(c, d)| format!("  {c:<width$}{d}"))
                .collect();
            return Err(crate::core::verdict::stopped_needs_yes(format!(
                "{}.\n\nName what you want instead:\n{}",
                shared::no_question_reason("there is no terminal to show the menu on"),
                lines.join("\n")
            )));
        }

        // Esc or q: leave before anything is written, the same way every
        // other prompt in init now does.
        let Some(mode) = menu_mode()? else {
            shared::aborted();
            print_docs_hint(&docs::INIT);
            return Ok(());
        };
        mode
    };

    // Which `validate` the next steps name: plain when the env file init
    // writes is the one commands read, with `--env-name` when it is not
    // (E1d). Worked out before the run records a default.
    let validate_cmd = match target.env_name.as_deref() {
        Some(_)
            if shared::default_to_set(&target).is_none()
                && Some(target.env_file.as_str())
                    != target
                        .config
                        .defaults
                        .env_name
                        .as_deref()
                        .map(|n| format!(".env.{n}"))
                        .as_deref() =>
        {
            format!(
                "evnx validate --env-name {}",
                target.env_file.trim_start_matches(".env.")
            )
        }
        _ => "evnx validate".to_string(),
    };

    // Step 2: Route to handler
    let run_mode = |mode: Mode| -> Result<shared::Outcome> {
        Ok(match mode {
            Mode::Blank => blank::handle(&target, opts, verbose)?,
            Mode::Components => components::handle(&target, opts, verbose, &with)?,
            Mode::Detected => components::handle_detected(&target, opts, verbose, &detected)?,
            Mode::Blueprint => {
                self::blueprint::handle(&target, opts, verbose, blueprint.as_deref())?
            }
            Mode::Architect => architect::handle(&target, opts, verbose)?,
        })
    };
    let mut outcome = run_mode(mode)?;
    // E5 (F37-a): Esc in the Blueprint list or a step of Architect goes back
    // to the mode menu; it used to quit, and a wrong pick meant starting over.
    while outcome == shared::Outcome::Back {
        let Some(mode) = menu_mode()? else {
            shared::aborted();
            print_docs_hint(&docs::INIT);
            return Ok(());
        };
        outcome = run_mode(mode)?;
    }

    // ⚠️ "Next steps: Edit .env" only when something was written. It used to
    // print after "Aborted." and after the user kept their own template, both
    // times about a `.env` that did not exist (I-013, N-01). Exit code is 0 in
    // all three cases (DQ-3).
    if outcome == shared::Outcome::Written {
        // GEN-7: "replace placeholder values" in a file with none.
        let empty = crate::commands::add::shared::read_assignments(&target.template_path())
            .ok()
            .flatten()
            .is_none_or(|m| m.is_empty());
        print_next_steps_ui(
            &target.root,
            target.template_name(),
            &target.env_file,
            !target.no_contract,
            empty,
            &validate_cmd,
        );
        let template = std::fs::read_to_string(target.template_path()).unwrap_or_default();
        if template.contains("MODAL_TOKEN_ID") {
            crate::say!(
                "  Modal: name the Secret under [targets.modal] in .evnx.toml, then evnx migrate --to modal"
            );
        }
    }
    print_docs_hint(&docs::INIT);
    Ok(())
}

/// Refuse a `-C/--dir` folder that does not exist (E1j).
///
/// ⚠️ It used to be created, silently, and set up: `evnx init -C apps/wbe` (a
/// typo for `apps/web`) left a new folder with a `.env` in it and exited 0
/// (F30-a). A folder to set up is one that exists, as for `git -C` and
/// `cargo -C`; the message gives the command that creates it.
fn check_folder(path: &Path) -> Result<()> {
    use crate::core::verdict::stopped;
    if path.is_dir() {
        return Ok(());
    }
    let shown = path.display();
    if path.exists() {
        return Err(stopped(format!(
            "'{shown}' is a file, not a folder.\n\n\
             Set up the folder it is in instead:\n  evnx init --dir {}",
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map_or(".".to_string(), |p| p.display().to_string())
        )));
    }
    Err(stopped(format!(
        "folder '{shown}' does not exist: check the path, or create it first.\n\n\
         To create it and set it up:\n  mkdir -p {quoted} && evnx init --dir {quoted}",
        quoted = shell_word(&shown.to_string())
    )))
}

/// `--env-name` takes a name, not a path (E1h).
///
/// ⚠️ The shared check said "for a file elsewhere use --env ../x", and `init`
/// has no `--env`: the suggestion ended in a second error, whose own tip
/// pointed back at `--env-name` (F28-b). For init the folder is `--dir`. Every
/// other refusal of the name is the shared one, ended the way init's own
/// refusals end (E4).
fn check_env_name(dir: &Path, name: Option<&str>) -> Result<()> {
    use crate::core::verdict::stopped;
    let Some(name) = name else { return Ok(()) };
    let trimmed = name.trim();
    if trimmed.contains('/') || trimmed.contains('\\') {
        let as_path = Path::new(trimmed);
        let env = as_path
            .file_name()
            .map(|n| n.to_string_lossy().trim_start_matches(".env.").to_string())
            .filter(|n| !n.is_empty() && n != ".." && n != ".")
            .unwrap_or_else(|| "<name>".to_string());
        let parent = as_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let folder = if dir == Path::new(".") {
            parent.to_path_buf()
        } else {
            dir.join(parent)
        };
        return Err(stopped(format!(
            "--env-name takes an environment name such as 'prod', not a path.\n\n\
             To set up another folder, name it with --dir:\n  \
             evnx init --dir {} --env-name {env}",
            shell_word(&folder.display().to_string())
        )));
    }
    crate::core::env_name::file_name(Some(name))
        .map(|_| ())
        .map_err(|e| stopped(format!("{e:#}")))
}

/// `s` as one shell word: quoted when it holds anything a shell would split or
/// expand.
fn shell_word(s: &str) -> String {
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./~+:@%".contains(c))
    {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', r"'\''"))
    }
}

/// Refuse a `--blueprint` or `--with` that names nothing evnx knows, before
/// anything is printed. The messages are the ones the mode handlers give.
fn check_choices(with: &[String], blueprint: Option<&str>) -> Result<()> {
    use crate::core::verdict::stopped;
    // E1e: `--with ""` and `--with " "` named no component, and went on to
    // write a blank project with "0 variables from 1 component" (F14-a). A
    // script that passes `--with "$COMPONENTS"` with the variable unset must
    // get an error, not an empty set-up. Empty items beside real ones
    // (`nextjs,`) are still dropped.
    if !with.is_empty() && with.iter().all(|w| w.trim().is_empty()) {
        return Err(crate::core::verdict::stopped(
            "--with needs at least one component name.\n\n\
             Name them:\n  evnx init --with nextjs,postgresql\n\
             See them all:\n  evnx init --list-components",
        ));
    }
    // E4 (F12-d, F28-c): these end with the stop line every init refusal
    // shares; they were usage errors with no word that nothing was written.
    if let Some(id) = blueprint {
        // F12-c: an empty id is a missing one, not an unknown one with six
        // unrelated "did you mean" ids.
        if id.trim().is_empty() {
            return Err(stopped(
                "--blueprint needs an id.\n\nSee them all:\n  evnx init --list-blueprints",
            ));
        }
        if crate::schema::loader::get_blueprint(id).is_none() {
            if crate::schema::component::find(id)?.is_some() {
                return Err(stopped(format!("{id} is a component: use --with {id}")));
            }
            return Err(stopped(crate::schema::loader::unknown_blueprint(id)));
        }
    }
    for id in with {
        let id = id.trim();
        if crate::schema::component::find(id)?.is_none()
            && crate::schema::loader::get_blueprint(id).is_some()
        {
            return Err(stopped(format!(
                "{id} is a blueprint: use --blueprint {id}"
            )));
        }
    }
    if !with.is_empty() {
        crate::schema::component::resolve(with).map_err(|e| {
            // F14-c: "Failed to resolve components:" read like an internal
            // failure; the message is the unknown name and its near matches.
            stopped(format!("{e:#}"))
        })?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
    Blank,
    /// An explicit component list: `--with nextjs,postgresql`.
    Components,
    /// What the project already declares, proposed for confirmation.
    Detected,
    /// A named stack, which is a shorthand for a component list.
    Blueprint,
    Architect,
}

/// The mode menu; `None` when it was cancelled (Esc or q).
fn menu_mode() -> Result<Option<Mode>> {
    let modes = [
        "Blank      — create empty .env files",
        "Blueprint  — use a pre-configured stack",
        "Architect  — build a custom stack",
    ];
    let selection = Select::with_theme(&crate::utils::prompt::MENU)
        .with_prompt("How do you want to start?")
        .items(&modes)
        // Blank, not Blueprint (DQ-6). Enter-Enter used to write a 27-variable
        // T3 stack into whatever directory this was run in.
        .default(0)
        .interact_opt()?;
    Ok(selection.map(|s| match s {
        1 => Mode::Blueprint,
        2 => Mode::Architect,
        _ => Mode::Blank,
    }))
}

fn print_init_header(root: &Path) {
    print_header(
        "evnx init",
        Some("Set up environment variables for your project"),
    );
    // F30-c: with --dir the "Created .env.example" lines name no folder; one
    // line says where they are.
    if root != Path::new(".") && !root.as_os_str().is_empty() && !crate::utils::ui::is_quiet() {
        eprintln!("  folder    {}\n", root.display());
    }
}

fn print_next_steps_ui(
    dir: &Path,
    template: &str,
    env_file: &str,
    contract: bool,
    empty: bool,
    validate: &str,
) {
    // E4 (F06-a, F30-b): steps that run where the user is. With --dir every
    // command names the folder; `evnx add` appears once; `.gitignore` is in
    // the commit step, since teammates are only protected once it is pushed;
    // the contract's explanation is part of that step, not a step of its own.
    let elsewhere = dir != Path::new(".") && !dir.as_os_str().is_empty();
    let at = if elsewhere {
        format!(" --dir {}", shell_word(&dir.display().to_string()))
    } else {
        String::new()
    };
    // `validate` has no --dir: it reads the folder it runs in. Found by the
    // replay of the manual pass (T28): "evnx validate --dir a" was an error.
    let validate = if elsewhere {
        format!(
            "Check it: cd {} && {validate}",
            shell_word(&dir.display().to_string())
        )
    } else {
        format!("Check it: {validate}")
    };
    let edit = if empty {
        format!("Add variables: evnx add custom NAME=value{at} (or evnx add{at} for a menu)")
    } else {
        format!(
            "Fill in the placeholder values in {env_file}: {}",
            crate::commands::fill::command_for(Some(dir), env_file)
        )
    };
    let shown = |f: &str| {
        if elsewhere {
            dir.join(f).display().to_string()
        } else {
            f.to_string()
        }
    };
    let commit = if contract {
        format!(
            "Commit {}, {} and {} (the contract validate checks; --no-contract skips it); never commit {}",
            shown(template),
            shown(".gitignore"),
            shown(".evnx.toml"),
            shown(env_file)
        )
    } else {
        format!(
            "Commit {} and {}; never commit {}",
            shown(template),
            shown(".gitignore"),
            shown(env_file)
        )
    };
    let mut steps = vec![edit, commit, validate];
    if !empty {
        steps.push(format!("Add more later: evnx add{at}"));
    }
    let steps: Vec<&str> = steps.iter().map(String::as_str).collect();
    print_next_steps(&steps);
}
