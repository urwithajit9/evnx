//! `evnx spec set` (DOGF-5) and `evnx rename` (DOGF-6), end to end.

mod support;

use support::{Project, run};

const CONTRACT: &str = "\
# kenly-web

[vars.VITE_API_URL]
required = false
# description = \"\"

[vars.VITE_SUPABASE_ANON_KEY]
required = true
secret = true
";

fn contract() -> Project {
    Project::new().git().file(".evnx.toml", CONTRACT)
}

#[test]
fn dogf5_set_writes_only_the_fields_and_undo_reverts() {
    let p = contract();
    let out = run(
        p.path(),
        &["spec", "set", "VITE_API_URL", "required=true", "format=url"],
    );
    out.assert_code(0);
    assert!(out.stdout.contains("format = \"url\""), "{}", out.stdout);
    assert_eq!(
        p.read(".evnx.toml"),
        CONTRACT.replacen(
            "required = false\n",
            "required = true\nformat = \"url\"\n",
            1
        )
    );
    let undo = run(p.path(), &["undo", ".evnx.toml", "--yes"]);
    undo.assert_code(0);
    assert!(!undo.stdout.contains("value changes"), "{}", undo.stdout);
    assert_eq!(p.read(".evnx.toml"), CONTRACT);
}

#[test]
fn dogf5_dry_run_shows_the_lines_and_quiet_says_nothing() {
    let p = contract();
    let args = ["spec", "set", "VITE_SUPABASE_ANON_KEY", "--unset", "secret"];
    let out = run(p.path(), &[&args[..], &["-n"]].concat());
    out.assert_code(0);
    assert!(out.stdout.contains("- secret = true"), "{}", out.stdout);
    assert_eq!(p.read(".evnx.toml"), CONTRACT);

    let out = run(p.path(), &[&args[..], &["-q"]].concat());
    out.assert_code(0);
    assert_eq!(out.stdout, "");
    assert_eq!(
        p.read(".evnx.toml"),
        CONTRACT.replacen("secret = true\n", "", 1)
    );
}

#[test]
fn dogf5_a_new_name_needs_create() {
    let p = contract();
    let out = run(p.path(), &["spec", "set", "PORT", "format=port"]);
    out.assert_code(2);
    assert!(out.stderr.contains("--create"), "{}", out.stderr);
    run(
        p.path(),
        &["spec", "set", "PORT", "format=port", "--create"],
    )
    .assert_code(0);
    assert_eq!(
        p.read(".evnx.toml"),
        format!("{CONTRACT}\n[vars.PORT]\nformat = \"port\"\n")
    );
    for bad in [
        &["spec", "set", "PORT"][..],
        &["spec", "set", "PORT", "format=prt"],
    ] {
        run(p.path(), bad).assert_code(2);
    }
}

/// kenly-web's rename: everything follows, and nothing but the name changes.
#[test]
fn dogf6_all_renames_every_file_and_validate_passes() {
    let env = "# from the dashboard\nVITE_SUPABASE_ANON_KEY=\"sb_publishable_x\" # login\nVITE_API_URL=https://a.dev\n";
    let example = "VITE_SUPABASE_ANON_KEY=\nVITE_API_URL=\n";
    let p = contract()
        .env(env)
        .file(".env.local", env)
        .example(example)
        .file(
            "src/client.ts",
            "const k = import.meta.env.VITE_SUPABASE_ANON_KEY;\n",
        )
        .file("dist/out.js", "VITE_SUPABASE_ANON_KEY\n")
        .file(".gitignore", ".env*\n!.env.example\ndist/\n*.bak\n.evnx/\n");
    let to = |s: &str| s.replace("VITE_SUPABASE_ANON_KEY", "VITE_SUPABASE_PUBLISHABLE_KEY");
    let out = run(
        p.path(),
        &[
            "rename",
            "VITE_SUPABASE_ANON_KEY",
            "VITE_SUPABASE_PUBLISHABLE_KEY",
            "--all",
            "--code",
            "--yes",
        ],
    );
    out.assert_code(0);
    assert!(out.stdout.contains("src/client.ts:1"), "{}", out.stdout);
    assert!(!out.stdout.contains("dist/"), "{}", out.stdout);
    assert!(!out.stdout.contains("sb_publishable_x"), "{}", out.stdout);
    assert_eq!(p.read(".env"), to(env));
    assert_eq!(p.read(".env.local"), to(env));
    assert_eq!(p.read(".env.example"), to(example));
    assert_eq!(p.read(".evnx.toml"), to(CONTRACT));
    assert_eq!(p.read(".env.bak"), env);
    assert_eq!(
        p.read("src/client.ts"),
        "const k = import.meta.env.VITE_SUPABASE_ANON_KEY;\n"
    );
}

#[test]
fn dogf6_one_file_by_default_and_it_names_the_rest() {
    let p = contract()
        .env("VITE_API_URL=x\n")
        .example("VITE_API_URL=\n");
    let args = ["rename", "VITE_API_URL", "API_URL"];
    run(p.path(), &args).assert_code(4);
    let out = run(p.path(), &[&args[..], &["--yes"]].concat());
    out.assert_code(0);
    assert!(out.stdout.contains("--all"), "{}", out.stdout);
    assert_eq!(p.read(".env"), "API_URL=x\n");
    assert_eq!(p.read(".env.example"), "VITE_API_URL=\n");
    assert_eq!(p.read(".evnx.toml"), CONTRACT);
}

#[test]
fn dogf6_a_name_that_is_there_needs_force() {
    let p = Project::new().git().env("A=1\nB=2\n");
    run(p.path(), &["rename", "A", "B", "--yes"]).assert_code(2);
    assert_eq!(p.read(".env"), "A=1\nB=2\n");
    let out = run(p.path(), &["rename", "A", "B", "--force", "--yes"]);
    out.assert_code(0);
    assert!(out.stderr.contains("different values"), "{}", out.stderr);
    assert_eq!(p.read(".env"), "B=2\n");
}

#[test]
fn t17_11_a_new_name_that_starts_with_a_digit_is_refused() {
    let p = Project::new().git().env("DB_URL=x\n1OLD=y\n");
    let out = run(p.path(), &["rename", "DB_URL", "1BAD", "--yes"]);
    out.assert_code(2);
    out.assert_contains("starts with a digit");
    assert!(p.read(".env").contains("DB_URL=x"));

    // Away from such a name is the repair, so it still works.
    run(p.path(), &["rename", "1OLD", "OLD", "--yes"]).assert_code(0);
    assert!(p.read(".env").contains("\nOLD=y"));
}
