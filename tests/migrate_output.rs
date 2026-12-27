//! What `evnx migrate` reads, and what it writes where (R-migrate).
//!
//! - I-104: `--strip-prefix` / `--add-prefix` could turn two names into one;
//!   one value was dropped and the run said only "1 of 2 secrets remain".
//!   Refused now, exit 2, naming both; `--allow-collisions` keeps the last
//!   (DEC-PL2, the rule convert follows).
//! - I-111: the commands shared stdout with the banner, status lines and the
//!   summary, so `> run.sh` saved something that was not a script.
//!   `--print-only` writes only commands to stdout.
//! - I-105: `-q` left the destination's own status lines in place; the
//!   `--from` help did not say what happens without a terminal.
//! - I-108: `--github-token` puts the token in `ps` and shell history; evnx
//!   now says so when it is used, and not when the token comes from
//!   `GITHUB_TOKEN`.
//! - I-031, S-M1: migrate had no `--env-name` and ignored
//!   `[defaults] env_name`, so it pushed `.env` while every other command
//!   read `.env.staging`.
#![cfg(all(unix, feature = "migrate"))]

mod support;

use support::{Project, run, run_with};

fn migrate(p: &Project, args: &[&str]) -> support::Output {
    let mut full = vec!["migrate", "--from", "env-file"];
    full.extend_from_slice(args);
    run(p.path(), &full)
}

// ── collisions (I-104) ──────────────────────────────────────────────────────

#[test]
fn t_i104_a_rename_that_merges_two_names_is_refused() {
    let p = Project::new().env("API_X=1\nX=2\n");
    let out = migrate(
        &p,
        &[
            "--to",
            "heroku",
            "--heroku-app",
            "demo-app",
            "--strip-prefix",
            "API_",
        ],
    );
    out.assert_code(2);
    assert!(out.stderr.contains("API_X, X → X"), "{}", out.stderr);
    assert!(out.stderr.contains("--allow-collisions"), "{}", out.stderr);
    assert!(!out.stdout.contains("config:set"), "{}", out.stdout);
}

#[test]
fn t_i104_allow_collisions_keeps_the_last_value_and_says_so() {
    let p = Project::new().env("API_X=1\nX=2\n");
    let out = migrate(
        &p,
        &[
            "--to",
            "heroku",
            "--heroku-app",
            "demo-app",
            "--strip-prefix",
            "API_",
            "--allow-collisions",
        ],
    );
    out.assert_code(0);
    assert!(
        out.stdout
            .contains("heroku config:set --app demo-app \\\n  X='2'\n"),
        "{}",
        out.stdout
    );
    assert!(out.stderr.contains("kept the value of X"), "{}", out.stderr);
}

/// Azure Key Vault ignores case and turns `_` into `-`: `A_B` and `a_b` are
/// one secret there, and `az keyvault secret set` would overwrite in silence.
#[test]
fn t_i104_names_the_destination_folds_together_are_refused() {
    let p = Project::new().env("A_B=1\na_b=2\n");
    let out = migrate(
        &p,
        &["--to", "azure-keyvault", "--vault-name", "demo-vault"],
    );
    out.assert_code(2);
    assert!(out.stderr.contains("A_B"), "{}", out.stderr);
    assert!(out.stderr.contains("a_b"), "{}", out.stderr);
    assert!(!out.stdout.contains("az keyvault"), "{}", out.stdout);
}

// ── --print-only (I-111) ────────────────────────────────────────────────────

const PRINTERS: &[&[&str]] = &[
    &["--to", "aws-secrets-manager", "--secret-name", "prod/app"],
    &["--to", "gcp-secret-manager", "--project", "my-proj"],
    &["--to", "azure-keyvault", "--vault-name", "demo-vault"],
    &["--to", "heroku", "--heroku-app", "demo-app"],
    &["--to", "vercel", "--vercel-project", "prj_1"],
    &[
        "--to",
        "doppler",
        "--project",
        "p",
        "--doppler-config",
        "dev",
    ],
    &[
        "--to",
        "infisical",
        "--project",
        "p",
        "--infisical-env",
        "dev",
    ],
    &[
        "--to",
        "railway",
        "--railway-project",
        "p-1",
        "--railway-environment",
        "production",
    ],
];

/// `evnx migrate … --print-only > run.sh` saves a script: stdout holds the
/// commands and nothing else, and `sh -n` reads it.
#[test]
fn t_i111_print_only_writes_only_commands_to_stdout() {
    let p = Project::new().env("APP_NAME=demo app\nAPI_SECRET=abc123\nPORT=8080\n");
    for args in PRINTERS {
        let mut full = args.to_vec();
        full.push("--print-only");
        let out = migrate(&p, &full);
        out.assert_code(0);
        for noise in [
            "Loaded",
            "Summary",
            "Next steps",
            "Install:",
            "Requires",
            "migration",
            "Run ",
            "Docs:",
        ] {
            assert!(
                !out.stdout.contains(noise),
                "{args:?}: {noise:?} on stdout:\n{}",
                out.stdout
            );
        }
        assert!(
            out.stderr.contains("Summary"),
            "{args:?}: the summary moves to stderr:\n{}",
            out.stderr
        );
        std::fs::write(p.path().join("run.sh"), &out.stdout).unwrap();
        let check = std::process::Command::new("sh")
            .args(["-n", "run.sh"])
            .current_dir(p.path())
            .output()
            .unwrap();
        assert!(
            check.status.success(),
            "{args:?}: not a script:\n{}\n{}",
            out.stdout,
            String::from_utf8_lossy(&check.stderr)
        );
    }
}

/// Without `--print-only` the output is what it was.
#[test]
fn t_i111_default_output_keeps_status_on_stdout() {
    let p = Project::new().env("A=1\n");
    let out = migrate(&p, &["--to", "heroku", "--heroku-app", "demo-app"]);
    out.assert_code(0);
    assert!(out.stdout.contains("Loaded 1 secret"), "{}", out.stdout);
    assert!(out.stdout.contains("Summary"), "{}", out.stdout);
    assert!(out.stdout.contains("config:set"), "{}", out.stdout);
}

#[test]
fn t_i111_print_only_is_refused_where_nothing_is_printed() {
    let p = Project::new().env("A=1\n");
    let github = migrate(&p, &["--to", "github", "--repo", "o/r", "--print-only"]);
    github.assert_code(2);
    assert!(github.stderr.contains("--print-only"), "{}", github.stderr);

    let dry = migrate(
        &p,
        &[
            "--to",
            "heroku",
            "--heroku-app",
            "demo-app",
            "--print-only",
            "--dry-run",
        ],
    );
    dry.assert_code(2);
    assert!(dry.stderr.contains("--print-only"), "{}", dry.stderr);
}

// ── -q and --from (I-105) ───────────────────────────────────────────────────

#[test]
fn t_i105_quiet_leaves_the_commands_and_the_summary() {
    let p = Project::new().env("A=1\n");
    let out = run(
        p.path(),
        &[
            "-q",
            "migrate",
            "--from",
            "env-file",
            "--to",
            "heroku",
            "--heroku-app",
            "demo-app",
        ],
    );
    out.assert_code(0);
    for gone in [
        "Heroku Config Vars migration",
        "Requires",
        "Install:",
        "Run this",
    ] {
        assert!(!out.stdout.contains(gone), "{gone:?}:\n{}", out.stdout);
    }
    assert!(out.stdout.contains("heroku config:set"), "{}", out.stdout);
    assert!(
        out.stdout.contains("command(s) generated"),
        "{}",
        out.stdout
    );
}

#[test]
fn t_i105_from_help_says_what_happens_without_a_terminal() {
    let p = Project::new();
    let out = run(p.path(), &["migrate", "--help"]);
    out.assert_code(0);
    let help = out.stdout.replace('\n', " ");
    assert!(help.contains("asks in a terminal"), "{}", out.stdout);
    assert!(help.contains("`env-file` without one"), "{}", out.stdout);
}

// ── --github-token (I-108) ──────────────────────────────────────────────────

#[test]
fn t_i108_a_token_on_the_command_line_is_warned_about() {
    let p = Project::new().env("A=1\n");
    let out = migrate(
        &p,
        &[
            "--to",
            "github",
            "--repo",
            "o/r",
            "--github-token",
            "tok-sentinel",
            "--dry-run",
        ],
    );
    out.assert_code(0);
    assert!(out.stderr.contains("GITHUB_TOKEN"), "{}", out.stderr);
    assert!(out.stderr.contains("shell history"), "{}", out.stderr);
    assert!(!out.all().contains("tok-sentinel"), "{}", out.all());
}

#[test]
fn t_i108_a_token_from_the_environment_is_not_warned_about() {
    let p = Project::new().env("A=1\n");
    let out = run_with(
        p.path(),
        &[
            "migrate",
            "--from",
            "env-file",
            "--to",
            "github",
            "--repo",
            "o/r",
            "--dry-run",
        ],
        &[("GITHUB_TOKEN", "tok-sentinel")],
        None,
    );
    out.assert_code(0);
    assert!(!out.stderr.contains("shell history"), "{}", out.stderr);
    assert!(!out.all().contains("tok-sentinel"), "{}", out.all());
}

// ── --env-name and [defaults] env_name (I-031, S-M1) ────────────────────────

fn two_environments() -> Project {
    Project::new()
        .env("DEV_ONLY=d\n")
        .file(".env.staging", "STAGING_ONLY=s\n")
}

const HEROKU: &[&str] = &["--to", "heroku", "--heroku-app", "demo-app"];

#[test]
fn t_i031_env_name_reads_that_environment() {
    let p = two_environments();
    let mut args = vec!["--env-name", "staging"];
    args.extend_from_slice(HEROKU);
    let out = migrate(&p, &args);
    out.assert_code(0);
    assert!(out.stdout.contains("STAGING_ONLY='s'"), "{}", out.stdout);
    assert!(!out.stdout.contains("DEV_ONLY"), "{}", out.stdout);
}

#[test]
fn t_i031_defaults_env_name_is_followed() {
    let p = two_environments().toml("[defaults]\nenv_name = \"staging\"\n");
    let out = migrate(&p, HEROKU);
    out.assert_code(0);
    assert!(out.stdout.contains("STAGING_ONLY='s'"), "{}", out.stdout);
    assert!(!out.stdout.contains("DEV_ONLY"), "{}", out.stdout);
}

/// An explicit file beats the config, as `--env` does for the other commands.
#[test]
fn t_i031_env_file_beats_the_config() {
    let p = two_environments().toml("[defaults]\nenv_name = \"staging\"\n");
    let mut args = vec!["--env", ".env"];
    args.extend_from_slice(HEROKU);
    let out = migrate(&p, &args);
    out.assert_code(0);
    assert!(out.stdout.contains("DEV_ONLY='d'"), "{}", out.stdout);
}

#[test]
fn t_i031_an_unknown_environment_lists_the_ones_there_are() {
    let p = two_environments();
    let mut args = vec!["--env-name", "prod"];
    args.extend_from_slice(HEROKU);
    let out = migrate(&p, &args);
    out.assert_code(2);
    assert!(out.stderr.contains("staging"), "{}", out.stderr);
    assert!(!out.stdout.contains("config:set"), "{}", out.stdout);
}

#[test]
fn t_i031_env_name_does_not_apply_to_the_process_environment() {
    let p = two_environments();
    let out = run(
        p.path(),
        &[
            "migrate",
            "--from",
            "environment",
            "--include",
            "X",
            "--env-name",
            "staging",
            "--to",
            "heroku",
            "--heroku-app",
            "demo-app",
        ],
    );
    out.assert_code(2);
    assert!(out.stderr.contains("--env-name"), "{}", out.stderr);
}

// ── README examples (T-MIG-49; D-54, D-56, D-58) ────────────────────────────

/// `line` split as `sh` would split it, for the quoting the README uses.
fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for c in line.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '\'' | '"') => quote = Some(c),
            (None, ' ') => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            (_, c) => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Every one-line `evnx migrate` example in the README runs and exits 0,
/// without any destination's tool installed. The README said migrate
/// "migrates secrets directly to cloud secret managers" — true for one of nine
/// — and taught `--github-token $GITHUB_TOKEN` (D-54, D-56). The GitHub
/// example uploads, so it is left out here; `migrate_exit.rs` covers it.
#[test]
fn t_mig_49_readme_migrate_examples_run() {
    let readme =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).unwrap();
    let section = readme
        .split("### `evnx migrate`")
        .nth(1)
        .and_then(|s| s.split("\n### ").next())
        .expect("README has a migrate section");
    assert!(!section.contains("directly to cloud"), "D-54");
    assert!(!section.contains("--github-token $GITHUB_TOKEN"), "D-56");

    let env = "APP_NAME=demo\nDATABASE_URL=postgres://u:p@db/app\n";
    let p = Project::new().env(env).file(".env.production", env);
    let mut ran = 0;
    for line in section.lines().map(str::trim) {
        if !line.starts_with("evnx migrate") || line.ends_with('\\') {
            continue;
        }
        // Modal's need its command: `tests/modal_target.rs`.
        if line.contains("--to github ") || line.contains("--to modal ") {
            continue;
        }
        let line = line.split(" #").next().unwrap();
        let line = line.split(" >").next().unwrap();
        let args = words(line);
        let args: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
        let out = run_with(
            p.path(),
            &args,
            &[("APP_NAME", "demo"), ("PATH", "/nonexistent")],
            None,
        );
        assert_eq!(
            out.code,
            Some(0),
            "README example failed: {line}\n{}",
            out.stderr
        );
        ran += 1;
    }
    assert!(ran >= 5, "only {ran} examples found");
}

// ── --output and the terminal default ───────────────────────────────────────

/// A value the project holds under a secret name, built at run time.
fn planted() -> String {
    format!("{}{}", "pw-", "Zq8Xk2mP9vLw3nB7")
}

#[test]
fn output_writes_the_commands_with_values_to_a_private_file() {
    use std::os::unix::fs::PermissionsExt;
    let value = planted();
    let p = Project::new().env(&format!("API_SECRET={value}\nPORT=8080\n"));
    let mut args = HEROKU.to_vec();
    args.extend(["-o", "run.sh", "--no-gitignore"]);
    let out = migrate(&p, &args);
    out.assert_code(0);
    assert!(
        !out.stdout.contains(&value),
        "the commands went to the file, not stdout:\n{}",
        out.stdout
    );
    let script = p.read("run.sh");
    assert!(script.contains("heroku config:set"), "{script}");
    assert!(script.contains(&value), "the file holds the real values");
    assert!(
        !script.contains('\u{1b}'),
        "no colour codes in a file: {script:?}"
    );
    let mode = std::fs::metadata(p.join("run.sh"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    let check = std::process::Command::new("sh")
        .args(["-n", "run.sh"])
        .current_dir(p.path())
        .output()
        .unwrap();
    assert!(check.status.success(), "{script}");
}

#[test]
fn output_refuses_an_existing_file_without_force() {
    let p = Project::new()
        .env("API_SECRET=abc123\n")
        .file("run.sh", "keep me\n");
    let mut args = HEROKU.to_vec();
    args.extend(["-o", "run.sh", "--no-gitignore"]);
    let out = migrate(&p, &args);
    assert_ne!(out.code, Some(0), "{}", out.all());
    assert!(out.all().contains("--force"), "{}", out.all());
    assert_eq!(p.read("run.sh"), "keep me\n");

    args.push("--force");
    migrate(&p, &args).assert_code(0);
    assert!(p.read("run.sh").contains("heroku config:set"));
}

#[test]
fn output_offers_to_git_ignore_the_file_like_convert() {
    let p = Project::new().git().env("API_SECRET=abc123\n");
    let mut args = HEROKU.to_vec();
    args.extend(["-o", "run.sh", "--gitignore"]);
    migrate(&p, &args).assert_code(0);
    assert!(p.is_ignored("run.sh"));
}

#[test]
fn output_does_not_combine_with_print_only() {
    let p = Project::new().env("A=1\n");
    let mut args = HEROKU.to_vec();
    args.extend(["-o", "run.sh", "--print-only"]);
    migrate(&p, &args).assert_code(2);
    assert!(!p.exists("run.sh"));
}

/// Piped, with neither flag: the real commands, as before.
#[test]
fn without_a_terminal_and_without_flags_the_values_are_printed() {
    let value = planted();
    let p = Project::new().env(&format!("API_SECRET={value}\n"));
    let out = migrate(&p, HEROKU);
    out.assert_code(0);
    assert!(out.stdout.contains(&value), "{}", out.stdout);
}

/// On a terminal the commands are for reading: values hidden, and one line
/// says how to get the runnable form. `--print-only` still prints them.
#[test]
fn on_a_terminal_the_values_are_hidden_unless_asked_for() {
    use support::pty::Pty;
    let value = planted();
    let p = Project::new().env(&format!("API_SECRET={value}\nPORT=8080\n"));
    let mut args = vec!["migrate", "--from", "env-file"];
    args.extend_from_slice(HEROKU);
    let (text, code) = Pty::spawn(p.path(), &args).finish();
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains(&value), "{text}");
    assert!(text.contains("heroku config:set"), "{text}");
    assert!(text.contains("--output FILE"), "{text}");

    args.push("--print-only");
    let (text, code) = Pty::spawn(p.path(), &args).finish();
    assert_eq!(code, 0, "{text}");
    assert!(text.contains(&value), "--print-only is an explicit request");
}

#[test]
fn output_with_force_tightens_an_existing_file_to_0600() {
    use std::os::unix::fs::PermissionsExt;
    let p = Project::new()
        .env("API_SECRET=abc123\n")
        .file("run.sh", "old\n");
    std::fs::set_permissions(p.join("run.sh"), std::fs::Permissions::from_mode(0o644)).unwrap();
    let mut args = HEROKU.to_vec();
    args.extend(["-o", "run.sh", "--force", "--no-gitignore"]);
    migrate(&p, &args).assert_code(0);
    let mode = std::fs::metadata(p.join("run.sh"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

/// The cloud tutorial run: `-o file` printed "Run these commands:" with
/// nothing under it, and next steps that said "Run the printed commands".
/// Every destination that prints commands now says they went to the file and
/// how to run it, and its next steps name the file.
#[test]
fn output_says_where_the_commands_went_and_how_to_run_them() {
    let value = planted();
    for dest in PRINTERS {
        let p = Project::new().env(&format!("API_SECRET={value}\nPORT=8080\n"));
        let mut args = dest.to_vec();
        args.extend(["-o", "run.sh", "--no-gitignore"]);
        let out = migrate(&p, &args);
        out.assert_code(0);
        for heading in [
            "Run these commands",
            "Run one of the following",
            "Run this command",
            "Upload secrets with",
            "Run the printed",
        ] {
            assert!(
                !out.stdout.contains(heading),
                "{dest:?}: {heading:?} with nothing printed:\n{}",
                out.stdout
            );
        }
        assert!(
            out.stdout
                .contains("Commands written to run.sh: review them, then run `sh run.sh`"),
            "{dest:?}:\n{}",
            out.stdout
        );
        let steps = out.stdout.split("Next steps:").nth(1).unwrap_or("");
        assert!(
            steps.contains(". Review run.sh, then run it: `sh run.sh`"),
            "{dest:?}:\n{}",
            out.stdout
        );
        assert!(!out.stdout.contains(&value), "{dest:?}");
    }
}
