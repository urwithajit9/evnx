use anyhow::{Context, Result};
use colored::*;
use dialoguer::{MultiSelect, Select};

use super::shared::{Outcome, Target, WriteOptions, aborted, write};
use crate::schema::{formatter, loader, resolver};
use crate::utils::ui::{info, print_header, print_preview_header, success};

/// Handle Architect mode: step-by-step custom stack building
pub fn handle(target: &Target, opts: WriteOptions, verbose: bool) -> Result<Outcome> {
    // Header for Architect mode
    if !opts.yes {
        print_header(
            "Architect Mode",
            Some("Build your custom stack: language → framework → services → infra"),
        );
    }
    // Step 1: Select Language
    let languages: Vec<_> = loader::schema()?
        .languages
        .keys()
        .map(|k| k.as_str())
        .collect();

    let lang_display: Vec<String> = languages
        .iter()
        .map(|id| format_language_display(id))
        .collect();

    let lang_idx = if opts.yes {
        0
    } else {
        match Select::with_theme(&crate::utils::prompt::MENU)
            .with_prompt("Select your primary language")
            .items(&lang_display)
            .default(0)
            .interact_opt()?
        {
            Some(v) => v,
            // E5 (F37-a): back to the mode menu, not out of init.
            None => return Ok(super::shared::Outcome::Back),
        }
    };
    let language_id = languages[lang_idx];

    // Step 2: Select Framework (filtered by language)
    let frameworks = loader::get_frameworks_for_language(language_id)
        .context(format!("No frameworks for language: {}", language_id))?;

    let fw_display: Vec<String> = frameworks
        .iter()
        .map(|(_, name)| name.to_string())
        .collect();

    let fw_idx = if opts.yes {
        0
    } else {
        match Select::with_theme(&crate::utils::prompt::MENU)
            .with_prompt("Select your framework")
            .items(&fw_display)
            .default(0)
            .interact_opt()?
        {
            Some(v) => v,
            // E5 (F37-a): back to the mode menu, not out of init.
            None => return Ok(super::shared::Outcome::Back),
        }
    };
    let framework_id = frameworks[fw_idx].0;

    // Step 3: Select Services (MultiSelect, grouped)
    let service_groups = loader::get_services_grouped();
    let (service_items, service_ids): (Vec<String>, Vec<String>) = service_groups
        .iter()
        .flat_map(|(group, services)| {
            services
                .iter()
                .map(move |(id, name)| (format!("[{}] {}", group, name), id.to_string()))
        })
        .unzip();

    let selected_svc_indices = if opts.yes {
        // Default: select first service from first group
        vec![0]
    } else {
        // E5 (F37-b): a filter first. The list is 30 entries long, and finding
        // Stripe meant scrolling past 21 of them. Enter shows them all.
        let filter: String = dialoguer::Input::with_theme(&crate::utils::prompt::MENU)
            .with_prompt("Filter services (e.g. stripe, auth, database; Enter for all)")
            .allow_empty(true)
            .interact_text()?;
        let filter = filter.trim().to_lowercase();
        let shown: Vec<usize> = (0..service_items.len())
            .filter(|&i| {
                filter.is_empty()
                    || service_items[i].to_lowercase().contains(&filter)
                    || service_ids[i].contains(&filter)
            })
            .collect();
        let shown = if shown.is_empty() {
            crate::utils::ui::info(format!("nothing matches '{filter}': showing every service"));
            (0..service_items.len()).collect()
        } else {
            shown
        };
        let items: Vec<&String> = shown.iter().map(|&i| &service_items[i]).collect();
        match MultiSelect::with_theme(&crate::utils::prompt::MENU)
            .with_prompt("Select services you'll use (Space to toggle, Enter to confirm)")
            .items(&items)
            .interact_opt()?
        {
            Some(v) => v.into_iter().map(|i| shown[i]).collect(),
            // E5 (F37-a): back to the mode menu, not out of init.
            None => return Ok(super::shared::Outcome::Back),
        }
    };

    let selected_services: Vec<String> = selected_svc_indices
        .iter()
        .filter_map(|&idx| service_ids.get(idx).cloned())
        .collect();

    // Step 4: Select Infrastructure (optional, MultiSelect)
    let infra_items: Vec<_> = loader::schema()?
        .infrastructure
        .iter()
        // The schema's display name, not the raw id: `aws_advanced` meant
        // nothing next to "[Auth] Clerk" in the services list (I-010).
        .map(|(k, v)| {
            let name = v.display_name.as_deref().unwrap_or(k.as_str());
            (k.as_str(), format!("[Infra] {name}"))
        })
        .collect();

    let infra_display: Vec<String> = infra_items.iter().map(|(_, d)| d.clone()).collect();
    let infra_ids: Vec<String> = infra_items.iter().map(|(id, _)| id.to_string()).collect();

    let selected_infra_indices = if opts.yes {
        vec![] // Default: no infra in non-interactive
    } else {
        match MultiSelect::with_theme(&crate::utils::prompt::MENU)
            .with_prompt("Select deployment/infrastructure (optional)")
            .items(&infra_display)
            .interact_opt()?
        {
            Some(v) => v,
            // E5 (F37-a): back to the mode menu, not out of init.
            None => return Ok(super::shared::Outcome::Back),
        }
    };

    let selected_infra: Vec<String> = selected_infra_indices
        .iter()
        .filter_map(|&idx| infra_ids.get(idx).cloned())
        .collect();

    if verbose {
        info("Selection summary:");
        // println!("{}", "[DEBUG] Selection summary:".dimmed());
        println!("  Language: {}", language_id);
        println!("  Framework: {}", framework_id);
        println!("  Services: {:?}", selected_services);
        println!("  Infrastructure: {:?}", selected_infra);
    }

    // Resolve variables
    let vars = resolver::resolve_architect_selection(
        language_id,
        framework_id,
        &selected_services,
        &selected_infra,
    )?;

    // Show preview
    if !opts.yes {
        print_preview_header();
        println!("{}", formatter::generate_preview(&vars).dimmed());
    }

    if !opts.yes {
        let confirm = super::shared::yes_no()
            .with_prompt(target.write_question())
            .default(true)
            .interact_opt()?;

        if confirm != Some(true) {
            return Ok(aborted());
        }
    }

    let mut ids = vec![framework_id.to_string()];
    ids.extend(selected_services.iter().cloned());
    ids.extend(selected_infra.iter().cloned());
    target.hint_add("service", &ids);
    // Format and write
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

fn format_language_display(id: &str) -> String {
    match id {
        "javascript_typescript" => "JavaScript / TypeScript".to_string(),
        "java_kotlin" => "Java / Kotlin".to_string(),
        "php" => "PHP".to_string(),
        other => {
            // Capitalize first letter
            let mut chars = other.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            }
        }
    }
}
