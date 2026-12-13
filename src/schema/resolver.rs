// src/schema/resolver.rs

use anyhow::Result;
// use std::collections::HashMap;

use super::loader::schema;
use super::models::{
    FrameworkConfig, InfrastructureConfig, ServiceConfig, StackBlueprint, VarCollection,
    VarMetadata, VarSource,
};

/// The placeholder for a variable the schema gives no example for.
///
/// ⚠️ This was always `your_{name}_value`, which is fine for an opaque string
/// and wrong for a typed one. `evnx init --with nextjs` wrote
/// `NEXT_PUBLIC_API_URL=your_next_public_api_url_value`, and
/// `evnx validate --validate-formats` then reported *"does not appear to be a
/// valid URL"* — evnx rejecting a file evnx had just written.
///
/// Three of that stack's four URL keys had explicit examples and one did not, so
/// the inconsistency was inside `init` itself. Keying the shape off the name
/// fixes the whole class rather than the one variable that happened to be
/// reported.
///
/// The values stay recognisably fake — `example.com` is reserved by RFC 2606 for
/// exactly this — so `scan` and `validate` still treat them as placeholders.
fn placeholder_for(var_name: &str) -> String {
    // GEN-20: the typed rule `sync` and `add` use (a database scheme for
    // `DATABASE_URL`, `false` for a debug switch); this shape otherwise.
    if let Some(t) = crate::core::placeholder::typed(var_name, None) {
        return t;
    }
    let upper = var_name.to_uppercase();
    let ends_with = |suffix: &str| upper.ends_with(suffix);

    if ends_with("_URL") || ends_with("_URI") || ends_with("_ENDPOINT") {
        "https://example.com".to_string()
    } else if ends_with("_PORT") {
        "8080".to_string()
    } else if ends_with("_EMAIL") || upper == "EMAIL" {
        "you@example.com".to_string()
    } else {
        format!("your_{}_value", var_name.to_lowercase())
    }
}

/// Resolve a blueprint into a collection of environment variables
pub fn resolve_blueprint(blueprint: &StackBlueprint) -> Result<VarCollection> {
    let schema = schema()?;
    let mut collection = VarCollection::default();

    // 1. Add framework variables
    if let Some(lang) = schema.languages.get(&blueprint.components.language) {
        if let Some(fw) = lang.frameworks.get(&blueprint.components.framework) {
            add_framework_vars(&mut collection, &blueprint.components.framework, fw);
        }
    }

    // 2. Add service variables
    for service_id in &blueprint.components.services {
        if let Some((_, service)) = super::loader::find_service(service_id) {
            add_service_vars(&mut collection, service_id, service);
        }
    }

    // 3. Add infrastructure variables
    for infra_id in &blueprint.components.infrastructure {
        if let Some(infra) = schema.infrastructure.get(infra_id) {
            add_infra_vars(&mut collection, infra_id, infra);
        }
    }

    // 4. Client-prefixed copies (I-002), so `evnx add blueprint` writes what
    // `evnx init --blueprint` writes: a blueprint is exactly its component list.
    super::component::browser_names_for(
        &mut collection,
        &[blueprint.components.framework.as_str()],
    );
    super::component::add_client_copies(&mut collection, &blueprint.components.framework);

    Ok(collection)
}

/// Resolve variables from architect selections
pub fn resolve_architect_selection(
    language_id: &str,
    framework_id: &str,
    service_ids: &[String],
    infra_ids: &[String],
) -> Result<VarCollection> {
    let schema = schema()?;
    let mut collection = VarCollection::default();

    // Framework vars
    if let Some(lang) = schema.languages.get(language_id) {
        if let Some(fw) = lang.frameworks.get(framework_id) {
            add_framework_vars(&mut collection, framework_id, fw);
        }
    }

    // Service vars
    for service_id in service_ids {
        if let Some((_, service)) = super::loader::find_service(service_id) {
            add_service_vars(&mut collection, service_id, service);
        }
    }

    // Infrastructure vars
    for infra_id in infra_ids {
        if let Some(infra) = schema.infrastructure.get(infra_id) {
            add_infra_vars(&mut collection, infra_id, infra);
        }
    }

    // The same client-prefixed copies `--with` adds, so the Architect menu and
    // the equivalent `--with` list keep writing byte-identical files (I-002).
    super::component::browser_names_for(&mut collection, &[framework_id]);
    super::component::add_client_copies(&mut collection, framework_id);

    Ok(collection)
}

/// NEW: Resolve variables for a single service
pub fn resolve_service(service_id: &str, service: &ServiceConfig) -> Result<VarCollection> {
    let mut collection = VarCollection::default();
    add_service_vars(&mut collection, service_id, service);
    Ok(collection)
}

/// NEW: Resolve variables for a single framework
pub fn resolve_framework(
    _language_id: &str,
    framework_id: &str,
    framework: &FrameworkConfig,
) -> Result<VarCollection> {
    let mut collection = VarCollection::default();
    add_framework_vars(&mut collection, framework_id, framework);
    Ok(collection)
}

/// Add framework variables to collection (with deduplication)
pub fn add_framework_vars(
    collection: &mut VarCollection,
    framework_id: &str,
    fw: &FrameworkConfig,
) {
    for var_name in &fw.vars {
        collection.vars.entry(var_name.clone()).or_insert_with(|| {
            let example_value = fw
                .defaults
                .get(var_name)
                .cloned()
                .unwrap_or_else(|| placeholder_for(var_name));
            // E2d: the rule a kept template gets (`spec::infer::required`): a
            // real default (`PORT=3000`, `NODE_ENV=development`) is optional,
            // a placeholder, a secret or a localhost URL must be set.
            //
            // ⚠️ Every framework name was required, so `validate` demanded a
            // `PORT` the template already gave a value (F10-a, F13-b).
            let required = crate::commands::spec::infer::required(var_name, &example_value);
            VarMetadata {
                example_value,
                description: fw.descriptions.get(var_name).cloned(),
                category: fw.categories.get(var_name).cloned().or_else(|| {
                    // Infer category from var name patterns
                    infer_category(var_name)
                }),
                required,
                source: VarSource::Framework(framework_id.to_string()),
            }
        });
    }
}

/// Add service variables to collection
pub fn add_service_vars(collection: &mut VarCollection, service_id: &str, svc: &ServiceConfig) {
    let category = svc
        .category
        .clone()
        .or_else(|| infer_category_from_service(service_id));

    for var_name in &svc.vars {
        let entry = collection.vars.entry(var_name.clone());
        // ⚠️ A service's own default beats a framework's for the same name, in
        // either order (I-250). The first value used to win, and a blueprint
        // adds its framework first, so `fastapi_ai`, `rust_high_perf` and
        // `django_enterprise` wrote the framework's `DATABASE_URL`
        // (`https://example.com`) into a PostgreSQL stack. Only the value moves:
        // the framework's description and `required` stay.
        if let std::collections::hash_map::Entry::Occupied(mut existing) = entry {
            if let (VarSource::Framework(_), Some(default)) =
                (&existing.get().source, svc.defaults.get(var_name))
            {
                let meta = existing.get_mut();
                meta.example_value = default.clone();
                // E2d: the framework's `required` was inferred from its own
                // default (Django's `sqlite:///…` is optional); with the
                // service's value it is inferred again.
                meta.required = crate::commands::spec::infer::required(var_name, default);
            }
            // A name the service requires is required, whoever added it first.
            if svc.required.contains(var_name) {
                existing.get_mut().required = true;
            }
            continue;
        }
        entry.or_insert_with(|| VarMetadata {
            example_value: svc
                .defaults
                .get(var_name)
                .cloned()
                .unwrap_or_else(|| placeholder_for(var_name)),
            description: svc.descriptions.get(var_name).cloned(),
            category: category.clone(),
            required: svc.required.contains(var_name),
            source: VarSource::Service(service_id.to_string()),
        });
    }
}

/// Add infrastructure variables
pub fn add_infra_vars(
    collection: &mut VarCollection,
    infra_id: &str,
    infra: &InfrastructureConfig,
) {
    let category = infra
        .category
        .clone()
        .or(Some("Infrastructure".to_string()));

    for var_name in &infra.vars {
        collection
            .vars
            .entry(var_name.clone())
            .or_insert_with(|| VarMetadata {
                example_value: infra
                    .defaults
                    .get(var_name)
                    .cloned()
                    .unwrap_or_else(|| placeholder_for(var_name)),
                description: infra.descriptions.get(var_name).cloned(),
                category: category.clone(),
                required: false,
                source: VarSource::Infrastructure(infra_id.to_string()),
            });
    }
    for name in &infra.ci_secrets {
        if !collection.ci_secrets.contains(name) && !collection.vars.contains_key(name) {
            collection.ci_secrets.push(name.clone());
        }
    }
    if let Some(note) = &infra.note {
        if !collection.notes.contains(note) {
            collection.notes.push(note.clone());
        }
    }
}

/// Helper: Infer category from variable name patterns
fn infer_category(var_name: &str) -> Option<String> {
    let name_lower = var_name.to_lowercase();

    if name_lower.contains("secret") || name_lower.contains("key") || name_lower.contains("token") {
        Some("Security".to_string())
    } else if name_lower.contains("database")
        || name_lower.contains("db_")
        || name_lower.contains("postgres")
        || name_lower.contains("mysql")
    {
        Some("Database".to_string())
    } else if name_lower.contains("redis") {
        Some("Cache".to_string())
    } else if name_lower.contains("auth") || name_lower.contains("oauth") {
        Some("Authentication".to_string())
    } else if name_lower.contains("url")
        || name_lower.contains("host")
        || name_lower.contains("port")
    {
        Some("Connection".to_string())
    } else if name_lower.contains("aws") || name_lower.contains("s3") {
        Some("Cloud".to_string())
    } else {
        Some("Application".to_string())
    }
}

/// Helper: Infer category from service ID
fn infer_category_from_service(service_id: &str) -> Option<String> {
    if service_id.contains("postgres")
        || service_id.contains("mysql")
        || service_id.contains("mongo")
    {
        Some("Database".to_string())
    } else if service_id.contains("redis") {
        Some("Cache".to_string())
    } else if service_id.contains("s3")
        || service_id.contains("storage")
        || service_id.contains("cloudinary")
    {
        Some("Storage".to_string())
    } else if service_id.contains("auth")
        || service_id.contains("oauth")
        || service_id.contains("clerk")
    {
        Some("Authentication".to_string())
    } else if service_id.contains("stripe")
        || service_id.contains("payment")
        || service_id.contains("razorpay")
    {
        Some("Payments".to_string())
    } else if service_id.contains("sentry")
        || service_id.contains("datadog")
        || service_id.contains("log")
    {
        Some("Monitoring".to_string())
    } else if service_id.contains("openai")
        || service_id.contains("anthropic")
        || service_id.contains("ai")
    {
        Some("AI/ML".to_string())
    } else {
        Some("Service".to_string())
    }
}
