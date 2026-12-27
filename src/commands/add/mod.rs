//! Add command: Append environment variables to existing .env files.
//!
//! Subcommands:
//! - `service <id>`    — Add variables for a service (e.g., postgresql)
//! - `framework <id>`  — Add variables for a framework (e.g., django)
//! - `blueprint <id>`  — Add variables from a stack blueprint
//! - `custom`          — Interactive custom variable addition
//! - `import <file>`   — Many variables from one file (.env, INI, JSON, YAML, CSV, …)

use anyhow::{Result, bail};
use colored::*;
use std::path::Path;

pub mod blueprint;
pub mod custom;
pub mod framework;
pub mod import;
pub mod report;
pub mod service;
pub mod shared;
use crate::{
    docs,
    utils::ui::{glyph, print_docs_hint, print_header, print_next_steps},
};
use shared::Mode;

/// Everything `evnx add` takes besides the subcommand.
pub struct Options {
    pub path: String,
    pub yes: bool,
    pub list: bool,
    pub dry_run: bool,
    pub json: bool,
    pub verbose: bool,
    /// `--env-name` (RM-17).
    pub env_name: Option<String>,
    /// `--example` (FLD-4).
    pub example: Option<String>,
    /// `--no-template` (ADD-3).
    pub no_template: bool,
}

/// Main entry point for `evnx add`
pub fn run(target: Option<crate::cli::AddTarget>, opts: Options) -> Result<()> {
    if opts.list {
        if target.is_some() {
            bail!(
                "--list takes no subcommand: it lists every id. Run `evnx add --list` on its own."
            );
        }
        return list();
    }
    let Some(target) = target else {
        bail!(
            "choose what to add: `evnx add service <id>`, `framework <id>`, \
             `blueprint <id>` or `custom`.\n\nEvery id: evnx add --list"
        );
    };
    // `--json` never asks: a question would land in the middle of the
    // document a script is about to parse.
    if opts.json && !opts.yes && !opts.dry_run {
        return Err(crate::core::verdict::usage(
            "--json needs --yes or --dry-run: it never asks.",
        ));
    }
    if opts.json {
        // Headers, hints and result lines would share stdout with the JSON.
        crate::utils::ui::set_quiet(true);
    }
    let mode = Mode {
        yes: opts.yes,
        dry_run: opts.dry_run,
        json: opts.json,
        verbose: opts.verbose,
        env_name: opts.env_name.clone(),
        example: opts.example.clone(),
        no_template: opts.no_template,
    };
    shared::check_new_env_name(Path::new(&opts.path), &mode)?;
    if !opts.json {
        if let Some(line) = shared::resolved(Path::new(&opts.path), &mode)?.line(opts.verbose) {
            crate::utils::ui::files_line(&line, crate::utils::ui::is_quiet());
        }
    }

    if mode.interactive() {
        print_header(
            "evnx add",
            Some("Add environment variables to existing .env files"),
        );
    }

    let output_path = Path::new(&opts.path);
    match &target {
        crate::cli::AddTarget::Service { service } => refuse_empty(service, "component")?,
        crate::cli::AddTarget::Framework { framework, .. } => refuse_empty(framework, "framework")?,
        crate::cli::AddTarget::Blueprint { blueprint } => refuse_empty(blueprint, "blueprint")?,
        _ => {}
    }

    let outcome = match target {
        crate::cli::AddTarget::Service { service } => {
            service::handle(service.as_deref(), &opts.path, &mode)?
        }
        crate::cli::AddTarget::Framework {
            language,
            framework,
        } => framework::handle(
            language.as_deref(),
            framework.as_deref(),
            output_path,
            &mode,
        )?,
        crate::cli::AddTarget::Blueprint { blueprint } => {
            blueprint::handle(blueprint.as_deref(), output_path, &mode)?
        }
        crate::cli::AddTarget::Custom {
            vars,
            desc,
            category,
            required,
            optional,
            file,
        } => custom::handle(
            output_path,
            custom::Args {
                vars,
                desc,
                category,
                required,
                optional,
                from_file: file.request(),
            },
            &mode,
        )?,
        crate::cli::AddTarget::Import {
            file,
            from,
            section,
            only,
            exclude,
        } => import::handle(
            output_path,
            import::Args {
                file,
                from: from.map(|f| f.format()),
                section,
                only,
                exclude,
            },
            &mode,
        )?,
    };

    // Next steps only after a write: they used to follow "Aborted." (N-12).
    // "Replace placeholder values" only when a name went in without a value of
    // its own; after `add custom NAME=value` there is nothing to replace.
    if mode.interactive() && outcome == shared::Outcome::WrittenWithValues {
        print_next_steps(&[
            "Run 'evnx validate' to check for issues",
            "Use 'evnx add' again to add more variables, 'evnx remove' to take one out",
        ]);
    } else if mode.interactive() && outcome == shared::Outcome::Written {
        let edit = format!(
            "Edit {} and replace placeholder values",
            shared::env_file_of(output_path, &mode)
        );
        print_next_steps(&[
            &edit,
            "Run 'evnx validate' to check for issues",
            "Use 'evnx add' again to add more variables, 'evnx remove' to take one out",
        ]);
    }
    if !mode.json {
        print_docs_hint(&docs::ADD);
    }
    Ok(())
}

fn none_given(what: &str) -> anyhow::Error {
    anyhow::anyhow!("no {what} given.\n\nGive one, or list them all: evnx add --list")
}

/// An id that is there but blank, as a script's unset variable gives
/// (`add service "$ID"`).
///
/// ⚠️ Fa10-a: `add framework ""` panicked, and `add service ""` said "Nothing
/// to add" with exit 0.
fn refuse_empty(id: &Option<String>, what: &str) -> Result<()> {
    match id {
        Some(id) if id.trim().is_empty() => Err(none_given(what)),
        _ => Ok(()),
    }
}

/// `evnx add --list`: every id `add` takes (I-026, 7a). The catalogue is the
/// one `init --list-components` prints, from the same function, so the two
/// cannot drift (7f); blueprints follow.
fn list() -> Result<()> {
    crate::commands::init::components::print_catalogue()?;
    println!("\n  {}", "BLUEPRINT".bold());
    for (id, name) in crate::schema::loader::list_blueprints() {
        println!("    {:<24} {}", id, name.dimmed());
    }
    println!(
        "\n  {}  evnx add service {}   evnx add blueprint {}\n",
        glyph::ARROW.dimmed(),
        "postgresql".dimmed(),
        "t3_modern".dimmed()
    );
    Ok(())
}

/// Pick one item in a terminal, when no id was given (I-026, 7a). Without a
/// terminal, or under `--yes`, `--dry-run` or `--json`, there is no one to
/// ask: say where the ids are instead. `None`: the user pressed Esc.
pub(crate) fn pick(mode: &Mode, what: &str, items: &[(String, String)]) -> Result<Option<String>> {
    if !mode.interactive() || !crate::utils::term::interactive() {
        return Err(none_given(what));
    }
    let labels: Vec<String> = items
        .iter()
        .map(|(id, name)| format!("{name}  ({id})"))
        .collect();
    let picked = dialoguer::Select::with_theme(&crate::utils::prompt::MENU)
        .with_prompt(format!("Which {what}?"))
        .items(&labels)
        .default(0)
        .max_length(15)
        .interact_opt()?;
    Ok(picked.map(|i| items[i].0.clone()))
}
