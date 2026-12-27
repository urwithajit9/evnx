//! RELEASE-GUARD: `scripts/check-release-version.sh` stops a tag that is not
//! the version in Cargo.toml, Cargo.lock and CHANGELOG.md.
#![cfg(unix)]

use std::process::Command;

/// The script's exit code in a folder holding these three versions.
fn check(toml: &str, lock: &str, changelog: &str, tag: Option<&str>) -> i32 {
    let d = tempfile::TempDir::new().unwrap();
    let write = |name: &str, text: String| std::fs::write(d.path().join(name), text).unwrap();
    std::fs::create_dir(d.path().join("scripts")).unwrap();
    let script = d.path().join("scripts/check.sh");
    let source = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/scripts/check-release-version.sh"
    );
    std::fs::copy(source, &script).unwrap();
    // Aligned as in the real file: that is what hid the 0.16.1 mistake.
    write(
        "Cargo.toml",
        format!(
            "[package]\nname        = \"evnx\"\nversion     = \"{toml}\"\n\n[dependencies]\nversion = \"9\"\n"
        ),
    );
    write(
        "Cargo.lock",
        format!("[[package]]\nname = \"evnx\"\nversion = \"{lock}\"\n"),
    );
    write(
        "CHANGELOG.md",
        format!("# Changelog\n\n## [Unreleased]\n\n## [{changelog}] - 2026-12-27\n\n## [0.1.0]\n"),
    );
    Command::new("bash")
        .arg(&script)
        .args(tag)
        .output()
        .unwrap()
        .status
        .code()
        .unwrap()
}

#[test]
fn one_version_everywhere_passes() {
    assert_eq!(check("0.17.0", "0.17.0", "0.17.0", None), 0);
    assert_eq!(check("0.17.0", "0.17.0", "0.17.0", Some("v0.17.0")), 0);
}

#[test]
fn any_difference_stops_the_release() {
    // The first v0.16.1 tag.
    assert_eq!(check("0.16.0", "0.16.0", "0.16.1", Some("v0.16.1")), 1);
    assert_eq!(check("0.17.0", "0.16.1", "0.17.0", None), 1);
    assert_eq!(check("0.17.0", "0.17.0", "0.16.1", None), 1);
    assert_eq!(check("0.17.0", "0.17.0", "0.17.0", Some("0.17.0")), 1);
}
