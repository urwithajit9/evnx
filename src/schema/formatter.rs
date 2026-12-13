// src/schema/formatter.rs

use anyhow::Result;
use std::collections::HashMap;

use crate::schema::models::{VarCollection, VarMetadata, VarSource};

/// Format as complete .env.example with section headers
/// Category order for the generated file.
///
/// Curated rather than alphabetical: a reader opening `.env.example` wants the
/// application's own settings before its third-party integrations.
const CATEGORY_ORDER: &[&str] = &[
    "Framework",
    "Application",
    "Security",
    "Database",
    "Cache",
    // No "Auth": it was a second name for "Authentication", which every auth
    // service in the schema uses, so NEXTAUTH_SECRET sat under its own "Auth"
    // heading next to an "Authentication" one (I-010). "Authentication" keeps the
    // position it has always had (unlisted, alphabetical after these).
    "Storage",
    "Service",
    "Infrastructure",
    "CI/CD",
];

/// The body of a generated `.env.example` — sections, descriptions, values.
///
/// ⚠️ One function, because there used to be two that differed in ways nobody
/// chose. `format_env_example` wrote `# ── Database ──`, sorted categories by a
/// curated order and marked required variables; `format_addition` wrote
/// `# [ADDED] Database`, sorted alphabetically and dropped the required marker.
/// The same component reached the same file in two shapes depending on which
/// verb put it there.
fn format_sections(vars: &VarCollection) -> String {
    let mut content = String::new();

    let mut by_category: HashMap<Option<String>, Vec<(&String, &VarMetadata)>> = HashMap::new();
    for (name, meta) in &vars.vars {
        by_category
            .entry(meta.category.clone())
            .or_default()
            .push((name, meta));
    }

    let mut categories: Vec<_> = by_category.keys().collect();
    categories.sort_by(|a, b| {
        let rank_a = get_category_rank(a.as_deref(), CATEGORY_ORDER);
        let rank_b = get_category_rank(b.as_deref(), CATEGORY_ORDER);
        rank_a.cmp(&rank_b).then_with(|| a.cmp(b))
    });

    for category in categories {
        match category {
            Some(cat_name) => content.push_str(&format!("\n# ── {} ──\n", cat_name)),
            None => content.push_str("\n# ── General ──\n"),
        }

        if let Some(vars_in_cat) = by_category.get(category) {
            let mut sorted: Vec<_> = vars_in_cat.iter().collect();
            sorted.sort_by_key(|(name, _)| *name);

            for (name, meta) in sorted {
                // ⚠️ The required marker goes **above** the variable, folded into
                // its description.
                //
                // It used to be written as a line of its own *after* the
                // assignment, which left `  # (required)` floating between two
                // unrelated variables with nothing to say which one it described.
                // Appending it to the assignment instead is no better: `add`
                // wraps that line as `# TODO: NAME=value  # <-- Fill in real
                // value`, so the marker would land as a second `#` comment
                // inside the first.
                //
                // Shared by `init` and `add`, so both change together — which is
                // the point of them sharing a renderer.
                match (&meta.description, meta.required) {
                    (Some(desc), true) => content.push_str(&format!("# {} (required)\n", desc)),
                    (Some(desc), false) => content.push_str(&format!("# {}\n", desc)),
                    (None, true) => content.push_str("# (required)\n"),
                    (None, false) => {}
                }
                content.push_str(&crate::core::envfile::line(name, &meta.example_value));
                content.push('\n');
            }
        }
        content.push('\n');
    }
    content.push_str(&format_ci_block(vars));

    content
}

/// The heading of the block of names a deploy reads from CI secrets. `.env`
/// is the template without this block ([`env_from_example`]).
pub const CI_HEADING: &str = "# ── Set in CI, not here ──";

/// What platforms set themselves and the CI secrets a deploy reads, as
/// comments (E2a, owner 2026-12-13). Names the runner injects (`GITHUB_TOKEN`)
/// are not written at all; deploy credentials (`VERCEL_TOKEN`) appear as
/// `# NAME=` so the template says they exist without anyone setting them in
/// `.env`.
fn format_ci_block(vars: &VarCollection) -> String {
    if vars.ci_secrets.is_empty() && vars.notes.is_empty() {
        return String::new();
    }
    let mut block = format!("\n{CI_HEADING}\n");
    for note in &vars.notes {
        block.push_str(&format!("# {note}\n"));
    }
    if !vars.ci_secrets.is_empty() {
        block.push_str(
            "# Store these in the CI provider's secret store; the app does not read them:\n",
        );
        for name in &vars.ci_secrets {
            block.push_str(&format!("# {name}=\n"));
        }
    }
    block.push('\n');
    block
}

pub fn format_env_example(vars: &VarCollection, include_footer: bool) -> Result<String> {
    let mut content = format_sections(vars);

    if include_footer {
        // F11-f (owner, 2026-12-14): the version, not the time. A committed
        // file whose last line changed every minute made each rerun a diff,
        // and git already records when the file changed.
        content.push_str(&format!(
            "# Generated by evnx v{}\n",
            env!("CARGO_PKG_VERSION")
        ));
    }

    Ok(content)
}

/// Format the `.env` that `init` writes.
///
/// ⚠️ **Active assignments, not `# TODO:` comments.** This used to emit
/// `# TODO: DB_HOST=localhost` for every variable, which meant a parser reading
/// the generated `.env` saw *nothing*. `init` closes by telling you to run
/// `evnx validate`, and doing exactly that on the project `init` had just
/// created reported every variable missing:
///
/// ```text
/// 3. Run 'evnx validate' to check configuration     <-- so you do
///
/// ✗  Missing required variable: DATABASE_URL
/// ✗  Missing required variable: DB_HOST
/// ... all six                                        exit 1
/// ```
///
/// It also made `init`'s first instruction — "Edit .env and replace placeholder
/// values" — untrue, since there were no values in `.env` to replace.
///
/// `.env` and `.env.example` now carry the same assignments, so the two files
/// agree and `validate` reports what actually needs attention: a placeholder is
/// reported as a placeholder, which is the thing it can act on.
pub fn format_env_template(vars: &VarCollection) -> Result<String> {
    Ok(env_from_example(&format_env_example(vars, true)?))
}

/// The first line of the `.env` that `init` writes.
const ENV_HEADER: &str =
    "# Generated by evnx. Replace the placeholder values below with real ones.";

/// The `.env` that `init` writes beside `example` (the template text it
/// writes): a header line, then the template's lines unchanged.
///
/// ⚠️ The template's lines, comments included, not a second rendering. The
/// `.env` used to write `# (required - must be set)` on its own line where the
/// template wrote `# <description> (required)`, so `evnx align --check` (the
/// `evnx-align` pre-commit hook) failed on a fresh `init`, and `evnx align`
/// then kept both comments above every name. The same text also keeps the two
/// in step when the template's wording changes.
pub fn env_from_example(example: &str) -> String {
    let body = without_ci_block(example);
    format!("{ENV_HEADER}\n\n{}\n", body.trim_start().trim_end())
}

/// `example` without the [`CI_HEADING`] block (up to the next blank line):
/// those names are CI secrets, and `.env` is not where they go (E2a).
pub fn without_ci_block(example: &str) -> String {
    let mut out = String::with_capacity(example.len());
    let mut skipping = false;
    for line in example.split_inclusive('\n') {
        if line.trim_end() == CI_HEADING {
            skipping = true;
            continue;
        }
        if skipping {
            if line.trim().is_empty() {
                skipping = false;
            }
            continue;
        }
        out.push_str(line);
    }
    out
}

/// Format as minimal addition for appending to existing .env.example,
/// stamped `# Added by evnx add on <date>`.
pub fn format_addition(vars: &VarCollection) -> Result<String> {
    format_addition_from(vars, "evnx add")
}

/// [`format_addition`] for `origin` (`evnx add`, `evnx init`).
///
/// ADD-3, FLD-12: no `# Added by <origin> on <date>` line any more. It made two
/// identical runs write different bytes, and outlived the section it dated;
/// git records when a line arrived. `origin` is kept for the API.
///
/// ⚠️ A separate function rather than a new parameter: `format_addition` is
/// re-exported from the library, and changing its signature would break every
/// caller outside this crate. `init --from-source` appends through the same
/// writer as `add`, and used to stamp its block "Added by evnx add" (I-009).
pub fn format_addition_from(vars: &VarCollection, origin: &str) -> Result<String> {
    // The same sections `init` writes. `evnx add postgresql` and
    // `evnx init --with postgresql` put the same component in the same file, and
    // used to disagree about what that looked like.
    let _ = origin;
    Ok(format_sections(vars))
}

/// Generate preview summary for interactive confirmation
pub fn generate_preview(vars: &VarCollection) -> String {
    let mut lines = vec![format!("{} variables", vars.vars.len())];

    // Count by source
    let mut by_source: HashMap<&str, usize> = HashMap::new();
    for meta in vars.vars.values() {
        let source = match &meta.source {
            VarSource::Framework(_) => "framework",
            VarSource::Service(_) => "service",
            VarSource::Infrastructure(_) => "infra",
            VarSource::BlueprintOverride => "override",
        };
        *by_source.entry(source).or_insert(0) += 1;
    }

    // ⚠️ A fixed order. Iterating the `HashMap` printed these lines in a
    // different order on every run (N-10), which made two previews of the
    // same stack look different.
    for source in ["framework", "service", "infra", "override"] {
        if let Some(count) = by_source.get(source) {
            lines.push(format!("  • {} ×{}", source, count));
        }
    }

    // List categories (convert to owned Strings for join)
    let mut categories: Vec<String> = vars
        .vars
        .values()
        .filter_map(|m| m.category.clone())
        .collect();
    categories.sort();
    categories.dedup();

    if !categories.is_empty() {
        lines.push(format!("  Categories: {}", categories.join(", ")));
    }

    // F15-c (0.16.2): the names, so the question can be answered. "4
    // variables / framework ×4" did not say which four, and a NextAuth secret
    // nobody wanted was only seen after the yes.
    let mut by_category: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
    for (name, meta) in &vars.vars {
        by_category
            .entry(meta.category.as_deref().unwrap_or("General"))
            .or_default()
            .push(name);
    }
    for (category, names) in &mut by_category {
        names.sort_unstable();
        lines.push(format!("    {category}: {}", names.join(", ")));
    }
    if !vars.ci_secrets.is_empty() {
        lines.push(format!(
            "    Set in CI, as comments only: {}",
            vars.ci_secrets.join(", ")
        ));
    }

    lines.join("\n")
}

/// Helper: Get sort rank for a category name
/// Returns index in priority list, or 999 for unknown categories
fn get_category_rank(category: Option<&str>, priority_order: &[&str]) -> usize {
    match category {
        Some(cat) => priority_order.iter().position(|&p| p == cat).unwrap_or(999),
        None => 999, // Unknown/None categories go last
    }
}
