//! Read the project, so `init` stops asking about a stack already on disk.
//!
//! # What this is, and what it is not
//!
//! A **heuristic that proposes**. Detection never applies itself: a `stripe`
//! dependency in a test fixture would otherwise add payment variables to a
//! project that has no payments, and a dependency table is wrong the week a
//! framework renames its package. Everything here is shown and confirmed.
//!
//! That is also why the table is small and obvious rather than clever. It maps
//! package names to the component ids in [`crate::schema::component`], and the
//! answer is a list of those ids — which C's resolver already knows how to turn
//! into variables. Detection contributes recognition, nothing else.
//!
//! # Signals, in descending order of how much they can be trusted
//!
//! 1. **Dependency manifests** — `package.json`, `pyproject.toml`,
//!    `requirements.txt`, `Cargo.toml`, `go.mod`, `composer.json`, `Gemfile`.
//!    A declared dependency is a strong signal: the project compiles against it.
//! 2. **`docker-compose.yml`** — the backing services, which is exactly what
//!    `init` currently makes people click through.
//! 3. **Marker files** — a `Dockerfile`, `.github/workflows/`, `vercel.json`.
//!
//! ⚠️ Source scanning is deliberately absent. A naive `env::var("…")` sweep
//! found 6 of 21 variables on this workspace's own server, because config there
//! goes through `required_var!` macros — and every project past its first week
//! wraps env access somehow. That is Proposal B's problem, with its own
//! false-positive budget, and it does not belong in the one-keystroke path.

use anyhow::Result;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// One component the project appears to use, and why we think so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detected {
    /// A component id from [`crate::schema::component`].
    pub component: String,
    /// The file that said so — shown to the user, because a proposal they cannot
    /// check is a proposal they have to take on faith.
    pub evidence: String,
    /// The exact token matched: `next`, `postgres:16`.
    pub matched: String,
}

/// Package name → component id.
///
/// ⚠️ A maintenance treadmill, and a known one. It is wrong the week a framework
/// renames its package, which is the cost of the fastest path being one
/// keystroke. Wrong here means *missing*, not *incorrect*: an unrecognised
/// dependency proposes nothing, and the user reaches for `--with`.
///
/// Ordered by ecosystem so an entry is easy to find and easy to add.
fn package_table() -> BTreeMap<&'static str, &'static str> {
    [
        // ── JavaScript / TypeScript ──
        ("next", "nextjs"),
        ("nuxt", "nuxt"),
        ("vite", "vite"),
        ("express", "express_fastify"),
        ("fastify", "express_fastify"),
        ("@nestjs/core", "nest"),
        ("@sveltejs/kit", "sveltekit"),
        ("astro", "astro"),
        ("hono", "hono"),
        // ── Python ──
        ("django", "django"),
        ("fastapi", "fastapi_flask"),
        ("flask", "fastapi_flask"),
        // ── Rust ──
        ("axum", "axum_actix"),
        ("actix-web", "axum_actix"),
        // ── Go ──
        ("github.com/gin-gonic/gin", "gin_echo"),
        ("github.com/labstack/echo/v4", "gin_echo"),
        // ── Ruby / PHP / JVM ──
        ("rails", "rails"),
        ("laravel/framework", "laravel"),
        // No Spring Boot row: nothing reads `pom.xml` or `build.gradle`, so a
        // Maven coordinate here could never match (N-04, DQ-11). Name it with
        // `--with spring_boot`.
        // ── Databases and caches ──
        ("pg", "postgresql"),
        ("psycopg2", "postgresql"),
        ("psycopg2-binary", "postgresql"),
        // psycopg 3: the package, its binary build and its pool.
        ("psycopg", "postgresql"),
        ("psycopg-binary", "postgresql"),
        ("psycopg-pool", "postgresql"),
        ("asyncpg", "postgresql"),
        ("mysql2", "mysql_mariadb"),
        // Python MySQL drivers, so SQLAlchemy over MySQL is not "no driver".
        ("mysqlclient", "mysql_mariadb"),
        ("pymysql", "mysql_mariadb"),
        ("aiomysql", "mysql_mariadb"),
        ("asyncmy", "mysql_mariadb"),
        // ── Rust: sqlx by feature (I-240), see `dependencies` ──
        ("sqlx (postgres)", "postgresql"),
        ("sqlx (mysql)", "mysql_mariadb"),
        ("mongodb", "mongodb"),
        ("mongoose", "mongodb"),
        ("redis", "redis"),
        ("ioredis", "redis"),
        ("@elastic/elasticsearch", "elasticsearch"),
        ("@neondatabase/serverless", "neon"),
        ("@supabase/supabase-js", "supabase"),
        ("@supabase/ssr", "supabase"),
        ("firebase", "firebase"),
        // ── Messaging ──
        ("kafkajs", "kafka"),
        ("amqplib", "rabbitmq"),
        ("pika", "rabbitmq"),
        // ── Auth, payments, storage ──
        // Clerk ships one package per framework, and exact rows were missing all
        // but two (I-006). Each was checked on the npm registry on 2026-10-13.
        // `@clerk/clerk-react` and `@clerk/clerk-sdk-node` are deprecated in
        // favour of `@clerk/react` and `@clerk/express`; the old names stay so
        // projects that have not moved are still recognised.
        ("@clerk/nextjs", "clerk"),
        ("@clerk/react", "clerk"),
        ("@clerk/clerk-react", "clerk"),
        ("@clerk/react-router", "clerk"),
        ("@clerk/remix", "clerk"),
        ("@clerk/astro", "clerk"),
        ("@clerk/express", "clerk"),
        ("@clerk/backend", "clerk"),
        ("@clerk/clerk-sdk-node", "clerk"),
        ("@auth0/auth0-react", "auth0"),
        // E2b: NextAuth and JWT signing are their own components now, so the
        // package that needs them brings them.
        ("next-auth", "nextauth"),
        ("@auth/core", "nextauth"),
        ("jsonwebtoken", "jwt"),
        ("@fastify/jwt", "jwt"),
        ("pyjwt", "jwt"),
        ("stripe", "stripe"),
        ("@lemonsqueezy/lemonsqueezy.js", "lemon_squeezy"),
        ("razorpay", "razorpay"),
        ("@aws-sdk/client-s3", "aws_s3"),
        ("boto3", "aws_s3"),
        ("cloudinary", "cloudinary"),
        ("uploadthing", "uploadthing"),
        // ── Observability ──
        ("@sentry/node", "sentry"),
        ("@sentry/nextjs", "sentry"),
        ("@sentry/react", "sentry"),
        ("@sentry/browser", "sentry"),
        ("@sentry/vue", "sentry"),
        ("@sentry/sveltekit", "sentry"),
        // ⚠️ No `@stripe/stripe-js`: it is the browser SDK, and proposing the
        // `stripe` component for it would put STRIPE_SECRET_KEY into a
        // client-only project (DQ-7). A real Stripe backend has `stripe`.
        ("sentry-sdk", "sentry"),
        ("@datadog/browser-logs", "datadog"),
        // ── AI ──
        ("openai", "openai_api"),
        ("@anthropic-ai/sdk", "anthropic"),
        ("anthropic", "anthropic"),
        ("@huggingface/inference", "huggingface"),
        // The Python SDK, and Modal's own JavaScript one.
        ("modal", "modal"),
        // ── Email / SMS ──
        ("resend", "resend_email"),
        ("@sendgrid/mail", "sendgrid"),
        ("twilio", "twilio"),
    ]
    .into_iter()
    .collect()
}

/// Docker image name → component id, matched on the part before any tag.
fn image_table() -> BTreeMap<&'static str, &'static str> {
    [
        ("postgres", "postgresql"),
        ("postgis/postgis", "postgresql"),
        ("mysql", "mysql_mariadb"),
        ("mariadb", "mysql_mariadb"),
        ("mongo", "mongodb"),
        ("redis", "redis"),
        // Valkey is a drop-in Redis replacement and shares its variables.
        ("valkey/valkey", "redis"),
        ("elasticsearch", "elasticsearch"),
        (
            "docker.elastic.co/elasticsearch/elasticsearch",
            "elasticsearch",
        ),
        ("rabbitmq", "rabbitmq"),
        ("confluentinc/cp-kafka", "kafka"),
        ("apache/kafka", "kafka"),
    ]
    .into_iter()
    .collect()
}

/// Everything the project appears to use, deduplicated, in detection order.
pub fn detect(root: &Path) -> Result<Vec<Detected>> {
    let mut found: Vec<Detected> = Vec::new();

    let push = |component: &str, evidence: &str, matched: &str, out: &mut Vec<Detected>| {
        if out.iter().any(|d| d.component == component) {
            return;
        }
        out.push(Detected {
            component: component.to_string(),
            evidence: evidence.to_string(),
            matched: matched.to_string(),
        });
    };

    for (dep, evidence) in dependencies(root) {
        if let Some(component) = package_table().get(dep.as_str()) {
            push(component, &evidence, &dep, &mut found);
        }
    }

    for (image, evidence) in compose_images(root) {
        // Match the repository part, so `postgres:16` and `postgres` agree.
        let repo = image.split(':').next().unwrap_or(&image).to_string();
        if let Some(component) = image_table().get(repo.as_str()) {
            push(component, &evidence, &image, &mut found);
        }
    }

    for (marker, component) in [
        (".github/workflows", "github_actions"),
        ("vercel.json", "vercel"),
        ("fly.toml", "fly"),
        ("Dockerfile", "docker"),
    ] {
        if root.join(marker).exists() {
            push(component, marker, marker, &mut found);
        }
    }
    if let Some(file) = modal_app(root) {
        push("modal", &file, "modal.App(", &mut found);
    }

    Ok(found)
}

/// A Modal app in the project folder itself: `modal_app.py`, or a `*.py` that
/// imports `modal` and creates an app. `modal` is usually installed for the
/// CLI, not declared, so the manifests do not name it.
///
/// shortcut: the project folder only, no subfolders; walk `src/` too if apps
/// kept there are reported missing.
pub(crate) fn modal_app(root: &Path) -> Option<String> {
    if root.join("modal_app.py").is_file() {
        return Some("modal_app.py".into());
    }
    let mut files: Vec<String> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".py"))
        .collect();
    files.sort();
    files.into_iter().find(|n| {
        let text = std::fs::read_to_string(root.join(n)).unwrap_or_default();
        text.contains("modal.App(") && text.lines().any(|l| l.trim_start() == "import modal")
    })
}

/// Things detection saw and deliberately did not turn into a component, each
/// as one line for the user — so "no database proposed" is never a silence
/// that reads like a miss.
pub fn notes(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(features) = sqlx_features(root) {
        let server = SQLX_DATABASES
            .iter()
            .any(|(f, _)| features.iter().any(|x| x == f));
        if !server {
            out.push(if features.iter().any(|x| x == "sqlite") {
                "sqlx (sqlite): SQLite is a file, not a server, so no database variables are proposed"
                    .to_string()
            } else {
                "sqlx with no database feature (postgres, mysql) in Cargo.toml, so no database is proposed"
                    .to_string()
            });
        }
    }
    // SQLAlchemy names no database; its driver does. Without one of the
    // drivers detection knows, say so rather than stay silent.
    let deps = dependencies(root);
    if deps.iter().any(|(d, _)| d == "sqlalchemy") {
        let table = package_table();
        let has_database = deps.iter().any(|(d, _)| {
            matches!(
                table.get(d.as_str()),
                Some(&"postgresql" | &"mysql_mariadb")
            )
        });
        if !has_database {
            out.push(
                // F20-b: and the next step.
                "SQLAlchemy with no PostgreSQL or MySQL driver in the dependencies \
                 (psycopg, asyncpg, pymysql…), so no database is proposed; \
                 name it: --with postgresql (or mysql_mariadb)"
                    .to_string(),
            );
        }
    }
    out
}

/// sqlx database features that name a server, and the component each means.
const SQLX_DATABASES: &[(&str, &str)] = &[("postgres", "postgresql"), ("mysql", "mysql_mariadb")];

/// The `features` of a `sqlx` dependency in `Cargo.toml`, or `None` when there
/// is no `sqlx`. A plain `sqlx = "0.8"` has no features.
fn sqlx_features(root: &Path) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(root.join("Cargo.toml")).ok()?;
    let doc = toml::from_str::<toml::Value>(&text).ok()?;
    let sqlx = doc.get("dependencies")?.get("sqlx")?;
    Some(
        sqlx.get("features")
            .and_then(toml::Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(toml::Value::as_str)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default(),
    )
}

/// Declared dependency names, paired with the file that declared them.
///
/// Every manifest is read if present: a repository with both `package.json` and
/// `pyproject.toml` is one project with two halves, not a contradiction.
fn dependencies(root: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();

    // package.json — dependencies and devDependencies
    if let Ok(text) = std::fs::read_to_string(root.join("package.json")) {
        if let Ok(json) = serde_json::from_str::<Value>(&text) {
            for field in ["dependencies", "devDependencies"] {
                if let Some(map) = json.get(field).and_then(Value::as_object) {
                    out.extend(map.keys().map(|k| (k.clone(), "package.json".into())));
                }
            }
        }
    }

    // Cargo.toml — dependencies table keys
    if let Ok(text) = std::fs::read_to_string(root.join("Cargo.toml")) {
        if let Ok(doc) = toml::from_str::<toml::Value>(&text) {
            if let Some(map) = doc.get("dependencies").and_then(toml::Value::as_table) {
                out.extend(map.keys().map(|k| (k.clone(), "Cargo.toml".into())));
            }
        }
    }
    // I-240: `sqlx` names no database; its features do. Each server feature
    // becomes `sqlx (postgres)`, which the package table maps and the
    // proposal shows as the matched token. SQLite and no feature are `notes`.
    for f in sqlx_features(root).unwrap_or_default() {
        if SQLX_DATABASES.iter().any(|(db, _)| *db == f) {
            out.push((format!("sqlx ({f})"), "Cargo.toml".into()));
        }
    }

    // requirements.txt — one name per line, before any version specifier
    if let Ok(text) = std::fs::read_to_string(root.join("requirements.txt")) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let name = python_name(line);
            if !name.is_empty() {
                out.push((name, "requirements.txt".into()));
            }
        }
    }

    // pyproject.toml — PEP 621 (dependencies, optional-dependencies), PEP 735
    // dependency groups, and Poetry (dependencies, dev-dependencies, groups).
    if let Ok(text) = std::fs::read_to_string(root.join("pyproject.toml")) {
        if let Ok(doc) = toml::from_str::<toml::Value>(&text) {
            let mut lists: Vec<&toml::Value> = Vec::new();
            let project = doc.get("project");
            lists.extend(project.and_then(|p| p.get("dependencies")));
            for table in [
                project.and_then(|p| p.get("optional-dependencies")),
                doc.get("dependency-groups"),
            ] {
                if let Some(t) = table.and_then(toml::Value::as_table) {
                    lists.extend(t.values());
                }
            }
            for list in lists.into_iter().filter_map(toml::Value::as_array) {
                // A dependency group may hold `{include-group = "…"}`: not a
                // name, and the group it names is read on its own.
                for entry in list.iter().filter_map(toml::Value::as_str) {
                    out.push((python_name(entry), "pyproject.toml".into()));
                }
            }

            let poetry = doc.get("tool").and_then(|t| t.get("poetry"));
            let mut tables: Vec<&toml::Value> = Vec::new();
            tables.extend(poetry.and_then(|p| p.get("dependencies")));
            tables.extend(poetry.and_then(|p| p.get("dev-dependencies")));
            if let Some(groups) = poetry
                .and_then(|p| p.get("group"))
                .and_then(toml::Value::as_table)
            {
                tables.extend(groups.values().filter_map(|g| g.get("dependencies")));
            }
            for map in tables.into_iter().filter_map(toml::Value::as_table) {
                out.extend(
                    map.keys()
                        .map(|k| (python_name(k), "pyproject.toml".into())),
                );
            }
        }
    }

    // go.mod — the module path on each require line
    if let Ok(text) = std::fs::read_to_string(root.join("go.mod")) {
        for line in text.lines() {
            let line = line.trim().trim_start_matches("require ").trim();
            if let Some(path) = line.split_whitespace().next() {
                if path.contains('/') {
                    out.push((path.to_string(), "go.mod".into()));
                }
            }
        }
    }

    // composer.json / Gemfile
    if let Ok(text) = std::fs::read_to_string(root.join("composer.json")) {
        if let Ok(json) = serde_json::from_str::<Value>(&text) {
            if let Some(map) = json.get("require").and_then(Value::as_object) {
                out.extend(map.keys().map(|k| (k.clone(), "composer.json".into())));
            }
        }
    }
    if let Ok(text) = std::fs::read_to_string(root.join("Gemfile")) {
        for line in text.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("gem ") {
                let name = rest.trim_matches(|c: char| c == '\'' || c == '"' || c == ',');
                let name = name.split(['\'', '"', ',']).next().unwrap_or(name);
                out.push((name.to_string(), "Gemfile".into()));
            }
        }
    }

    out
}

/// A Python requirement's project name, normalised as PyPI compares them
/// (PEP 503): lower case, `_` and `.` as `-`, without extras, version or marker.
/// `Psycopg_Pool[x] >=3 ; python_version>"3"` is `psycopg-pool`.
fn python_name(requirement: &str) -> String {
    requirement
        .split(['=', '>', '<', '~', '!', '[', ';', ' ', '@'])
        .next()
        .unwrap_or(requirement)
        .trim()
        .to_lowercase()
        .replace(['_', '.'], "-")
}

/// Images under `services:` in a compose file.
///
/// ⚠️ **`services:`, never the document root.** A top-level key scan returns the
/// `volumes:` entries too — on this workspace's own compose file that is
/// `postgres_data`, `valkey_data`, `localstack_data`, which look enough like
/// service names to be proposed and are not services at all.
fn compose_images(root: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();

    // The one list (I-257): `compose.yaml`, the name Docker Compose prefers,
    // was missing here, so a project using it had no services detected.
    for name in crate::core::project::compose_files() {
        let Ok(text) = std::fs::read_to_string(root.join(name)) else {
            continue;
        };
        let Ok(doc) = crate::core::yaml::document(&text, crate::core::yaml::Duplicates::Refuse)
        else {
            continue;
        };
        let Some(services) = doc.get("services").and_then(|s| s.as_map()) else {
            continue;
        };

        for (key, spec) in services {
            // `image:` when given; otherwise the service's own name, which is
            // how people write `postgres:` with a build or a default.
            let image = spec
                .get("image")
                .and_then(|i| i.as_str())
                .unwrap_or(key)
                .to_string();
            out.push((image, name.to_string()));
        }
        break;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn project(files: &[(&str, &str)]) -> TempDir {
        let d = TempDir::new().unwrap();
        for (name, body) in files {
            let path = d.path().join(name);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::write(path, body).unwrap();
        }
        d
    }

    /// Owned, so a caller can write `ids(&detect(..)?)` without the borrow
    /// outliving the temporary.
    fn ids(found: &[Detected]) -> Vec<String> {
        found.iter().map(|d| d.component.clone()).collect()
    }

    #[test]
    fn a_node_project_is_read_from_package_json() {
        let d = project(&[(
            "package.json",
            r#"{"dependencies":{"next":"16","stripe":"14","@clerk/nextjs":"5"}}"#,
        )]);
        let found = detect(d.path()).unwrap();
        for want in ["nextjs", "stripe", "clerk"] {
            assert!(
                ids(&found).iter().any(|c| c == want),
                "{want} missing: {:?}",
                ids(&found)
            );
        }
    }

    #[test]
    fn modal_f1_a_modal_app_is_detected() {
        for files in [
            &[("modal_app.py", "")][..],
            &[("serve.py", "import modal\n\napp = modal.App(\"x\")\n")],
            &[("requirements.txt", "modal>=1.0\n")],
            &[("pyproject.toml", "[project]\ndependencies = [\"modal\"]\n")],
        ] {
            let found = detect(project(files).path()).unwrap();
            assert_eq!(ids(&found), ["modal"], "{files:?}");
        }
        let d = project(&[("a.py", "import modal\n"), ("b.py", "# modal.App(\n")]);
        assert!(detect(d.path()).unwrap().is_empty());
    }

    /// I-240 (T-INIT-30): `sqlx` names no database by itself — its features do.
    /// An Axum + sqlx project got no database at all.
    #[test]
    fn t_i240_sqlx_with_a_database_feature_proposes_that_database() {
        for (cargo, want, matched) in [
            (
                "[dependencies]\naxum = \"0.7\"\nsqlx = { version = \"0.8\", features = [\"runtime-tokio\", \"postgres\"] }\n",
                "postgresql",
                "sqlx (postgres)",
            ),
            (
                "[dependencies.sqlx]\nversion = \"0.8\"\nfeatures = [\"mysql\"]\n",
                "mysql_mariadb",
                "sqlx (mysql)",
            ),
        ] {
            let d = project(&[("Cargo.toml", cargo)]);
            let found = detect(d.path()).unwrap();
            let hit = found
                .iter()
                .find(|f| f.component == want)
                .unwrap_or_else(|| panic!("{want} missing: {:?}", ids(&found)));
            assert_eq!(hit.matched, matched);
            assert_eq!(hit.evidence, "Cargo.toml");
            assert!(notes(d.path()).is_empty(), "{:?}", notes(d.path()));
        }
    }

    /// SQLite is a file, not a server; no feature names no database. Neither
    /// proposes one, and each says why rather than staying silent.
    #[test]
    fn t_i240_sqlx_without_a_server_database_proposes_none_and_says_why() {
        for (cargo, says) in [
            (
                "[dependencies]\nsqlx = { version = \"0.8\", features = [\"sqlite\"] }\n",
                "SQLite",
            ),
            ("[dependencies]\nsqlx = \"0.8\"\n", "no database feature"),
        ] {
            let d = project(&[("Cargo.toml", cargo)]);
            let found = detect(d.path()).unwrap();
            assert!(
                !ids(&found)
                    .iter()
                    .any(|c| c == "postgresql" || c == "mysql_mariadb"),
                "{:?}",
                ids(&found)
            );
            let n = notes(d.path());
            assert!(n.iter().any(|l| l.contains(says)), "{n:?}");
        }
    }

    #[test]
    fn dev_dependencies_count_too() {
        let d = project(&[("package.json", r#"{"devDependencies":{"vite":"5"}}"#)]);
        assert!(ids(&detect(d.path()).unwrap()).iter().any(|c| c == "vite"));
    }

    /// ⚠️ The compose trap. A top-level key scan returns `volumes:` entries as
    /// well — `postgres_data` reads enough like a service to be proposed, and is
    /// not one.
    #[test]
    fn compose_reads_services_and_not_volumes() {
        let d = project(&[(
            "docker-compose.yml",
            "services:\n  postgres:\n    image: postgres:16\n  cache:\n    image: valkey/valkey:9-alpine\nvolumes:\n  postgres_data:\n  mysql_data:\n",
        )]);
        let found = detect(d.path()).unwrap();
        assert!(
            ids(&found).iter().any(|c| c == "postgresql"),
            "{:?}",
            ids(&found)
        );
        assert!(
            ids(&found).iter().any(|c| c == "redis"),
            "valkey is redis-compatible"
        );
        assert!(
            !ids(&found).iter().any(|c| c == "mysql_mariadb"),
            "mysql_data is a volume, not a service: {:?}",
            ids(&found)
        );
    }

    /// A service with no `image:` is named by its key, which is how people write
    /// `postgres:` with a build section.
    #[test]
    fn a_service_without_an_image_is_named_by_its_key() {
        let d = project(&[("docker-compose.yml", "services:\n  redis:\n    build: .\n")]);
        assert!(ids(&detect(d.path()).unwrap()).iter().any(|c| c == "redis"));
    }

    #[test]
    fn python_is_read_from_both_manifest_shapes() {
        let reqs = project(&[(
            "requirements.txt",
            "Django>=5.0\n# a comment\npsycopg2-binary==2.9\n",
        )]);
        let found = ids(&detect(reqs.path()).unwrap());
        assert!(found.iter().any(|c| c == "django"), "{found:?}");
        assert!(found.iter().any(|c| c == "postgresql"), "{found:?}");

        let pyproject = project(&[(
            "pyproject.toml",
            "[project]\nname = \"x\"\ndependencies = [\"fastapi>=0.110\", \"redis\"]\n",
        )]);
        let found = ids(&detect(pyproject.path()).unwrap());
        assert!(found.iter().any(|c| c == "fastapi_flask"), "{found:?}");
        assert!(found.iter().any(|c| c == "redis"), "{found:?}");
    }

    /// psycopg 3 ships as `psycopg`, with `psycopg[binary]`, `psycopg-binary`
    /// and `psycopg-pool` beside it; each means PostgreSQL.
    #[test]
    fn psycopg_3_is_postgresql() {
        for line in [
            "psycopg[binary]>=3.1",
            "psycopg>=3.1",
            "psycopg-binary==3.2",
            "psycopg_pool",
            "Psycopg-Pool ; python_version >= '3.9'",
        ] {
            let d = project(&[("requirements.txt", &format!("{line}\n"))]);
            let found = ids(&detect(d.path()).unwrap());
            assert!(found.iter().any(|c| c == "postgresql"), "{line}: {found:?}");
        }
    }

    /// Optional dependencies, PEP 735 dependency groups and Poetry groups are
    /// dependencies too: a driver listed only there was missed.
    #[test]
    fn pyproject_groups_and_extras_are_read() {
        for pyproject in [
            "[project]\nname = \"x\"\ndependencies = []\n[project.optional-dependencies]\ndb = [\"psycopg[binary]>=3.1\"]\n",
            "[project]\nname = \"x\"\n[dependency-groups]\ndev = [\"pytest\", {include-group = \"db\"}]\ndb = [\"asyncpg\"]\n",
            "[tool.poetry]\nname = \"x\"\n[tool.poetry.dependencies]\npython = \"^3.12\"\n[tool.poetry.group.db.dependencies]\npsycopg = { version = \"^3.1\", extras = [\"binary\"] }\n",
        ] {
            let d = project(&[("pyproject.toml", pyproject)]);
            let found = detect(d.path()).unwrap();
            let hit = found
                .iter()
                .find(|f| f.component == "postgresql")
                .unwrap_or_else(|| panic!("{pyproject}: {:?}", ids(&found)));
            assert_eq!(hit.evidence, "pyproject.toml");
        }
    }

    /// SQLAlchemy names no database by itself: no database is proposed, and
    /// a note says why. With a driver beside it, the driver decides.
    #[test]
    fn sqlalchemy_alone_proposes_no_database_and_says_why() {
        let d = project(&[("requirements.txt", "SQLAlchemy[asyncio]>=2.0\n")]);
        let found = ids(&detect(d.path()).unwrap());
        assert!(!found.iter().any(|c| c == "postgresql"), "{found:?}");
        let n = notes(d.path());
        assert!(n.iter().any(|l| l.contains("SQLAlchemy")), "{n:?}");

        let d = project(&[("requirements.txt", "sqlalchemy\npsycopg[binary]\n")]);
        assert!(
            ids(&detect(d.path()).unwrap())
                .iter()
                .any(|c| c == "postgresql")
        );
        assert!(notes(d.path()).is_empty(), "{:?}", notes(d.path()));
    }

    #[test]
    fn marker_files_are_signals_too() {
        let d = project(&[
            (".github/workflows/ci.yml", "on: push\n"),
            ("Dockerfile", "FROM rust:1\n"),
        ]);
        let found = ids(&detect(d.path()).unwrap());
        assert!(found.iter().any(|c| c == "github_actions"), "{found:?}");
        assert!(found.iter().any(|c| c == "docker"), "{found:?}");
    }

    /// T-INIT-05. Every per-framework Clerk, Sentry and Supabase package maps
    /// to its component, and a look-alike scope maps to nothing.
    #[test]
    fn framework_packages_map_to_their_component() {
        for (dep, component) in [
            ("@clerk/react", "clerk"),
            ("@clerk/clerk-react", "clerk"),
            ("@clerk/react-router", "clerk"),
            ("@clerk/remix", "clerk"),
            ("@clerk/astro", "clerk"),
            ("@clerk/express", "clerk"),
            ("@clerk/backend", "clerk"),
            ("@sentry/react", "sentry"),
            ("@sentry/browser", "sentry"),
            ("@sentry/vue", "sentry"),
            ("@sentry/sveltekit", "sentry"),
            ("@supabase/ssr", "supabase"),
        ] {
            let manifest = format!(r#"{{"dependencies":{{"{dep}":"1"}}}}"#);
            let d = project(&[("package.json", manifest.as_str())]);
            assert_eq!(ids(&detect(d.path()).unwrap()), vec![component], "{dep}");
        }

        for not_ours in ["@clerk-like/react", "@stripe/stripe-js", "clerk"] {
            let manifest = format!(r#"{{"dependencies":{{"{not_ours}":"1"}}}}"#);
            let d = project(&[("package.json", manifest.as_str())]);
            assert!(
                detect(d.path()).unwrap().is_empty(),
                "{not_ours} was detected"
            );
        }
    }

    #[test]
    fn an_empty_project_detects_nothing() {
        let d = project(&[]);
        assert!(detect(d.path()).unwrap().is_empty());
    }

    /// Two manifests naming the same thing propose it once.
    #[test]
    fn a_component_is_proposed_at_most_once() {
        let d = project(&[
            (
                "package.json",
                r#"{"dependencies":{"redis":"4","ioredis":"5"}}"#,
            ),
            (
                "docker-compose.yml",
                "services:\n  redis:\n    image: redis:7\n",
            ),
        ]);
        let found = ids(&detect(d.path()).unwrap());
        assert_eq!(
            found.iter().filter(|c| *c == "redis").count(),
            1,
            "{found:?}"
        );
    }

    /// ⚠️ Every id this proposes must exist in the catalogue, or `--with` would
    /// reject what `init` just offered.
    #[test]
    fn every_detectable_component_is_in_the_catalogue() {
        let known: Vec<String> = crate::schema::component::catalogue()
            .unwrap()
            .into_iter()
            .map(|c| c.id)
            .collect();

        for (pkg, component) in package_table() {
            assert!(
                known.iter().any(|c| c == component),
                "package '{pkg}' maps to '{component}', which is not a component"
            );
        }
        for (image, component) in image_table() {
            assert!(
                known.iter().any(|c| c == component),
                "image '{image}' maps to '{component}', which is not a component"
            );
        }
    }

    /// Garbage in a manifest must not panic — a half-written `package.json` is a
    /// normal thing to find mid-edit.
    #[test]
    fn a_malformed_manifest_is_ignored_not_fatal() {
        let d = project(&[
            ("package.json", "{ not json at all"),
            ("docker-compose.yml", ":::: not yaml"),
            ("Cargo.toml", "[[[["),
        ]);
        assert!(detect(d.path()).is_ok());
    }
}
