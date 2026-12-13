use anyhow::{Context, Result};
use colored::*;
use dialoguer::Select;

use super::shared::{Outcome, Target, WriteOptions, aborted, write};
use crate::schema::{component, formatter, loader};
use crate::utils::ui::{print_header, print_preview_header, success};

/// Handle Blueprint mode: use `requested` when given, otherwise ask.
///
/// # Why an explicit id matters
///
/// The non-interactive path used to take `blueprints[0]`, and the blueprint list
/// came out of a `HashMap` — so `evnx init --yes` chose a *different* stack on
/// every run. The ordering is fixed now (see `schema::models::Ordered`), but a
/// positional default is still the wrong contract for a script: "whatever happens
/// to be first" silently changes meaning the day a blueprint is added. A script
/// that wants a stack should name it.
pub fn handle(
    target: &Target,
    opts: WriteOptions,
    verbose: bool,
    requested: Option<&str>,
) -> Result<Outcome> {
    if !opts.yes {
        print_header("Blueprint Mode", Some("Select a pre-configured stack"));
    }
    let blueprints = loader::list_blueprints();

    if blueprints.is_empty() {
        return Err(anyhow::anyhow!("No blueprints available in schema"));
    }

    let selected_id = match requested {
        Some(id) => {
            if loader::get_blueprint(id).is_none() {
                // A component named where a stack was expected says which flag
                // takes it (I-235); anything else gets the near match and the
                // full list, which is how people discover the ids (I-001).
                if crate::schema::component::find(id)?.is_some() {
                    return Err(crate::core::verdict::stopped(format!(
                        "{id} is a component: use --with {id}"
                    )));
                }
                // E4 (F12-d): a plain `Error:` line, with no word that nothing
                // was written; now the line every init stop shares.
                return Err(crate::core::verdict::stopped(loader::unknown_blueprint(id)));
            }
            id
        }
        None if opts.yes => {
            return Err(crate::core::verdict::stopped(format!(
                "Blueprint mode needs a blueprint when there is nobody to ask.\n\n\
                 Pass one explicitly:\n  evnx init --yes --blueprint <ID>\n\n\
                 Available blueprints:\n{}",
                blueprints
                    .iter()
                    .map(|(bid, name)| format!("  {bid:<22} {name}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            )));
        }
        None => {
            let display_items: Vec<String> = blueprints
                .iter()
                .map(|(id, name)| {
                    let bp = loader::get_blueprint(id).unwrap();
                    format!("{}\n   {}", name.bold(), bp.description.dimmed())
                })
                .collect();

            let Some(selection) = Select::with_theme(&crate::utils::prompt::MENU)
                .with_prompt("Choose a stack blueprint")
                .items(&display_items)
                .default(0)
                .interact_opt()?
            else {
                return Ok(aborted()); // Esc or q
            };
            blueprints[selection].0
        }
    };

    let blueprint = loader::get_blueprint(selected_id)
        .context(format!("Blueprint '{}' not found", selected_id))?;

    if verbose {
        println!(
            "{} Resolving blueprint: {} ({})",
            "[DEBUG]".dimmed(),
            blueprint.name,
            selected_id
        );
    }

    // ⚠️ Resolved through the component catalogue, not `resolve_blueprint`.
    //
    // A blueprint *is* a component list — `t3_modern` is
    // `nextjs, postgresql, clerk, aws_s3, stripe, github_actions, vercel` — and
    // routing it through the same path makes that structural rather than merely
    // true. `schema::component::tests::a_blueprint_is_exactly_its_component_list`
    // asserts the two agree for every blueprint.
    //
    // It also closes a fail-open: `resolve_blueprint` used `if let Some(…)` with
    // no `else`, so a typo in `schema.json` silently dropped that component's
    // variables. Here an unresolvable name is an error.
    let mut names = vec![blueprint.components.framework.clone()];
    names.extend(blueprint.components.services.iter().cloned());
    names.extend(blueprint.components.infrastructure.iter().cloned());

    let vars = component::resolve(&names).with_context(|| {
        format!("Blueprint '{selected_id}' references a component that is not in the schema")
    })?;

    // Show preview
    // println!("\n{}", "📋 Preview:".bold());
    // println!("{}", formatter::generate_preview(&vars).dimmed());
    // Preview section
    if !opts.yes {
        print_preview_header(); // 📋 Preview:
        println!("{}", formatter::generate_preview(&vars).dimmed());
    }

    if !opts.yes {
        super::shared::require_terminal(&format!("evnx init --blueprint {selected_id} --yes"))?;
        let confirm = super::shared::yes_no()
            .with_prompt(target.write_question())
            .default(true)
            .interact_opt()?;

        if confirm != Some(true) {
            return Ok(aborted());
        }
    }

    target.hint_add("blueprint", &[selected_id.to_string()]);
    // Format and write files
    let example_content = formatter::format_env_example(&vars, true)?;
    let template_content = formatter::env_from_example(&example_content);

    write(
        target,
        &vars,
        &example_content,
        &template_content,
        opts,
        &|| {
            success(format!(
                "Created {} with {} variables",
                target.template_name(),
                vars.vars.len()
            ))
        },
    )
}
