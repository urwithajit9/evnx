//! Auto-fix logic and file operations for validation
//!
//! This module handles:
//! - Suggesting fixes for common issues
//! - Applying fixes to in-memory env vars
//! - Writing fixed content back to .env files

// use std::collections::HashMap;
use crate::core::secret::{Secret, Vars};
use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result};

use super::policy::{FixAction, is_placeholder};
use super::types::FixApplied;

// ─────────────────────────────────────────────────────────────
// Secure Secret Generation
// ─────────────────────────────────────────────────────────────

/// Generate a secret: 32 bytes from the operating system's CSPRNG, as 64 hex
/// characters.
///
/// ⚠️ **Until 2026-09-24 this was the clock.** The body read:
///
/// ```text
/// let seed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
/// format!("{:064x}", seed ^ 0x5DEECE66D)
/// ```
///
/// with a comment saying "Simple time-based entropy for demo; replace with
/// crypto RNG in production". It was not replaced. A `u128` of nanoseconds
/// occupies about 61 bits, so 48 of the 64 hex characters were always `0`, and
/// three runs seconds apart differed only in their last few:
///
/// ```text
/// 000000000000000000000000000000000000000000000000 18d81d26b81a8f18
/// 000000000000000000000000000000000000000000000000 18d81d26b6d438e2
/// 000000000000000000000000000000000000000000000000 18d81d26b760501b
/// ```
///
/// That is roughly 25 bits of *time*, not randomness. Anyone who knew the day a
/// project ran `evnx validate --fix` could search the whole space in seconds —
/// and evnx printed "Generated secure secret" over it.
///
/// `getrandom` reads the OS CSPRNG directly: `getrandom` on Linux, `BCryptGen…`
/// on Windows, `getentropy` on macOS.
///
/// # Panics
///
/// If the OS cannot supply randomness. That is not a condition to paper over
/// with a fallback: a silent downgrade to a weaker source is exactly the bug
/// this replaced, and a secret nobody can generate is better than one everybody
/// can guess.
pub fn generate_secure_secret() -> String {
    crate::core::generate::Generate::default()
        .value()
        .expose()
        .to_string()
}

// ─────────────────────────────────────────────────────────────
// Apply Fix to In-Memory HashMap
// ─────────────────────────────────────────────────────────────

/// Is repeating the value evnx is about to replace harmless?
///
/// Two conditions, and the key matters as much as the value: `DEBUG=True` → `true`
/// is exactly the kind of change a report should show, and `SECRET_KEY=changeme`
/// names a placeholder rather than a credential. What must not be echoed is a
/// credential-shaped variable that held something real.
fn old_value_is_safe_to_show(key: &str, value: &str) -> bool {
    !crate::core::classify::is_secret_name(key, crate::core::classify::Strictness::Strict)
        || is_placeholder(key, value)
}

/// The previous value as a report may show it: only when printing it is
/// harmless, and then through the shared mask unless it is a placeholder.
fn shown_old_value(key: &str, value: &str) -> Option<String> {
    old_value_is_safe_to_show(key, value).then(|| {
        if is_placeholder(key, value) {
            value.to_string()
        } else {
            crate::core::mask::mask(key, value)
        }
    })
}

/// The written value as a report may show it: nothing for a generated one,
/// `(empty)`, a placeholder as it is, anything else masked. What `print_fix`
/// always printed, worked out where the value is still at hand.
fn shown_new(key: &str, value: &Secret, generated: bool) -> String {
    if generated {
        return String::new();
    }
    let written = value.expose();
    if written.is_empty() {
        "(empty)".to_string()
    } else if is_placeholder(key, written) {
        written.to_string()
    } else {
        crate::core::mask::mask(key, written)
    }
}

pub fn apply_fix(
    key: &str,
    value: &str,
    action: &FixAction,
    env_vars: &mut Vars,
) -> Option<FixApplied> {
    match action {
        FixAction::GenerateSecret(how) => {
            let new_val = how.value();
            env_vars.insert(key.to_string(), new_val.clone());
            let show = old_value_is_safe_to_show(key, value);
            Some(FixApplied {
                variable: key.to_string(),
                action: "Generated secure secret".to_string(),
                old_value: shown_old_value(key, value),
                old_value_withheld: !show,
                new_length: new_val.char_count(),
                new_shown: shown_new(key, &new_val, true),
                placeholder: is_placeholder(key, new_val.expose()),
                generated: true,
            })
        }
        FixAction::ReplacePlaceholder(new_val) => {
            let new_val = Secret::from(new_val.as_str());
            env_vars.insert(key.to_string(), new_val.clone());
            let show = old_value_is_safe_to_show(key, value);
            Some(FixApplied {
                variable: key.to_string(),
                action: "Replaced placeholder".to_string(),
                old_value: shown_old_value(key, value),
                old_value_withheld: !show,
                new_length: new_val.char_count(),
                new_shown: shown_new(key, &new_val, false),
                placeholder: is_placeholder(key, new_val.expose()),
                generated: false,
            })
        }
        FixAction::FixBoolean(new_val) => {
            let new_val = Secret::from(new_val.as_str());
            env_vars.insert(key.to_string(), new_val.clone());
            let show = old_value_is_safe_to_show(key, value);
            Some(FixApplied {
                variable: key.to_string(),
                action: "Fixed boolean format".to_string(),
                old_value: shown_old_value(key, value),
                old_value_withheld: !show,
                new_length: new_val.char_count(),
                new_shown: shown_new(key, &new_val, false),
                placeholder: is_placeholder(key, new_val.expose()),
                generated: false,
            })
        }
        FixAction::AddSecret(how) => {
            let new_val = how.value();
            env_vars.insert(key.to_string(), new_val.clone());
            Some(FixApplied {
                variable: key.to_string(),
                action: "Added a generated secret".to_string(),
                // There was no previous value.
                old_value: None,
                old_value_withheld: false,
                new_length: new_val.char_count(),
                new_shown: shown_new(key, &new_val, true),
                placeholder: is_placeholder(key, new_val.expose()),
                generated: true,
            })
        }
        FixAction::AddMissing(new_val) => {
            let new_val = Secret::from(new_val.as_str());
            env_vars.insert(key.to_string(), new_val.clone());
            Some(FixApplied {
                variable: key.to_string(),
                action: "Added missing variable".to_string(),
                // There was no previous value, which is a different thing from
                // declining to show one.
                old_value: None,
                old_value_withheld: false,
                new_length: new_val.char_count(),
                new_shown: shown_new(key, &new_val, false),
                placeholder: is_placeholder(key, new_val.expose()),
                generated: false,
            })
        }
        FixAction::Skip => None,
    }
}

// ─────────────────────────────────────────────────────────────
// File I/O: Write Fixed Content
// ─────────────────────────────────────────────────────────────

/// Rewrite **only** the lines whose key was actually fixed, and leave every
/// other byte of the file alone.
///
/// Returns the path of the backup it wrote first.
///
/// ⛔ **This function used to rewrite every line in the file**, by looking each
/// key up in `env_vars` — which is the *whole parsed map*, not the fixes. So a
/// single repaired variable round-tripped the entire file through the parser
/// and back out, and everything the parser normalises away was normalised away
/// for good:
///
/// ```text
/// QUOTED="has spaces and #hash"   →   QUOTED=has spaces and #hash
/// NOTE=value # trailing comment   →   NOTE=value
/// export PATH_LIKE=x              →   PATH_LIKE=x
/// ```
///
/// The first line is the serious one. It is not a cosmetic change: the value
/// cannot be read back. `sh` fails on it outright —
///
/// ```text
/// $ . ./.env
/// ./.env: line 1: spaces: command not found
/// $ echo "[$QUOTED]"
/// []
/// ```
///
/// — and a dotenv parser truncates it at ` #`. evnx reported `✓ All checks
/// passed` over that.
///
/// Two rules, and both are structural rather than careful:
///
/// 1. **A line whose key is not in `changed` is copied verbatim.** Not
///    re-serialised, not re-quoted, not trimmed. The only lines this function
///    may alter are the ones it was asked to alter.
/// 2. **A value this function writes is quoted when it would not survive being
///    read back.** The bug above was a write that could not be re-read; the
///    guard belongs at the write.
///
/// The backup is [`crate::core::safe_write::backup`] (one `.bak`, replaced on
/// each run, the original's mode) and the write is
/// [`crate::core::safe_write::write_private`]: atomic, the file keeps its mode,
/// and a symlinked `.env` is written through with the link left in place. It
/// was a truncate-in-place `fs::write`, the last `.env` writer that was not on
/// the shared path (C-04).
pub fn write_fixed_file(
    env_path: &str,
    env_vars: &Vars,
    original_content: &str,
    changed: &BTreeSet<String>,
) -> Result<(
    crate::core::safe_write::Backup,
    crate::core::safe_write::Written,
)> {
    let mut output = String::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();

    // ⚠️ Keys come from the document's entries, by the line each one opens on.
    // A line inside a multiline value opens nothing, so `A=x` there is copied
    // verbatim: read line by line, it was taken for `A` and rewritten, which
    // put a fix for `A` inside another key's value.
    let doc = crate::core::Parser::default().parse_document(original_content);
    let opens: HashMap<usize, &crate::core::parser::Entry> =
        doc.entries.iter().map(|e| (e.span.line, e)).collect();
    // A repeated key is rewritten only where it takes effect: its last line.
    let last: HashMap<&str, usize> = doc
        .entries
        .iter()
        .map(|e| (e.key.as_str(), e.span.line))
        .collect();
    // The last line of a rewritten multiline entry: its other lines are dropped.
    let mut replaced_to = 0;

    for (idx, line) in original_content.lines().enumerate() {
        let n = idx + 1;
        if n <= replaced_to {
            continue;
        }
        // Blanks, comments, malformed lines and the inside of a multiline value
        // open no entry, so all of them fall into the verbatim branch.
        let entry = opens.get(&n);
        match entry.map(|e| e.key.as_str()) {
            Some(key) if changed.contains(key) && last.get(key) == Some(&n) => {
                seen.insert(key);
                let value = match env_vars.get(key) {
                    Some(v) => v,
                    // Asked to change a key we hold no value for. Copy the line
                    // rather than invent one.
                    None => {
                        output.push_str(line);
                        output.push('\n');
                        continue;
                    }
                };
                // Preserve indentation and an `export ` prefix: they are part of
                // how the file is written, and rewriting a value is not a
                // licence to restyle the line.
                let indent_len = line.len() - line.trim_start().len();
                output.push_str(&line[..indent_len]);
                if line.trim_start().starts_with("export ") {
                    output.push_str("export ");
                }
                output.push_str(key);
                output.push('=');
                output.push_str(&render_value(key, value.expose())?);
                output.push('\n');
                replaced_to = entry.map_or(n, |e| e.span.end_line);
            }
            Some(key) => {
                seen.insert(key);
                output.push_str(line);
                output.push('\n');
            }
            None => {
                output.push_str(line);
                output.push('\n');
            }
        }
    }

    // Append variables that were added rather than repaired.
    //
    // ⚠️ The membership test is the line scan above, not
    // `original_content.contains("KEY=")`. That substring matched `KEY=` inside
    // `MY_KEY=`, inside `# KEY=…` in a comment, and inside any *value* that
    // happened to contain it — so a genuinely missing variable could be
    // silently dropped on the floor by a comment mentioning it.
    for key in changed {
        if seen.contains(key.as_str()) {
            continue;
        }
        if let Some(value) = env_vars.get(key) {
            let rendered = render_value(key, value.expose())?;
            let line = format!("{key}={rendered}");
            // A `# KEY=` placeholder (what `align` writes) is filled where it
            // stands, as `set`, `sync` and `add` do; otherwise appended.
            match crate::core::env_set::fill_placeholder_line(&output, key, &line) {
                Some(filled) => output = filled,
                None => {
                    output.push_str(&line);
                    output.push('\n');
                }
            }
        }
    }

    // The fixes were worked out from `original_content`: write them only if
    // no other run holds the file or has changed it since.
    let _lock = crate::core::lock::acquire(std::path::Path::new(env_path))?;
    if std::fs::read(env_path).is_ok_and(|now| now != original_content.as_bytes()) {
        anyhow::bail!("{env_path} changed while it was being fixed, so nothing was written.");
    }
    let backup = crate::core::safe_write::backup(env_path, original_content.as_bytes())?;
    let written = crate::core::safe_write::write_private(env_path, output.as_bytes())
        .with_context(|| format!("Failed to write fixes to {env_path}"))?;
    Ok((backup, written))
}

/// A value, quoted if it would not survive being read back unquoted.
///
/// ⓘ Every value evnx generates today — 64 hex characters, `true`, `false`,
/// `8080`, `https://example.com`, `user@example.com`, `your_value_here` — is
/// safe bare, so in practice this quotes nothing. It exists so that a fix
/// action added later cannot reintroduce the bug this file documents.
///
/// The rule is `core::envfile::quote`, the one every `.env` writer uses (U5);
/// it also writes a line break as `\n`, which this copy used to refuse.
fn render_value(_key: &str, value: &str) -> Result<String> {
    Ok(crate::core::envfile::quote(value).into_owned())
}

// ─────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::super::policy::{WeakSecretPolicy, suggest_fix};
    use super::super::types::IssueType;
    use super::*;
    use crate::core::secret::Vars;
    use std::fs;

    // ─────────────────────────────────────────────────────────
    // S1 — `--fix` must not destroy what it was pointed at
    //
    // Each of these fails against the code as it stood on 2026-10-07.
    // ─────────────────────────────────────────────────────────

    fn fix(original: &str, changed: &[&str], vars: &[(&str, &str)]) -> String {
        let dir = std::env::temp_dir().join(format!(
            "evnx-fixer-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(".env");
        fs::write(&path, original).unwrap();

        let map: Vars = vars
            .iter()
            .map(|(k, v)| (k.to_string(), (*v).into()))
            .collect();
        let set: BTreeSet<String> = changed.iter().map(|k| k.to_string()).collect();

        let (backup, _) =
            write_fixed_file(path.to_str().unwrap(), &map, original, &set).expect("write failed");
        assert_eq!(
            fs::read_to_string(&backup).unwrap(),
            original,
            "the backup is not the original"
        );
        let out = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_dir_all(&dir);
        out
    }

    /// ⛔ The one that mattered. A quoted value containing a space and a `#`
    /// was rewritten unquoted, which `sh` cannot parse and a dotenv parser
    /// truncates at ` #` — while evnx printed "All checks passed".
    /// A line inside a multiline value is value text. 0.11.0 took `A=x` in
    /// `P` for `A`, rewrote it there, and so corrupted `P` and left `A` missing.
    #[test]
    fn b1_a_line_inside_a_multiline_value_is_not_rewritten() {
        let out = fix("P=\"a\nA=x\nb\"\n", &["A"], &[("A", "")]);
        assert_eq!(out, "P=\"a\nA=x\nb\"\nA=\n");
    }

    /// A multiline entry that is fixed is replaced whole, not just its first line.
    #[test]
    fn b1_a_fixed_multiline_entry_is_replaced_whole() {
        let out = fix("P=\"a\nb\"\nQ=1\n", &["P"], &[("P", "new")]);
        assert_eq!(out, "P=new\nQ=1\n");
    }

    /// A missing name with a `# NAME=` placeholder (what `align` writes) is
    /// filled where it stands, as `set`, `sync` and `add` do; one without is
    /// appended.
    #[test]
    fn a_placeholder_line_is_filled_in_place() {
        let out = fix(
            "# A=\nC=3\n# API_TOKEN=\n",
            &["A", "API_TOKEN", "Z"],
            &[("A", "1"), ("API_TOKEN", "tok"), ("Z", "z")],
        );
        assert_eq!(out, "A=1\nC=3\nAPI_TOKEN=tok\nZ=z\n");
    }

    /// `--fix` keeps a leading BOM when line 1 is not the line it repairs:
    /// the parser skips it, the copy of line 1 is still byte for byte (P0.1).
    #[test]
    fn p0_1_a_leading_bom_survives_a_fix_elsewhere() {
        let out = fix("\u{feff}K=v\nA=CHANGE_ME\n", &["A"], &[("A", "fixed")]);
        assert_eq!(out, "\u{feff}K=v\nA=fixed\n");
    }

    #[test]
    fn an_untouched_line_is_copied_byte_for_byte() {
        let original = "# a comment\n\
                        QUOTED=\"has spaces and #hash\"\n\
                        export EXPORTED=plain\n\
                        NOTE=value # trailing comment\n\
                        \n\
                        DEBUG=True\n";
        let out = fix(
            original,
            &["DEBUG"],
            &[
                ("QUOTED", "has spaces and #hash"),
                ("EXPORTED", "plain"),
                ("NOTE", "value"),
                ("DEBUG", "true"),
            ],
        );
        assert_eq!(
            out,
            "# a comment\n\
             QUOTED=\"has spaces and #hash\"\n\
             export EXPORTED=plain\n\
             NOTE=value # trailing comment\n\
             \n\
             DEBUG=true\n",
            "a line that was not fixed was rewritten"
        );
    }

    /// `export ` and leading whitespace are how the file is written, and
    /// repairing a value is not a licence to restyle the line.
    #[test]
    fn rewriting_a_line_keeps_its_export_prefix_and_indent() {
        let out = fix("  export DEBUG=True\n", &["DEBUG"], &[("DEBUG", "true")]);
        assert_eq!(out, "  export DEBUG=true\n");
    }

    /// ⛔ The membership test was `original.contains("KEY=")`, so a comment
    /// mentioning the variable convinced the appender it was already present
    /// and a genuinely missing variable was dropped.
    #[test]
    fn a_missing_variable_is_appended_even_if_a_comment_names_it() {
        let out = fix(
            "# set NEW_TOKEN= before deploying\nA=1\n",
            &["NEW_TOKEN"],
            &[("A", "1"), ("NEW_TOKEN", "your_value_here")],
        );
        assert!(
            out.ends_with("NEW_TOKEN=your_value_here\n"),
            "the variable was not appended: {out:?}"
        );
        assert!(out.starts_with("# set NEW_TOKEN= before deploying\n"));
    }

    /// A substring of a longer key must not be mistaken for the key.
    #[test]
    fn a_longer_key_containing_the_fixed_one_is_untouched() {
        let out = fix(
            "MY_DEBUG=True\nDEBUG=True\n",
            &["DEBUG"],
            &[("MY_DEBUG", "True"), ("DEBUG", "true")],
        );
        assert_eq!(out, "MY_DEBUG=True\nDEBUG=true\n");
    }

    /// Whatever this function writes, it must be able to read back.
    #[test]
    fn a_written_value_survives_a_round_trip() {
        for value in [
            "has spaces",
            "has #hash",
            "has\"quote",
            "has\\backslash",
            "  leading and trailing  ",
            "",
            "plain",
            "a=b",
        ] {
            let rendered = render_value("K", value).unwrap();
            let line = format!("K={rendered}");
            let parsed = crate::core::Parser::new(crate::core::ParserConfig::default())
                .parse_content(&line)
                .expect("evnx could not parse what evnx wrote");
            assert_eq!(
                parsed.get("K").map(Secret::expose),
                Some(value),
                "round trip changed the value: wrote {line:?}"
            );
        }
    }

    /// A line break is written as `\n` in double quotes and reads back whole —
    /// never the first line only (U5: one writer for every `.env`).
    #[test]
    fn a_value_with_a_line_break_survives_a_round_trip() {
        let line = format!("K={}", render_value("K", "one\ntwo").unwrap());
        let parsed = crate::core::Parser::default().parse_content(&line).unwrap();
        assert_eq!(parsed["K"], "one\ntwo", "{line:?}");
    }

    /// ⛔ `--fix` replaced working credentials with random hex, printed the old
    /// one, and reported success.
    #[test]
    fn a_real_credential_is_never_regenerated() {
        for value in ["p@ss word#1", "hunter2", "sk_live_short"] {
            assert!(
                matches!(
                    suggest_fix(
                        "DATABASE_PASSWORD",
                        value,
                        &IssueType::WeakSecret,
                        WeakSecretPolicy::PlaceholdersOnly,
                        &Default::default()
                    ),
                    FixAction::Skip
                ),
                "--fix offered to overwrite a real value: {value:?}"
            );
        }
    }

    /// A placeholder is not a credential, so generating over one is the repair
    /// the flag is for.
    #[test]
    fn a_placeholder_secret_is_still_generated() {
        for value in ["changeme", "your_secret_here", "", "<replace me>"] {
            assert!(
                matches!(
                    suggest_fix(
                        "DATABASE_PASSWORD",
                        value,
                        &IssueType::WeakSecret,
                        WeakSecretPolicy::PlaceholdersOnly,
                        &Default::default()
                    ),
                    FixAction::GenerateSecret(_)
                ),
                "--fix declined a placeholder: {value:?}"
            );
        }
    }

    /// ⛔ The replaced credential must not be echoed — not to stdout, and not
    /// into `--format json`, which serialises this struct verbatim.
    #[test]
    fn a_replaced_credential_is_not_repeated_back() {
        let mut env = Vars::new();
        let fix = apply_fix(
            "DATABASE_PASSWORD",
            "p@ss word#1",
            &FixAction::GenerateSecret(Default::default()),
            &mut env,
        )
        .unwrap();
        assert_eq!(fix.old_value, None, "the old credential was carried along");
        assert!(fix.old_value_withheld, "the redaction was not recorded");

        let json = serde_json::to_string(&fix).unwrap();
        assert!(
            !json.contains("p@ss word#1"),
            "the old credential reached --format json: {json}"
        );
    }

    /// The complement: a value that is not a credential is shown, because
    /// `"True" → true` is the whole point of the report.
    #[test]
    fn a_harmless_old_value_is_still_shown() {
        let mut env = Vars::new();
        let boolean = apply_fix(
            "DEBUG",
            "True",
            &FixAction::FixBoolean("true".to_string()),
            &mut env,
        )
        .unwrap();
        assert_eq!(boolean.old_value.as_deref(), Some("True"));
        assert!(!boolean.old_value_withheld);

        // A placeholder names no credential, so it is shown even on a
        // secret-shaped key.
        let placeholder = apply_fix(
            "API_KEY",
            "changeme",
            &FixAction::GenerateSecret(Default::default()),
            &mut env,
        )
        .unwrap();
        assert_eq!(placeholder.old_value.as_deref(), Some("changeme"));
        assert!(!placeholder.old_value_withheld);
    }

    /// One backup per file (owner, 2026-11-11): a second run replaces `.env.bak`
    /// with the file as it was before that run, and leaves no `.bak.2`.
    #[test]
    fn a_second_run_replaces_the_backup_and_leaves_no_numbered_copy() {
        let dir = std::env::temp_dir().join(format!("evnx-fixer-bak-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(".env");
        let p = path.to_str().unwrap();

        let first = "A=one\n";
        fs::write(&path, first).unwrap();
        let mut map = Vars::new();
        map.insert("A".to_string(), "two".into());
        let (b1, _) =
            write_fixed_file(p, &map, first, &["A".to_string()].into_iter().collect()).unwrap();

        let second = fs::read_to_string(&path).unwrap();
        map.insert("A".to_string(), "three".into());
        let (b2, _) =
            write_fixed_file(p, &map, &second, &["A".to_string()].into_iter().collect()).unwrap();

        assert_eq!(b1.path, b2.path, "one backup per file");
        assert!(b2.replaced);
        assert!(!dir.join(".env.bak.2").exists());
        assert_eq!(fs::read_to_string(&b2).unwrap(), "A=two\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_suggest_fix_placeholder_secret() {
        let action = suggest_fix(
            "SECRET_KEY",
            "changeme",
            &IssueType::PlaceholderValue,
            WeakSecretPolicy::PlaceholdersOnly,
            &Default::default(),
        );
        assert!(matches!(action, FixAction::GenerateSecret(_)));
    }

    /// I-260: this test asserted `API_KEY=changeme` → a generated value, which
    /// is the bug. A key someone else issues is never invented, not even under
    /// `--rotate-weak-secrets` (DEC-VA5).
    #[test]
    fn t_i260_a_provider_key_is_never_generated() {
        for (ty, policy) in [
            (
                IssueType::PlaceholderValue,
                WeakSecretPolicy::PlaceholdersOnly,
            ),
            (IssueType::WeakSecret, WeakSecretPolicy::PlaceholdersOnly),
            (IssueType::WeakSecret, WeakSecretPolicy::Rotate),
        ] {
            let action = suggest_fix("API_KEY", "changeme", &ty, policy, &Default::default());
            assert!(matches!(action, FixAction::Skip), "{ty:?} {policy:?}");
        }
        assert!(matches!(
            suggest_fix(
                "STRIPE_KEY",
                "",
                &IssueType::MissingVariable,
                WeakSecretPolicy::PlaceholdersOnly,
                &Default::default()
            ),
            FixAction::AddMissing(_)
        ));
        assert!(matches!(
            suggest_fix(
                "SECRET_KEY",
                "",
                &IssueType::MissingVariable,
                WeakSecretPolicy::PlaceholdersOnly,
                &Default::default()
            ),
            FixAction::AddSecret(_)
        ));
    }

    #[test]
    fn test_suggest_fix_boolean() {
        let action = suggest_fix(
            "DEBUG",
            "True",
            &IssueType::BooleanTrap,
            WeakSecretPolicy::PlaceholdersOnly,
            &Default::default(),
        );
        assert!(matches!(action, FixAction::FixBoolean(s) if s == "true"));
    }

    #[test]
    fn test_apply_fix_generates_secret() {
        let mut env = Vars::new();
        let action = FixAction::GenerateSecret(Default::default());
        let result = apply_fix("SECRET_KEY", "weak", &action, &mut env);

        assert!(result.is_some());
        let fix = result.unwrap();
        assert_eq!(fix.variable, "SECRET_KEY");
        assert_eq!(fix.new_length, 64); // 32 bytes = 64 hex chars
        assert_eq!(env.get("SECRET_KEY").map(Secret::char_count), Some(64));
        assert!(fix.new_shown.is_empty(), "a generated value is never shown");
    }

    /// ⚠️ The test above passed for two years against a generator that returned
    /// the clock. `len() == 64` was true of
    /// `000000000000000000000000000000000000000000000000 18d81d26b81a8f18`
    /// as well, so the assertion checked the *shape* and never the property the
    /// function exists for.
    ///
    /// These check the property. A time-based generator fails all three.
    #[test]
    fn a_generated_secret_is_actually_random() {
        let secrets: Vec<String> = (0..16).map(|_| generate_secure_secret()).collect();

        // 1. Distinct. A clock read twice in the same nanosecond repeats.
        let unique: std::collections::HashSet<&String> = secrets.iter().collect();
        assert_eq!(unique.len(), secrets.len(), "generated secrets repeated");

        // 2. No shared prefix. This is what actually caught the old generator:
        //    consecutive timestamps agreed on their first ~58 characters.
        let first = &secrets[0];
        for other in &secrets[1..] {
            let shared = first
                .chars()
                .zip(other.chars())
                .take_while(|(a, b)| a == b)
                .count();
            assert!(
                shared < 8,
                "two secrets share {shared} leading characters — this is a counter, not randomness:\n  {first}\n  {other}"
            );
        }

        // 3. Not dominated by one character. The old value was 75% zeros.
        for secret in &secrets {
            let zeros = secret.chars().filter(|c| *c == '0').count();
            assert!(
                zeros < 32,
                "{zeros} of 64 characters are '0' — the high bytes are not being filled: {secret}"
            );
            assert!(
                secret.chars().all(|c| c.is_ascii_hexdigit()),
                "not hex: {secret}"
            );
        }
    }

    #[test]
    fn test_apply_fix_boolean() {
        let mut env = Vars::new();
        let action = FixAction::FixBoolean("false".to_string());
        let result = apply_fix("DEBUG", "True", &action, &mut env);

        assert!(result.is_some());
        assert_eq!(env.get("DEBUG"), Some(&"false".into()));
    }

    #[test]
    fn test_generate_secret_length() {
        let secret = generate_secure_secret();
        assert_eq!(secret.len(), 64); // 32 bytes in hex
        assert!(secret.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
