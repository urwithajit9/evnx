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
