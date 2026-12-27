//! Fixes before 0.17.0: B2, B3 and B6a of the 0.16.2 plan, and Fa05-a and
//! Fa10-a of the `evnx add` manual pass, and the 0.17.0 test pass (T17).

mod support;

use support::{Project, run};

fn line<'a>(text: &'a str, name: &str) -> &'a str {
    let prefix = format!("{name}=");
    text.lines()
        .find(|l| l.starts_with(&prefix))
        .unwrap_or_else(|| panic!("{name} not written:\n{text}"))
}

/// B2: a `# NAME=` line is filled where it stands, not added again.
#[test]
fn b2_forward_sync_fills_a_commented_name() {
    let p = Project::new()
        .env("APP=1\nPRICE_ID=pri_1\nNEW=x\n")
        .example("APP=1\n# The paid plan.\n# PRICE_ID=\nLAST=1\n");
    run(p.path(), &["sync", "--direction", "forward", "--yes"]).assert_code(0);
    let t = p.read(".env.example");
    assert!(
        t.starts_with("APP=1\n# The paid plan.\nPRICE_ID=YOUR_VALUE_HERE\nLAST=1\n"),
        "{t}"
    );
    assert_eq!(t.matches("PRICE_ID").count(), 1, "{t}");
    assert!(t.contains("# Synced from .env\nNEW="), "{t}");
}

/// With nothing left to append there is no empty "Synced from" block.
#[test]
fn b2_no_heading_when_every_name_was_filled() {
    let p = Project::new().env("A=x\n").example("# A=\n");
    run(p.path(), &["sync", "--direction", "forward", "--yes"]).assert_code(0);
    assert_eq!(p.read(".env.example"), "A=YOUR_VALUE_HERE\n");
}

/// B3: numbers, booleans and `secret = false` are copied; nothing that could be
/// a secret is.
#[test]
fn b3_forward_sync_copies_safe_defaults_only() {
    let p = Project::new()
        .env(
            "REFRESH_TOKEN_EXPIRY_DAYS=30\nSESSION_ONLY=false\nENVIRONMENT=development\n\
             LEVEL=debug\nDEBUG=true\nDB_PASSWORD=99887766\nLOGIN_PIN=1234\n\
             SIGN_TOKEN=5551234\nCARD=4242424242424242\n\
             STRIPE=sk_live_51HqJ8sKZvKYlo2Cabcdefgh\n",
        )
        .file(
            ".evnx.toml",
            "[vars.ENVIRONMENT]\nsecret = false\n[vars.SIGN_TOKEN]\nsecret = true\n\
             [vars.STRIPE]\nsecret = false\n",
        )
        .example("");
    let out = run(p.path(), &["sync", "--direction", "forward", "--yes"]);
    out.assert_code(0)
        .assert_contains("REFRESH_TOKEN_EXPIRY_DAYS, SESSION_ONLY, ENVIRONMENT");
    let t = p.read(".env.example");
    for kept in [
        "REFRESH_TOKEN_EXPIRY_DAYS=30",
        "SESSION_ONLY=false",
        "ENVIRONMENT=development",
        "DEBUG=false",
    ] {
        assert!(t.lines().any(|l| l == kept), "{kept} missing:\n{t}");
    }
    assert_eq!(line(&t, "LEVEL"), "LEVEL=YOUR_VALUE_HERE");
    for secret in ["99887766", "1234", "4242", "sk_live"] {
        assert!(!t.contains(secret), "{secret} was copied:\n{t}");
    }
}

/// B6a: `# NAME=` in the template is an answer; the name is not "new".
#[test]
fn b6a_from_source_does_not_propose_a_commented_name() {
    let p = Project::new()
        .file(
            "app.js",
            "const a = process.env.OPTIONAL_ONE;\nconst b = process.env.BRAND_NEW;\n",
        )
        .example("APP=1\n# OPTIONAL_ONE=\n");
    run(p.path(), &["init", "--from-source", "--dry-run"])
        .assert_code(0)
        .assert_contains("would add 1 variable: BRAND_NEW")
        .assert_not_contains("OPTIONAL_ONE");
}

fn git(p: &Project, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(p.path())
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Fa05-a: the `.env` that `add` writes to is protected with its backup.
#[test]
fn fa05_add_protects_an_existing_env() {
    let p = Project::new().env("A=1\n").private(".env");
    git(&p, &["init", "-q"]);
    run(p.path(), &["add", "service", "redis", "--dry-run"])
        .assert_code(0)
        .assert_contains(".gitignore: would add .env,");
    assert!(!p.path().join(".gitignore").exists());
    run(p.path(), &["add", "service", "redis", "--yes"])
        .assert_code(0)
        .assert_not_contains("may contain secrets and is not in .gitignore");
    let status = git(&p, &["status", "--short", "-uall"]);
    assert!(status.contains(".env.example"), "{status}");
    for private in ["?? .env\n", ".env.bak"] {
        assert!(!status.contains(private), "{private} is exposed:\n{status}");
    }
}

/// A project whose own rules cover `.env` gets no second set.
#[test]
fn fa05_the_users_own_rule_is_enough() {
    let p = Project::new()
        .env("A=1\n")
        .private(".env")
        .file(".gitignore", ".env\n*.bak\n.evnx/\n");
    git(&p, &["init", "-q"]);
    run(p.path(), &["add", "service", "redis", "--yes"]).assert_code(0);
    assert_eq!(p.read(".gitignore"), ".env\n*.bak\n.evnx/\n");
}

/// Fa10-a: a blank id is a missing one: exit 2, nothing written, no crash.
#[test]
fn fa10_a_blank_id_is_refused() {
    for kind in ["service", "framework", "blueprint"] {
        for id in ["", " "] {
            let p = Project::new();
            run(p.path(), &["add", kind, id, "--yes"])
                .assert_code(2)
                .assert_contains("given")
                .assert_not_contains("Did you mean");
            assert!(!p.path().join(".env.example").exists());
        }
    }
}

/// T17-1: a long path with non-ASCII letters crashed the "Variables to Add" box.
#[test]
fn t17_1_sync_with_a_long_accented_path() {
    for lead in ["a", "aa", "aaa"] {
        let dir = format!("{lead}{}", "é".repeat(40));
        let p = Project::new()
            .file(&format!("{dir}/.env"), "A=x\nB=y\n")
            .file(&format!("{dir}/.env.example"), "A=\n");
        let env = format!("{dir}/.env");
        let example = format!("{dir}/.env.example");
        run(
            p.path(),
            &[
                "sync",
                "--env",
                &env,
                "--example",
                &example,
                "--direction",
                "forward",
                "--dry-run",
            ],
        )
        .assert_code(0)
        .assert_contains("Variables to Add");
    }
}

/// T17-3: nothing has changed while evnx is still asking, and the command to
/// copy keeps the size.
#[test]
fn t17_3_a_proposed_value_is_not_called_changed() {
    let p = Project::new().env("SESSION_SECRET=q7Zt2LmX9vKc4RbW8nYp\n");
    run(p.path(), &["set", "SESSION_SECRET", "--generate=16"])
        .assert_code(4)
        .assert_contains("SESSION_SECRET  would change")
        .assert_contains("evnx set SESSION_SECRET --generate=16 --yes")
        .assert_not_contains("SESSION_SECRET  changed");
}

/// T17-4: `.evnx.toml` is named as the other files are.
#[test]
fn t17_4_the_undo_hint_is_short() {
    let p = Project::new().file(".evnx.toml", "[vars.A]\nrequired = true\n");
    run(p.path(), &["spec", "set", "A", "secret=true"])
        .assert_code(0)
        .assert_contains("undo: evnx undo .evnx.toml");
}

/// T17-5, T17-6: `remove` names only the places that hold the value.
#[test]
fn t17_6_remove_claims_only_what_is_true() {
    let p = Project::new()
        .env("KEEP=1\nOLD=2\n")
        .private(".env")
        .file(".gitignore", "*.bak\n.evnx/\n");
    git(&p, &["init", "-q"]);
    run(p.path(), &["remove", "OLD", "--yes"])
        .assert_code(0)
        .assert_contains("not covered by .gitignore: it could be committed")
        .assert_contains("The value still exists in ./.env.bak. Rotate")
        .assert_not_contains("git history")
        .assert_not_contains("vault");
    git(&p, &["add", "-f", ".env"]);
    git(
        &p,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "commit",
            "-qm",
            "x",
        ],
    );
    run(p.path(), &["remove", "KEEP", "--yes"])
        .assert_code(0)
        .assert_contains("git history");
}
