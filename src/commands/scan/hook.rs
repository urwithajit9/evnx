//! `evnx scan hook install | uninstall | status` (C9; S11, S12).
//!
//! A managed block in the repository's `pre-commit` hook runs
//! `evnx scan --staged`; with `--pre-push`, one in `pre-push` runs
//! `evnx scan --history` over the commits being pushed (SCAN-PREPUSH). Lines
//! the hook already had are kept. The block goes first, right after the `#!`
//! line, so an earlier `exit` or a later command's status cannot bypass or
//! mask it; a hook that is not a shell script is left alone. With husky the
//! block goes in `.husky/<hook>`. `uninstall` removes only the block.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::Command;

const BEGIN: &str = "# >>> evnx scan (managed) >>>";
const END: &str = "# <<< evnx scan <<<";

/// What the hook runs. ⚠️ A missing evnx blocks (S12), and so does a scan that
/// could not run (exit 2): a hook that quietly passes is how a check vanishes.
const BLOCK: &str = r#"# >>> evnx scan (managed) >>>
# Added by `evnx scan hook install`; `evnx scan hook uninstall` removes it.
if [ "$(git config --bool hooks.evnx-scan)" = "false" ]; then
  echo "evnx scan: skipped (git config hooks.evnx-scan is false)" >&2
elif ! command -v evnx >/dev/null 2>&1; then
  echo "evnx scan: evnx is not on PATH, so this commit was not checked and is blocked." >&2
  echo "  Install it (https://evnx.dev/install.sh), or commit with git commit --no-verify" >&2
  exit 1
else
  evnx_status=0
  evnx scan --staged || evnx_status=$?
  if [ "$evnx_status" -ne 0 ]; then
    if [ "$evnx_status" -eq 1 ]; then
      echo "evnx scan: commit blocked, secrets are staged (see above)." >&2
    else
      echo "evnx scan: commit blocked, the scan could not run (see above)." >&2
    fi
    echo "  To commit anyway: git commit --no-verify. To turn the hook off: git config hooks.evnx-scan false" >&2
    exit 1
  fi
fi
# <<< evnx scan <<<
"#;

/// The `pre-push` block (SCAN-PREPUSH). Git writes one line per ref being
/// pushed to the hook's stdin: `<local ref> <local sha> <remote ref> <remote
/// sha>`. A delete (local sha all zeros) is skipped; a new branch, or a remote
/// sha this clone does not have, is scanned as `<local sha> --not --remotes`
/// (everything no remote has); any other push, as `<remote sha>..<local sha>`.
/// With nothing on stdin (the hook run by hand) it is `@{u}..HEAD`, or
/// `HEAD --not --remotes` with no upstream.
///
/// ⚠️ The bypass (D11) is `EVNX_SCAN_BYPASS="<reason>"`. A reason is required:
/// set but empty, or only blanks, blocks the push. It is logged, with the time,
/// the author's email, the ranges and the reason, to `.git/evnx/bypass.log` by
/// this script, so it works with no evnx on `PATH`. The reason is flattened to
/// one line first, so it cannot forge a second log entry. `git push
/// --no-verify` skips the hook itself and cannot be logged.
const PUSH_BLOCK: &str = r#"# >>> evnx scan (managed) >>>
# Added by `evnx scan hook install --pre-push`; `evnx scan hook uninstall --pre-push` removes it.
evnx_ranges=""
evnx_lines=0
evnx_input=""
evnx_piped=0
if [ ! -t 0 ]; then
  evnx_piped=1
  evnx_input=$(cat)
  while read -r evnx_lref evnx_lsha evnx_rref evnx_rsha; do
    [ -n "$evnx_lsha" ] || continue
    evnx_lines=$((evnx_lines + 1))
    case "$evnx_lsha" in *[!0]*) ;; *) continue ;; esac
    evnx_known=0
    case "$evnx_rsha" in *[!0]*)
      if git cat-file -e "$evnx_rsha^{commit}" 2>/dev/null; then evnx_known=1; fi ;;
    esac
    if [ "$evnx_known" -eq 1 ]; then
      evnx_ranges="$evnx_ranges$evnx_rsha..$evnx_lsha
"
    else
      evnx_ranges="$evnx_ranges$evnx_lsha --not --remotes
"
    fi
  done <<EVNX_STDIN
$evnx_input
EVNX_STDIN
fi
if [ "$evnx_lines" -eq 0 ]; then
  if git rev-parse --verify -q '@{u}' >/dev/null 2>&1; then
    evnx_ranges='@{u}..HEAD
'
  else
    evnx_ranges='HEAD --not --remotes
'
  fi
fi
if [ -z "$evnx_ranges" ]; then
  :
elif [ "$(git config --bool hooks.evnx-scan)" = "false" ]; then
  echo "evnx scan: skipped (git config hooks.evnx-scan is false)" >&2
elif [ "${EVNX_SCAN_BYPASS+set}" = "set" ]; then
  evnx_reason=$(printf '%s' "$EVNX_SCAN_BYPASS" | tr '
	' '   ')
  if [ -z "$(printf '%s' "$evnx_reason" | tr -d '[:space:]')" ]; then
    echo "evnx scan: EVNX_SCAN_BYPASS needs a reason, so this push is blocked." >&2
    echo "  EVNX_SCAN_BYPASS=\"why this is safe\" git push" >&2
    exit 1
  fi
  evnx_log=$(git rev-parse --git-path evnx/bypass.log)
  mkdir -p "$(dirname "$evnx_log")"
  printf '%s\t%s\t%s\t%s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$(git config user.email)" \
    "$(printf '%s' "$evnx_ranges" | tr '\n' ' ' | sed 's/ *$//')" "$evnx_reason" >> "$evnx_log"
  echo "evnx scan: push not scanned, bypassed with a reason: $evnx_reason" >&2
  echo "  logged to $evnx_log" >&2
elif ! command -v evnx >/dev/null 2>&1; then
  echo "evnx scan: evnx is not on PATH, so this push was not checked and is blocked." >&2
  echo "  Install it (INSTALL_URL), or push with git push --no-verify" >&2
  exit 1
else
  evnx_status=0
  evnx_ifs=$IFS
  IFS='
'
  for evnx_range in $evnx_ranges; do
    IFS=$evnx_ifs
    evnx_one=0
    evnx scan --history "$evnx_range" || evnx_one=$?
    if [ "$evnx_one" -ne 0 ] && [ "$evnx_status" -ne 2 ]; then evnx_status=$evnx_one; fi
    IFS='
'
  done
  IFS=$evnx_ifs
  if [ "$evnx_status" -ne 0 ]; then
    if [ "$evnx_status" -eq 1 ]; then
      echo "evnx scan: push blocked, secrets are in the commits being pushed (see above)." >&2
      echo "  Fix the commits as the next steps above say. To push anyway, with a reason that is logged:" >&2
    else
      echo "evnx scan: push blocked, the scan could not run (see above)." >&2
      echo "  To push anyway, with a reason that is logged:" >&2
    fi
    echo "  EVNX_SCAN_BYPASS=\"why\" git push. To turn the hook off: git config hooks.evnx-scan false" >&2
    exit 1
  fi
fi
# The rest of this hook (git-lfs, for one) reads the same lines from stdin.
if [ "$evnx_piped" -eq 1 ]; then
  if [ -z "$evnx_input" ]; then
    exec </dev/null
  else
    exec <<EVNX_STDIN
$evnx_input
EVNX_STDIN
  fi
fi
# <<< evnx scan <<<
"#;

/// A line in the block of a hook that existed before `install`, so `uninstall`
/// does not delete a file that held only its `#!` line.
const KEPT: &str = "# This hook existed before the block was added.\n";

/// Which hook a command is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    PreCommit,
    PrePush,
}

impl Kind {
    pub fn from_flag(pre_push: bool) -> Kind {
        if pre_push {
            Kind::PrePush
        } else {
            Kind::PreCommit
        }
    }

    /// The hook's file name in the hooks folder.
    fn file(self) -> &'static str {
        match self {
            Kind::PreCommit => "pre-commit",
            Kind::PrePush => "pre-push",
        }
    }

    /// The managed block, ready to write.
    fn block(self) -> String {
        match self {
            Kind::PreCommit => BLOCK.to_string(),
            Kind::PrePush => PUSH_BLOCK.replace("INSTALL_URL", crate::core::build::INSTALL_URL),
        }
    }

    /// What the installed hook does, for the message.
    fn does(self) -> &'static str {
        match self {
            Kind::PreCommit => "`evnx scan --staged` before every commit",
            Kind::PrePush => "`evnx scan --history` on the commits of every push",
        }
    }

    /// The id of the hook for a manager's config.
    fn manager_hook(self) -> &'static str {
        match self {
            Kind::PreCommit => "evnx-scan-installed",
            Kind::PrePush => "evnx-scan-push",
        }
    }

    /// What a manager's `install` needs to write this hook.
    fn manager_install(self) -> &'static str {
        match self {
            Kind::PreCommit => "",
            Kind::PrePush => " --hook-type pre-push",
        }
    }

    /// The flag that names this hook.
    fn flag(self) -> &'static str {
        match self {
            Kind::PreCommit => "",
            Kind::PrePush => " --pre-push",
        }
    }
}

/// Hook managers that own the file outright, by the line they generate.
const MANAGERS: [(&str, &str); 2] = [
    ("# File generated by pre-commit", "pre-commit"),
    ("# File generated by prek", "prek"),
];

/// `.git/hooks`, or wherever `core.hooksPath` and worktrees put it.
fn hooks_dir(cwd: &Path) -> Result<PathBuf> {
    let root = super::git_blobs::toplevel(cwd, "scan hook")?;
    let out = Command::new("git")
        .args(["rev-parse", "--git-path", "hooks"])
        .current_dir(&root)
        .output()
        .context("running git")?;
    if !out.status.success() {
        bail!("git could not name the hooks folder");
    }
    let dir = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim_end());
    // Relative answers are relative to where git ran: the top folder.
    Ok(root.join(dir))
}

/// Whether `dir` is husky's `.husky/_`, whose scripts only run `.husky/<hook>`.
fn is_husky(dir: &Path) -> bool {
    dir.file_name().is_some_and(|n| n == "_")
        && dir
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|n| n == ".husky")
}

/// The file the block belongs in and, with husky, the generated file an older
/// version wrote it to.
fn hook_paths(cwd: &Path, kind: Kind) -> Result<(PathBuf, Option<PathBuf>)> {
    let dir = hooks_dir(cwd)?;
    let generated = dir.join(kind.file());
    match dir.parent() {
        Some(husky) if is_husky(&dir) => Ok((husky.join(kind.file()), Some(generated))),
        _ => Ok((generated, None)),
    }
}

/// Whether `text` can take the block: no `#!` line (run by `sh`), or one that
/// names a POSIX shell. `zsh` is not one: it does not split the range list.
fn is_shell(text: &str) -> bool {
    let Some(first) = text.strip_prefix("#!").and_then(|t| t.lines().next()) else {
        return true;
    };
    let mut words = first.split_whitespace();
    let base = |w: &str| w.rsplit('/').next().unwrap_or_default().to_string();
    let mut name = words.next().map(base).unwrap_or_default();
    if name == "env" {
        name = words
            .find(|w| !w.starts_with('-') && !w.contains('='))
            .map(base)
            .unwrap_or_default();
    }
    matches!(name.as_str(), "sh" | "bash" | "dash" | "ash" | "ksh")
}

/// `rest` (a hook without the block) with `block` after its `#!` line.
fn with_block(rest: &str, block: &str) -> String {
    let at = if rest.starts_with("#!") {
        rest.find('\n').map_or(rest.len(), |n| n + 1)
    } else {
        0
    };
    let (head, tail) = rest.split_at(at);
    let newline = if !head.is_empty() && !head.ends_with('\n') {
        "\n"
    } else {
        ""
    };
    format!("{head}{newline}{block}{tail}")
}

/// The refusal for a hook the shell block cannot be added to.
fn not_shell(path: &Path, kind: Kind, has_block: bool) -> anyhow::Error {
    let line = match kind {
        Kind::PreCommit => "evnx scan --staged",
        Kind::PrePush => "evnx scan --history \"HEAD --not --remotes\"",
    };
    let old = if has_block {
        format!(
            " It has an evnx block that its interpreter cannot run: remove it \
             with `evnx scan hook uninstall{}`.",
            kind.flag()
        )
    } else {
        String::new()
    };
    crate::core::verdict::stopped(format!(
        "{} is not a shell script, so evnx did not change it. Have it run \
         `{line}` and stop when that exits non-zero.{old}",
        path.display()
    ))
}

/// Whether git would run the file at `path`.
fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.exists()
    }
}

/// `text` with the managed block removed, and whether there was one.
fn without_block(text: &str) -> (String, bool) {
    let (Some(start), Some(end)) = (text.find(BEGIN), text.find(END)) else {
        return (text.to_string(), false);
    };
    let end = text[end..].find('\n').map_or(text.len(), |n| end + n + 1);
    (format!("{}{}", &text[..start], &text[end..]), true)
}

fn manager(text: &str) -> Option<&'static str> {
    MANAGERS
        .iter()
        .find(|(marker, _)| text.contains(marker))
        .map(|(_, name)| *name)
}

pub fn install(cwd: &Path, kind: Kind) -> Result<PathBuf> {
    let (path, generated) = hook_paths(cwd, kind)?;
    let existing = match std::fs::read(&path) {
        Ok(bytes) => Some(String::from_utf8(bytes).map_err(|_| not_shell(&path, kind, false))?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    if let Some(name) = existing.as_deref().and_then(manager) {
        return Err(crate::core::verdict::stopped(format!(
            "{name} manages {}; two managers on one hook fight. Add evnx to \
             .pre-commit-config.yaml instead (prek reads the same file):\n\n\
             - repo: https://github.com/urwithajit9/evnx\n  \
             rev: v{}\n  \
             hooks:\n    \
             - id: {}\n\n\
             then run `{name} install{}`.",
            path.display(),
            env!("CARGO_PKG_VERSION"),
            kind.manager_hook(),
            kind.manager_install(),
        )));
    }
    let text = match &existing {
        Some(t) => {
            let (rest, had) = without_block(t);
            // husky runs `.husky/<hook>` with `sh`, whatever its first line.
            if generated.is_none() && !is_shell(t) {
                return Err(not_shell(&path, kind, had));
            }
            let mut block = kind.block();
            if !had || t.contains(KEPT) || !only_shebang(&rest) {
                block = block.replacen('\n', &format!("\n{KEPT}"), 1);
            }
            with_block(&rest, &block)
        }
        None => format!("#!/bin/sh\n{}", kind.block()),
    };
    if let Some(dir) = path.parent() {
        crate::core::safe_write::create_dirs(dir)?;
    }
    std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
    // Git ignores a hook without the execute bit. husky's is read by `sh`.
    #[cfg(unix)]
    if generated.is_none() && !is_executable(&path) {
        use std::os::unix::fs::PermissionsExt;
        // A new hook is 0755 whatever the umask; an existing one keeps its bits.
        let kept = match existing {
            Some(_) => std::fs::metadata(&path)?.permissions().mode(),
            None => 0,
        };
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(kept | 0o755))?;
        if existing.is_some() {
            crate::utils::ui::info(format!("made {} executable", path.display()));
        }
    }
    if let Some(old) = &generated {
        remove_block(old)?;
    }
    crate::utils::ui::success(format!("{} runs {}", path.display(), kind.does()));
    Ok(path)
}

/// Whether `text` is empty or the one line `install` starts a new hook with.
fn only_shebang(text: &str) -> bool {
    text.trim().is_empty() || text.trim() == "#!/bin/sh"
}

/// Take the block out of the file at `path`; whether there was one.
fn remove_block(path: &Path) -> Result<bool> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ok(false);
    };
    let (rest, had) = without_block(&text);
    if !had {
        return Ok(false);
    }
    // Only what install itself would have written is left: the file was ours.
    if only_shebang(&rest) && !text.contains(KEPT) {
        std::fs::remove_file(path)?;
    } else {
        std::fs::write(path, rest)?;
    }
    crate::utils::ui::success(format!("removed the evnx block from {}", path.display()));
    Ok(true)
}

pub fn uninstall(cwd: &Path, kind: Kind) -> Result<()> {
    let (path, generated) = hook_paths(cwd, kind)?;
    let mut removed = remove_block(&path)?;
    if let Some(old) = &generated {
        removed |= remove_block(old)?;
    }
    if !removed {
        if path.exists() {
            crate::utils::ui::info(format!("{} has no evnx block", path.display()));
        } else {
            crate::utils::ui::info(format!("no {}; nothing to remove", path.display()));
        }
    }
    Ok(())
}

/// The file pre-commit and prek read their hooks from, at the top folder.
const MANAGER_CONFIG: &str = ".pre-commit-config.yaml";

/// The evnx scan hooks for `kind` that `.pre-commit-config.yaml` at `root`
/// runs, each with its repo's `rev` (`None` for a `local` repo or no rev).
/// Read through `core::yaml`; a missing or unreadable file is none.
fn configured(root: &Path, kind: Kind) -> Vec<(String, Option<String>)> {
    use crate::core::yaml::{self, Duplicates, Value};
    let Ok(text) = std::fs::read_to_string(root.join(MANAGER_CONFIG)) else {
        return Vec::new();
    };
    let Ok(doc) = yaml::document(&text, Duplicates::LastWins) else {
        return Vec::new();
    };
    let ids: &[&str] = match kind {
        Kind::PreCommit => &["evnx-scan", "evnx-scan-installed"],
        Kind::PrePush => &["evnx-scan-push"],
    };
    let mut out = Vec::new();
    for repo in doc.get("repos").and_then(Value::as_seq).unwrap_or_default() {
        let rev = match repo.get("rev") {
            Some(Value::String(r) | Value::Number(r)) => Some(r.clone()),
            _ => None,
        };
        for hook in repo
            .get("hooks")
            .and_then(Value::as_seq)
            .unwrap_or_default()
        {
            if let Some(id) = hook.get("id").and_then(Value::as_str) {
                if ids.contains(&id) {
                    out.push((id.to_string(), rev.clone()));
                }
            }
        }
    }
    out
}

/// `(major, minor, patch)` of `v0.11.0`, `0.11` or `0.16.0-rc.1`; `None` for
/// a commit id or anything else.
fn version_of(rev: &str) -> Option<(u64, u64, u64)> {
    let core = rev.strip_prefix('v').unwrap_or(rev);
    let core = core.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|p| p.parse::<u64>());
    let major = parts.next()?.ok()?;
    let minor = parts.next().unwrap_or(Ok(0)).ok()?;
    let patch = parts.next().unwrap_or(Ok(0)).ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn status(cwd: &Path, kind: Kind) -> Result<()> {
    let (path, generated) = hook_paths(cwd, kind)?;
    let root = super::git_blobs::toplevel(cwd, "scan hook")?;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    // ⚠️ A hook a manager runs from `.pre-commit-config.yaml` is installed:
    // the quick-start run had pre-commit running `evnx-scan` and was told
    // "not installed". Read only; this never writes the file.
    let configured = configured(&root, kind);
    let runs = configured
        .iter()
        .map(|(id, rev)| match rev {
            Some(rev) => format!("{id} (rev {rev})"),
            None => format!("{id} (no rev)"),
        })
        .collect::<Vec<_>>()
        .join(", ");
    if without_block(&text).1 {
        if generated.is_none() && !is_executable(&path) {
            println!(
                "not installed: {} is not executable, so git does not run it \
                 (run `evnx scan hook install{}`)",
                path.display(),
                kind.flag()
            );
        } else if generated.is_none() && !is_shell(&text) {
            println!(
                "not installed: {} is not a shell script, so the evnx block cannot run",
                path.display()
            );
        } else {
            println!("installed: {}", path.display());
        }
        if !configured.is_empty() {
            println!("also: {MANAGER_CONFIG} runs {runs}");
        }
    } else if let Some(name) = manager(&text) {
        if configured.is_empty() {
            println!(
                "not installed: {name} manages {}; add the {} hook there",
                path.display(),
                kind.manager_hook()
            );
        } else {
            println!(
                "installed through {name}: {MANAGER_CONFIG} runs {runs}, from {}",
                path.display()
            );
        }
    } else if !configured.is_empty() {
        println!("not installed: {}", path.display());
        println!(
            "{MANAGER_CONFIG} runs {runs}, but no manager has installed the git hook: \
             run `pre-commit install{0}` (or `prek install{0}`)",
            kind.manager_install()
        );
    } else {
        println!(
            "not installed: {} (run `evnx scan hook install{}`)",
            path.display(),
            kind.flag()
        );
    }
    let ours = env!("CARGO_PKG_VERSION");
    let mut said: Vec<&str> = Vec::new();
    for (_, rev) in &configured {
        let Some(rev) = rev.as_deref() else { continue };
        let older = version_of(rev)
            .zip(version_of(ours))
            .is_some_and(|(theirs, mine)| theirs < mine);
        if older && !said.contains(&rev) {
            said.push(rev);
            println!(
                "rev {rev} is older than this evnx ({ours}): set rev: v{ours} in {MANAGER_CONFIG}"
            );
        }
    }
    // The other hook, in one line, so `status` after `install --pre-push`
    // does not read as "nothing is installed" (QA2-16).
    let other = match kind {
        Kind::PreCommit => Kind::PrePush,
        Kind::PrePush => Kind::PreCommit,
    };
    if let Ok((other_path, _)) = hook_paths(cwd, other) {
        let text = std::fs::read_to_string(&other_path).unwrap_or_default();
        if without_block(&text).1 {
            println!(
                "also installed: {} (`evnx scan hook status{}` for its details)",
                other_path.display(),
                other.flag()
            );
        }
    }
    let off = Command::new("git")
        .args(["config", "--bool", "hooks.evnx-scan"])
        .current_dir(cwd)
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "false");
    if off {
        println!(
            "turned off: git config hooks.evnx-scan is false (this turns off the \
             pre-commit and the pre-push hook)"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WP-16: the message in the hook names the one install URL.
    #[test]
    fn versions_are_read_from_a_rev_and_a_commit_id_is_none() {
        assert_eq!(version_of("v0.11.0"), Some((0, 11, 0)));
        assert_eq!(version_of("0.16"), Some((0, 16, 0)));
        assert_eq!(version_of("v0.16.0-rc.1"), Some((0, 16, 0)));
        assert_eq!(version_of("4f2a9c1"), None);
        assert_eq!(version_of("v1.2.3.4"), None);
    }

    #[test]
    fn wp16_hook_message_uses_the_install_url() {
        assert!(BLOCK.contains(&format!("({})", crate::core::build::INSTALL_URL)));
        assert!(!BLOCK.contains("www.evnx.dev"));
    }

    /// SCAN-PREPUSH: the block is the same managed block, in the same markers,
    /// so install, reinstall and uninstall treat both hooks alike.
    #[test]
    fn the_push_block_uses_the_same_markers_and_the_install_url() {
        let block = Kind::PrePush.block();
        assert!(block.starts_with(BEGIN) && block.trim_end().ends_with(END));
        assert!(block.contains(&format!("({})", crate::core::build::INSTALL_URL)));
        assert!(!block.contains("INSTALL_URL"));
        let text = format!("#!/bin/sh\necho mine\n{block}echo after\n");
        assert_eq!(
            without_block(&text),
            ("#!/bin/sh\necho mine\necho after\n".into(), true)
        );
    }

    #[test]
    fn the_block_comes_out_whole_and_nothing_else_does() {
        let text = format!("#!/bin/sh\necho mine\n{BLOCK}echo after\n");
        let (rest, had) = without_block(&text);
        assert!(had);
        assert_eq!(rest, "#!/bin/sh\necho mine\necho after\n");
        assert_eq!(without_block("echo mine\n"), ("echo mine\n".into(), false));
    }

    #[test]
    fn only_posix_shells_take_the_block() {
        for t in ["echo a\n", "#!/bin/sh -e\n", "#!/usr/bin/env bash\n"] {
            assert!(is_shell(t), "{t}");
        }
        for t in [
            "#!/usr/bin/env python3\n",
            "#!/bin/zsh\n",
            "#!/usr/bin/env node\n",
        ] {
            assert!(!is_shell(t), "{t}");
        }
    }

    #[test]
    fn managers_are_known_by_their_generated_line() {
        assert_eq!(
            manager("#!/bin/sh\n# File generated by prek\n"),
            Some("prek")
        );
        assert_eq!(
            manager("#!/usr/bin/env bash\n# File generated by pre-commit: x\n"),
            Some("pre-commit")
        );
        assert_eq!(manager("#!/bin/sh\necho mine\n"), None);
    }
}
