//! A finding's identity does not depend on how the path was typed (QA2-3),
//! and `--update-baseline` on a narrower run keeps what it did not look at
//! (QA2-2).

use assert_cmd::cargo::cargo_bin_cmd;
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

fn stripe() -> String {
    format!("sk_live_{}", "51Habc1234567890ABCDEFGHq")
}

fn aws() -> String {
    format!("AKIA{}", "4OZRMFJ3VREALKEY")
}

fn git(dir: &Path, args: &[&str]) -> bool {
    Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// A repository with `app.yml` (a Stripe key), `sub/` and `other.yml` (an
/// AWS key). `None` without git.
fn repo() -> Option<TempDir> {
    let d = TempDir::new().unwrap();
    if !git(d.path(), &["init", "-q"]) {
        return None;
    }
    fs::write(d.path().join("app.yml"), format!("key: {}\n", stripe())).unwrap();
    fs::write(d.path().join("other.yml"), format!("aws: {}\n", aws())).unwrap();
    fs::create_dir(d.path().join("sub")).unwrap();
    fs::write(d.path().join("sub/readme.txt"), "nothing\n").unwrap();
    Some(d)
}

/// (exit code, JSON or SARIF on stdout, stderr), run in `dir`.
fn scan(dir: &Path, args: &[&str]) -> (i32, serde_json::Value, String) {
    let out = cargo_bin_cmd!("evnx")
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .arg("scan")
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        serde_json::from_slice(&out.stdout).unwrap_or(serde_json::Value::Null),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn baseline_files(d: &Path) -> Vec<String> {
    let b: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(d.join(".evnx/baseline.json")).unwrap()).unwrap();
    b["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["file"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_scan_from_a_subfolder_matches_the_baseline_written_at_the_root() {
    let Some(d) = repo() else { return };
    let (code, _, _) = scan(d.path(), &["--update-baseline"]);
    assert_eq!(code, 0);
    let sub = d.path().join("sub");
    // The default baseline is found at the repository's top, and the path
    // as typed does not change the fingerprint.
    let (code, doc, err) = scan(&sub, &["..", "--format", "json"]);
    assert_eq!(code, 0, "{err}\n{doc}");
    assert_eq!(doc["summary"]["known"], 2, "{doc}");
    let (code, doc, _) = scan(
        &sub,
        &[
            "--baseline",
            "../.evnx/baseline.json",
            "../app.yml",
            "--format",
            "json",
        ],
    );
    assert_eq!((code, doc["summary"]["known"].clone()), (0, 1.into()));
    // Writing from the subfolder writes the root's baseline, not sub/'s.
    let (code, _, _) = scan(&sub, &["..", "--update-baseline"]);
    assert_eq!(code, 0);
    assert!(!sub.join(".evnx").exists());
    assert_eq!(baseline_files(d.path()), ["app.yml", "other.yml"]);
}

#[test]
fn sarif_names_files_from_the_repository_root() {
    let Some(d) = repo() else { return };
    let sub = d.path().join("sub");
    let (_, doc, _) = scan(&sub, &["../app.yml", "--format", "sarif"]);
    let r = &doc["runs"][0]["results"][0];
    assert_eq!(
        r["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "app.yml"
    );
    // The same alert identity as a walk from the root.
    let (_, root, _) = scan(d.path(), &["--format", "sarif"]);
    let at_root = root["runs"][0]["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| {
            r["partialFingerprints"]["evnxSecretV1"]
                .as_str()
                .unwrap()
                .contains("app.yml")
        })
        .unwrap()
        .clone();
    assert_eq!(r["partialFingerprints"], at_root["partialFingerprints"]);
    assert_eq!(
        at_root["partialFingerprints"]["evnxSecretV1"]
            .as_str()
            .unwrap()
            .split("::")
            .next(),
        Some("./app.yml")
    );
}
