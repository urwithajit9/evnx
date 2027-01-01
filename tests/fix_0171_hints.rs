//! A command evnx prints keeps the arguments that say which files the run was
//! about.

mod support;

use support::{Project, run};

/// Runs `args` and checks that the output holds `hint`.
fn printed(p: &Project, args: &[&str], hint: &str) {
    let out = run(p.path(), args);
    let all = format!("{}{}", out.stdout, out.stderr);
    assert!(
        all.contains(hint),
        "{args:?} did not print {hint:?}:\n{all}"
    );
}

#[test]
fn undo_clear_keeps_the_file() {
    let p = Project::new().env("A=1\n").file(".env.bak", "A=0\n");
    printed(
        &p,
        &["undo", "--clear", ".env"],
        "evnx undo --clear .env --yes",
    );
}

#[test]
fn modal_hint_keeps_the_env_file() {
    let p = Project::new()
        .env("K=dev\n")
        .file(".env.prod", "K=old\n")
        .file(".evnx.toml", "[targets.modal]\nsecret = \"app\"\n");
    printed(
        &p,
        &["set", "K=new", "--env", ".env.prod", "--yes"],
        "evnx migrate --to modal --env .env.prod --overwrite",
    );
}

#[test]
fn migrate_github_keeps_the_env_file_and_not_the_token() {
    let p = Project::new().env("K=1\n").file(".env.prod", "K=2\n");
    let token = ["ghp_", &"a1".repeat(18)].concat();
    let args = [
        "migrate",
        "--to",
        "github",
        "--repo",
        "o/r",
        "--env",
        ".env.prod",
        "--github-token",
        &token,
    ];
    let out = run(p.path(), &args);
    let all = format!("{}{}", out.stdout, out.stderr);
    assert!(
        all.contains("evnx migrate --to github --repo o/r --env .env.prod --yes"),
        "{all}"
    );
    assert!(!all.contains(&token), "the token was repeated");
}

#[test]
fn baseline_hint_keeps_the_scanned_path() {
    let value = ["q8Zr2LmV9xTbN4cW", "kP7sHdY3fJgA6eRu"].concat();
    let p = Project::new().file("a/x.py", &format!("client_secret = \"{value}\"\n"));
    printed(&p, &["scan", "a"], "evnx scan a --update-baseline");
}

#[test]
fn remove_everywhere_hint_keeps_the_folder() {
    let p = Project::new()
        .file("app/.env", "A=1\nB=1\n")
        .file("app/.env.prod", "B=1\n")
        .file("app/.env.example", "A=\nB=\n");
    printed(
        &p,
        &[
            "validate",
            "--env",
            "app/.env",
            "--example",
            "app/.env.example",
        ],
        "evnx remove A --all --dir ./app",
    );
}

#[test]
fn remove_check_hint_keeps_the_folder() {
    let p = Project::new().file("app/.env", "OLD=1\n");
    printed(
        &p,
        &["remove", "OLD", "--dir", "app", "--check"],
        "evnx remove OLD --all --dir app",
    );
}

#[test]
fn still_present_hint_keeps_the_environment() {
    let p = Project::new()
        .env("A=dev\n")
        .file(".env.staging", "A=stg\n")
        .example("A=\n");
    printed(
        &p,
        &["remove", "A", "--env-name", "staging", "--yes"],
        "evnx remove A --template --env-name staging",
    );
}

#[test]
fn rename_everywhere_hint_keeps_the_folder() {
    let p = Project::new()
        .file("app/.env", "OLD=1\n")
        .file("app/.env.example", "OLD=\n");
    printed(
        &p,
        &["rename", "OLD", "NEW", "--dir", "app", "--yes"],
        "evnx rename OLD NEW --all --dir app",
    );
}

#[test]
fn remove_and_rename_without_a_terminal_keep_flags_and_quotes() {
    let p = Project::new()
        .env("T_1=dev\n")
        .file(".env.prod", "T_1=prod\n");
    printed(
        &p,
        &["remove", "T_*", "--env-name", "prod", "--all-names"],
        "evnx remove 'T_*' --env-name prod --all-names --yes",
    );
    printed(
        &p,
        &["rename", "T_1", "T_2", "--env-name", "prod"],
        "evnx rename T_1 T_2 --env-name prod --yes",
    );
}

#[test]
fn template_only_hint_names_the_environment_template() {
    let p = Project::new()
        .env("A=1\n")
        .example("A=\n")
        .file(".env.prod", "A=2\n")
        .file(".env.prod.example", "A=\nOLD=\n");
    printed(
        &p,
        &["sync", "--env-name", "prod", "--yes"],
        "evnx remove OLD --template --env-name prod",
    );
}

#[test]
fn template_only_hint_gives_no_command_for_another_template() {
    let p = Project::new().env("A=1\n").file("env.sample", "A=\nOLD=\n");
    let out = run(p.path(), &["sync", "--example", "env.sample", "--yes"]);
    out.assert_contains("by editing that file");
}

#[test]
fn set_hints_keep_the_environment_and_the_value() {
    let p = Project::new().env("A=1\n").file(".env.prod", "A=1\n");
    printed(
        &p,
        &["set", "NEW", "--env-name", "prod"],
        "evnx set NEW=VALUE --env-name prod",
    );
    printed(
        &p,
        &["set", "A=2", "--env-name", "prod"],
        "evnx set A=2 --env-name prod --yes",
    );
}

#[test]
fn get_reveal_hint_keeps_the_environment() {
    let p = Project::new()
        .env("API_TOKEN=a\n")
        .file(".env.prod", "API_TOKEN=b\n");
    printed(
        &p,
        &["get", "API_TOKEN", "--env-name", "prod"],
        "evnx get API_TOKEN --env-name prod --reveal",
    );
}

#[test]
fn restore_hint_keeps_the_output() {
    let p = Project::new().env("A=1\n").file(".env.prod", "A=2\n");
    let pass = ["correct-horse", "-battery-staple-9"].concat();
    let p = p.file("pw", &pass);
    run(p.path(), &["backup", ".env", "--key-file", "pw"]).assert_code(0);
    printed(
        &p,
        &[
            "restore",
            ".env.backup",
            "--output",
            ".env.prod",
            "--key-file",
            "pw",
        ],
        "evnx restore .env.backup --output .env.prod --key-file pw --yes",
    );
}

#[test]
fn template_replace_hint_keeps_the_env_file() {
    let p = Project::new()
        .env("A=1\n")
        .file(".env.prod", "A=2\n")
        .file("t.tpl", "v={{A}}\n")
        .file("out.conf", "old\n");
    printed(
        &p,
        &[
            "template",
            "--input",
            "t.tpl",
            "--output",
            "out.conf",
            "--env",
            ".env.prod",
        ],
        "evnx template --input t.tpl --output out.conf --env .env.prod --force",
    );
}

#[test]
fn prune_hint_keeps_the_template() {
    let p = Project::new().env("A=1\n").file("env.sample", "A=\nOLD=\n");
    printed(
        &p,
        &["sync", "--prune", "--example", "env.sample"],
        "evnx sync --prune --example env.sample --yes",
    );
}

#[test]
fn undo_names_files_from_the_current_folder() {
    let p = Project::new()
        .file(".git/HEAD", "ref: refs/heads/main\n")
        .file("api/.env", "A=1\n")
        .file("web/.env", "A=1\n");
    let api = p.path().join("api");
    run(&api, &["set", "A=2", "--yes"]).assert_code(0);
    run(&p.path().join("web"), &["set", "A=3", "--yes"]).assert_code(0);
    let out = run(&api, &["history"]);
    assert!(!out.stdout.contains("api/.env "), "{}", out.stdout);
    run(&api, &["undo", ".env", "--yes"]).assert_code(0);
}
