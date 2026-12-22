//! The commented-out field suggestions under each `[vars.NAME]`, in the
//! `sshd_config` style: every field the table does not set is listed, and a
//! line someone uncomments does what its note says.

mod support;

use support::{Project, run};

const TEMPLATE: &str = "# ── Database ──\n\
                        # Postgres connection\n\
                        DATABASE_URL=\n\
                        # Port the API listens on\n\
                        PORT=8000\n\
                        APP_NAME=demo\n";

fn table(text: &str, name: &str) -> String {
    let head = format!("[vars.{name}]");
    let start = text
        .find(&head)
        .unwrap_or_else(|| panic!("no {head} in:\n{text}"));
    let rest = &text[start + head.len()..];
    let end = rest.find("\n[").map(|i| i + 1).unwrap_or(rest.len());
    rest[..end].to_string()
}

#[test]
fn spec_init_suggests_description_format_secret_and_environments() {
    let p = Project::new().dir(".git").example(TEMPLATE);
    let out = run(p.path(), &["spec", "init", "--stdout"]);
    out.assert_code(0);
    let s = &out.stdout;
    assert!(s.contains("# Fields: required, description, format"), "{s}");

    let db = table(s, "DATABASE_URL");
    assert!(
        db.contains("# description = \"Postgres connection\"")
            && db.contains("from the comment above it in .env.example"),
        "{db}"
    );
    // A heading two lines up is not a description: only the line right above.
    assert!(!db.contains("Database"), "{db}");
    assert!(
        db.contains("# format = \"url\"") && db.contains("the name ends in _URL"),
        "{db}"
    );
    assert!(db.contains("# environments = [\"production\"]"), "{db}");

    // A real field gets no hint.
    let port = table(s, "PORT");
    assert!(port.contains("\nformat = \"port\""), "{port}");
    assert!(!port.contains("# format ="), "{port}");
    assert!(
        port.contains("# description = \"Port the API listens on\""),
        "{port}"
    );

    // Nothing to suggest: a bare `# format =` with the kinds, never a guess.
    let name = table(s, "APP_NAME");
    assert!(name.contains("# format =  "), "{name}");
    assert!(name.contains("# description = \"\""), "{name}");
}

#[test]
fn no_hints_and_the_spec_setting_turn_them_off() {
    let p = Project::new().dir(".git").example(TEMPLATE);
    let out = run(p.path(), &["spec", "init", "--stdout", "--no-hints"]);
    out.assert_code(0);
    assert!(!out.stdout.contains("# format"), "{}", out.stdout);
    assert!(!out.stdout.contains("# Fields:"), "{}", out.stdout);

    let p = Project::new()
        .dir(".git")
        .example(TEMPLATE)
        .toml("[spec]\nhints = false\n");
    run(p.path(), &["spec", "init"]).assert_code(0);
    let t = p.read(".evnx.toml");
    assert!(t.contains("[vars.DATABASE_URL]"), "{t}");
    assert!(!t.contains("# format"), "{t}");
}

#[test]
fn the_written_file_validates_and_merge_adds_the_fields_block_only_once() {
    let p = Project::new()
        .dir(".git")
        .example("API_URL=\n")
        .env("API_URL=https://api.acme.io\n");
    run(p.path(), &["spec", "init"]).assert_code(0);
    run(p.path(), &["validate"]).assert_code(0);

    std::fs::write(p.path().join(".env.example"), "API_URL=\nSMTP_PORT=\n").unwrap();
    std::fs::write(
        p.path().join(".env"),
        "API_URL=https://api.acme.io\nSMTP_PORT=587\n",
    )
    .unwrap();
    run(p.path(), &["spec", "init", "--merge"]).assert_code(0);
    let t = p.read(".evnx.toml");
    assert_eq!(t.matches("# Fields: required").count(), 1, "{t}");
    assert!(t.contains("[vars.SMTP_PORT]"), "{t}");
}

#[test]
fn spec_check_notes_suggested_fields_still_commented_out() {
    let p = Project::new()
        .dir(".git")
        .example("# Where the API lives\nAPI_URL=\nAPP_NAME=demo\n");
    run(p.path(), &["spec", "init"]).assert_code(0);
    let out = run(p.path(), &["spec", "check"]);
    out.assert_code(0);
    assert!(
        out.stdout
            .contains("1 variable has a suggested field still commented out (-v lists them)"),
        "{}",
        out.stdout
    );

    let out = run(p.path(), &["spec", "check", "-v"]);
    out.assert_code(0);
    assert!(
        out.stdout.contains("API_URL (format, description)"),
        "{}",
        out.stdout
    );
    // APP_NAME has nothing to suggest, so it is never listed.
    assert!(!out.stdout.contains("APP_NAME ("), "{}", out.stdout);

    let out = run(p.path(), &["spec", "check", "--format", "json"]);
    out.assert_code(0);
    let doc: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(doc["suggested"][0]["name"], "API_URL");
    assert_eq!(doc["suggested"].as_array().unwrap().len(), 1, "{doc}");
}

/// The note counts the contract's own commented lines: none when hints are
/// off, when the contract was written by hand, or when a hint has no value.
#[test]
fn spec_check_notes_nothing_the_contract_does_not_suggest() {
    let quiet = |p: &Project| {
        let out = run(p.path(), &["spec", "check", "-v"]);
        out.assert_code(0);
        assert!(
            !out.stdout.contains("commented out"),
            "{}\n{}",
            out.stdout,
            p.read(".evnx.toml")
        );
        let out = run(p.path(), &["spec", "check", "--format", "json"]);
        let doc: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        assert_eq!(doc["suggested"], serde_json::json!([]), "{doc}");
    };
    let template = "# Database\nDATABASE_URL=postgres://localhost/db\n# Port\nPORT=8000\n";

    // spec init --no-hints: no commented lines in the contract.
    let p = Project::new().dir(".git").example(template);
    run(p.path(), &["spec", "init", "--no-hints"]).assert_code(0);
    quiet(&p);

    // [spec] hints = false, even with hint lines left in the file.
    let p = Project::new().dir(".git").example(template);
    run(p.path(), &["spec", "init"]).assert_code(0);
    let t = p.read(".evnx.toml");
    std::fs::write(
        p.path().join(".evnx.toml"),
        format!("[spec]\nhints = false\n{t}"),
    )
    .unwrap();
    quiet(&p);

    // A hand-written contract with no comments.
    let p = Project::new()
        .dir(".git")
        .example("REQ_URL=\n# The port\nPORT=1\n")
        .toml("[vars.REQ_URL]\nrequired = true\n\n[vars.PORT]\nrequired = true\n");
    quiet(&p);

    // An empty description hint has nothing to uncomment.
    let p = Project::new()
        .dir(".git")
        .example("# The name\nAPP_NAME=x\n")
        .toml("[vars.APP_NAME]\nrequired = true\n# description = \"\"\n");
    quiet(&p);

    // A fresh `init` project.
    let p = Project::new().dir(".git");
    run(p.path(), &["init", "--with", "django,postgresql", "--yes"]).assert_code(0);
    quiet(&p);
}

/// evnx's own `(required)` marker is not a description.
#[test]
fn the_required_marker_is_not_a_description() {
    let p = Project::new()
        .dir(".git")
        .example("# (required)\nAPP_NAME=x\n# Main host (required)\nHOST=x\n");
    let out = run(p.path(), &["spec", "init", "--stdout"]);
    out.assert_code(0);
    assert!(!out.stdout.contains("\"(required)\""), "{}", out.stdout);
    assert!(
        out.stdout.contains("# description = \"Main host\""),
        "{}",
        out.stdout
    );
}

/// `spec init -n` / `--dry-run` print the block, as `--stdout` does, and write
/// nothing.
#[test]
fn spec_init_dry_run_is_stdout() {
    for flag in ["-n", "--dry-run"] {
        let p = Project::new().dir(".git").example("A_URL=\n");
        let out = run(p.path(), &["spec", "init", flag]);
        out.assert_code(0);
        assert!(
            out.stdout.contains("[vars.A_URL]"),
            "{flag}: {}",
            out.stdout
        );
        assert!(!p.path().join(".evnx.toml").exists(), "{flag}");
    }
}

/// kenly-web's template (DOGF-3 lite, DOGF-4): a comment saying the group may
/// stay unset makes both lines optional, and a service-role key under `VITE_`
/// is a secret with a note that it ships to the browser.
#[test]
fn dogf3_dogf4_kenly_web_template() {
    let template = "# Leave these unset to run the admin in demo mode\n\
                    VITE_SUPABASE_URL=\n\
                    VITE_SUPABASE_PUBLISHABLE_KEY=\n\
                    \n\
                    # The API\n\
                    VITE_API_URL=http://localhost:8000\n\
                    VITE_SUPABASE_SERVICE_ROLE_KEY=\n";
    let p = Project::new().dir(".git").example(template);
    let out = run(p.path(), &["spec", "init", "--stdout"]);
    out.assert_code(0);
    let s = &out.stdout;
    for name in ["VITE_SUPABASE_URL", "VITE_SUPABASE_PUBLISHABLE_KEY"] {
        let t = table(s, name);
        assert!(t.contains("required = false"), "{t}");
        assert!(t.contains("Leave these unset"), "{t}");
        assert!(!t.contains("\nsecret = true"), "{t}");
    }
    let role = table(s, "VITE_SUPABASE_SERVICE_ROLE_KEY");
    assert!(role.contains("\nsecret = true"), "{role}");
    assert!(role.contains("ships to the browser"), "{role}");
    assert!(!role.contains("Leave these unset"), "{role}");
}
