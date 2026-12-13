//! Keeping a file evnx wrote out of git: one flow for every command that writes
//! real values to a path the person names.
//!
//! Moved out of `commands::template` in 0.10.5 (R-template), where it was the
//! only complete copy. `init` and `add` print their own "still not ignored"
//! lines, and `restore` and `cloud pull --file` have no such step at all; each adopts
//! this module in its own patch (see their `R-` notes). `convert -o` adopted
//! it in 0.10.9 (R-convert).
//!
//! ⚠️ This module asks and prints; [`crate::core::gitignore`] only answers
//! (finds the file, asks git, appends a line). The split is deliberate: a core
//! function that prompted could hang a caller that has no terminal.

use std::path::Path;

use anyhow::Result;

use crate::core::gitignore;
use crate::utils::ui;

/// How a command updates `.gitignore` after writing a file that holds secrets.
///
/// Resolved from the command's flags before the write; terminal detection and
/// the question happen in [`protect_output`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitignoreMode {
    /// `--gitignore`: write the entry without asking. Suitable for CI scripts.
    Auto,
    /// `--no-gitignore`: skip every check and warning.
    Skip,
    /// No flag: ask when there is a terminal, warn only when there is not.
    Default,
}

impl GitignoreMode {
    /// From a command's `--gitignore` / `--no-gitignore` pair (`template`,
    /// `convert`); clap keeps the two exclusive.
    pub fn from_flags(gitignore: bool, no_gitignore: bool) -> Self {
        if gitignore {
            GitignoreMode::Auto
        } else if no_gitignore {
            GitignoreMode::Skip
        } else {
            GitignoreMode::Default
        }
    }
}

/// After `output` was written, make sure git will not pick it up.
///
/// - `Auto`: add it to `.gitignore` without asking.
/// - `Skip`: do nothing and print nothing.
/// - `Default` with a terminal: ask (`Y/n`, answered on Enter).
/// - `Default` without one (CI): warn, change nothing.
///
/// Whatever the mode (except `Skip`), git is asked, not the text of
/// `.gitignore` (I-139, DEC-T11): an exact-line match called `out.yml` covered
/// when a later `!out.yml` re-included it, missed `*.yml` and `config/` (and so
/// added redundant lines), and could not see a file that is already tracked.
///
/// Says nothing when there is no git repository, except under `Auto`, where the
/// flag asked for something that cannot be done. An output outside the
/// repository is a warning.
pub fn protect_output(output: &str, mode: &GitignoreMode) -> Result<()> {
    if matches!(mode, GitignoreMode::Skip) {
        return Ok(());
    }

    let cwd = std::env::current_dir()?;
    let Some(gitignore_path) = gitignore::find_gitignore_path(&cwd) else {
        if matches!(mode, GitignoreMode::Auto) {
            ui::warning("Not a git repository — cannot update .gitignore");
        }
        return Ok(());
    };

    let git_root = gitignore_path
        .parent()
        .expect(".gitignore path always has a parent directory");

    // Absolute, so `relative_output_path` can strip the repository root.
    let output_path = {
        let p = Path::new(output);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            cwd.join(p)
        }
    };

    let Some(entry_path) = gitignore::relative_output_path(git_root, &output_path) else {
        ui::warning(format!(
            "'{}' is outside the git repository — .gitignore cannot protect it",
            output
        ));
        return Ok(());
    };
    let entry = entry_path.to_string_lossy().to_string();

    match gitignore::exposure(git_root, &entry) {
        gitignore::Exposure::Protected => {
            ui::success(format!("'{}' is already ignored by git", entry));
            return Ok(());
        }
        gitignore::Exposure::Tracked => {
            warn_tracked(&entry);
            return Ok(());
        }
        gitignore::Exposure::Unignored => {}
    }

    let should_write = match mode {
        GitignoreMode::Auto => true,
        GitignoreMode::Skip => false, // unreachable, handled above
        GitignoreMode::Default => ask_to_add(&entry),
    };

    if should_write {
        gitignore::append_entry(&gitignore_path, &entry)?;
        ui::success(format!("Added '{}' to .gitignore", entry));
        // A later `!entry` (or a nested .gitignore) can still win: say so,
        // and leave the user's line alone (G8).
        if !gitignore::is_protected(git_root, &entry) {
            warn_still_unignored(&entry);
        }
    }

    Ok(())
}

/// The one `.gitignore` line that covers every backup evnx keeps
/// ([`crate::core::safe_write::backup`] writes `<file>.bak`, whatever the file
/// is called: `cloud pull --file`, `restore` and `diff --apply` take any name).
pub const BACKUP_PATTERN: &str = "*.bak";

/// After `kept` (a `.bak` copy) was written, make sure git will not pick it up
/// — with ONE pattern ([`BACKUP_PATTERN`]) instead of one line per copy.
///
/// Same modes as [`protect_output`]: `Auto` adds the pattern, `Skip` does
/// nothing, `Default` asks with a terminal and warns without one. Unlike
/// [`protect_output`], it says nothing when git already ignores the copy (the
/// pattern was added before, or the user's own rule covers it).
pub fn protect_backup(kept: &str, mode: &GitignoreMode) -> Result<()> {
    if matches!(mode, GitignoreMode::Skip) {
        return Ok(());
    }
    let cwd = std::env::current_dir()?;
    let Some(gitignore_path) = gitignore::find_gitignore_path(&cwd) else {
        if matches!(mode, GitignoreMode::Auto) {
            ui::warning("Not a git repository — cannot update .gitignore");
        }
        return Ok(());
    };
    let git_root = gitignore_path
        .parent()
        .expect(".gitignore path always has a parent directory");
    let kept_path = {
        let p = Path::new(kept);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            cwd.join(p)
        }
    };
    let Some(entry_path) = gitignore::relative_output_path(git_root, &kept_path) else {
        ui::warning(format!(
            "'{kept}' is outside the git repository — .gitignore cannot protect it"
        ));
        return Ok(());
    };
    let entry = entry_path.to_string_lossy().to_string();

    match gitignore::exposure(git_root, &entry) {
        gitignore::Exposure::Protected => return Ok(()),
        gitignore::Exposure::Tracked => {
            warn_tracked(&entry);
            return Ok(());
        }
        gitignore::Exposure::Unignored => {}
    }
    // The pattern is there and still loses to a later rule: say so, add nothing.
    if matches!(
        gitignore::check_ignored(&gitignore_path, BACKUP_PATTERN),
        Ok(gitignore::GitignoreStatus::AlreadyIgnored)
    ) {
        warn_still_unignored(&entry);
        return Ok(());
    }

    let should_write = match mode {
        GitignoreMode::Auto => true,
        GitignoreMode::Skip => false,
        GitignoreMode::Default => {
            if crate::utils::term::interactive() {
                match crate::utils::prompt::yes_no()
                    .with_prompt(format!(
                        "Backups ('{entry}') may contain secrets — add {BACKUP_PATTERN} to .gitignore?"
                    ))
                    .default(true)
                    .interact_opt()
                {
                    Ok(answer) => answer.unwrap_or(false),
                    Err(_) => false,
                }
            } else {
                false
            }
        }
    };
    if !should_write {
        if matches!(mode, GitignoreMode::Default) {
            warn_not_in_gitignore(&entry);
        }
        return Ok(());
    }
    gitignore::append_entry(&gitignore_path, BACKUP_PATTERN)?;
    ui::success(format!("Added '{BACKUP_PATTERN}' to .gitignore"));
    if !gitignore::is_protected(git_root, &entry) {
        warn_still_unignored(&entry);
    }
    Ok(())
}

/// `Default` mode: the question, or the warning when it cannot be asked.
///
/// Esc is "no". A prompt that fails (stderr is not a terminal although stdin
/// is) falls back to the warning: the file is already written, so failing the
/// command now would report an error for a run that did its job.
fn ask_to_add(entry: &str) -> bool {
    let unprotected = || {
        warn_not_in_gitignore(entry);
        false
    };
    if !crate::utils::term::interactive() {
        return unprotected();
    }
    match crate::utils::prompt::yes_no()
        .with_prompt(format!(
            "'{}' may contain secrets — add it to .gitignore?",
            entry
        ))
        .default(true)
        .interact_opt()
    {
        Ok(answer) => answer.unwrap_or(false),
        Err(_) => unprotected(),
    }
}

/// Say what git would do with `entry`, a file of real values in
/// `project_root` that a command just wrote, when it would not leave it out
/// of a commit. Returns its [`gitignore::Exposure`].
///
/// One wording for `init`, `add` and the output commands (R-template's note,
/// R-init E6). init said ".env is still not ignored: a later line in
/// .gitignore re-includes it" — also for a `.env` that was tracked, where no
/// rule was at fault and only `git rm --cached` helps — and add said ".env is
/// not covered by .gitignore" in its own words.
pub fn warn_if_exposed(project_root: &Path, entry: &str) -> gitignore::Exposure {
    let exposure = gitignore::exposure(project_root, entry);
    match exposure {
        gitignore::Exposure::Protected => {}
        gitignore::Exposure::Tracked => warn_tracked(entry),
        gitignore::Exposure::Unignored => {
            let gitignore_path = project_root.join(".gitignore");
            let has_rule = |rule: &str| {
                matches!(
                    gitignore::check_ignored(&gitignore_path, rule),
                    Ok(gitignore::GitignoreStatus::AlreadyIgnored)
                )
            };
            if has_rule(entry) || (entry.starts_with(".env") && has_rule(".env*")) {
                match reinclude_line(&gitignore_path, entry) {
                    Some((number, line)) => {
                        ui::warning(format!(
                            "'{entry}' is not ignored: .gitignore line {number} \
                             re-includes it: {line}"
                        ));
                        ui::warning_detail(format!(
                            "     →  remove that line, or check with: git check-ignore -v {entry}"
                        ));
                    }
                    None => warn_still_unignored(entry),
                }
            } else {
                warn_not_in_gitignore(entry);
            }
        }
    }
    exposure
}

/// The last `!` line of `.gitignore` that matches `entry` (1-based number, the
/// line as written): the rule that undoes the ignore (E1a, F35-a). Patterns
/// are matched on the file name with `*` and `?`; a rule from a nested
/// `.gitignore` or a global excludes file is not found here, and the warning
/// then falls back to `git check-ignore -v`.
pub fn reinclude_line(gitignore_path: &Path, entry: &str) -> Option<(usize, String)> {
    let text = std::fs::read_to_string(gitignore_path).ok()?;
    text.lines()
        .enumerate()
        .filter_map(|(i, raw)| {
            let line = raw.trim();
            let pattern = line.strip_prefix('!')?.trim_start_matches('/');
            let pattern = pattern.strip_prefix("**/").unwrap_or(pattern);
            crate::core::glob::glob_match(pattern, entry).then(|| (i + 1, line.to_string()))
        })
        .last()
}

/// `entry` holds values and no `.gitignore` rule covers it.
pub fn warn_not_in_gitignore(entry: &str) {
    ui::warning(format!(
        "'{}' may contain secrets and is not in .gitignore",
        entry
    ));
}

/// `entry` is tracked by git: `.gitignore` cannot help, `git rm --cached` can.
pub fn warn_tracked(entry: &str) {
    ui::warning(format!(
        "'{entry}' is tracked by git: a commit includes it whatever .gitignore says"
    ));
    ui::warning_detail(format!("     →  git rm --cached {entry}"));
}

/// `entry` was added to `.gitignore` and git still does not ignore it.
pub fn warn_still_unignored(entry: &str) {
    ui::warning(format!(
        "'{entry}' is not ignored: a later rule re-includes it. \
         Check with: git check-ignore -v {entry}"
    ));
}
