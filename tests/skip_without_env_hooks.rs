//! `--skip-without-env` on `validate` and `align`, and the hooks that use it
//! (0.16.1, G4 and G8): a fresh clone has a template and no `.env`, and a hook
//! must let its first commit through, saying it skipped.

mod support;

use support::{Project, run};

/// The `entry` of a hook in `.pre-commit-hooks.yaml`, without the leading `evnx`.
fn hook_args(id: &str) -> Vec<String> {
    let hooks = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".pre-commit-hooks.yaml"),
    )
    .unwrap();
    let block = hooks
        .split("- id: ")
        .find(|b| b.starts_with(&format!("{id}\n")))
        .unwrap_or_else(|| panic!("{id} hook"));
    let entry = block
        .lines()
        .find_map(|l| l.trim().strip_prefix("entry: "))
        .expect("entry");
    let mut words = entry.split_whitespace().map(str::to_string);
    assert_eq!(words.next().as_deref(), Some("evnx"));
    words.collect()
}

fn fresh_clone() -> Project {
    Project::new().example("A=\nB=\n")
}

#[test]
fn validate_skips_without_env_only_when_asked() {
    let p = fresh_clone();
    run(p.path(), &["validate"]).assert_code(2);
    let out = run(p.path(), &["validate", "--skip-without-env"]);
    out.assert_code(0);
    assert!(out.stderr.contains("skipped"), "{}", out.stderr);
}

#[test]
fn align_skips_without_env_only_when_asked() {
    let p = fresh_clone();
    run(p.path(), &["align", "--check"]).assert_code(2);
    let out = run(p.path(), &["align", "--check", "--skip-without-env"]);
    out.assert_code(0);
    assert!(out.stderr.contains("skipped"), "{}", out.stderr);
    // With a .env the check runs as before.
    let p = Project::new().example("A=\nB=\n").env("B=2\nA=1\n");
    run(p.path(), &["align", "--check", "--skip-without-env"]).assert_code(1);
}

#[test]
fn the_validate_and_align_hooks_pass_a_fresh_clone() {
    for id in ["evnx-validate", "evnx-align"] {
        let args = hook_args(id);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = run(fresh_clone().path(), &args);
        out.assert_code(0);
        assert!(out.stderr.contains("skipped"), "{id}: {}", out.stderr);
    }
}
