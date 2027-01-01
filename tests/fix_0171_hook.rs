//! `scan hook install` over existing hooks, `scan --history` and the excludes,
//! the pre-commit run, and a declined `scan rules update`.
//!
//! ⚠️ Fixture keys are assembled at run time, so this file holds none whole.
#![cfg(unix)]

mod support;

use support::pty::{ENTER, Pty};

use assert_cmd::cargo::cargo_bin_cmd;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

fn aws() -> String {
    format!("AKIA{}", "4OZRMFJ3VREALKEY")
}

/// A command in `dir` with no user git config and the built evnx on `PATH`.
fn isolated(c: &mut Command, dir: &Path) {
    let bin = Path::new(env!("CARGO_BIN_EXE_evnx")).parent().unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    c.current_dir(dir)
        .env("PATH", path)
        .env("NO_COLOR", "1")
        .env_remove("PRE_COMMIT")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com");
}

fn git(dir: &Path, args: &[&str]) -> Output {
    let mut c = Command::new("git");
    isolated(&mut c, dir);
    c.args(args).output().unwrap()
}

fn evnx(dir: &Path, args: &[&str]) -> Output {
    let mut c = cargo_bin_cmd!("evnx");
    c.current_dir(dir)
        .env("NO_COLOR", "1")
        .env_remove("PRE_COMMIT")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    c.args(args).output().unwrap()
}

fn repo() -> TempDir {
    let d = TempDir::new().unwrap();
    assert!(git(d.path(), &["init", "-q"]).status.success());
    d
}

fn write_hook(path: &Path, text: &str, mode: u32) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn commit_key(d: &Path) -> Output {
    fs::write(d.join("c"), format!("K={}\n", aws())).unwrap();
    git(d, &["add", "c"]);
    git(d, &["commit", "-qm", "x"])
}

/// Install over `original`, see the commit blocked, uninstall to the same text.
fn blocks_beside(original: &str, mode: u32) {
    let d = repo();
    let hook = d.path().join(".git/hooks/pre-commit");
    write_hook(&hook, original, mode);
    for _ in 0..2 {
        assert!(
            evnx(d.path(), &["scan", "hook", "install"])
                .status
                .success()
        );
    }
    let out = commit_key(d.path());
    assert!(!out.status.success(), "{original}: committed");
    assert!(
        evnx(d.path(), &["scan", "hook", "uninstall"])
            .status
            .success()
    );
    assert_eq!(fs::read_to_string(&hook).unwrap(), original);
}

#[test]
fn a_hook_that_fails_by_its_last_command_still_fails() {
    let d = repo();
    write_hook(
        &d.path().join(".git/hooks/pre-commit"),
        "#!/bin/sh\nfalse\n",
        0o755,
    );
    assert!(
        evnx(d.path(), &["scan", "hook", "install"])
            .status
            .success()
    );
    fs::write(d.path().join("a"), "a\n").unwrap();
    git(d.path(), &["add", "a"]);
    assert!(!git(d.path(), &["commit", "-qm", "x"]).status.success());
}

#[test]
fn a_hook_ending_in_exit_0_is_still_scanned() {
    blocks_beside("#!/bin/sh\necho mine\nexit 0\n", 0o755);
}

#[test]
fn a_hook_without_the_execute_bit_is_made_to_run() {
    blocks_beside("#!/bin/sh\n", 0o644);
}

#[test]
fn a_hook_in_another_language_is_left_alone() {
    let d = repo();
    let hook = d.path().join(".git/hooks/pre-commit");
    let original = "#!/usr/bin/env python3\nprint(\"mine\")\n";
    write_hook(&hook, original, 0o755);
    let out = evnx(d.path(), &["scan", "hook", "install"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("evnx scan --staged"));
    assert_eq!(fs::read_to_string(&hook).unwrap(), original);
}

#[test]
fn with_husky_the_block_goes_where_it_runs() {
    let d = repo();
    git(d.path(), &["config", "core.hooksPath", ".husky/_"]);
    write_hook(
        &d.path().join(".husky/_/pre-commit"),
        "#!/bin/sh\nsh -e .husky/pre-commit\n",
        0o755,
    );
    let user = d.path().join(".husky/pre-commit");
    fs::write(&user, "echo lint\n").unwrap();
    assert!(
        evnx(d.path(), &["scan", "hook", "install"])
            .status
            .success()
    );
    assert!(!commit_key(d.path()).status.success());
    assert!(
        evnx(d.path(), &["scan", "hook", "uninstall"])
            .status
            .success()
    );
    assert_eq!(fs::read_to_string(&user).unwrap(), "echo lint\n");
}

#[test]
fn the_rest_of_a_pre_push_hook_still_gets_stdin() {
    let d = repo();
    fs::write(d.path().join("a"), "a\n").unwrap();
    git(d.path(), &["add", "a"]);
    assert!(git(d.path(), &["commit", "-qm", "a"]).status.success());
    let hook = d.path().join(".git/hooks/pre-push");
    write_hook(&hook, "#!/bin/sh\ncat > seen\n", 0o755);
    assert!(
        evnx(d.path(), &["scan", "hook", "install", "--pre-push"])
            .status
            .success()
    );
    let head = git(d.path(), &["rev-parse", "HEAD"]);
    let head = String::from_utf8_lossy(&head.stdout).trim().to_string();
    let line = format!("refs/heads/m {head} refs/heads/m {}\n", "0".repeat(40));
    let mut c = Command::new("sh");
    isolated(&mut c, d.path());
    let mut child = c.arg(&hook).stdin(Stdio::piped()).spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(line.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
    assert_eq!(fs::read_to_string(d.path().join("seen")).unwrap(), line);
}

#[test]
fn history_reads_a_file_that_also_sits_at_an_excluded_path() {
    let d = repo();
    fs::create_dir_all(d.path().join("fixtures")).unwrap();
    fs::write(
        d.path().join(".evnx.toml"),
        "[scan]\nexclude = [\"fixtures/**\"]\n",
    )
    .unwrap();
    let text = format!("k={}\n", aws());
    fs::write(d.path().join("fixtures/f.py"), &text).unwrap();
    fs::write(d.path().join("zz.py"), &text).unwrap();
    git(d.path(), &["add", "-A"]);
    assert!(git(d.path(), &["commit", "-qm", "a"]).status.success());
    let out = evnx(d.path(), &["scan", "--history"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("zz.py"));
}

#[test]
fn under_pre_commit_excludes_apply_to_named_files() {
    let d = repo();
    fs::create_dir_all(d.path().join("fixtures")).unwrap();
    fs::write(
        d.path().join(".evnx.toml"),
        "[scan]\nexclude = [\"fixtures/**\"]\n",
    )
    .unwrap();
    fs::write(d.path().join("fixtures/f.py"), format!("k={}\n", aws())).unwrap();
    let mut c = cargo_bin_cmd!("evnx");
    c.current_dir(d.path())
        .env("PRE_COMMIT", "1")
        .args(["scan", "fixtures/f.py"]);
    assert_eq!(c.output().unwrap().status.code(), Some(0));
    // Named by hand, the file is still read.
    let out = evnx(d.path(), &["scan", "fixtures/f.py"]);
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn a_declined_pack_update_exits_4() {
    let d = repo();
    let pack = d.path().join("p.toml");
    let first = "version = 1\n[[rules]]\nid=\"a\"\nname=\"A\"\nregex=\"A-[0-9]+\"\n";
    fs::write(&pack, first).unwrap();
    assert!(
        evnx(d.path(), &["scan", "rules", "add", "./p.toml"])
            .status
            .success()
    );
    fs::write(
        &pack,
        format!("{first}[[rules]]\nid=\"b\"\nname=\"B\"\nregex=\"B-[0-9]+\"\n"),
    )
    .unwrap();
    let mut s = Pty::spawn(d.path(), &["scan", "rules", "update"]);
    s.wait_for("Replace ");
    s.press(&["n", ENTER]);
    let (rest, code) = s.finish();
    assert_eq!(code, 4, "{rest}");
}
