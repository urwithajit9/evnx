//! Restore command — decrypt a backup created by `evnx backup`.
//!
//! # Overview
//!
//! Reads a Base64-encoded AES-256-GCM backup file, derives the decryption key
//! from the user-supplied password using Argon2id, decrypts the payload, and
//! writes the recovered `.env` content to disk.
//!
//! This file is the **CLI adapter**: it owns all TTY interaction — the
//! decorative header, the password prompt, the overwrite question and the
//! `.gitignore` question. Pure restore logic (decryption, path selection,
//! writing) lives in [`core`] and is independently testable without a terminal.
//!
//! # Module layout
//!
//! | Module   | Responsibility                                       |
//! |----------|------------------------------------------------------|
//! | `mod.rs` | CLI adapter — header, prompts, orchestration         |
//! | `core`   | Pure logic — decrypt, validate, write                |
//! | `source` | Reading the backup file                              |
//! | `error`  | Typed error variants and process exit code mapping   |
//!
//! # Safety behaviours
//!
//! ## Password resolution order
//!
//! [`crate::utils::secret_source`], the same rule `backup` uses:
//!
//! 1. `--key-file <path>` — read from a file (CI/CD friendly).
//! 2. `EVNX_PASSWORD` environment variable — read and immediately unset.
//! 3. Interactive prompt — default; most secure.
//!
//! There is no length floor here (DEC-B2): a backup made before `backup`
//! required 8 characters still opens.
//!
//! ## Replacing an existing output
//!
//! Never silently. When the output already holds exactly what the backup
//! holds, nothing is asked or written ("already up to date", DEC-B12).
//! Otherwise, with a terminal, evnx asks (default No); without one, `--yes`
//! (alias `--force`, as in `cloud pull`) answers, and without it the run
//! stops with exit 4 naming `--yes` and `--output` (DEC-B1, I-148, D3). Either way
//! the replaced file is kept as `<output>.bak` (DEC-B11). The output may not be
//! the backup itself (DEC-B3).
//!
//! ⚠️ The module header once said "there is intentionally no `--force`
//! flag". Without one a script had no way past an existing file but
//! `--output <new>` and `mv`, and with no terminal the question failed as
//! "IO error: not a terminal" — exit 2, not the 4 it is now.
//!
//! ## Validation failure fallback
//!
//! When the decrypted content is not a `.env` evnx can read, the file is
//! written to `<o>.restored` instead of `<o>`. The typed error
//! [`RestoreError::ValidationFallback`] is returned so `main.rs` can use exit
//! code 5 without printing a redundant error message.
//!
//! ## Memory safety
//!
//! The password and the decrypted content are [`zeroize::Zeroizing`] strings,
//! cleared on every exit path, including `?`-propagated errors and panics.
//! The encoded ciphertext blob is explicitly zeroized in this file after
//! `prepare_restore` returns.
//!
//! # Exit codes
//!
//! | Code | Meaning                                              |
//! |------|------------------------------------------------------|
//! | 0    | Success (or inspected, dry run, already up to date)  |
//! | 2    | Could not run, could not decrypt, backup file not found (was 3 until 0.15.0) |
//! | 4    | User cancelled the overwrite prompt, or no terminal to ask on and no `--yes` |
//! | 5    | Restored to `.restored` fallback (bad content)       |
//!
//! Exit 1 is never produced (DEC-B9). Exit 6 was "evnx-cloud restore not yet
//! available" and is retired with `cloud://` (DEC-B4).
//!
//! # A backup is not a vault
//!
//! `restore` reads files `evnx backup` wrote: a passphrase you chose, no
//! account, no network. A vault in evnx cloud is restored with
//! `evnx cloud pull --version N` (one version) or `evnx cloud export` (every
//! version). Neither reads the other's files.
//!
//! # Examples
//!
//! ```bash
//! # Interactive (default)
//! evnx restore .env.backup
//!
//! # Inspect key names without restoring
//! evnx restore .env.backup --inspect
//!
//! # Non-interactive via env var (CI/CD), replacing an existing .env
//! EVNX_PASSWORD=mypass evnx restore .env.backup --yes
//!
//! # Non-interactive via password file
//! evnx restore .env.backup --key-file /run/secrets/evnx-pass --output .env.production
//!
//! # Validate without writing
//! evnx restore .env.backup --dry-run
//! ```

#[cfg(feature = "backup")]
pub mod core;

#[cfg(feature = "backup")]
// Defined in `core` so that `core::error::EvnxError` can name it.
pub use crate::core::restore_error as error;

#[cfg(feature = "backup")]
pub mod source;

#[cfg(feature = "backup")]
pub use error::RestoreError;

use anyhow::Result;

/// Everything `restore` takes besides the backup path.
#[derive(Debug, Clone)]
pub struct Options {
    /// Destination path. `None`: the file the backup was made from (RM-18).
    pub output: Option<String>,
    /// `--show-values`: with `--output -`, print to a terminal anyway.
    pub show_values: bool,
    /// Emit a diagnostic line at each pipeline stage.
    pub verbose: bool,
    /// Decrypt and validate, but do not write any files.
    pub dry_run: bool,
    /// List variable names (never values), do not write.
    pub inspect: bool,
    /// Read the decryption password from this file instead of prompting
    /// (`EVNX_PASSWORD` is checked when this is `None`).
    pub password_file: Option<String>,
    /// Replace an existing output without asking (`--yes`, `--force`).
    pub yes: bool,
    /// The `.gitignore` step for the written file.
    pub gitignore: crate::utils::protect::GitignoreMode,
}

/// Entry point for the `restore` subcommand.
///
/// When the `backup` feature is **not** enabled this prints a helpful message
/// and exits cleanly without returning an error.
pub fn run(backup: String, opts: Options) -> Result<()> {
    // ── Feature-disabled stub ─────────────────────────────────────────────────
    #[cfg(not(feature = "backup"))]
    {
        let _ = (&backup, &opts);
        eprintln!("✗ Backup/restore feature not enabled");
        eprintln!("Rebuild with: cargo build --features backup");
        Ok(())
    }

    // ── Full implementation ───────────────────────────────────────────────────
    #[cfg(feature = "backup")]
    {
        use std::path::PathBuf;
        use zeroize::Zeroize;

        use self::core::{
            Existing, PrepareResult, RestoreOptions, commit_restore, existing_output, finish,
            keep_previous, prepare_restore,
        };
        use self::error::RestoreError;
        use crate::utils::secret_source::{self, Purpose};
        use crate::utils::ui;

        let Options {
            output,
            show_values,
            verbose,
            dry_run,
            inspect,
            password_file,
            yes,
            gitignore,
        } = opts;

        // `--output -` is the decrypted text on stdout (D5): the data is the
        // secret, so a terminal refuses it unless `--show-values`, the rule
        // `parse --values` follows. Every status line goes to stderr, nothing
        // is written, so there is no `.bak` and no `.gitignore` question.
        // `--inspect` and `--dry-run` print names only and need no terminal.
        let to_stdout = output
            .as_deref()
            .is_some_and(crate::core::safe_write::is_stdout);
        if to_stdout
            && !inspect
            && !dry_run
            && !show_values
            && std::io::IsTerminal::is_terminal(&std::io::stdout())
        {
            anyhow::bail!(
                "--output - prints every value in plain text, and stdout is a terminal, \
                 where it stays in the scrollback. Pipe it, or pass --show-values."
            );
        }

        if to_stdout {
            ui::set_status_to_stderr(true);
        }

        // ── Fetch encoded blob, and check the key file ────────────────────────
        // Before the banner: a backup or key file that is not there is an
        // argument problem (WP-10).
        let mut encoded = source::fetch(&backup)?;
        if let Err(e) = secret_source::check_key_file(password_file.as_deref(), Purpose::Decrypt) {
            encoded.zeroize();
            return Err(e);
        }

        // ── Header ────────────────────────────────────────────────────────────
        ui::print_header(
            "evnx restore",
            Some("Decrypt and restore from an encrypted backup"),
        );

        if verbose {
            ui::verbose_stderr(format!("Source : {backup}"));
            ui::verbose_stderr(format!("Inspect: {inspect}"));
            ui::verbose_stderr(format!("Dry-run: {dry_run}"));
        }

        if to_stdout {
            if !ui::is_quiet() {
                eprintln!("✓ Read backup from {backup}");
            }
        } else {
            ui::success(format!("Read backup from {backup}"));
        }

        // ── The output may not be the backup itself (DEC-B3) ──────────────────
        // Restoring a backup over itself replaces the only copy of the
        // ciphertext with the plaintext. `--inspect` and `--dry-run` write
        // nothing, so where `--output` points does not matter to them.
        // Without `--output` the destination is in the backup, so the same
        // check runs once it is decrypted, below, before anything is written.
        if let Some(output) = output
            .as_deref()
            .filter(|_| !inspect && !dry_run && !to_stdout)
        {
            if let Err(e) = writable_destination(output, &backup) {
                encoded.zeroize();
                return Err(e);
            }
        }

        // ── Password resolution ───────────────────────────────────────────────
        // Key file, then EVNX_PASSWORD, then the prompt — `backup`'s rule.
        let password = match secret_source::resolve(
            password_file.as_deref(),
            Purpose::Decrypt,
            &format!("evnx restore {backup}"),
            verbose,
        ) {
            Ok(pw) => pw,
            Err(e) => {
                encoded.zeroize();
                return Err(e);
            }
        };

        // ── Core restore logic ────────────────────────────────────────────────
        let options = RestoreOptions {
            output: output.as_deref().map(PathBuf::from),
            inspect,
            dry_run,
            verbose,
            to_stdout,
        };

        let result = prepare_restore(&encoded, password, &options);

        // Zeroize the ciphertext blob unconditionally.
        encoded.zeroize();

        let outcome = match result? {
            // ── Inspect: key names printed, nothing written ───────────────────
            PrepareResult::Inspect => return Ok(()),

            // ── Dry-run: nothing to write ─────────────────────────────────────
            PrepareResult::DryRun => return Ok(()),

            PrepareResult::Ready(outcome) => outcome,
        };
        if to_stdout {
            // The text, then nothing else on stdout. Not a file: no `.restored`
            // fallback either, the reader of the pipe decides what it is.
            let count = crate::utils::count_dotenv_vars(&outcome.content);
            crate::utils::term::write_stdout(outcome.content.as_bytes())
                .map_err(|e| anyhow::Error::new(e).context("writing to stdout"))?;
            if !ui::is_quiet() {
                eprintln!("✓ Restored {count} variable(s) to stdout");
            }
            return Ok(());
        }
        if options.output.is_none() {
            writable_destination(&outcome.output.to_string_lossy(), &backup)?;
        }
        // RM-32: `./.env`, as `cloud pull` names the same file.
        let path = crate::utils::path::label(&outcome.write_path.display().to_string());

        // ── An existing output: identical, or replaced only on a yes ─────────
        match existing_output(&outcome)? {
            Existing::Absent => {}
            Existing::Same => {
                // DEC-B12 (S-B4): nothing to ask and nothing to write — and no
                // "next steps", which are about a file that was just written.
                ui::success(format!(
                    "{path} is already up to date — nothing was written"
                ));
                if !outcome.used_fallback {
                    ui::print_docs_hint(&crate::docs::RESTORE);
                    return Ok(());
                }
                // Still not a `.env` evnx can read: exit 5, with its steps.
                let restored = core::Restored {
                    path: outcome.write_path.clone(),
                    used_fallback: true,
                    output: outcome.output.clone(),
                };
                return finish(&restored);
            }
            Existing::Differs(previous) => {
                if !yes {
                    ui::warning(format!("Output file already exists: {path}"));
                    // I-148: dialoguer's "IO error: not a terminal" named
                    // neither way out.
                    if !crate::utils::prompt::confirm_replace(
                        &path,
                        &format!(
                            "Add --yes to replace it (the current file is kept as a .bak copy), \
                             or restore somewhere else with --output <path>:\n  \
                             {}",
                            crate::core::shell::rerun("--yes")
                        ),
                    )? {
                        ui::info("Tip: use --output <path> to restore to a different location.");
                        return Err(RestoreError::Cancelled.into());
                    }
                }
                // DEC-B11: what was there is kept, whichever way the yes came.
                let kept = keep_previous(&outcome, &previous)?;
                // VAL-2: the copy holds the same secrets; the same
                // `--gitignore` choice as the restored file.
                crate::utils::protect::protect_backup(&kept.to_string_lossy(), &gitignore)?;
                ui::info(format!(
                    "Kept the previous {path} as {}{}",
                    crate::utils::path::label(&kept.display().to_string()),
                    if kept.replaced {
                        " (replaced the previous backup)"
                    } else {
                        ""
                    }
                ));
            }
        }

        let restored = commit_restore(outcome, &options)?;
        // The restored file holds plaintext: keep it out of git, the step
        // `template` and `convert -o` take (R-template).
        crate::utils::protect::protect_output(&restored.path.to_string_lossy(), &gitignore)?;
        finish(&restored)
    }
}

/// The output may not be the backup itself (DEC-B3), and must be a path a
/// write can reach. Restoring a backup over itself replaces the only copy of
/// the ciphertext with the plaintext.
#[cfg(feature = "backup")]
fn writable_destination(output: &str, backup: &str) -> anyhow::Result<()> {
    crate::core::safe_write::refuse_same_file(output, "backup", backup)
        .and_then(|()| crate::core::safe_write::preview(output).map(drop))
}
