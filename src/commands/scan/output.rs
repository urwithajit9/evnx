//! Output formatters for scan results.
//!
//! This module provides multiple output formats:
//! - **Pretty**: Human-readable terminal output with colors and icons
//! - **JSON**: Machine-readable JSON for tooling integration
//! - **SARIF**: Standard format for GitHub Code Scanning and static analysis
//!
//! # Example
//!
//! ```no_run
//! # use evnx::commands::scan::OutputFormat;
//! # use evnx::commands::scan::ScanResults;
//! # use evnx::commands::scan::render;
//! let results = ScanResults::new(10);
//! render(&results, OutputFormat::Pretty, &[]).unwrap();
//! ```

use super::models::{Confidence, Finding, ScanResults, Severity};
use crate::core::output::{Mode, Out, Report};
use crate::utils::string::pluralize;
use crate::utils::ui;
use crate::utils::ui::glyph;

/// Column the confidence level is right-aligned against.
const WIDTH: usize = 44;
use anyhow::Result;
use colored::*;
use std::path::PathBuf;

/// Output format for scan results.
///
/// Determines how results are presented to the user or downstream tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    /// Human-readable terminal output with colors
    Pretty,
    /// JSON format for machine parsing
    Json,
    /// SARIF format for GitHub Code Scanning
    Sarif,
    /// GitHub Actions workflow commands — inline annotations on the PR diff
    Github,
}

// impl OutputFormat {
//     /// Parse output format from string argument.
//     ///
//     /// # Arguments
//     ///
//     /// * `s` - Format string (case-insensitive)
//     ///
//     /// # Returns
//     ///
//     /// Matching OutputFormat variant, defaults to Pretty for unknown values.
//     ///
//     /// # Example
//     ///
//     /// ```
//     /// # use evnx::commands::scan::OutputFormat;
//     /// assert_eq!(OutputFormat::from_str("json"), OutputFormat::Json);
//     /// assert_eq!(OutputFormat::from_str("SARIF"), OutputFormat::Sarif);
//     /// assert_eq!(OutputFormat::from_str("unknown"), OutputFormat::Pretty);
//     /// ```
//     pub fn from_str(s: &str) -> Self {
//         match s.to_lowercase().as_str() {
//             "json" => Self::Json,
//             "sarif" => Self::Sarif,
//             _ => Self::Pretty,
//         }
//     }
// }
/// Render scan results in the specified format.
///
/// # Arguments
///
/// * `results` - Scan results to render
/// * `format` - Output format to use
/// * `files` - List of scanned files (used in pretty output)
///
/// # Returns
///
/// Ok(()) on success, Err if output fails (e.g., JSON serialization error).
///
/// # Example
///
/// ```no_run
/// # use evnx::commands::scan::OutputFormat;
/// # use evnx::commands::scan::ScanResults;
/// # use evnx::commands::scan::output::render;
/// let results = ScanResults::new(10);
/// render(&results, OutputFormat::Json, &[]).unwrap();
/// ```
pub fn render(results: &ScanResults, format: OutputFormat, files: &[PathBuf]) -> Result<()> {
    let mode = match format {
        OutputFormat::Pretty => Mode::Text,
        OutputFormat::Json => Mode::Json,
        OutputFormat::Sarif => Mode::Sarif,
        OutputFormat::Github => Mode::Github,
    };
    Out::new(mode).emit(&ScanReport { results, files })
}

/// What `scan` prints at the end: the results, and the files for the summary
/// line of the pretty output. Findings carry a masked preview, never a value.
///
/// `schema_version` 3 (SCAN-REASONS): findings carry `reason_code` when they
/// are allowed or known, `summary.by_reason` counts by it, and the scanner adds
/// `encoded` and `context` to a finding (RM-71, SCAN-CONTEXT). Version 2 added
/// `rule_id` and `severity` (C2); version 1 had neither.
#[derive(Debug)]
pub struct ScanReport<'a> {
    pub results: &'a ScanResults,
    pub files: &'a [PathBuf],
}

impl serde::Serialize for ScanReport<'_> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        // `flatten` keeps every existing top-level key exactly where it was —
        // adding `summary` is purely additive, so anything already parsing
        // `secrets_found` or `high_confidence` keeps working.
        #[derive(serde::Serialize)]
        struct JsonReport<'a> {
            schema_version: u32,
            #[serde(flatten)]
            results: &'a ScanResults,
            summary: super::models::Summary,
        }
        serde::Serialize::serialize(
            &JsonReport {
                schema_version: 3,
                results: self.results,
                summary: self.results.summary(),
            },
            s,
        )
    }
}

impl Report for ScanReport<'_> {
    const SCHEMA_VERSION: u32 = 3;

    fn ruleset(&self) -> Option<&str> {
        Some(RULESET)
    }

    fn text(&self, _out: &Out) -> Result<()> {
        render_pretty(self.results, self.files)
    }

    fn sarif(&self) -> Option<Result<serde_json::Value>> {
        Some(Ok(sarif_document(self.results)))
    }

    fn github(&self) -> Option<Result<()>> {
        Some(render_github(self.results))
    }
}

/// Render results in human-readable pretty format.
///
/// Includes colored output, icons, and remediation guidance.
///
/// # Arguments
///
/// * `results` - Scan results to render
/// * `files` - List of scanned files for summary
fn render_pretty(results: &ScanResults, files: &[PathBuf]) -> Result<()> {
    // `-q` (I-060): no progress line and, on a clean run, no all-clear. Findings,
    // unreadable files and the summary under findings still print (G1).
    let quiet = crate::utils::ui::is_quiet();
    if !files.is_empty() && !quiet {
        // Counted files first; the git-ignored ones a walk read and only
        // summarised are named apart, so the line does not present a `.env`
        // that is not counted as one that is.
        let (held, counted): (Vec<&PathBuf>, Vec<&PathBuf>) =
            files.iter().partition(|f| results.summarised.contains(f));
        let few = |list: &[&PathBuf]| {
            let shown = list
                .iter()
                .take(3)
                .map(|f| crate::utils::fs::display_portable(f))
                .collect::<Vec<_>>()
                .join(", ");
            match list.len().saturating_sub(3) {
                0 => shown,
                rest => format!(
                    "{shown} and {}",
                    pluralize(rest, "other file", "other files")
                ),
            }
        };
        let line = match (counted.is_empty(), held.is_empty()) {
            (_, true) => few(&counted),
            (true, false) => format!("git-ignored (summarised only): {}", few(&held)),
            (false, false) => format!(
                "{} · git-ignored (summarised only): {}",
                few(&counted),
                few(&held)
            ),
        };
        println!("  scanning {}\n", line.dimmed());
    }

    // ⛔ Before the all-clear, because an unread file makes the all-clear false.
    //
    // `✓ No secrets detected` over a file the scanner could not open is the
    // worst output this command can produce: it is the answer someone gates a
    // deploy on. Printed first so it cannot be read as a footnote to a pass.
    render_unreadable(results);

    if results.secrets_found == 0 {
        if results.unreadable.is_empty() {
            if quiet {
                return Ok(());
            }
            // ⚠️ Not "No secrets detected" when an ignored file held some: they
            // were detected, and the line below says where (I-285).
            if !results.allowed.is_empty() || !results.known.is_empty() {
                // C5: found, and accepted; not "no secrets".
                println!("  {}  No new secrets", glyph::OK.green());
            } else if results.ignored_by_git.is_empty() {
                println!("  {}  No secrets detected", glyph::OK.green());
            } else {
                println!(
                    "  {}  No secrets in files git would commit",
                    glyph::OK.green()
                );
            }
        } else {
            // Not a tick. Nothing was found, and that is not the same as clean.
            println!(
                "  {}  No secrets detected {}",
                glyph::WARN.yellow(),
                format!(
                    "in the files that could be read; {} could not be read",
                    results.unreadable.len()
                )
                .dimmed()
            );
        }
        println!("\n  {}", files_line(results).dimmed());
        print_ignored_by_git(results);
        print_accepted(results);
        print_effective_config(results);
        return Ok(());
    }

    // ⚠️ Every finding starts with its glyph at the same column, and every field
    // under it is indented past that glyph. The remediation note used to be
    // printed by `ui::warning`, which writes at column 0 — so a line that belongs
    // to one finding appeared to belong to none.
    for finding in &results.findings {
        // Severity leads (C2): it is what `--severity` gates on. Confidence
        // follows only when it is not high, as the qualifier it is.
        let (mark, level) = match finding.severity {
            Severity::Critical => (glyph::FAIL.red(), "critical".red()),
            Severity::High => (glyph::FAIL.red(), "high".red()),
            Severity::Medium => (glyph::WARN.yellow(), "medium".yellow()),
            Severity::Low => (glyph::INFO.dimmed(), "low".dimmed()),
        };
        let level = match finding.confidence {
            Confidence::High => level.to_string(),
            other => format!("{level}{}", format!(", {other} confidence").dimmed()),
        };

        // Confidence right-aligned against a fixed column, so the levels form a
        // column of their own however long the pattern name is.
        let name = finding.pattern.bold().to_string();
        // `.max(2)` so a pattern name longer than the column still gets a gap
        // before its level, rather than running straight into it.
        let pad = WIDTH.saturating_sub(finding.pattern.chars().count()).max(2);
        println!("  {mark}  {name}{:pad$}{level}", "", pad = pad);

        println!(
            "     {}  {}",
            finding.location.dimmed(),
            finding.value_preview
        );

        // ⚠️ Three different reasons a finding is here, and they need three
        // different sentences. Saying "matches a live key format" for all of
        // them is a claim about the *value* that two of the three never made.
        //
        // Reported (F18, 2026-09-24): `NEXTAUTH_SECRET=dev-not-a-real-secret`
        // printed "matches a live key format, not a placeholder" — about a
        // value that is literally the word placeholder. Nothing had read it;
        // the variable's *name* is what matched.
        if finding.pattern == super::detector::DECLARED_SECRET {
            println!(
                "     {}  {}",
                glyph::INFO.dimmed(),
                "declared `secret = true` in .evnx.toml".dimmed()
            );
        } else if !finding.judged_value {
            println!(
                "     {}  {}",
                glyph::INFO.dimmed(),
                "flagged by variable name — the value was not checked".dimmed()
            );
        } else if finding.confidence == Confidence::High || finding.note.is_some() {
            let why = finding
                .note
                .as_deref()
                .unwrap_or("matches a live key format, not a placeholder");
            println!("     {}  {}", glyph::WARN.yellow(), why.dimmed());
        }
        // RM-71: the value as written is encoded; what matched is inside it.
        if let Some(enc) = &finding.encoded {
            println!(
                "     {}  {}",
                glyph::INFO.dimmed(),
                format!("found inside a {enc}-encoded value, decoded once").dimmed()
            );
        }
        // ⚠️ Printed before the revoke link on purpose. For a variable the
        // bundler publishes, revoking is not the first thing to do and is not
        // sufficient on its own — the value is already in every build that has
        // shipped, so the name has to change too.
        if let Some(prefix) = &finding.public_prefix {
            let what = crate::core::secretscan::rules::public_prefix(prefix)
                .map(|(_, tool)| tool)
                .unwrap_or("your bundler");
            println!(
                "     {}  {}",
                glyph::WARN.yellow(),
                format!(
                    "{prefix} is inlined into the client bundle by {what} — anyone \
                     who loads your site can read this"
                )
                .yellow()
            );
            if let Some(var) = &finding.variable {
                let server_side = var
                    .strip_prefix(prefix)
                    .filter(|rest| !rest.is_empty())
                    .unwrap_or(var.as_str());
                // ⚠️ Hedged when nothing recognised the value's format. Analytics
                // and error-reporting keys — a PostHog key, a Sentry DSN — are
                // *designed* to ship in the bundle, and evnx cannot tell one from
                // an unrecognised 32-character token. Telling someone to move a
                // key server-side when it is meant to be public would be as wrong
                // as staying silent about one that is not.
                if finding.action_url.is_some() {
                    println!(
                        "     {}  rename to {} and read it server-side",
                        glyph::ARROW.dimmed(),
                        server_side.cyan()
                    );
                } else {
                    println!(
                        "     {}  if this is not meant to be public, rename it to {} \
                         and read it server-side",
                        glyph::ARROW.dimmed(),
                        server_side.cyan()
                    );
                }
            }
        }
        if let Some(url) = &finding.action_url {
            println!("     {}  revoke at {}", glyph::ARROW.dimmed(), url.cyan());
        }
        println!();
    }

    // One line, and only the counts that are non-zero — "0 medium-confidence
    // secrets" is noise, and "1 secrets" was simply wrong.
    let mut parts = vec![pluralize(results.secrets_found, "finding", "findings")];
    let by = results.severity_counts();
    for (n, label) in [
        (by.critical, "critical"),
        (by.high, "high"),
        (by.medium, "medium"),
        (by.low, "low"),
    ] {
        if n > 0 {
            parts.push(format!("{n} {label}"));
        }
    }
    println!("  {}", parts.join("  ·  ").bold());
    print_ignored_by_git(results);
    print_accepted(results);
    print_effective_config(results);

    if results.has_critical_findings() {
        println!();

        // ⚠️ The steps below used to be unconditional, and for a variable behind
        // a build-time public prefix two of the three were wrong. Scrubbing git
        // history and force-pushing contains nothing when the value has been
        // compiled into every bundle already served — it is work that produces a
        // feeling of containment and no containment. Someone following it
        // literally would rewrite history and believe they were done.
        let public: Vec<_> = results
            .findings
            .iter()
            .filter(|f| f.public_prefix.is_some())
            .collect();

        // ⚠️ And the *second* version of these steps was wrong in the other
        // direction, which is why this branches again.
        //
        // "Revoke and reissue those keys" was unconditional, so a Supabase anon
        // key behind `NEXT_PUBLIC_` — a credential designed to ship in the
        // browser and protected by row-level security, not by secrecy — was met
        // with "treat them as public, not merely leaked". It *is* public. The
        // per-finding line already hedges for exactly this case; the footer
        // asserted over the top of it, one line later.
        //
        // The discriminator is the same one the per-finding hedge uses: a named
        // provider format carries an `action_url`, shape alone does not.
        let any_named_provider = public.iter().any(|f| f.action_url.is_some());

        // ⚠️ History advice names the files it is about (I-286). It said
        // `git filter-repo --path .env` whatever file held the key, so a key in
        // `src/main.py` came with a command that rewrote the wrong file.
        let committed_public = paths_where(public.iter().copied(), |f| {
            may_be_committed(f) && !local_only(f)
        });
        let mut then_history: Vec<String> = Vec::new();
        if !committed_public.is_empty() {
            then_history.push(format!(
                "Then, for anything that was ALSO committed: {}, and force push after \
                 coordinating with everyone who has a clone",
                filter_repo(&committed_public)
            ));
        }
        if public.iter().any(|f| local_only(f)) {
            then_history.push(format!(
                "Then take them out of the local commits that hold them: {}, and push \
                 as usual: no remote has those commits",
                local_rewrite(results)
            ));
        }

        let steps: Vec<String> = if !public.is_empty() && any_named_provider {
            let mut steps = vec![
                "Rename the public-prefixed variables above and read them server-side \
                 — while the name carries the prefix, every build republishes the value"
                    .to_string(),
                "Revoke and reissue those keys — they have been readable by every \
                 visitor to your site, so treat them as public, not merely leaked"
                    .to_string(),
            ];
            steps.extend(then_history);
            steps
        } else if !public.is_empty() {
            // Nothing matched a known provider format, so evnx cannot tell a
            // deliberately publishable key from an unrecognised secret. Say that,
            // rather than prescribing a rotation that may be pointless work.
            let mut steps = vec![
                "Check whether these are meant to be public — analytics and \
                 error-reporting keys are designed to ship in the bundle, and \
                 evnx cannot tell those from a secret it does not recognise"
                    .to_string(),
                "If one is NOT meant to be public, rename it to drop the prefix and \
                 read it server-side, then revoke and reissue it — it has been \
                 readable by every visitor to your site"
                    .to_string(),
            ];
            steps.extend(then_history);
            steps
        } else {
            git_steps(results)
        };
        let steps: Vec<&str> = steps.iter().map(String::as_str).collect();
        ui::print_next_steps(&steps);
    }

    Ok(())
}

/// The one line about walked files git ignores (I-285): which, how many
/// findings they held, and that those are not counted. Not under `-q`, which
/// keeps findings only.
/// One line when configuration narrows the scan: rules turned off, a raised
/// severity or confidence floor, a baseline in force. Not under `-q`; the
/// config banner on stderr already says so there.
fn print_effective_config(results: &ScanResults) {
    let Some(cfg) = results.effective_config.as_ref().filter(|c| c.narrows()) else {
        return;
    };
    if crate::utils::ui::is_quiet() {
        return;
    }
    let by = match cfg.config_files.first() {
        Some(f) => f.clone(),
        None => "configuration".to_string(),
    };
    let mut notes: Vec<String> = Vec::new();
    if !cfg.disabled_rules.is_empty() {
        notes.push(format!(
            "{} disabled by {by}: {}",
            pluralize(cfg.disabled_rules.len(), "rule", "rules"),
            cfg.disabled_rules.join(", ")
        ));
    }
    if cfg.builtins_disabled {
        notes.push(format!("built-in rules disabled by {by}"));
    }
    if cfg.severity_floor != "low" {
        notes.push(format!("severity floor {}", cfg.severity_floor));
    }
    if cfg.confidence_floor != "low" {
        notes.push(format!("confidence floor {}", cfg.confidence_floor));
    }
    if !cfg.config_excludes.is_empty() {
        notes.push(format!(
            "{} excluded by {by}",
            pluralize(cfg.config_excludes.len(), "path pattern", "path patterns")
        ));
    }
    if cfg.ignore_placeholders {
        notes.push(format!("placeholder-looking values ignored by {by}"));
    }
    if let Some(list) = &cfg.extensions {
        notes.push(format!("folders read only for .{} files", list.join(", .")));
    }
    if let Some(bytes) = cfg.max_file_size {
        notes.push(format!(
            "files over {} not read in folders",
            super::filters::size_label(bytes)
        ));
    }
    if !cfg.secret_false.is_empty() {
        notes.push(format!(
            "{} marked secret = false by {by}: {}",
            pluralize(cfg.secret_false.len(), "variable", "variables"),
            cfg.secret_false.join(", ")
        ));
    }
    if let Some(b) = &cfg.baseline {
        notes.push(format!(
            "baseline {} accepts {}",
            b.path,
            pluralize(b.entries, "finding", "findings")
        ));
    }
    for note in notes {
        println!("  {}  {}", glyph::INFO.dimmed(), note.dimmed());
    }
}

/// What `evnx:allow` markers and the baseline set aside (C5): one line. `-v`
/// lists each one (the runner, after the report).
fn print_accepted(results: &ScanResults) {
    if crate::utils::ui::is_quiet() || (results.allowed.is_empty() && results.known.is_empty()) {
        return;
    }
    // SCAN-REASONS: "3 allowed inline (2 used-in-tests, 1 false-positive)".
    let counted = |label: &str, set: &[Finding]| {
        let by = results.reason_counts(set.iter());
        if by.is_empty() {
            return format!("{} {label}", set.len());
        }
        let coded: usize = by.values().sum();
        let mut each: Vec<String> = by.iter().map(|(c, n)| format!("{n} {c}")).collect();
        if coded < set.len() {
            each.push(format!("{} no reason", set.len() - coded));
        }
        format!("{} {label} ({})", set.len(), each.join(", "))
    };
    let mut parts = Vec::new();
    if !results.allowed.is_empty() {
        parts.push(counted("allowed inline", &results.allowed));
    }
    if !results.known.is_empty() {
        parts.push(counted("known (baseline)", &results.known));
    }
    println!(
        "  {}  {}{}",
        glyph::INFO.dimmed(),
        parts.join(", ").dimmed(),
        " — not counted; -v lists them".dimmed()
    );
}

fn print_ignored_by_git(results: &ScanResults) {
    if results.ignored_by_git.is_empty() || crate::utils::ui::is_quiet() {
        return;
    }
    let held: usize = results.ignored_by_git.iter().map(|f| f.findings).sum();
    let paths: Vec<&str> = results
        .ignored_by_git
        .iter()
        .map(|f| f.path.as_str())
        .collect();
    let (it, is) = if paths.len() == 1 {
        ("it is", if held == 1 { "is" } else { "are" })
    } else {
        ("they are", if held == 1 { "is" } else { "are" })
    };
    println!(
        "  {}  {}",
        glyph::INFO.dimmed(),
        format!(
            "git ignores {} — {} there {is} not counted, because {it} not committed \
             (--include-ignored lists {})",
            name_files(&paths),
            pluralize(held, "finding", "findings"),
            if held == 1 { "it" } else { "them" },
        )
        .dimmed()
    );
}

/// `a`, `a and b`, `a, b and c`, `a, b, c and 2 other files`.
fn name_files(paths: &[&str]) -> String {
    match paths {
        [] => String::new(),
        [one] => (*one).to_string(),
        [init @ .., last] if paths.len() <= 3 => format!("{} and {last}", init.join(", ")),
        _ => format!(
            "{} and {}",
            paths[..3].join(", "),
            pluralize(paths.len() - 3, "other file", "other files")
        ),
    }
}

/// Whether the file a finding is in may be in git history: a commit holds
/// it, or nothing is known (outside a repository the old advice stands).
///
/// ⚠️ Tracked is not committed. A file that is only staged — the hook blocked
/// the commit, or none was made yet — is in no commit, and was told to run
/// `git filter-repo` and force push. A walk and `--staged` both ask git
/// which files some commit holds (`in_commit`); a tracked file git could not
/// answer for keeps the history advice.
fn may_be_committed(f: &super::models::Finding) -> bool {
    use super::models::GitState;
    !from_stdin(f)
        && match f.git {
            None | Some(GitState::History) => true,
            Some(GitState::Tracked) => f.in_commit != Some(false),
            Some(GitState::Staged) => f.in_commit == Some(true),
            Some(GitState::Unignored | GitState::Ignored) => false,
        }
}

/// In the index and in no commit: unstaging it is the whole fix.
fn only_staged(f: &super::models::Finding) -> bool {
    use super::models::GitState;
    matches!(f.git, Some(GitState::Tracked | GitState::Staged)) && !may_be_committed(f)
}

/// Found in what `evnx scan -` read (RM-48): no file, so no history to rewrite.
fn from_stdin(f: &super::models::Finding) -> bool {
    split_location(&f.location).0 == super::walk::STDIN_LABEL
}

/// The distinct files among `findings` that `keep` selects, in order, as
/// `git filter-repo` names them: from the repository root when git said so,
/// else as shown without a leading `./`.
fn paths_where<'a>(
    findings: impl Iterator<Item = &'a super::models::Finding>,
    keep: fn(&super::models::Finding) -> bool,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for f in findings.filter(|f| keep(f)) {
        let path = history_path(f);
        if !out.contains(&path) {
            out.push(path);
        }
    }
    out
}

/// A finding's file as `git filter-repo` names it.
fn history_path(f: &super::models::Finding) -> String {
    match &f.repo_path {
        Some(p) => p.clone(),
        None => {
            let (file, _) = split_location(&f.location);
            file.strip_prefix("./").unwrap_or(file).to_string()
        }
    }
}

/// A file that goes from history whole: an env file, or one whose findings
/// are all private keys or keystores. Any other file keeps its code and
/// loses only the key.
fn remove_whole(results: &ScanResults, path: &str) -> bool {
    super::walk::named_like_dotenv(std::path::Path::new(path))
        || results
            .findings
            .iter()
            .filter(|f| rewrite_in_history(f) && history_path(f) == path)
            .all(|f| f.rule_id.contains("private-key") || f.rule_id.contains("keystore"))
}

/// The distinct files among `findings` in `state`, as the report shows them.
fn shown_in(results: &ScanResults, state: super::models::GitState) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for f in results.findings.iter().filter(|f| f.git == Some(state)) {
        let (file, _) = split_location(&f.location);
        if !out.iter().any(|p| p == file) {
            out.push(file.to_string());
        }
    }
    out
}

/// `git filter-repo --path a --path b --invert-paths`, for up to three files.
fn filter_repo(paths: &[String]) -> String {
    if paths.len() <= 3 {
        let args: String = paths.iter().map(|p| format!("--path {p} ")).collect();
        format!("git filter-repo {args}--invert-paths")
    } else {
        format!(
            "git filter-repo --path <file> --invert-paths, with one --path for each of the {} files above",
            paths.len()
        )
    }
}

/// Whether a finding is worth rewriting history for: a format rule matched
/// its value (not a variable's name, the entropy fallback or a declaration)
/// with high confidence, before any context hint moved it.
fn warrants_rewrite(f: &super::models::Finding) -> bool {
    let heuristic = super::detector::HEURISTIC_NAMES
        .iter()
        .any(|h| f.pattern.starts_with(h));
    f.judged_value
        && !heuristic
        && f.pattern != super::detector::DECLARED_SECRET
        && f.confidence_before_context.unwrap_or(f.confidence) == Confidence::High
}

/// A `--history` finding whose blob no remote has: it is in local commits
/// only (what the pre-push hook scans), so amending or rebasing them before
/// the push is the fix, with no force push.
fn local_only(f: &super::models::Finding) -> bool {
    f.git == Some(super::models::GitState::History) && f.on_remote == Some(false)
}

/// The command that rewrites the local commits, as the runner worked it out.
fn local_rewrite(results: &ScanResults) -> &str {
    results
        .local_rewrite
        .as_deref()
        .unwrap_or("git rebase -i <the commit before the first one that holds it>")
}

/// [`may_be_committed`] and [`warrants_rewrite`], in history a remote may have.
fn rewrite_in_history(f: &super::models::Finding) -> bool {
    may_be_committed(f) && warrants_rewrite(f) && !local_only(f)
}

/// [`warrants_rewrite`], in local commits only.
fn rewrite_locally(f: &super::models::Finding) -> bool {
    local_only(f) && warrants_rewrite(f)
}

/// [`may_be_committed`], and not [`warrants_rewrite`]: check it first.
fn check_in_history(f: &super::models::Finding) -> bool {
    may_be_committed(f) && !warrants_rewrite(f)
}

/// The steps for findings with no public prefix, by what git knows (I-286).
///
/// * May be in history (tracked, or no repository), and a format rule matched
///   the value with high confidence: revoke, rewrite the history of exactly
///   those files, force push — the old advice.
/// * May be in history, and matched by a name, entropy or with less
///   confidence: check it; allow or baseline what is not a secret. A history
///   rewrite is a lot of work, and for a sample value in a test it is none
///   that was needed.
/// * Not ignored and not tracked: nothing is committed yet, so keep it so.
/// * Ignored and not tracked (a file named on the command line, or
///   `--include-ignored`): nothing was committed.
fn git_steps(results: &ScanResults) -> Vec<String> {
    use super::models::GitState;
    let history = paths_where(results.findings.iter(), rewrite_in_history);
    let to_check: Vec<&super::models::Finding> = results
        .findings
        .iter()
        .filter(|f| check_in_history(f))
        .collect();
    let uncommitted = shown_in(results, GitState::Unignored);
    let ignored = shown_in(results, GitState::Ignored);
    let names = |v: &[String]| name_files(&v.iter().map(String::as_str).collect::<Vec<_>>());

    let mut steps = Vec::new();
    let mut rotate_said = false;
    if results.findings.iter().any(from_stdin) {
        steps.push(
            "Keep the keys found in <stdin> out of wherever that text was going \
             (a commit, a log, a message); revoke or rotate any already shared"
                .to_string(),
        );
    }
    if !history.is_empty() {
        if to_check.is_empty() {
            steps.push("Revoke or rotate the keys above — assume they are compromised".to_string());
        } else {
            let mut shown: Vec<String> = Vec::new();
            for f in results.findings.iter().filter(|f| rewrite_in_history(f)) {
                let file = split_location(&f.location).0.to_string();
                if !shown.contains(&file) {
                    shown.push(file);
                }
            }
            steps.push(format!(
                "Revoke or rotate the keys in {} — assume they are compromised",
                names(&shown)
            ));
        }
        // Outside a repository there is no history here to rewrite (S13).
        let outside = results
            .findings
            .iter()
            .filter(|f| rewrite_in_history(f))
            .all(|f| f.git.is_none());
        if outside {
            steps.push(
                "If these files are in a git repository elsewhere, remove the keys from \
                 its history there"
                    .to_string(),
            );
        } else {
            // An env or key file goes from history whole; a source file keeps
            // its code and loses the key (QA2-13).
            let (env, source): (Vec<String>, Vec<String>) = history
                .iter()
                .cloned()
                .partition(|p| remove_whole(results, p));
            if !env.is_empty() {
                steps.push(format!("Remove them from history: {}", filter_repo(&env)));
            }
            if !source.is_empty() {
                steps.push(format!(
                    "Remove the keys from the history of {}: git filter-repo --replace-text \
                     keys.txt, with one line per key in keys.txt: <the key>==>REMOVED",
                    names(&source)
                ));
            }
            if results.no_remote {
                steps.push("This repository has no remote, so no force push is needed".to_string());
            } else {
                steps.push(
                    "Force push, after coordinating with everyone who has a clone".to_string(),
                );
            }
        }
    }
    let mut local: Vec<String> = Vec::new();
    for f in results.findings.iter().filter(|f| rewrite_locally(f)) {
        let file = split_location(&f.location).0.to_string();
        if !local.contains(&file) {
            local.push(file);
        }
    }
    if !local.is_empty() {
        let cmd = local_rewrite(results);
        let how = if cmd.contains("rebase") {
            ", marking each commit that has them as edit"
        } else {
            ""
        };
        steps.push(format!(
            "Take the keys out of {}, then rewrite the local commits that hold them: {cmd}{how}",
            names(&local)
        ));
        steps.push(
            "Then push as usual: no remote has these commits, so no force push or \
             git filter-repo is needed"
                .to_string(),
        );
        if history.is_empty() {
            steps.push(
                "If a key was shared another way (copied, sent, pushed from another \
                 clone), rotate it"
                    .to_string(),
            );
            rotate_said = true;
        }
    }
    if !to_check.is_empty() {
        let mut shown: Vec<String> = Vec::new();
        let mut in_tests: Vec<String> = Vec::new();
        for f in &to_check {
            let file = split_location(&f.location).0.to_string();
            if f.context.iter().any(|c| c == super::context::TEST_PATH) && !in_tests.contains(&file)
            {
                in_tests.push(file.clone());
            }
            if !shown.contains(&file) {
                shown.push(file);
            }
        }
        let all_local = to_check.iter().all(|f| local_only(f));
        // Outside a repository nothing is committed, and nothing is known.
        let no_repo = to_check.iter().all(|f| f.git.is_none());
        steps.push(format!(
            "Check {}: {}only a variable name, an entropy guess or a \
             lower-confidence match flagged it, so it may not be a secret",
            names(&shown),
            if no_repo {
                ""
            } else if all_local {
                "it is in local commits no remote has, but "
            } else {
                "it is committed, but "
            }
        ));
        if !in_tests.is_empty() {
            steps.push(format!(
                "{} {} in a test folder, where sample values are usual",
                names(&in_tests),
                if in_tests.len() == 1 { "is" } else { "are" }
            ));
        }
        // With the run's own paths and filters: a wider scan would accept
        // findings that were not shown.
        steps.push(format!(
            "Not a secret: mark its line evnx:allow <rule-id> reason=used-in-tests (or \
             false-positive), or accept it with {}",
            crate::core::shell::rerun("--update-baseline")
        ));
        if no_repo {
            steps.push("If one is a real secret, revoke or rotate it".to_string());
        } else if all_local {
            steps.push(format!(
                "If one is a real secret, take it out of the local commits before you \
                 push: {}",
                local_rewrite(results)
            ));
        } else {
            steps.push(
                "If one is a real secret, revoke or rotate it: it is in git history".to_string(),
            );
        }
    }
    if !uncommitted.is_empty() {
        // ⚠️ Two remedies: an env file is gitignored; a source file is not —
        // its value moves out of it. "Add src/billing.py to .gitignore" would
        // stop the source being committed, not the secret.
        let (env, source): (Vec<String>, Vec<String>) = uncommitted
            .iter()
            .cloned()
            .partition(|p| super::walk::named_like_dotenv(std::path::Path::new(p)));
        let them = |v: &[String]| if v.len() == 1 { "it" } else { "them" };
        if !env.is_empty() {
            steps.push(format!(
                "Keep them out of git: git would commit {} — add {} to .gitignore",
                names(&env),
                them(&env)
            ));
        }
        if !source.is_empty() {
            steps.push(format!(
                "Move the values out of {} before you commit — into a file git ignores, \
                 such as .env, read at run time",
                names(&source)
            ));
        }
        if history.is_empty() && to_check.is_empty() {
            steps.push("If one was pushed or shared before, revoke or rotate it".to_string());
            rotate_said = true;
        }
    }
    // C9: nothing is committed yet, so the fix is to unstage, never to
    // rewrite history. The same for a walk's tracked file that no commit
    // holds yet.
    let mut staged: Vec<String> = Vec::new();
    for f in results.findings.iter().filter(|f| only_staged(f)) {
        let file = split_location(&f.location).0.to_string();
        if !staged.contains(&file) {
            staged.push(file);
        }
    }
    if !staged.is_empty() {
        let list = staged
            .iter()
            .map(|p| p.strip_prefix("./").unwrap_or(p))
            .collect::<Vec<_>>()
            .join(" ");
        let it = if staged.len() == 1 { "it" } else { "them" };
        steps.push(format!(
            "Unstage {}: git restore --staged {list} (git rm --cached {list} before the \
             first commit). No commit holds {it}, so there is no history to rewrite",
            names(&staged)
        ));
        let (env, source): (Vec<String>, Vec<String>) = staged
            .iter()
            .cloned()
            .partition(|p| super::walk::named_like_dotenv(std::path::Path::new(p)));
        if !env.is_empty() {
            steps.push(format!(
                "Keep {} out of commits: values belong there, so make sure .gitignore \
                 covers {}",
                names(&env),
                if env.len() == 1 { "it" } else { "them" }
            ));
        }
        if !source.is_empty() {
            steps.push(format!(
                "Before you stage {} again, move the values into .env (or another file \
                 git ignores), read at run time",
                names(&source)
            ));
        }
        if !rotate_said {
            steps.push(
                "If a key was shared another way (copied, sent, pushed from another \
                 clone), rotate it"
                    .to_string(),
            );
        }
    }
    if !ignored.is_empty() {
        steps.push(format!(
            "git ignores {} and does not track {}, so nothing was committed",
            names(&ignored),
            if ignored.len() == 1 { "it" } else { "them" }
        ));
        if history.is_empty() && to_check.is_empty() && uncommitted.is_empty() {
            steps.push(
                "Rotate a key only if the file was shared another way — a copy, an \
                 archive, a container image"
                    .to_string(),
            );
        }
    }
    steps
}

/// `run.ruleset` on `scan --format json`: the built-in rule set, which is
/// versioned with the binary. Rule packs added with `scan rules add` are listed
/// in `rules.lock`, not here.
const RULESET: &str = concat!("builtin@", env!("CARGO_PKG_VERSION"));

/// Split a finding's `location` into (file, line).
///
/// `location` is built as `path:line` or `path:line (VAR)`. Splitting from the
/// **right** matters: a Windows path like `C:\\src\\.env:8` contains a colon that is
/// not the separator, and splitting from the left would report the file as `C`.
/// The file part of a finding's `location`.
pub(super) fn file_of(location: &str) -> &str {
    split_location(location).0
}

fn split_location(location: &str) -> (&str, usize) {
    let head = location.split(" (").next().unwrap_or(location);
    match head.rsplit_once(':') {
        Some((file, line)) => (without_commit(file), line.parse().unwrap_or(1)),
        None => (head, 1),
    }
}

/// `path` from `path@abc1234`: the form `--history` gives a location (RM-69).
/// Seven hex digits after the last `@`, nothing else, so a file that merely
/// has an `@` in its name is left alone.
fn without_commit(file: &str) -> &str {
    match file.rsplit_once('@') {
        Some((path, short))
            if !path.is_empty()
                && short.len() == 7
                && short.bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            path
        }
        _ => file,
    }
}

/// Escape a value for a GitHub Actions workflow command.
///
/// GitHub's own spec: `%`, CR and LF must be encoded everywhere, and inside a
/// *property* value `:` and `,` must be encoded too — they are the property
/// delimiters, so a raw one silently truncates the annotation.
fn gh_escape(value: &str, is_property: bool) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '%' => out.push_str("%25"),
            '\r' => out.push_str("%0D"),
            '\n' => out.push_str("%0A"),
            ':' if is_property => out.push_str("%3A"),
            ',' if is_property => out.push_str("%2C"),
            _ => out.push(c),
        }
    }
    out
}

/// Render findings as GitHub Actions annotations.
///
/// ```text
/// ::error file=.env,line=8,title=Secret detected (high)::AWS_ACCESS_KEY_ID matches AWS Access Key
/// ```
///
/// GitHub renders these on the pull request diff, so a reviewer sees the flagged
/// line without opening the workflow log.
///
/// ⚠️ **The value never appears in the annotation** — only the variable name and
/// the pattern that matched. Annotations are shown on the PR and kept in the
/// workflow log, both of which are readable by more people than the branch is.
/// A secret scanner that publishes the secret in order to report it would be
/// doing the leaking itself, even in truncated form.
fn render_github(results: &ScanResults) -> Result<()> {
    for f in &results.findings {
        let level = match f.severity {
            Severity::Critical | Severity::High => "error",
            Severity::Medium => "warning",
            Severity::Low => "notice",
        };
        let (file, line) = split_location(&f.location);

        // ⚠️ The same split as the terminal output (F18). "matches" and
        // "Rotate this credential" are claims about the *value*, and a
        // name-based finding never read one — so a NEXTAUTH_SECRET holding the
        // literal text `dev-not-a-real-secret` told CI to rotate a live key.
        // The wording has to soften here too, or the audience most likely to
        // automate on it is the one audience that cannot tell the two apart.
        let what = match (f.variable.as_deref(), f.judged_value) {
            (Some(v), true) => format!("{v} matches {}", f.pattern),
            (Some(v), false) => format!("{v} is named like a secret ({})", f.pattern),
            (None, _) => format!("{} detected", f.pattern),
        };

        let mut message = if f.judged_value {
            match &f.action_url {
                Some(url) => format!("{what}. Rotate it at {url}"),
                None => format!("{what}. Rotate this credential at its source"),
            }
        } else {
            format!(
                "{what}. The value was not checked against a known key format \
                 — confirm before rotating"
            )
        };

        // ⚠️ The annotation is what a reviewer actually reads on the pull
        // request, so the fact that changes the required action belongs in it.
        // "Rotate it" alone is incomplete advice for a variable the bundler
        // publishes: the name has to change too, or the next build republishes
        // the replacement.
        if let Some(prefix) = &f.public_prefix {
            message.push_str(&format!(
                " — and rename it: {prefix} is inlined into the client bundle, \
                 so rotating alone republishes the new value"
            ));
        }

        println!(
            "::{level} file={},line={},title={}::{}",
            gh_escape(file, true),
            line,
            gh_escape(&format!("Secret detected ({})", f.severity), true),
            gh_escape(&message, false),
        );
    }
    Ok(())
}

/// SARIF's `level` for a severity (C2): what a finding costs if real, so a
/// low-risk key is a `note` however sure the match.
fn sarif_level(severity: Severity) -> &'static str {
    match severity {
        Severity::Critical | Severity::High => "error",
        Severity::Medium => "warning",
        Severity::Low => "note",
    }
}

/// Render results in SARIF format for GitHub Code Scanning.
///
/// SARIF (Static Analysis Results Interchange Format) is a standard
/// format for reporting static analysis results. This output can be
/// uploaded to GitHub Security tab or other SARIF-compatible platforms.
///
/// # Arguments
///
/// * `results` - Scan results to convert
///
/// # References
///
/// - [SARIF Specification](https://docs.oasis-open.org/sarif/sarif/v2.1.0/)
/// - [GitHub Code Scanning](https://docs.github.com/en/code-security/code-scanning/integrating-with-code-scanning/sarif-support-for-code-scanning)
fn sarif_document(results: &ScanResults) -> serde_json::Value {
    // ⚠️ `rules[]` was absent entirely. Without it GitHub has no name, no
    // description and no help link for an alert — the Security tab shows a bare
    // id. Collected in first-seen order so the document is reproducible.
    let mut rules: Vec<serde_json::Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();

    for f in results
        .findings
        .iter()
        .chain(&results.allowed)
        .chain(&results.known)
    {
        let id = f.rule_id.clone();
        if seen.contains(&id) {
            continue;
        }
        seen.push(id.clone());
        let class = f.pattern.split(':').next().unwrap_or(&f.pattern).trim();
        rules.push(serde_json::json!({
            "id": id,
            "name": class.replace(' ', ""),
            "shortDescription": { "text": class },
            "fullDescription": {
                "text": format!("evnx scan matched {class} in a file that may be committed.")
            },
            "helpUri": "https://docs.evnx.dev/cli/commands/scan",
            "defaultConfiguration": { "level": sarif_level(f.severity) }
        }));
    }

    // Findings with no variable are told apart by their order within the same
    // file and rule: nothing about the value goes into the fingerprint.
    let mut ordinals: std::collections::HashMap<(String, String), usize> =
        std::collections::HashMap::new();
    let sarif_results: Vec<serde_json::Value> = results
        .findings
        .iter()
        .chain(&results.allowed)
        .chain(&results.known)
        .map(|f| {
            let level = sarif_level(f.severity);

            let (typed, line) = split_location(&f.location);
            let id = &f.rule_id;
            // The path from the project root, as SARIF expects, whatever the
            // path as typed (QA2-3). The fingerprint keeps the `./` a walk
            // from the root always gave, so alerts uploaded before keep their
            // identity.
            let file = f.project_file.as_deref().unwrap_or(typed);
            let walked = f.project_file.is_some()
                && f.commit.is_none()
                && f.git != Some(super::models::GitState::Staged)
                && typed != super::walk::STDIN_LABEL;
            let key = if walked {
                format!("./{file}")
            } else {
                file.to_string()
            };

            // ⚠️ Without a fingerprint GitHub tracks an alert by its line
            // number, so inserting a line above a secret closes the old alert
            // and opens a new one — losing any dismissal or comment on it.
            // Deliberately readable rather than hashed: it is the identity of
            // the finding, and someone debugging why two alerts did not merge
            // should be able to see why.
            let fingerprint = match &f.variable {
                Some(v) => format!("{key}::{v}::{id}"),
                None => {
                    let n = ordinals
                        .entry((key.clone(), id.to_string()))
                        .or_insert(0);
                    *n += 1;
                    format!("{key}::{id}::#{n}")
                }
            };

            let mut result = serde_json::json!({
                "ruleId": id,
                "level": level,
                "message": { "text": match &f.variable {
                    Some(v) => format!("{} detected in {v}", f.pattern.split(':').next().unwrap_or(&f.pattern).trim()),
                    None => format!("{} detected", f.pattern),
                }},
                "partialFingerprints": { "evnxSecretV1": fingerprint },
                "properties": {
                    "severity": f.severity.to_string(),
                    "confidence": f.confidence.to_string(),
                },
                "locations": [{
                    "physicalLocation": {
                        "artifactLocation": { "uri": file },
                        "region": { "startLine": line }
                    }
                }]
            });

            // Where to revoke it, when the pattern knows.
            if let Some(url) = &f.action_url {
                result["hostedViewerUri"] = serde_json::json!(url);
            }
            // SCAN-REASONS: an allowed or known finding is a suppressed
            // result, with its reason as the justification, so GitHub shows
            // it closed and why instead of open again.
            let kind = match f.status {
                super::models::Status::Allowed => Some("inSource"),
                super::models::Status::Known => Some("external"),
                _ => None,
            };
            if let Some(kind) = kind {
                let justification = match (&f.reason_code, &f.reason) {
                    (Some(c), Some(r)) => format!("{c}: {r}"),
                    (Some(c), None) => c.clone(),
                    (None, Some(r)) => r.clone(),
                    (None, None) => String::new(),
                };
                result["suppressions"] = serde_json::json!([{
                    "kind": kind,
                    "status": "accepted",
                    "justification": justification,
                }]);
            }
            result
        })
        .collect();

    let mut run_properties = serde_json::json!({ "effective_config": results.effective_config });
    if !results.skipped_dirs.is_empty() {
        run_properties["skipped_dirs"] = serde_json::json!(results.skipped_dirs);
    }
    let sarif = serde_json::json!({
        "version": "2.1.0",
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "runs": [{
            "tool": {
                "driver": {
                    "name": "evnx scan",
                    "version": env!("CARGO_PKG_VERSION"),
                    "informationUri": "https://docs.evnx.dev/cli/commands/scan",
                    "rules": rules
                }
            },
            "results": sarif_results,
            "properties": run_properties
        }]
    });

    // SARIF has its own schema: no `run` header (`Out::emit` writes it unwrapped).
    sarif
}

#[cfg(test)]
mod tests {
    use super::super::models::{Confidence, Finding};
    use super::*;

    #[test]
    fn test_render_json_structure() {
        let mut results = ScanResults::new(5);
        results.add_finding(Finding::new(
            "Test Key",
            Confidence::High,
            "test_...123",
            "test.rs:10",
            None,
            None,
        ));

        // The document has the `run` header, then the results and the summary.
        let (res, docs) = crate::core::json::capture(|| render(&results, OutputFormat::Json, &[]));
        res.unwrap();
        let v: serde_json::Value = serde_json::from_str(&docs[0]).unwrap();
        assert_eq!(v["run"]["schema_version"], 3);
        assert_eq!(v["schema_version"], 3);
        assert!(
            v["run"]["ruleset"]
                .as_str()
                .unwrap()
                .starts_with("builtin@")
        );
        assert!(v.get("summary").is_some());
    }

    /// A finding holds a masked preview, so the report's `Debug`, JSON and
    /// SARIF hold no part of the value that matched (WP-17).
    #[test]
    fn the_report_holds_no_value() {
        use crate::commands::scan::preview_value;
        let canary = crate::core::output::canary::value();
        let mut results = ScanResults::new(1);
        results.add_finding(Finding::new(
            "High Entropy String",
            Confidence::High,
            preview_value("high-entropy-string", &canary),
            ".env:1",
            Some("API_TOKEN".to_string()),
            None,
        ));
        let report = ScanReport {
            results: &results,
            files: &[],
        };
        crate::core::output::canary::assert_report_clean(&canary, &report);
        let sarif = Report::sarif(&report).unwrap().unwrap();
        crate::core::output::canary::assert_absent(&canary, "SARIF", &sarif.to_string());
    }

    #[test]
    fn test_render_sarif_structure() {
        let mut results = ScanResults::new(5);
        results.add_finding(Finding::new(
            "AWS Key",
            Confidence::High,
            "AKIA...XYZ",
            ".env:15",
            Some("AWS_KEY".to_string()),
            Some("https://aws.amazon.com".to_string()),
        ));

        let doc = sarif_document(&results);
        assert_eq!(doc["version"], "2.1.0");
    }
}

#[cfg(test)]
mod github_tests {
    use super::*;

    #[test]
    fn location_splits_from_the_right() {
        assert_eq!(split_location(".env:8"), (".env", 8));
        assert_eq!(split_location(".env:8 (API_KEY)"), (".env", 8));
        assert_eq!(
            split_location("config/.env.staging:3"),
            ("config/.env.staging", 3)
        );
        // A drive letter is not the separator.
        assert_eq!(split_location(r"C:\src\.env:12"), (r"C:\src\.env", 12));
        // No line number at all.
        assert_eq!(split_location(".env"), (".env", 1));
    }

    #[test]
    fn property_values_escape_the_delimiters() {
        // `:` and `,` terminate a property, so a raw one truncates the annotation.
        assert_eq!(gh_escape("a,b", true), "a%2Cb");
        assert_eq!(gh_escape("a:b", true), "a%3Ab");
        // In the message body they are ordinary characters.
        assert_eq!(gh_escape("a,b:c", false), "a,b:c");
    }

    #[test]
    fn newlines_and_percent_escape_everywhere() {
        for is_property in [true, false] {
            assert_eq!(gh_escape("100%", is_property), "100%25");
            assert_eq!(gh_escape("a\nb", is_property), "a%0Ab");
            assert_eq!(gh_escape("a\r\nb", is_property), "a%0D%0Ab");
        }
    }
}

/// The files this scan selected and could not read.
///
/// ⚠️ Named rather than counted. "1 file could not be read" sends someone
/// looking; the path and the reason tell them what to do, and the reason is
/// usually "it is UTF-16", which is a one-line fix in their editor.
fn render_unreadable(results: &ScanResults) {
    if results.unreadable.is_empty() {
        return;
    }
    println!(
        "  {}  {}",
        glyph::FAIL.red(),
        pluralize(
            results.unreadable.len(),
            "file could not be read, so it was NOT scanned",
            "files could not be read, so they were NOT scanned"
        )
        .bold()
    );
    for f in &results.unreadable {
        println!("     {}  {}", f.path.dimmed(), f.reason.dimmed());
    }
    // An operating-system error is an access problem, not an encoding one.
    let hint = if results
        .unreadable
        .iter()
        .all(|f| f.reason.contains("os error"))
    {
        "make it readable and scan again — a file that was not read is not clean"
    } else {
        "re-save as UTF-8 and scan again — a file that was not read is not clean"
    };
    println!("     {}  {}", glyph::ARROW.dimmed(), hint.dimmed());
    println!();
}

/// `N files scanned`, plus the ones that were not.
fn files_line(results: &ScanResults) -> String {
    let scanned = pluralize(results.files_scanned, "file scanned", "files scanned");
    if results.unreadable.is_empty() {
        scanned
    } else {
        format!("{scanned}  ·  {} unreadable", results.unreadable.len())
    }
}
