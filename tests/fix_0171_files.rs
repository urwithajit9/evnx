//! `template`, `doctor`, `convert`, `spec set` and `init` on inputs that
//! crashed, passed wrongly or lost text.

mod support;

use std::process::Command;
use support::{Project, run};

fn git(p: &Project, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(p.path())
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
}

#[test]
fn template_copies_non_ascii_text() {
    let p = Project::new()
        .env("A=1\n")
        .file("t.tpl", "\u{feff}# D\u{e9}ploiement\nx={{A}} \\\u{e9}\n");
    run(p.path(), &["template", "t.tpl", "out"]).assert_code(0);
    assert_eq!(p.read("out"), "\u{feff}# D\u{e9}ploiement\nx=1 \\\u{e9}\n");
}

#[test]
fn a_gitignore_header_with_a_bom_and_a_space_is_found() {
    let header = format!("\u{feff}{} \n", evnx::core::gitignore::SECTION_HEADER);
    let p = Project::new().env("A=1\n").file(".gitignore", &header);
    git(&p, &["init", "-q"]);
    run(p.path(), &["doctor", "--fix"]);
    let t = p.read(".gitignore");
    assert!(t.lines().any(|l| l == ".env"), "{t}");
    assert_eq!(t.matches("evnx generated").count(), 1, "{t}");
}

#[test]
fn doctor_does_not_pass_when_git_refuses_to_answer() {
    let p = Project::new()
        .env("A=1\n")
        .example("A=\n")
        .file(".gitignore", ".env\n");
    // A `.git` that git cannot read.
    std::fs::write(p.path().join(".git"), "gitdir: /nonexistent\n").unwrap();
    let out = run(p.path(), &["doctor"]);
    out.assert_code(2).assert_contains("could not run");
}

#[test]
fn a_new_env_wildcard_keeps_the_template_visible() {
    let p = Project::new()
        .env("A=1\n")
        .file(".env.local", "A=2\n")
        .example("A=\n")
        .file(".gitignore", ".env\n!.env.example\n");
    git(&p, &["init", "-q"]);
    run(p.path(), &["doctor", "--fix"]);
    git(&p, &["add", ".env.example"]);
}

#[test]
fn secrets_stay_secret_when_renamed_or_encoded() {
    let password = ["redis://:", "pw1", "@h"].concat();
    let p = Project::new().env(&format!("SIGNING_KEY=abc\nCACHE={password}\n"));
    let args = [
        "convert",
        "--to",
        "terraform",
        "--terraform-declarations",
        "--base64",
        "--transform",
        "camelCase",
    ];
    let out = run(p.path(), &args);
    out.assert_code(0);
    out.assert_contains("sensitive = true");
    assert!(!p.path().join("-").exists());
    let out = run(
        p.path(),
        &["convert", "--to", "vercel", "--base64", "-o", "-"],
    );
    out.assert_code(0).assert_contains("\"sensitive\"");
    assert!(!p.path().join("-").exists());
}

#[test]
fn upload_scripts_stop_on_failure_and_kubernetes_keys_are_quoted() {
    let p = Project::new().env("YES=2\n");
    run(
        p.path(),
        &[
            "convert",
            "--to",
            "gcp-secrets",
            "--project",
            "my-project-1",
        ],
    )
    .assert_contains("set -eu");
    run(p.path(), &["convert", "--to", "k8s", "--name", "app"]).assert_contains("\"YES\":");
}

#[test]
fn init_keeps_a_backup_of_the_env_it_appends_to() {
    let p = Project::new().env("PORT=1\n");
    run(p.path(), &["init", "--with", "redis", "--yes"]).assert_code(0);
    assert_eq!(p.read(".env.bak"), "PORT=1\n");
}

#[test]
fn spec_set_keeps_the_comment_above_a_field() {
    let p = Project::new().file(
        ".evnx.toml",
        "[vars.A]\n# agreed with ops\nrequired = true\n",
    );
    run(p.path(), &["spec", "set", "A", "required=false"]).assert_code(0);
    assert!(
        p.read(".evnx.toml")
            .contains("# agreed with ops\nrequired = false")
    );
    run(p.path(), &["spec", "set", "A", "--unset", "required"]).assert_code(0);
    let t = p.read(".evnx.toml");
    assert!(t.contains("# agreed with ops"), "{t}");
}

#[test]
fn doctor_says_so_when_the_git_index_is_damaged() {
    let dir = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        assert!(
            std::process::Command::new("git")
                .arg("-C")
                .arg(dir.path())
                .args(args)
                .output()
                .unwrap()
                .status
                .success()
        );
    };
    git(&["init", "-q"]);
    std::fs::write(dir.path().join(".env"), "A=1\n").unwrap();
    git(&["add", "-f", ".env"]);
    std::fs::write(dir.path().join(".git/index"), "damaged").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_evnx"))
        .arg("doctor")
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}
