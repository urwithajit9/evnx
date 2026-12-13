//! Regressions for the `evnx init` 0.16.1 manual pass (plan 0.16.2, section E).
//!
//! Each test names the plan item and the finding it covers. They drive the
//! binary with stdin closed, as a CI job or an agent would.

use assert_cmd::cargo::cargo_bin_cmd;
use std::path::Path;
use tempfile::TempDir;

fn init_in(dir: &Path, args: &[&str]) -> std::process::Output {
    cargo_bin_cmd!("evnx")
        .current_dir(dir)
        .env_remove("CI")
        .arg("init")
        .args(args)
        .write_stdin("")
        .output()
        .unwrap()
}

fn evnx_in(dir: &Path, args: &[&str]) -> std::process::Output {
    cargo_bin_cmd!("evnx")
        .current_dir(dir)
        .env_remove("CI")
        .args(args)
        .write_stdin("")
        .output()
        .unwrap()
}

fn text_of(out: &std::process::Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

/// E1e (F14-a): an empty `--with` is an error, not a blank project.
#[test]
fn an_empty_with_is_refused_and_writes_nothing() {
    for value in ["", " ", ","] {
        let d = TempDir::new().unwrap();
        let out = init_in(d.path(), &["--with", value, "--yes"]);
        assert_eq!(out.status.code(), Some(2), "{value:?}: {}", text_of(&out));
        assert!(
            text_of(&out).contains("--with needs at least one component name"),
            "{}",
            text_of(&out)
        );
        assert!(entries(d.path()).is_empty(), "{value:?} wrote files");
    }
}

/// E1e: a stray empty item beside a real name is dropped, and not counted.
#[test]
fn a_trailing_comma_is_dropped_and_not_counted() {
    let d = TempDir::new().unwrap();
    let out = init_in(d.path(), &["--with", "nextjs,", "--yes"]);
    assert!(out.status.success(), "{}", text_of(&out));
    assert!(
        text_of(&out).contains("from 1 component"),
        "{}",
        text_of(&out)
    );
}

/// E1h (F28-b): a path given to `--env-name` points at `--dir`, which init
/// has, not at `--env`, which it does not.
#[test]
fn a_path_as_env_name_points_at_dir_not_env() {
    let d = TempDir::new().unwrap();
    let out = init_in(d.path(), &["--yes", "--env-name", "apps/web/.env.prod"]);
    let text = text_of(&out);
    assert_eq!(out.status.code(), Some(2), "{text}");
    assert!(
        text.contains("evnx init --dir apps/web --env-name prod"),
        "{text}"
    );
    assert!(!text.contains("use --env "), "{text}");
    assert!(
        text.contains("evnx stopped before making changes (exit 2)"),
        "{text}"
    );
    assert!(entries(d.path()).is_empty());
}

/// E1j (F30-a): a missing `--dir` folder is refused, with the command that
/// creates it.
#[test]
fn a_missing_dir_is_refused_with_the_command_that_creates_it() {
    let d = TempDir::new().unwrap();
    let out = init_in(d.path(), &["--yes", "--dir", "my app"]);
    let text = text_of(&out);
    assert_eq!(out.status.code(), Some(2), "{text}");
    assert!(
        text.contains("mkdir -p 'my app' && evnx init --dir 'my app'"),
        "{text}"
    );
    assert!(entries(d.path()).is_empty());
}

/// E1d (F28-a): `--env-name` in a project with no default and no `.env`
/// records the name, so the `validate` init tells you to run reads the file
/// init wrote.
#[test]
fn env_name_is_recorded_so_the_next_validate_reads_it() {
    let d = TempDir::new().unwrap();
    let out = init_in(d.path(), &["--yes", "--env-name", "staging"]);
    assert!(out.status.success(), "{}", text_of(&out));
    let toml = std::fs::read_to_string(d.path().join(".evnx.toml")).unwrap();
    assert!(toml.contains("env_name = \"staging\""), "{toml}");

    let v = cargo_bin_cmd!("evnx")
        .current_dir(d.path())
        .arg("validate")
        .output()
        .unwrap();
    assert_eq!(v.status.code(), Some(0), "{}", text_of(&v));
}

/// E1d: beside a plain `.env` the default is left alone (commands keep
/// reading `.env`), and the next steps name the flag instead.
#[test]
fn env_name_beside_a_plain_env_keeps_the_default_and_names_the_flag() {
    let d = TempDir::new().unwrap();
    std::fs::write(d.path().join(".env"), "A=1\n").unwrap();
    let out = init_in(d.path(), &["--yes", "--env-name", "prod"]);
    assert!(out.status.success(), "{}", text_of(&out));
    let toml = std::fs::read_to_string(d.path().join(".evnx.toml")).unwrap();
    assert!(!toml.contains("env_name"), "{toml}");
    assert!(
        text_of(&out).contains("evnx validate --env-name prod"),
        "{}",
        text_of(&out)
    );
}

/// E1d: `--dry-run` lists the default it would record.
#[test]
fn a_dry_run_lists_the_default_it_would_record() {
    let d = TempDir::new().unwrap();
    let out = init_in(d.path(), &["--dry-run", "--yes", "--env-name", "staging"]);
    assert!(out.status.success(), "{}", text_of(&out));
    assert!(
        text_of(&out).contains("would set [defaults] env_name = \"staging\""),
        "{}",
        text_of(&out)
    );
    assert!(entries(d.path()).is_empty());
}

/// E1c (F26-a): with no terminal, a dry run's suggestions keep `--dry-run`,
/// so copying one previews instead of writing.
#[test]
fn dry_run_suggestions_keep_dry_run() {
    let d = TempDir::new().unwrap();
    let out = init_in(d.path(), &["--dry-run"]);
    let text = text_of(&out);
    assert_eq!(out.status.code(), Some(4), "{text}");
    let suggestions: Vec<&str> = text
        .lines()
        .filter(|l| l.trim_start().starts_with("evnx init --"))
        .collect();
    assert!(suggestions.len() >= 4, "{text}");
    for line in suggestions {
        assert!(line.contains("--dry-run"), "{line}");
    }
    assert!(entries(d.path()).is_empty());
}

/// E1f (F04-a): `--list-components --json` is JSON, not the text list.
#[test]
fn list_components_json_is_one_json_document() {
    let d = TempDir::new().unwrap();
    for flags in [&["--json"][..], &["--format", "json"][..]] {
        let mut args = vec!["--list-components"];
        args.extend_from_slice(flags);
        let out = init_in(d.path(), &args);
        assert!(out.status.success(), "{}", text_of(&out));
        let doc: serde_json::Value =
            serde_json::from_slice(&out.stdout).expect("stdout is one JSON document");
        let components = doc["components"].as_array().unwrap();
        assert_eq!(components.len(), 58);
        let next = components.iter().find(|c| c["id"] == "nextjs").unwrap();
        assert_eq!(next["aliases"], serde_json::json!(["next"]));
        assert_eq!(next["kind"], "framework");
    }
    assert!(entries(d.path()).is_empty());
}

/// F04-b, F38-b: harmless repeats are accepted: `--yes` with a listing, and
/// `--yes` twice.
#[test]
fn harmless_repeats_are_accepted() {
    let d = TempDir::new().unwrap();
    let out = init_in(d.path(), &["--list-components", "--yes"]);
    assert!(out.status.success(), "{}", text_of(&out));
    let out = init_in(d.path(), &["--yes", "--yes"]);
    assert!(out.status.success(), "{}", text_of(&out));
}

/// E1i (F24-a): with `--json`, a refusal is also a JSON document on stdout,
/// so a script reading stdout gets an answer, not an empty string.
#[test]
fn a_refusal_with_json_is_a_json_error_on_stdout() {
    let d = TempDir::new().unwrap();
    std::fs::write(d.path().join(".env.example"), "MINE=1\n").unwrap();
    let out = init_in(d.path(), &["--with", "redis", "--yes", "--json"]);
    assert_eq!(out.status.code(), Some(2));
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", text_of(&out)));
    assert_eq!(v["error"]["code"], "stopped");
    assert_eq!(v["error"]["exit"], 2);
    let message = v["error"]["message"].as_str().unwrap();
    assert!(message.contains("evnx add service redis"), "{message}");
    assert!(!message.contains('\u{1b}'), "{message}");
    // The text is still on stderr for a person.
    assert!(String::from_utf8_lossy(&out.stderr).contains("already exists"));
}

/// E1i: a usage refusal (exit 2) and a needs-`--yes` stop (exit 4) too.
#[test]
fn every_init_failure_with_json_has_a_json_error() {
    let d = TempDir::new().unwrap();
    let out = init_in(d.path(), &["--with", "", "--json"]);
    assert_eq!(out.status.code(), Some(2));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error"]["exit"], 2);

    let out = init_in(d.path(), &["--json"]);
    let code = out.status.code().unwrap();
    assert_ne!(code, 0);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error"]["exit"], code);
}

/// F14-b: the refusal says "tracked in git" only when git tracks the file.
#[test]
fn the_refusal_says_tracked_only_when_it_is() {
    let d = TempDir::new().unwrap();
    std::fs::write(d.path().join(".env.example"), "MINE=1\n").unwrap();
    let out = init_in(d.path(), &["--with", "redis", "--yes"]);
    let text = text_of(&out);
    assert!(!text.contains("tracked"), "{text}");
    assert!(text.contains("evnx add service redis"), "{text}");

    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(d.path())
            .output()
            .unwrap()
    };
    git(&["init", "-q"]);
    git(&["add", ".env.example"]);
    let text = text_of(&init_in(d.path(), &["--with", "redis", "--yes"]));
    assert!(text.contains("tracked in git"), "{text}");
}

/// E1b with `--env-name` and `--dir`: the `evnx add` line acts on the same files.
#[test]
fn the_add_line_carries_dir_and_env_name() {
    let d = TempDir::new().unwrap();
    std::fs::create_dir(d.path().join("api")).unwrap();
    std::fs::write(d.path().join("api/.env.example"), "MINE=1\n").unwrap();
    let out = init_in(
        d.path(),
        &[
            "--with",
            "redis",
            "--yes",
            "--dir",
            "api",
            "--env-name",
            "prod",
        ],
    );
    let text = text_of(&out);
    assert!(
        text.contains("evnx add service redis --dir api --env-name prod"),
        "{text}"
    );
}

/// E1a (F35-a): `.env` re-included by a later `!.env` rule. No "✓ already set
/// up"; the warning names the `.gitignore` line that undoes the ignore.
#[test]
fn a_reincluded_env_is_not_reported_as_set_up() {
    let d = TempDir::new().unwrap();
    std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(d.path())
        .output()
        .unwrap();
    std::fs::write(d.path().join(".env.example"), "A=\n").unwrap();
    std::fs::write(d.path().join(".env"), "A=1\n").unwrap();
    // init's own block, then a hand-added rule that undoes it (T35 b).
    std::fs::write(
        d.path().join(".gitignore"),
        "node_modules/\n.env*\n!.env*.example\n!.env*.sample\n!.env*.template\n!.env\n",
    )
    .unwrap();
    let out = init_in(d.path(), &["--yes"]);
    let text = text_of(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(!text.contains("already set up"), "{text}");
    assert!(text.contains("is not protected"), "{text}");
    assert!(
        text.contains(".gitignore line 6 re-includes it: !.env"),
        "{text}"
    );
}

// ── E5 (0.16.2): feature items, owner decision 2026-12-13 ─────────────

/// F03-a, F12-e: the blueprints can be listed, with the components each
/// stands for, and --list-components points at them.
#[test]
fn list_blueprints_lists_ids_names_and_components() {
    let d = TempDir::new().unwrap();
    let out = init_in(d.path(), &["--list-blueprints", "--json"]);
    assert_eq!(out.status.code(), Some(0), "{}", text_of(&out));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let t3 = v["blueprints"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == "t3_modern")
        .expect("t3_modern listed");
    assert_eq!(t3["components"][0], "nextjs");
    let text = text_of(&init_in(d.path(), &["--list-blueprints"]));
    assert!(text.contains("--with nextjs,"), "{text}");
    let text = text_of(&init_in(d.path(), &["--list-components"]));
    assert!(text.contains("evnx init --list-blueprints"), "{text}");
}

/// F12-a, F12-b, F12-c: ids in any case and display names are accepted; an
/// empty id is "needs an id", not six unrelated suggestions.
#[test]
fn blueprint_ids_in_any_case_and_names_are_accepted() {
    let d = TempDir::new().unwrap();
    for b in ["T3_MODERN", "t3_modern", "MERN API"] {
        let out = init_in(d.path(), &["--blueprint", b, "--yes", "--dry-run"]);
        assert_eq!(out.status.code(), Some(0), "{b}: {}", text_of(&out));
    }
    let out = init_in(d.path(), &["--blueprint", "", "--yes"]);
    assert_eq!(out.status.code(), Some(2));
    let text = text_of(&out);
    assert!(text.contains("--blueprint needs an id"), "{text}");
    assert!(!text.contains("Did you mean"), "{text}");
}

/// F38-c: brand names work where the id adds a word.
#[test]
fn brand_names_are_aliases() {
    let d = TempDir::new().unwrap();
    let out = init_in(d.path(), &["--with", "resend,openai", "--yes"]);
    assert_eq!(out.status.code(), Some(0), "{}", text_of(&out));
}

/// F27-b: the JSON says what happened to the template and .gitignore.
#[test]
fn json_says_what_happened_to_the_template() {
    let d = TempDir::new().unwrap();
    let out = init_in(d.path(), &["--with", "redis", "--yes", "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["template_action"], "created");
    assert_eq!(v["gitignore_action"], "created");
}

/// F10-b: a comment above a name in a kept template is its description.
#[test]
fn template_comments_become_descriptions() {
    let d = TempDir::new().unwrap();
    std::fs::write(
        d.path().join(".env.example"),
        "# Stripe secret key (from the dashboard)\nSTRIPE_SECRET_KEY=\n\n# ── App ──\nPORT=3000\n",
    )
    .unwrap();
    assert_eq!(init_in(d.path(), &["--yes"]).status.code(), Some(0));
    let toml = std::fs::read_to_string(d.path().join(".evnx.toml")).unwrap();
    assert!(
        toml.contains("description = \"Stripe secret key (from the dashboard)\""),
        "{toml}"
    );
    let port = toml.split("[vars.PORT]").nth(1).unwrap();
    assert!(
        !port.lines().take(3).any(|l| l.starts_with("description")),
        "{toml}"
    );
}

/// F29-a: adopting an env file with no template creates one from its names,
/// with no values, and records [vars].
#[test]
fn adoption_creates_a_template_from_the_names() {
    let d = TempDir::new().unwrap();
    std::fs::write(
        d.path().join(".env.development"),
        "DATABASE_URL=postgres://u:realpw@db/app\nSTRIPE_SECRET_KEY=sk_test_abc\n",
    )
    .unwrap();
    let out = init_in(d.path(), &["--yes"]);
    assert_eq!(out.status.code(), Some(0), "{}", text_of(&out));
    let example = std::fs::read_to_string(d.path().join(".env.example")).unwrap();
    assert!(example.contains("STRIPE_SECRET_KEY="), "{example}");
    assert!(
        !example.contains("realpw") && !example.contains("sk_test_abc"),
        "{example}"
    );
    let toml = std::fs::read_to_string(d.path().join(".evnx.toml")).unwrap();
    assert!(toml.contains("[vars.STRIPE_SECRET_KEY]"), "{toml}");
}

/// F23-c: a read whose name is computed is located, not skipped silently.
#[test]
fn from_source_names_dynamic_reads() {
    let d = TempDir::new().unwrap();
    std::fs::create_dir(d.path().join("src")).unwrap();
    std::fs::write(
        d.path().join("src/app.js"),
        "const a = process.env.API_URL;\nconst k = 'X';\nconst b = process.env[k];\n",
    )
    .unwrap();
    // Windows prints `src\app.js`, as for every other location.
    let text = text_of(&init_in(d.path(), &["--from-source", "--yes"])).replace('\\', "/");
    assert!(text.contains("1 dynamic read at src/app.js:3"), "{text}");
}

/// F24-b: a prefixed name gets what the catalogue knows about the rest.
#[test]
fn from_source_infers_a_prefixed_name() {
    let d = TempDir::new().unwrap();
    std::fs::create_dir(d.path().join("src")).unwrap();
    std::fs::write(
        d.path().join("src/s.py"),
        "from pydantic_settings import BaseSettings, SettingsConfigDict\n\
         class S(BaseSettings):\n    model_config = SettingsConfigDict(env_prefix=\"APP_\")\n    database_url: str\n",
    )
    .unwrap();
    assert_eq!(
        init_in(d.path(), &["--from-source", "--yes"]).status.code(),
        Some(0)
    );
    let toml = std::fs::read_to_string(d.path().join(".evnx.toml")).unwrap();
    let entry = toml.split("[vars.APP_DATABASE_URL]").nth(1).unwrap();
    let entry: String = entry.lines().take(6).collect::<Vec<_>>().join("\n");
    assert!(entry.contains("format = \"url\""), "{entry}");
}

// ── E6 (0.16.2): validate wording seen during the init pass ────────────

/// F09-b: a project with nothing required says so.
#[test]
fn validate_with_nothing_required_says_so() {
    let d = TempDir::new().unwrap();
    std::fs::write(d.path().join(".env.example"), "").unwrap();
    std::fs::write(d.path().join(".env"), "").unwrap();
    let out = evnx_in(d.path(), &["validate"]);
    let text = text_of(&out);
    assert!(
        text.contains("No required variables declared yet"),
        "{text}"
    );
}

/// F10-e: an empty value is "empty", not "a placeholder".
#[test]
fn validate_calls_an_empty_value_empty() {
    let d = TempDir::new().unwrap();
    std::fs::write(d.path().join(".env.example"), "API_KEY=\n").unwrap();
    std::fs::write(d.path().join(".env"), "API_KEY=\n").unwrap();
    let text = text_of(&evnx_in(d.path(), &["validate"]));
    assert!(text.contains("API_KEY is empty"), "{text}");
    assert!(!text.contains("API_KEY looks like a placeholder"), "{text}");
}

/// F22-a: the detection refusal has the plural right and the list ready.
#[test]
fn the_detection_refusal_prefills_the_list() {
    let d = TempDir::new().unwrap();
    std::fs::write(
        d.path().join("package.json"),
        r#"{"dependencies":{"next":"14.0.0"}}"#,
    )
    .unwrap();
    let text = text_of(&init_in(d.path(), &[]));
    assert!(text.contains("detected 1 component but"), "{text}");
    assert!(text.contains("evnx init --with nextjs"), "{text}");
}
