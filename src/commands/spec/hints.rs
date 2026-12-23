//! Commented-out field suggestions under each `[vars.NAME]` table.
//!
//! # The convention
//!
//! The one OpenSSH's `sshd_config` and PostgreSQL's `postgresql.conf` ship
//! with: every setting is listed, commented out, so the file documents itself,
//! and a line someone uncomments either changes nothing surprising or does what
//! its note says. For a variable contract that means:
//!
//! ```toml
//! [vars.DATABASE_URL]
//! required = true
//! # description = "Postgres connection"     # from the comment above it in .env.example
//! # format = "url"                           # the name ends in _URL
//! # secret = true                            # leave out to let scan decide
//! # environments = ["production"]            # leave out: every environment
//! ```
//!
//! # ⛔ No line may uncomment into something silently wrong
//!
//! - `environments` is never `[]`: a present list means "only these", so an
//!   empty one would make the variable apply nowhere and `validate` would stop
//!   checking it without a word.
//! - `secret` is only ever suggested as `true`: an explicit `false` tells
//!   `scan` not to flag the value.
//! - `format` is suggested only from the name or a sample that failed it; with
//!   nothing to suggest the line has no value at all (`# format =`), so
//!   uncommenting it as is fails to parse, loudly, instead of guessing.
//!
//! Fields inference already set are real fields and get no hint. Off with
//! `[spec] hints = false` in `.evnx.toml`, or `spec init --no-hints`.

use std::collections::HashMap;
use std::path::Path;

use crate::core::config;
use crate::core::spec::{Format, VarSpec};

/// The block written once above the first table in a run, when hints are on.
/// Its first line doubles as the marker that the file already has it.
pub(crate) const FIELDS_HELP: &str = "# Fields: required, description, format (url | int | port | bool | email |\n\
     # regex:<pattern>), secret, environments. A commented line is a suggestion:\n\
     # uncomment it to make it so. A field that is left out is \"not declared\".\n";

/// The marker line of [`FIELDS_HELP`].
pub(crate) fn has_fields_help(text: &str) -> bool {
    text.contains(FIELDS_HELP.lines().next().unwrap_or_default())
}

/// What one variable's hints can say beyond its real fields.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Hints {
    /// The description, and where it came from.
    pub description: Option<(String, String)>,
    /// A format, and why it is suggested.
    pub format: Option<(Format, String)>,
    /// Why the entry is `required = false`, when a comment said so (D-K6).
    pub required: Option<String>,
}

/// Whether hints are on for the project at or above `start`: on unless
/// `[spec] hints = false`. A config that does not load leaves them on; the
/// command that writes reports the config's own error.
pub(crate) fn enabled(start: &Path) -> bool {
    config::load(start)
        .map(|l| l.config.spec.hints != Some(false))
        .unwrap_or(true)
}

/// The format worth suggesting for `name` when inference did not set one:
/// the one its sample failed (said so), else the one its name points to.
pub(crate) fn suggested_format(name: &str, sample: &str) -> Option<(Format, String)> {
    let g = super::infer::guess(name, sample);
    if g.format.is_some() {
        return None;
    }
    if let Some(f) = g.left_out {
        let why = format!("left out: the sample value is not {}", f.describe());
        return Some((f, why));
    }
    by_name(name)
}

/// Whether a contract that leaves `name`'s format out still has one
/// suggested: the sample passes a format, or the name points to one and no
/// sample contradicts it. A format the sample fails does not count: taking
/// that suggestion would fail `validate`.
pub(crate) fn format_still_suggested(name: &str, sample: &str) -> bool {
    let g = super::infer::guess(name, sample);
    g.format.is_some() || (g.left_out.is_none() && by_name(name).is_some())
}

/// The format a name alone points to.
fn by_name(name: &str) -> Option<(Format, String)> {
    let upper = name.to_ascii_uppercase();
    let ends = |suffix: &str| upper.ends_with(suffix);
    let (format, why) = if ends("_URL") || ends("_URI") || upper == "URL" {
        (
            Format::Url,
            format!(
                "the name ends in {}",
                &upper[upper.len().saturating_sub(4)..]
            ),
        )
    } else if ends("_PORT") || upper == "PORT" {
        (Format::Port, "the name says port".to_string())
    } else if ends("_EMAIL") || upper == "EMAIL" {
        (Format::Email, "the name says email".to_string())
    } else if upper.starts_with("ENABLE_") || ends("_ENABLED") || upper == "DEBUG" {
        (Format::Bool, "the name says on or off".to_string())
    } else {
        return None;
    };
    Some((format, why))
}

/// The variables a template comment marks optional (D-K6, DOGF-3), each with
/// that comment. A comment counts for the assignment right below it and for
/// the assignments that follow without a blank line: kenly-web's
/// `# Leave these unset to run the admin in demo mode` heads two lines.
pub(crate) fn optional_by_comment(text: &str) -> HashMap<String, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut out = HashMap::new();
    // The comment heading the current run of lines, if it says optional.
    let mut heading: Option<String> = None;
    let mut comment: Option<String> = None;
    for line in text.lines().map(str::trim) {
        if line.is_empty() {
            (heading, comment) = (None, None);
        } else if let Some(c) = line.strip_prefix('#') {
            let c = c.trim_start_matches('#').trim();
            if assignment_name(c).is_none() {
                comment = Some(c.to_string());
                heading = None;
            }
        } else if let Some(name) = assignment_name(line) {
            if let Some(c) = comment.take() {
                heading = says_optional(&c).then_some(c);
            }
            if let Some(c) = &heading {
                out.insert(name.to_string(), c.clone());
            }
        }
    }
    out
}

/// Whether a template comment says the variables under it may stay unset.
fn says_optional(comment: &str) -> bool {
    let c = comment.to_ascii_lowercase();
    // Strict on purpose: a false yes hides a missing variable from validate.
    let optional = c.contains("optional") && !c.contains("not optional");
    let leave_unset = c.find("leave").is_some_and(|i| {
        ["unset", "empty", "blank"]
            .iter()
            .any(|w| c[i..].contains(w))
    });
    let may_be_empty = [
        "can be empty",
        "may be empty",
        "can be blank",
        "may be blank",
    ]
    .iter()
    .any(|p| c.contains(p));
    optional || leave_unset || may_be_empty
}

/// The comment directly above each assignment in an env template, as a
/// description: one line, right above, not part of a longer comment block,
/// not a section heading and not a commented-out assignment.
pub(crate) fn template_comments(text: &str) -> HashMap<String, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut out = HashMap::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(name) = assignment_name(line) else {
            continue;
        };
        let Some(above) = i.checked_sub(1).map(|j| lines[j]) else {
            continue;
        };
        if !above.starts_with('#') {
            continue;
        }
        // A block of two or more comment lines is a section's prose, not
        // this variable's description. A heading above the one line is fine.
        if i >= 2 && lines[i - 2].starts_with('#') && !is_heading_line(lines[i - 2]) {
            continue;
        }
        if above.starts_with("##") {
            continue;
        }
        let text = above.trim_start_matches('#').trim();
        // evnx's own `(required)` marker is not a description.
        let text = text.strip_suffix("(required)").map_or(text, str::trim_end);
        if text.is_empty() || is_heading(text) || assignment_name(text).is_some() {
            continue;
        }
        out.insert(name.to_string(), text.to_string());
    }
    out
}

/// The suggestions a contract still has commented out, per `[vars.NAME]`:
/// a `# description = "…"` or `# format = "…"` line with a value, under that
/// table. Only these count for `spec check`'s note, so a contract written by
/// hand, or with hints off, is never asked to uncomment what it does not have.
pub(crate) fn pending(contract: &str) -> HashMap<String, Vec<&'static str>> {
    let mut out: HashMap<String, Vec<&'static str>> = HashMap::new();
    let mut table: Option<String> = None;
    for line in contract.lines().map(str::trim) {
        if line.starts_with('[') {
            table = vars_table(line);
            continue;
        }
        let Some(name) = &table else { continue };
        let Some(rest) = line.strip_prefix('#') else {
            continue;
        };
        let Some((key, value)) = rest.split_once('=') else {
            continue;
        };
        let field = match key.trim() {
            "description" => "description",
            "format" => "format",
            _ => continue,
        };
        let value = value.trim_start();
        let has_value = value
            .strip_prefix('"')
            .is_some_and(|v| !v.is_empty() && !v.starts_with('"'));
        if has_value {
            let fields = out.entry(name.clone()).or_default();
            if !fields.contains(&field) {
                fields.push(field);
            }
        }
    }
    out
}

/// `[vars.NAME]` or `[vars."dotted.name"]`: the name.
fn vars_table(line: &str) -> Option<String> {
    let inner = line.strip_prefix("[vars.")?;
    let inner = inner[..inner.rfind(']')?].trim();
    match inner.strip_prefix('"') {
        Some(q) => Some(q.strip_suffix('"')?.replace("\\\"", "\"")),
        None => Some(inner.to_string()),
    }
}

/// `NAME=…` or `export NAME=…`: the name.
fn assignment_name(line: &str) -> Option<&str> {
    let line = line.strip_prefix("export ").unwrap_or(line).trim_start();
    let (name, _) = line.split_once('=')?;
    let name = name.trim_end();
    let mut chars = name.chars();
    let first = chars.next()?;
    ((first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-'))
    .then_some(name)
}

/// A whole comment line that is a heading: `# ── Database ──`, `## Mail`.
fn is_heading_line(line: &str) -> bool {
    line.starts_with("##") || is_heading(line.trim_start_matches('#').trim())
}

/// `── Database ──`, `=== Cache ===`, `--- Mail ---`.
fn is_heading(text: &str) -> bool {
    text.contains(['─', '━', '═', '—'])
        || ["===", "---", "***", "###"]
            .iter()
            .any(|run| text.contains(run))
}

/// The hint lines for a table whose real fields are `spec`.
pub(crate) fn render(spec: &VarSpec, hints: &Hints, toml_string: fn(&str) -> String) -> String {
    let mut s = String::new();
    if spec.description.is_none() {
        match &hints.description {
            Some((text, from)) => s.push_str(&line("description", &toml_string(text), from)),
            None => s.push_str("# description = \"\"\n"),
        }
    }
    if spec.format.is_none() {
        match &hints.format {
            Some((f, why)) => {
                s.push_str(&line("format", &toml_string(&format_value(f)), why));
            }
            None => s.push_str(&padded(
                "# format =",
                "url | int | port | bool | email | regex:<pattern>",
            )),
        }
    }
    if spec.secret != Some(true) {
        s.push_str(&line("secret", "true", "leave out to let scan decide"));
    }
    if spec.environments.is_none() {
        s.push_str(&line(
            "environments",
            "[\"production\"]",
            "leave out: every environment",
        ));
    }
    s
}

/// The value `format =` takes for `f`.
pub(crate) fn format_value(f: &Format) -> String {
    match f {
        Format::Url => "url".into(),
        Format::Int => "int".into(),
        Format::Port => "port".into(),
        Format::Bool => "bool".into(),
        Format::Email => "email".into(),
        Format::Pattern(re) => format!("regex:{}", re.as_str()),
    }
}

fn line(key: &str, value: &str, note: &str) -> String {
    padded(&format!("# {key} = {value}"), note)
}

/// The notes line up in one column when the suggestion is short enough.
const NOTE_COLUMN: usize = 43;

fn padded(left: &str, note: &str) -> String {
    let width = left.chars().count();
    let pad = if width + 2 <= NOTE_COLUMN {
        NOTE_COLUMN - width
    } else {
        2
    };
    format!("{left}{}# {note}\n", " ".repeat(pad))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DOGF-3 (D-K6): kenly-web's demo-mode comment heads two lines; a blank
    /// line or another comment ends the run.
    #[test]
    fn dogf3_a_comment_saying_optional_marks_its_group() {
        let t = "VITE_API_URL=https://api.kenly.dev\n\
                 # Leave these unset to run the admin in demo mode\n\
                 VITE_SUPABASE_URL=\nVITE_SUPABASE_PUBLISHABLE_KEY=\n\n\
                 VITE_SENTRY_DSN=\n\
                 # Optional: the Plausible domain\nPLAUSIBLE_DOMAIN=\n\
                 # The database\nDATABASE_URL=\n";
        let mut got: Vec<_> = optional_by_comment(t).into_keys().collect();
        got.sort();
        assert_eq!(
            got,
            [
                "PLAUSIBLE_DOMAIN",
                "VITE_SUPABASE_PUBLISHABLE_KEY",
                "VITE_SUPABASE_URL"
            ]
        );
    }

    #[test]
    fn dogf3_which_comments_say_optional() {
        for c in [
            "Optional",
            "optional: the Plausible domain",
            "Leave these unset to run the admin in demo mode",
            "leave empty to disable uploads",
            "Can be empty",
        ] {
            assert!(says_optional(c), "{c}");
        }
        for c in ["The database", "Required", "Not optional", "Leave as is"] {
            assert!(!says_optional(c), "{c}");
        }
    }

    #[test]
    fn a_comment_directly_above_is_the_description() {
        let c = template_comments(
            "# Postgres connection\nDATABASE_URL=\n\n# Port the API listens on\nexport PORT=8000\n",
        );
        assert_eq!(c["DATABASE_URL"], "Postgres connection");
        assert_eq!(c["PORT"], "Port the API listens on");
    }

    #[test]
    fn a_byte_order_mark_does_not_hide_the_first_comment() {
        let c = template_comments("\u{feff}# Main DB\nDATABASE_URL=postgres://localhost/db\n");
        assert_eq!(c["DATABASE_URL"], "Main DB");
    }

    #[test]
    fn pending_counts_only_commented_lines_with_a_value_under_their_table() {
        let p = pending(
            "# description = \"top\"\n\
             [vars.A]\nrequired = true\n# description = \"The A\"\n# format = \"url\"  # why\n\
             [vars.\"b.c\"]\n# description = \"\"\n# format =                 # url | int\n\
             [spec]\n# format = \"url\"\n",
        );
        assert_eq!(p.len(), 1, "{p:?}");
        assert_eq!(p["A"], vec!["description", "format"]);
    }

    #[test]
    fn a_heading_above_the_comment_does_not_hide_it() {
        let c = template_comments("# ── Database ──\n# Postgres connection\nDATABASE_URL=\n");
        assert_eq!(c["DATABASE_URL"], "Postgres connection");
    }

    #[test]
    fn headings_blocks_blank_lines_and_commented_assignments_are_not() {
        let c = template_comments(
            "# ── Database ──\nDB_HOST=\n\
             # first line\n# second line\nDB_PORT=5432\n\
             # Cache\n\nREDIS_URL=\n\
             # API_KEY=\nAPI_SECRET=\n\
             ## Mail\nSMTP_HOST=\n\
             # === Queue ===\nQUEUE=\n",
        );
        assert!(c.is_empty(), "{c:?}");
    }

    #[test]
    fn a_format_is_suggested_from_the_name_or_a_failing_sample() {
        assert_eq!(suggested_format("DATABASE_URL", "").unwrap().0, Format::Url);
        assert_eq!(suggested_format("SMTP_PORT", "").unwrap().0, Format::Port);
        assert_eq!(
            suggested_format("ADMIN_EMAIL", "").unwrap().0,
            Format::Email
        );
        assert_eq!(
            suggested_format("ENABLE_CACHE", "").unwrap().0,
            Format::Bool
        );
        assert!(suggested_format("APP_NAME", "").is_none());
        // Inference already set it: no hint.
        assert!(suggested_format("PORT", "8000").is_none());
        let (f, why) = suggested_format("PORT", "0").unwrap();
        assert_eq!(f, Format::Port);
        assert!(why.starts_with("left out"), "{why}");
    }
}
