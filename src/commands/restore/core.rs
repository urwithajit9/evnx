//! Pure restore logic — decryption, path selection, and file writing.
//!
//! No TTY interaction occurs here. All prompts (password, overwrite
//! confirmation) are handled by the CLI adapter in [`mod.rs`](super).
//! Every function in this module is independently testable without a terminal.
//!
//! # Pipeline
//!
//! ```text
//! encoded blob (&str)  +  password (String)  +  RestoreOptions
//!         │
//!         ▼
//!   prepare_restore()
//!         │
//!         ├─ password arrives as Zeroizing<String>: cleared on every exit path
//!         ├─ spinner starts          (suppressed in verbose mode)
//!         ├─ decrypt_content()       (Argon2id + AES-256-GCM)
//!         ├─ spinner stops
//!         ├─ print_metadata()        (always — inspect, dry-run, and normal paths)
//!         │
//!         ├─[inspect = true]─────► list key names → zeroize → Inspect
//!         ├─[dry_run = true]──────► validate → print → zeroize → DryRun
//!         │
//!         └─[dry_run = false]─────► choose_write_path()
//!                                          │
//!                                          ▼
//!                                    PrepareResult::Ready(RestoreOutcome)
//!                                          │
//!                      existing_output(): absent / same bytes / differs
//!                                          │
//!            (mod.rs: same → "already up to date"; differs → --yes or the
//!             question, then keep_previous() → <output>.bak)
//!                                          │
//!                                          ▼
//!                                    commit_restore()
//!                                          │
//!                                    safe_write::write_private() → zeroize content
//!                                          │
//!                    (mod.rs: the .gitignore step, utils::protect)
//!                                          │
//!                                          ▼
//!                                    finish() → Ok(()) — or Err(ValidationFallback)
//!                                    when .restored path was used
//! ```
//!
//! # Error types
//!
//! Failures that deserve a distinct exit code are returned as
//! [`RestoreError`] variants wrapped in
//! `anyhow::Error`. Generic IO errors propagate as plain `anyhow` errors
//! and map to exit code 2 in `main.rs`, with the "No verdict" line.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use colored::*;
use zeroize::Zeroizing;

use crate::utils::ui;

use super::error::RestoreError;

// ─── Options ──────────────────────────────────────────────────────────────────

/// Configuration for a restore operation.
///
/// Constructed by the CLI adapter (`mod.rs`) from parsed CLI arguments and
/// passed into [`prepare_restore`]. Adding future flags here is additive —
/// existing call sites can use `..Default::default()` for new fields.
///
/// # Defaults
///
/// All booleans default to `false`; `output` to `None` (the file the backup
/// was made from).
#[derive(Debug, Clone, Default)]
pub struct RestoreOptions {
    /// Destination path for the restored `.env` file. `None`: the file the
    /// backup was made from, in the current folder (RM-18, I-029).
    ///
    /// A `.restored` suffix is appended automatically when the decrypted
    /// content fails `looks_like_dotenv` validation, to protect any
    /// existing live file.
    pub output: Option<PathBuf>,

    /// `--output -`: the text goes to stdout, so every status line goes to
    /// stderr and no write path is chosen.
    pub to_stdout: bool,

    /// If `true`, decrypt and list variable *names* (never values) without
    /// writing any files. Cheaper than `--dry-run`: no overwrite prompt,
    /// no validation heuristic. Useful for "what keys are in this backup?".
    pub inspect: bool,

    /// If `true`, decrypt and validate without writing any files.
    pub dry_run: bool,

    /// If `true`, emit a diagnostic message at each pipeline stage via
    /// [`ui::verbose_stderr`].
    ///
    /// In verbose mode the Argon2id spinner is suppressed so that the
    /// per-step diagnostic lines are not interleaved with spinner output.
    pub verbose: bool,
    // ── Planned flags — not yet wired to the CLI ─────────────────────────────
    // pub print_to_stdout: bool,        // --print  (decrypt and emit to stdout)
    // pub select: Option<Vec<String>>,  // --select KEY1,KEY2 (partial restore)
    // pub merge: bool,                  // --merge (add missing keys, prompt on conflict)
}

// ─── Result types ─────────────────────────────────────────────────────────────

/// The possible outcomes from a successful [`prepare_restore`] call.
#[derive(Debug)]
pub enum PrepareResult {
    /// `--inspect` was requested; metadata and key names were printed but no
    /// file was written.
    Inspect,

    /// `--dry-run` was requested; decryption and validation succeeded, but no
    /// file was written.
    DryRun,

    /// Decryption succeeded and the output is ready to be written.
    ///
    /// The caller (`mod.rs`) should check whether `outcome.write_path` already
    /// exists, prompt the user for confirmation if so, and then call
    /// [`commit_restore`].
    Ready(RestoreOutcome),
}

/// Everything needed to write the restored file.
///
/// Returned by [`prepare_restore`] when not in dry-run or inspect mode.
/// The `content` field is sensitive and **must** be consumed by
/// [`commit_restore`], which zeroizes it after writing.
#[derive(Debug)]
pub struct RestoreOutcome {
    /// Resolved destination path.
    ///
    /// Equals `output` when content passed validation, or
    /// `output + ".restored"` when the fallback was triggered.
    pub write_path: PathBuf,

    /// `true` when `write_path` differs from `output` because the
    /// decrypted content did not pass the `.env` validation heuristic.
    pub used_fallback: bool,

    /// Decrypted `.env` content. Zeroized when the outcome is dropped, on
    /// every path: written, cancelled, or already up to date.
    pub(crate) content: Zeroizing<String>,

    /// Metadata embedded in the backup by `evnx backup`.
    pub metadata: crate::commands::backup::BackupMetadata,

    /// The file the restore is for: `--output`, or the one the backup was
    /// made from. `write_path` is this, or this plus `.restored`.
    pub output: PathBuf,
}

// ─── Core functions ───────────────────────────────────────────────────────────

/// Decrypt the backup blob and prepare for writing.
///
/// This is the primary testable entry point for restore logic. The caller
/// is responsible only for fetching `encoded` from [`source`](super::source)
/// and prompting for the `password` — no other state is needed.
///
/// # Steps
///
/// 1. `password` is a [`Zeroizing`] string: cleared on every exit path,
///    including `?`-propagated errors and panics.
/// 2. Starts an Argon2id progress spinner (suppressed when `verbose = true`).
/// 3. Decrypts `encoded` with Argon2id key derivation + AES-256-GCM.
/// 4. Stops the spinner unconditionally.
/// 5. Prints backup metadata.
/// 6. If `options.inspect`: lists variable names (never values), zeroizes
///    content, returns [`PrepareResult::Inspect`].
/// 7. If `options.dry_run`: validates content, prints result, zeroizes
///    content, returns [`PrepareResult::DryRun`].
/// 8. Otherwise: resolves the write path and returns [`PrepareResult::Ready`].
///
/// # Security notes
///
/// - `password` is zeroized regardless of outcome.
/// - A wrong password and a tampered file are one error, deliberately.
///
/// # Errors
///
/// - [`RestoreError::WrongPassword`] — wrong password or tampered backup.
/// - [`RestoreError::Unreadable`] — not a backup, truncated, or made by a
///   newer evnx; the message says which (I-149).
/// - Other `anyhow` errors — unexpected IO or encoding failures.
pub fn prepare_restore(
    encoded: &str,
    password: Zeroizing<String>,
    options: &RestoreOptions,
) -> Result<PrepareResult> {
    if options.verbose {
        ui::verbose_stderr("Restore pipeline starting");
        ui::verbose_stderr(format!(
            "Output path  : {}",
            options
                .output
                .as_deref()
                .map_or("(the file the backup was made from)".into(), |p| p
                    .display()
                    .to_string())
        ));
        ui::verbose_stderr(format!("Dry-run      : {}", options.dry_run));
        ui::verbose_stderr(format!("Inspect      : {}", options.inspect));
        ui::verbose_stderr("Argon2id key derivation in progress…");
    }

    // ── Spinner ───────────────────────────────────────────────────────────────
    // Shown only when verbose is off. The KDF is deliberately slow — without
    // feedback users may assume the tool has hung.
    let spinner = if options.verbose {
        None
    } else {
        Some(ui::spinner(
            "Decrypting… (Argon2id key derivation in progress)",
        ))
    };

    // ── Decrypt ───────────────────────────────────────────────────────────────
    // ⚠️ Every failure used to become "Wrong password or corrupt backup", so a
    // backup from a newer evnx never said "upgrade" (I-149). Only a failed
    // authentication tag still reads that way (DEC-B6).
    let decrypt_result =
        crate::commands::backup::decrypt_content(encoded, &password).map_err(|e| {
            use crate::commands::backup::DecryptError;
            if options.verbose {
                ui::verbose_stderr(format!("Decrypt error detail: {e:#}"));
            }
            anyhow::Error::from(match e.downcast_ref::<DecryptError>() {
                Some(DecryptError::WrongPasswordOrTampered) | None => RestoreError::WrongPassword,
                Some(known) => RestoreError::Unreadable(known.to_string()),
            })
        });

    // Stop spinner unconditionally — before any further output and before
    // propagating a potential error.
    if let Some(sp) = spinner {
        sp.finish_and_clear();
    }

    let (content, metadata) = decrypt_result?;
    let content = Zeroizing::new(content);

    if options.verbose {
        ui::verbose_stderr(format!(
            "Decrypted successfully — {} variable(s)",
            crate::utils::count_dotenv_vars(&content),
        ));
        ui::verbose_stderr(format!("Backup schema : v{}", metadata.schema_version));
    }

    // ── Metadata ──────────────────────────────────────────────────────────────
    // Shown on inspect, dry-run, and normal paths so the user can confirm this
    // is the correct backup before any file is written.
    // `-q` hides it on a plain restore (DEC-G4); `--inspect` and `--dry-run`
    // print it because it is what they were asked for.
    if (!ui::is_quiet() || options.inspect || options.dry_run)
        && !(options.to_stdout && !options.inspect && !options.dry_run)
    {
        print_metadata(&metadata, &content);
    }

    // ── Inspect ───────────────────────────────────────────────────────────────
    // List variable names (never values) and exit. No file is written, no
    // overwrite check needed, and the content is zeroized immediately after.
    if options.inspect {
        print_inspect(&content);
        return Ok(PrepareResult::Inspect);
    }

    // ── Dry-run ───────────────────────────────────────────────────────────────
    if options.dry_run {
        print_validation_result(crate::utils::looks_like_dotenv(&content));
        println!(
            "\n{}",
            "✓ Dry-run complete — no files were written".green().bold()
        );
        return Ok(PrepareResult::DryRun);
    }

    // ── Success message ───────────────────────────────────────────────────────
    if options.to_stdout {
        if !ui::is_quiet() {
            eprintln!("✓ Decryption successful");
        }
        if !crate::utils::looks_like_dotenv(&content) {
            ui::warning("Decrypted content does not look like a valid .env file.");
        }
        return Ok(PrepareResult::Ready(RestoreOutcome {
            write_path: PathBuf::from("-"),
            used_fallback: false,
            content,
            metadata,
            output: PathBuf::from("-"),
        }));
    }
    ui::success("Decryption successful");
    ui::say(format!("  {} Decryption key cleared from memory", "✓".green()).dimmed());

    // ── Choose write path ─────────────────────────────────────────────────────
    let output = match &options.output {
        Some(path) => path.clone(),
        None => {
            let output = recorded_output(&metadata.original_file);
            // Said when it is not `.env`, the destination before 0.11.0.
            if output != Path::new(crate::core::env_name::DEFAULT_FILE) {
                ui::info(format!(
                    "Restoring to {}, the file this backup was made from (--output to choose another)",
                    output.display()
                ));
            }
            output
        }
    };
    let (write_path, used_fallback) = choose_write_path(&output, &content, options.verbose);

    Ok(PrepareResult::Ready(RestoreOutcome {
        write_path,
        used_fallback,
        content,
        metadata,
        output,
    }))
}

/// Where a restore with no `--output` writes: the file the backup was made
/// from, by name, in the current folder (RM-18, I-029). It was always `.env`,
/// so a backup of `.env.staging` landed over the development file.
///
/// ⚠️ The name comes from the backup. It is authenticated (inside the
/// ciphertext), but it is still only taken when it is `.env` or a valid
/// `.env.<name>` — the rule `--env-name` uses — and never with a directory.
/// Anything else is `.env`, as before.
pub(crate) fn recorded_output(original_file: &str) -> PathBuf {
    let name = Path::new(original_file)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let file = match name.strip_prefix(".env.") {
        Some(env) => crate::core::env_name::file_name(Some(env)).ok(),
        None => (name == ".env").then(|| name.to_string()),
    };
    PathBuf::from(file.unwrap_or_else(|| crate::core::env_name::DEFAULT_FILE.to_string()))
}

/// What is at the path a restore would write, compared with what it would
/// write (DEC-B12, S-B4).
#[derive(Debug)]
pub enum Existing {
    /// Nothing: the write creates the file.
    Absent,
    /// The same bytes: there is nothing to do.
    Same,
    /// Something else, which the write would replace. The bytes are kept so a
    /// copy can be made from exactly what was there (DEC-B11).
    Differs(Zeroizing<Vec<u8>>),
}

/// Compare the file at `outcome.write_path` with the restored content.
///
/// # Errors
///
/// The file exists and cannot be read.
pub fn existing_output(outcome: &RestoreOutcome) -> Result<Existing> {
    match std::fs::read(&outcome.write_path) {
        Ok(bytes) if bytes == outcome.content.as_bytes() => Ok(Existing::Same),
        Ok(bytes) => Ok(Existing::Differs(Zeroizing::new(bytes))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Existing::Absent),
        Err(e) => Err(e).with_context(|| format!("reading {}", outcome.write_path.display())),
    }
}

/// Keep `previous` — what the output held — beside it as `<output>.bak`
/// (replacing the previous copy), with the file's mode, before it is
/// replaced. The helper `validate --fix` keeps its copies with (DEC-B11).
///
/// # Errors
///
/// The copy could not be written; the output is then left as it was.
pub fn keep_previous(
    outcome: &RestoreOutcome,
    previous: &[u8],
) -> Result<crate::core::safe_write::Backup> {
    crate::core::safe_write::backup_unignored(&outcome.write_path, previous)
}

/// What [`commit_restore`] wrote, for the steps after it.
#[derive(Debug)]
pub struct Restored {
    /// The file written: the output, or `<output>.restored`.
    pub path: PathBuf,
    /// `path` is the `.restored` fallback.
    pub used_fallback: bool,
    /// The file the restore is for (see [`RestoreOutcome::output`]).
    pub output: PathBuf,
}

/// Write the decrypted content to `outcome.write_path` and print confirmation.
///
/// Called by `mod.rs` **after** any overwrite question was answered.
/// The content is zeroized when `outcome` drops, here.
///
/// # Errors
///
/// IO failure writing the file.
pub fn commit_restore(outcome: RestoreOutcome, options: &RestoreOptions) -> Result<Restored> {
    let var_count = crate::utils::count_dotenv_vars(&outcome.content);

    // ⚠️ Atomic (I-151, DEC-B7). `write_secure` truncated the file in place, so
    // a crash or a full disk mid-write left a half-written `.env`. A symlink at
    // the output is now written through with a notice (DEC-B7, same as sync);
    // `write_secure` refused it. An existing output keeps its mode, with a
    // warning if others can read it (DEC-G6).
    let written =
        crate::core::safe_write::write_private(&outcome.write_path, outcome.content.as_bytes())
            .with_context(|| {
                format!(
                    "Failed to write restored file to {}",
                    outcome.write_path.display()
                )
            })?;
    crate::core::safe_write::report(&written);

    if options.verbose {
        ui::verbose_stderr("Plaintext content zeroized from memory");
    }

    if outcome.used_fallback {
        // ⚠️ Not "✓ Restored N variable(s)": it printed beside exit 5, and for
        // a file that is not a `.env` the count was usually 0 (I-154). A
        // warning, so `-q` keeps it (DEC-G2).
        ui::warning(format!(
            "Wrote the backup's content to {}, not to {}",
            shown(&outcome.write_path),
            shown(&outcome.output),
        ));
        // RST-3: private, whatever mode an earlier file had, and named in full.
        if let Err(e) = crate::core::permissions::make_private(&outcome.write_path) {
            ui::warning(format!(
                "Could not make {} private: {e:#}",
                shown(&outcome.write_path)
            ));
        }
        let full =
            std::path::absolute(&outcome.write_path).unwrap_or_else(|_| outcome.write_path.clone());
        ui::warning_detail(format!("  Full path: {}", full.display()));
        ui::warning_detail("  This file holds plaintext secrets. Keep it out of git.");
    } else {
        // `-q`: nothing on success (DEC-G4, I-153).
        ui::say(format!(
            "\n{} Restored {} variable(s) to {}",
            "✓".green(),
            var_count,
            shown(&outcome.write_path),
        ));
    }

    Ok(Restored {
        path: outcome.write_path,
        used_fallback: outcome.used_fallback,
        output: outcome.output,
    })
}

/// The next steps and the docs line, then the exit code: exit 5
/// ([`RestoreError::ValidationFallback`]) when the `.restored` fallback was
/// written.
///
/// # Errors
///
/// [`RestoreError::ValidationFallback`], silent: everything was printed.
pub fn finish(restored: &Restored) -> Result<()> {
    // A fallback write is not a plain success (exit 5), so its steps print
    // under `-q` too.
    if !ui::is_quiet() || restored.used_fallback {
        print_next_steps(&restored.path, &restored.output, restored.used_fallback);
    }
    ui::print_docs_hint(&crate::docs::RESTORE);

    if restored.used_fallback {
        return Err(RestoreError::ValidationFallback {
            fallback_path: restored.path.display().to_string(),
        }
        .into());
    }
    Ok(())
}

// ─── Private helpers ──────────────────────────────────────────────────────────

/// Print variable names from the decrypted content (never values).
///
/// Used by the `--inspect` path. Comments and blank lines are skipped.
/// Keys are printed in the order they appear in the file.
fn print_inspect(content: &str) {
    let keys = extract_key_names(content);

    ui::print_section_header(
        "",
        "Variables in this backup (names only — values never shown)",
    );

    if keys.is_empty() {
        println!("  (no variables found)");
    } else {
        for key in &keys {
            println!("  {}", key);
        }
    }

    println!("\n{} {} variable(s) found", "✓".green(), keys.len());
    println!("{}", "  To restore: evnx restore <backup-file>".dimmed());
}

/// Extract variable key names from `.env` content, preserving file order.
///
/// ⛔ **This used to be its own line-splitter, and it printed secret values.**
///
/// It took "everything before the first `=`" as a key name and, in its own
/// words, "if there is no `=`, treat the whole line as a key". A multiline value
/// has no `=` on its continuation lines — so every line of a PEM private key was
/// printed as a key name, under a heading that says *"names only — values never
/// shown"*:
///
/// ```text
/// Variables in this backup (names only — values never shown)
///   TLS_KEY
///   MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC…
///   …
/// ```
///
/// The comment above it said it was "kept deliberately simple to avoid false
/// negatives on edge cases". The edge case it could not see was the one that
/// leaks.
///
/// It now uses `core::parser`, which is the thing that knows what a multiline
/// value is. ⚠️ Expansion is off: a backup is read back literally, and expanding
/// `$OTHER` here could substitute one of the user's own secrets into a *name*.
fn extract_key_names(content: &str) -> Vec<String> {
    use crate::core::parser::{Parser, ParserConfig, nameable};

    let parser = Parser::new(ParserConfig {
        allow_expansion: false,
        ..Default::default()
    });

    // ⚠️ A backup that does not parse still has to list something, and the
    // fallback must not reintroduce the defect. So it takes the entries the
    // parser could read, plus the key of each line it refused when that key
    // looks like one (`app.port=…`, an unterminated quote). Never a line
    // inside a multiline value: a base64 line ending in `=` is a key body.
    let doc = parser.parse_document(content);
    let first_bad = doc.problems.iter().map(|p| p.span.line).min();
    let refused = doc.problems.iter().filter_map(|p| {
        let first = p.raw.expose().lines().next()?.trim();
        let first = first.strip_prefix("export ").unwrap_or(first);
        let (key, _) = first.split_once('=')?;
        let key = key.trim();
        // A key is a key. A base64 line is not.
        let plausible = !key.is_empty()
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
        (plausible && nameable(key)).then(|| (p.span.line, key.to_string()))
    });
    let mut found: Vec<(usize, String)> = doc
        .entries
        .iter()
        // After a line that could not be read, a "name" may be part of a value.
        .filter(|e| first_bad.is_none_or(|n| e.span.line < n) || nameable(&e.key))
        .map(|e| (e.span.line, e.key.clone()))
        .chain(refused)
        .collect();
    found.sort_by_key(|(line, _)| *line);
    let mut seen = std::collections::HashSet::new();
    found
        .into_iter()
        .filter_map(|(_, k)| seen.insert(k.clone()).then_some(k))
        .collect()
}

/// Determine where to write the restored file.
///
/// Returns `(write_path, used_fallback)`.
fn choose_write_path(output: &Path, content: &str, verbose: bool) -> (PathBuf, bool) {
    if crate::utils::looks_like_dotenv(content) {
        if verbose {
            ui::verbose_stderr(format!(
                "Content validated — writing to {}",
                output.display()
            ));
        }
        return (output.to_path_buf(), false);
    }

    let fallback = PathBuf::from(format!("{}.restored", output.display()));

    ui::warning("Decrypted content does not look like a valid .env file.");
    ui::warning_detail(format!(
        "  Writing to {} instead of {} to protect your current file.",
        shown(&fallback),
        shown(output),
    ));
    ui::warning_detail("  Inspect the file manually, then rename it if the content looks correct:");
    ui::warning_detail(format!("    mv {} {}", shown(&fallback), shown(output)));

    if verbose {
        ui::verbose_stderr(format!("Fallback path: {}", fallback.display()));
    }

    (fallback, true)
}

/// Print backup metadata in an aligned key-value block.
fn print_metadata(metadata: &crate::commands::backup::BackupMetadata, content: &str) {
    let schema = format!("v{}", metadata.schema_version);
    let tool_ver = format!("evnx v{}", metadata.tool_version);
    let var_count = crate::utils::count_dotenv_vars(content).to_string();

    ui::print_section_header("", "Backup information");
    ui::print_key_value(&[
        ("Schema version", &schema),
        ("Original file", &metadata.original_file),
        ("Created at", &metadata.created_at),
        ("Tool version", &tool_ver),
        ("Variables", &var_count),
    ]);
}

/// Print a validation result line after the metadata block (dry-run path).
fn print_validation_result(valid: bool) {
    if valid {
        println!(
            "\n{} Decrypted content appears to be a valid .env file",
            "✓".green()
        );
    } else {
        ui::warning("Decrypted content does not look like a valid .env file");
    }
}

/// A path as every restore message names it: `./.env` (RM-32).
fn shown(path: &Path) -> String {
    crate::utils::path::label(&path.display().to_string())
}

/// Print context-aware next steps after a successful write.
fn print_next_steps(write_path: &Path, output: &Path, used_fallback: bool) {
    println!("\n{}", "Next steps:".bold());
    if used_fallback {
        println!("  1. Inspect the restored file:  cat {}", shown(write_path));
        println!(
            "  2. If the content is correct:  mv {} {}",
            shown(write_path),
            shown(output),
        );
        println!(
            "  3. Validate the result:        evnx validate --env {}",
            shown(output)
        );
    } else {
        println!("  1. Run: evnx validate --env {}", shown(write_path));
        println!("  2. Verify your application starts correctly");
        println!("  3. Delete the backup file once you have confirmed the restore");
    }
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {

    /// RM-18: the recorded name is used only when it is an env file name, and
    /// never with its directory; anything else restores to `.env`.
    #[test]
    fn rm18_recorded_output_takes_only_env_file_names() {
        use super::recorded_output;
        use std::path::PathBuf;
        assert_eq!(
            recorded_output(".env.staging"),
            PathBuf::from(".env.staging")
        );
        assert_eq!(recorded_output(".env"), PathBuf::from(".env"));
        assert_eq!(
            recorded_output("deploy/.env.prod"),
            PathBuf::from(".env.prod")
        );
        assert_eq!(recorded_output("../../.bashrc"), PathBuf::from(".env"));
        assert_eq!(recorded_output("prod.env"), PathBuf::from(".env"));
        assert_eq!(recorded_output(""), PathBuf::from(".env"));
    }

    /// ⛔ **`--inspect` printed private-key bodies under a heading that says
    /// "values never shown".**
    ///
    /// `extract_key_names` took "everything before the first `=`" and, failing
    /// that, "the whole line" — and a multiline value has no `=` on its
    /// continuation lines. Measured against the shipped 0.9.0 binary:
    ///
    /// ```text
    /// Variables in this backup (names only — values never shown):
    ///   APP
    ///   TLS_KEY
    ///   MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggS…SUPERSECRET1
    ///   aGVsbG8gdGhpcyBpcyB0aGUgc2Vjb25kIGxpbmU…
    ///   -----END PRIVATE KEY-----"
    ///   PORT
    /// ✓ 6 variable(s) found
    /// ```
    #[test]
    fn inspect_lists_names_and_never_a_value() {
        let content = concat!(
            "APP=demo\n",
            "TLS_KEY=\"-----BEGIN PRIVATE KEY-----\n",
            "MIIEvQIBADANBgkqSUPERSECRETBODY1\n",
            "c2Vjb25kIGxpbmUgb2YgdGhlIGtleQ==\n",
            "-----END PRIVATE KEY-----\"\n",
            "PORT=8080\n",
        );

        let keys = extract_key_names(content);

        assert_eq!(keys, vec!["APP", "TLS_KEY", "PORT"]);
        for k in &keys {
            assert!(
                !k.contains("SUPERSECRET") && !k.contains("PRIVATE KEY"),
                "a key body reached the name list: {k}"
            );
        }
    }

    /// The fallback for a backup that does not parse must not reintroduce the
    /// defect: it takes only lines that genuinely look like an assignment, and
    /// never "the whole line".
    #[test]
    fn the_unparseable_fallback_still_refuses_key_bodies() {
        // An unterminated quote makes the real parser fail.
        let content = concat!(
            "GOOD=1\n",
            "BROKEN=\"never closed\n",
            "MIIEvQIBADANBgkqSUPERSECRETBODY1\n",
            "-----END PRIVATE KEY-----\n",
        );
        let keys = extract_key_names(content);
        assert!(
            keys.iter()
                .all(|k| !k.contains("SUPERSECRET") && !k.contains("PRIVATE")),
            "the fallback printed a key body: {keys:?}"
        );
        assert!(keys.contains(&"GOOD".to_string()));
    }
    use super::*;

    fn pw(s: &str) -> Zeroizing<String> {
        Zeroizing::new(s.to_owned())
    }

    // ── extract_key_names ─────────────────────────────────────────────────────

    #[test]
    fn extract_keys_skips_comments_and_blank_lines() {
        let content = "# comment\n\nKEY=value\nOTHER=123\n";
        let keys = extract_key_names(content);
        assert_eq!(keys, vec!["KEY", "OTHER"]);
    }

    #[test]
    fn extract_keys_preserves_file_order() {
        let content = "ZEBRA=1\nAPPLE=2\nMIDDLE=3\n";
        assert_eq!(extract_key_names(content), vec!["ZEBRA", "APPLE", "MIDDLE"]);
    }

    #[test]
    fn extract_keys_empty_content_returns_empty_vec() {
        assert!(extract_key_names("").is_empty());
        assert!(extract_key_names("# only comments\n\n").is_empty());
    }

    #[test]
    fn extract_keys_handles_values_with_equals_signs() {
        // e.g. DATABASE_URL=postgres://user:pass@host/db?ssl=true
        let content = "DATABASE_URL=postgres://user:pass@host/db?ssl=true\n";
        assert_eq!(extract_key_names(content), vec!["DATABASE_URL"]);
    }

    /// A backup that does not parse: 0.11.0 read it line by line, so a base64
    /// line ending in `=` inside a quoted value was listed as a name, which
    /// printed part of a key body under "values never shown".
    #[test]
    fn b1_the_fallback_never_lists_a_line_inside_a_value() {
        let content = "GOOD=1\nTLS=\"a\nc2VjcmV0Ym9keQ==\nb\"\nbad line\n";
        assert_eq!(extract_key_names(content), vec!["GOOD", "TLS"]);
    }

    /// The fallback keeps its leniency: a key the parser refuses is still a
    /// name, and so is the key of an unterminated quote.
    #[test]
    fn b1_the_fallback_still_lists_keys_the_parser_refuses() {
        let content = "app.port=1\nGOOD=2\nBROKEN=\"never closed\nMIIEvQ==\n";
        assert_eq!(
            extract_key_names(content),
            vec!["app.port", "GOOD", "BROKEN"]
        );
    }

    #[test]
    fn extract_keys_handles_export_prefix() {
        // `export KEY=value` — key is `export KEY`, which is not ideal but
        // safe: values are still never exposed.
        let content = "export KEY=value\n";
        let keys = extract_key_names(content);
        // Just verify no value content is returned.
        assert!(!keys.iter().any(|k| k.contains("value")));
    }

    // ── choose_write_path ─────────────────────────────────────────────────────

    #[test]
    fn valid_content_uses_requested_output_path() {
        let output = PathBuf::from(".env");
        let (path, used_fallback) = choose_write_path(&output, "KEY=value\nOTHER=123\n", false);
        assert_eq!(path, output);
        assert!(!used_fallback);
    }

    #[test]
    fn invalid_content_redirects_to_restored_fallback() {
        let output = PathBuf::from(".env");
        let prose = "This is plain prose.\nNo variables here.\nNot a dotenv file at all.\n";
        let (path, used_fallback) = choose_write_path(&output, prose, false);
        assert_eq!(path, PathBuf::from(".env.restored"));
        assert!(used_fallback);
    }

    #[test]
    fn empty_content_uses_requested_output_path() {
        let output = PathBuf::from(".env");
        let (path, used_fallback) = choose_write_path(&output, "", false);
        assert_eq!(path, output);
        assert!(!used_fallback);
    }

    // ── Integration tests (feature = "backup") ────────────────────────────────

    #[test]
    #[cfg(feature = "backup")]
    fn inspect_mode_lists_keys_and_writes_nothing() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let env_content = "# header\nDB_URL=secret\nAPI_KEY=topsecret\nPORT=8080\n";
        let backup_path = dir.path().join("test.backup");

        let encoded = crate::commands::backup::encrypt_content(env_content, "inspectpass", ".env")
            .expect("encrypt_content should succeed");
        std::fs::write(&backup_path, &encoded).unwrap();

        let encoded_str = std::fs::read_to_string(&backup_path).unwrap();
        let output_path = dir.path().join(".env");

        let options = RestoreOptions {
            output: Some(output_path.clone()),
            inspect: true,
            dry_run: false,
            verbose: false,
            to_stdout: false,
        };

        let result = prepare_restore(&encoded_str, pw("inspectpass"), &options);

        assert!(result.is_ok(), "prepare_restore failed: {:?}", result.err());
        assert!(
            !output_path.exists(),
            "inspect must not create the output file"
        );
        assert!(
            matches!(result.unwrap(), PrepareResult::Inspect),
            "expected PrepareResult::Inspect"
        );
    }

    #[test]
    #[cfg(feature = "backup")]
    fn dry_run_decrypts_correctly_and_writes_nothing() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let env_content = "TEST_KEY=test_value\nANOTHER_VAR=123\n";
        let backup_path = dir.path().join("test.backup");

        let encoded = crate::commands::backup::encrypt_content(env_content, "testpass123", ".env")
            .expect("encrypt_content should succeed");
        std::fs::write(&backup_path, &encoded).unwrap();

        let encoded_str = std::fs::read_to_string(&backup_path).unwrap();
        let output_path = dir.path().join(".env");
        let options = RestoreOptions {
            output: Some(output_path.clone()),
            inspect: false,
            dry_run: true,
            verbose: false,
            to_stdout: false,
        };

        let result = prepare_restore(&encoded_str, pw("testpass123"), &options);

        assert!(result.is_ok(), "prepare_restore failed: {:?}", result.err());
        assert!(
            !output_path.exists(),
            "dry-run must not create the output file"
        );
        assert!(
            matches!(result.unwrap(), PrepareResult::DryRun),
            "expected PrepareResult::DryRun"
        );
    }

    #[test]
    #[cfg(feature = "backup")]
    fn wrong_password_returns_wrong_password_error_with_exit_code_2() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let backup_path = dir.path().join("test.backup");

        let encoded =
            crate::commands::backup::encrypt_content("KEY=val\n", "correct_password", ".env")
                .expect("encrypt_content should succeed");
        std::fs::write(&backup_path, &encoded).unwrap();

        let encoded_str = std::fs::read_to_string(&backup_path).unwrap();
        let options = RestoreOptions {
            output: Some(dir.path().join(".env")),
            inspect: false,
            dry_run: false,
            verbose: false,
            to_stdout: false,
        };

        let result = prepare_restore(&encoded_str, pw("wrong_password"), &options);

        assert!(result.is_err());
        let err = result.unwrap_err();
        let typed = err.downcast_ref::<RestoreError>();
        assert!(
            matches!(typed, Some(RestoreError::WrongPassword)),
            "expected RestoreError::WrongPassword, got: {err}"
        );
        assert_eq!(typed.unwrap().exit_code(), 2);
    }

    #[test]
    #[cfg(feature = "backup")]
    fn prepare_and_commit_round_trip_writes_correct_content() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let env_content = "ROUND_TRIP=yes\nFOO=bar\n";
        let backup_path = dir.path().join("test.backup");
        let output_path = dir.path().join(".env");

        let encoded =
            crate::commands::backup::encrypt_content(env_content, "roundtrippass", ".env")
                .expect("encrypt_content should succeed");
        std::fs::write(&backup_path, &encoded).unwrap();

        let encoded_str = std::fs::read_to_string(&backup_path).unwrap();
        let options = RestoreOptions {
            output: Some(output_path.clone()),
            inspect: false,
            dry_run: false,
            verbose: false,
            to_stdout: false,
        };

        let result = prepare_restore(&encoded_str, pw("roundtrippass"), &options)
            .expect("prepare_restore should succeed");

        let outcome = match result {
            PrepareResult::Ready(o) => o,
            other => panic!("expected Ready, got {:?}", other),
        };

        let restored = commit_restore(outcome, &options).expect("commit_restore should succeed");
        finish(&restored).expect("a plain restore finishes with Ok");

        let written = std::fs::read_to_string(&output_path).unwrap();
        assert_eq!(written, env_content, "written content must match original");
    }

    #[test]
    #[cfg(feature = "backup")]
    fn finish_returns_validation_fallback_error_for_non_dotenv_content() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let prose_content = "This is plain prose.\nNo variables here.\nNot a dotenv file.\nStill not.\nNope.\nNope.\n";
        let backup_path = dir.path().join("test.backup");
        let output_path = dir.path().join(".env");

        let encoded = crate::commands::backup::encrypt_content(prose_content, "pass", ".env")
            .expect("encrypt_content should succeed");
        std::fs::write(&backup_path, &encoded).unwrap();

        let encoded_str = std::fs::read_to_string(&backup_path).unwrap();
        let options = RestoreOptions {
            output: Some(output_path.clone()),
            inspect: false,
            dry_run: false,
            verbose: false,
            to_stdout: false,
        };

        let result = prepare_restore(&encoded_str, pw("pass"), &options)
            .expect("prepare_restore should succeed despite bad content");

        let outcome = match result {
            PrepareResult::Ready(o) => o,
            other => panic!("expected Ready, got {:?}", other),
        };

        let restored = commit_restore(outcome, &options).expect("the fallback is written");
        assert!(restored.used_fallback);
        let finish_result = finish(&restored);
        assert!(finish_result.is_err());

        let err = finish_result.unwrap_err();
        let typed = err.downcast_ref::<RestoreError>();
        assert!(
            matches!(typed, Some(RestoreError::ValidationFallback { .. })),
            "expected RestoreError::ValidationFallback, got: {err}"
        );
        assert_eq!(typed.unwrap().exit_code(), 5);
        assert!(typed.unwrap().is_silent());

        assert!(dir.path().join(".env.restored").exists());
        assert!(!output_path.exists());
    }
}
