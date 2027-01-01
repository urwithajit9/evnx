//! Fixes to the commands that write env files and templates.

mod support;

use support::{Project, run};

#[test]
fn add_custom_refuses_a_value_given_as_a_name_and_does_not_repeat_it() {
    let p = Project::new().env("A=1\n");
    let value = format!("sk_{}_51HqJ8sKZvKYlo2Cabcdefgh", "live");
    for args in [
        ["add", "custom", "STRIPE_KEY", value.as_str(), "--yes"],
        ["add", "custom", "DB_PASSWORD", "hunter2canary", "--yes"],
    ] {
        let out = run(p.path(), &args);
        assert_ne!(out.code, Some(0));
        let said = format!("{}{}", out.stdout, out.stderr);
        assert!(!said.contains(args[3]), "{said}");
        assert_eq!(p.read(".env"), "A=1\n");
    }
}

#[test]
fn sync_copies_neither_a_numeric_password_nor_a_referenced_value() {
    let p = Project::new()
        .env(
            "PGPASSWORD=73829104\nDBPASSWORD=73829105\nSSHPASS=73829106\nCVV=737\n\
             LIMIT=${PGPASSWORD}\nTTL_SECONDS=60\n",
        )
        .example("");
    run(p.path(), &["sync", "--direction", "forward", "--yes"]).assert_code(0);
    let t = p.read(".env.example");
    for v in ["73829104", "73829105", "73829106", "737\n"] {
        assert!(!t.contains(v), "{t}");
    }
    assert!(t.contains("TTL_SECONDS=60"), "{t}");
}

#[test]
fn remove_and_rename_refuse_a_file_with_an_unreadable_line() {
    let p = Project::new()
        .env("OLD=dev\n")
        .file(".env.prod", "OLD=1\nA=\"x\n");
    run(p.path(), &["remove", "OLD", "--all", "--yes"]).assert_code(2);
    run(
        p.path(),
        &["rename", "OLD", "NEW", "--env-name", "prod", "--yes"],
    )
    .assert_code(2);
    assert_eq!(p.read(".env"), "OLD=dev\n");
}

#[cfg(unix)]
#[test]
fn remove_all_edits_a_linked_env_file() {
    let p = Project::new()
        .env("OLD=1\n")
        .file("shared/local.env", "OLD=2\nKEEP=1\n");
    std::os::unix::fs::symlink("shared/local.env", p.path().join(".env.local")).unwrap();
    run(p.path(), &["remove", "OLD", "--all", "--yes"]).assert_code(0);
    assert_eq!(p.read("shared/local.env"), "KEEP=1\n");
}

#[test]
fn add_refuses_a_file_with_an_unclosed_quote() {
    let p = Project::new().env("A=\"abc\n");
    let out = run(p.path(), &["add", "custom", "NEW=1", "--yes"]);
    assert_ne!(out.code, Some(0));
    assert_eq!(p.read(".env"), "A=\"abc\n");
}

#[test]
fn validate_fix_leaves_values_that_only_resemble_placeholders_or_ports() {
    let text = "TRANSPORT_QUEUE=todo_jobs\nREPORT_DB_NAME=todos\n";
    let p = Project::new().env(text).example(text);
    run(p.path(), &["validate", "--fix"]);
    assert_eq!(p.read(".env"), text);
}

#[test]
fn validate_fix_rewrites_only_the_line_in_effect() {
    let p = Project::new()
        .env("SECRET_KEY=first-value-Zq9\nSECRET_KEY=changeme\n")
        .example("SECRET_KEY=\n");
    run(p.path(), &["validate", "--fix"]);
    let t = p.read(".env");
    assert!(t.starts_with("SECRET_KEY=first-value-Zq9\n"), "{t}");
    assert!(!t.contains("changeme"), "{t}");
}

#[test]
fn a_writer_stops_while_another_run_holds_the_file() {
    let p = Project::new()
        .env("A=1\n")
        .file(".evnx-.env.lock", "held\n");
    let out = run(p.path(), &["add", "custom", "NEW=1", "--yes"]);
    assert_ne!(out.code, Some(0));
    assert_eq!(p.read(".env"), "A=1\n");
}
