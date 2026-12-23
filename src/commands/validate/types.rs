//! Shared types for validation module

use serde::{Deserialize, Serialize};

/// Serialised as [`IssueType::as_str`]; a test holds the two equal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueType {
    MissingVariable,
    ExtraVariable,
    PlaceholderValue,
    BooleanTrap,
    WeakSecret,
    LocalhostInDocker,
    InvalidUrl,
    InvalidPort,
    InvalidEmail,
    /// A value that does not match the format its `[vars]` entry declares.
    FormatMismatch,
    /// The same key assigned more than once in one file.
    DuplicateKey,
    /// A key under `[vars.X]` evnx does not understand — usually a typo that
    /// leaves the variable's contract other than its author meant (I-187).
    UnknownSpecKey,
    /// An `environments` name that matches no environment here, or a file
    /// named close to a listed one: the variable's requirement silently stops
    /// applying (I-042).
    UnknownEnvironment,
    /// The env file is not covered by `.gitignore`: `git add .` takes it
    /// (D-27, DEC-VA1). A warning.
    EnvNotIgnored,
    /// The env file is already tracked by git: its values are in the history
    /// (D-27, DEC-VA1). An error.
    EnvTracked,
    /// A line this project's readers (Docker Compose, python-dotenv, Node
    /// dotenv) read differently from evnx (RM-04). A warning, never fixable:
    /// fixing it would choose a reader for the user.
    ReaderMismatch,
    /// A carriage return that ends no CRLF line (B2 P0.5): evnx and Compose
    /// keep it in the value, python-dotenv and Node dotenv split the line there.
    /// A warning, never fixable: which reading was meant is the author's call.
    LoneCarriageReturn,
    /// A NUL byte in a value (B2 P0.6). An error: no process can receive it,
    /// so the file already fails wherever it is loaded.
    NulByte,
    /// A bare `$NAME` naming a variable assigned only below it (D10, 0.13.0).
    /// Expansion runs top to bottom, so it is kept as written, where 0.12.0
    /// substituted the value from below. A warning: the value changed silently.
    ForwardReference,
    /// A name a shell cannot `export`, such as `spring.datasource.url` (D12,
    /// 0.13.0). The parser reads it, as Docker Compose does, and a process
    /// receives it; `source`, `export` and `convert --to shell` cannot. A
    /// warning, never fixable: renaming it is the author's call.
    NotShellName,
    /// A name some environment files hold and others lack (N14-12). A warning:
    /// environments legitimately differ, and the contract can say where.
    PartialPresence,
    /// A secret-shaped value under a browser-exposed prefix (`VITE_`,
    /// `NEXT_PUBLIC_`, …): the bundler ships it to every visitor (F14-5). An
    /// error; a secret-like name there with any other value is
    /// [`PublicSecretName`](Self::PublicSecretName).
    PublicSecret,
    /// A secret-like name under a browser-exposed prefix, whatever its value.
    /// A warning, and a type of its own so that turning it off leaves the
    /// error for a real secret value in place.
    PublicSecretName,
    /// The contract says `secret = false`, but the value has a strong secret
    /// shape (DOGF-2). A warning: the contract wins, the safety net stays.
    ContractSecretMismatch,
}

impl IssueType {
    /// Every type, in the order `--ignore`'s error lists them.
    pub const ALL: [IssueType; 24] = [
        IssueType::MissingVariable,
        IssueType::ExtraVariable,
        IssueType::PlaceholderValue,
        IssueType::BooleanTrap,
        IssueType::WeakSecret,
        IssueType::LocalhostInDocker,
        IssueType::InvalidUrl,
        IssueType::InvalidPort,
        IssueType::InvalidEmail,
        IssueType::FormatMismatch,
        IssueType::DuplicateKey,
        IssueType::UnknownSpecKey,
        IssueType::UnknownEnvironment,
        IssueType::EnvNotIgnored,
        IssueType::EnvTracked,
        IssueType::ReaderMismatch,
        IssueType::LoneCarriageReturn,
        IssueType::NulByte,
        IssueType::ForwardReference,
        IssueType::NotShellName,
        IssueType::PartialPresence,
        IssueType::PublicSecret,
        IssueType::PublicSecretName,
        IssueType::ContractSecretMismatch,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            IssueType::MissingVariable => "missing_variable",
            IssueType::ExtraVariable => "extra_variable",
            IssueType::PlaceholderValue => "placeholder_value",
            IssueType::BooleanTrap => "boolean_trap",
            IssueType::WeakSecret => "weak_secret",
            IssueType::LocalhostInDocker => "localhost_in_docker",
            IssueType::DuplicateKey => "duplicate_key",
            IssueType::InvalidUrl => "invalid_url",
            IssueType::InvalidPort => "invalid_port",
            IssueType::InvalidEmail => "invalid_email",
            IssueType::FormatMismatch => "format_mismatch",
            IssueType::UnknownSpecKey => "unknown_spec_key",
            IssueType::UnknownEnvironment => "unknown_environment",
            IssueType::EnvNotIgnored => "env_not_ignored",
            IssueType::EnvTracked => "env_tracked",
            IssueType::ReaderMismatch => "reader_mismatch",
            IssueType::LoneCarriageReturn => "lone_carriage_return",
            IssueType::NulByte => "nul_byte",
            IssueType::ForwardReference => "forward_reference",
            IssueType::NotShellName => "not_shell_name",
            IssueType::PartialPresence => "partial_presence",
            IssueType::PublicSecret => "public_secret",
            IssueType::PublicSecretName => "public_secret_name",
            IssueType::ContractSecretMismatch => "contract_secret_mismatch",
        }
    }
}

/// How serious a finding is: `"error"` or `"warning"` in JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Issue {
    pub severity: Severity,
    #[serde(rename = "type")]
    pub issue_type: IssueType,
    pub variable: String,
    pub message: String,
    pub location: String,
    pub suggestion: Option<String>,
    pub auto_fixable: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FixApplied {
    pub variable: String,
    pub action: String,
    /// The value that was replaced — **only when printing it is harmless**.
    ///
    /// `None` with `old_value_withheld == false` means there was no previous
    /// value: the variable was added, not repaired.
    pub old_value: Option<String>,
    /// `true` when there *was* a previous value and evnx declined to repeat it.
    ///
    /// ⛔ The redaction lives on the struct rather than in the pretty printer
    /// because `--format json` serialises this type verbatim. A printer-side
    /// mask would have left `evnx validate --fix --rotate-weak-secrets
    /// --format json` piping the old credential into whatever read it.
    ///
    /// The replaced value is in `.env.bak`, which is the right place for it:
    /// one file, 0600, not a terminal scrollback or a CI log.
    #[serde(default)]
    pub old_value_withheld: bool,
    /// What was written, **as a report may show it** (WP-17): `(empty)`, a
    /// placeholder as it is, any other value masked, and nothing for a
    /// generated one. ⛔ Never serialised, and never the value itself: the
    /// fixer keeps that in the map it writes, so a report (and its `Debug`)
    /// cannot hold a secret. A report says how long the new value is
    /// ([`new_length`](Self::new_length)), not what it is.
    #[serde(skip, default)]
    pub new_shown: String,
    /// Whether the written value is a placeholder the user must replace
    /// (decides "Fixed" against "Needs your input", I-037).
    #[serde(skip, default)]
    pub placeholder: bool,
    /// Characters in the value that was written.
    #[serde(default)]
    pub new_length: usize,
    /// Whether evnx made the value up (a random secret), so the report names
    /// its length and nothing else.
    #[serde(skip, default)]
    pub generated: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Summary {
    pub errors: usize,
    pub warnings: usize,
    pub style: usize,
    /// Repairs that are complete: `fixed`'s length.
    pub fixed_count: usize,
    /// Variables `--fix` added with a placeholder: `needs_input`'s length.
    #[serde(default)]
    pub needs_input: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ValidationResult {
    pub status: String,
    /// `--fix --dry-run`: `fixed` and `needs_input` are what `--fix` would do,
    /// and everything else describes the file as it stands — nothing was
    /// written.
    #[serde(default)]
    pub dry_run: bool,
    pub required_present: usize,
    pub required_total: usize,
    pub issues: Vec<Issue>,
    /// Repairs `--fix` completed.
    pub fixed: Vec<FixApplied>,
    /// ⚠️ Not repairs (I-037): variables `--fix` added with a placeholder,
    /// because evnx cannot invent their values. Each still has its
    /// `placeholder_value` finding in `issues`, so `status`, the error count
    /// and the exit code agree until someone fills it in.
    #[serde(default)]
    pub needs_input: Vec<FixApplied>,
    pub summary: Summary,
}

#[derive(Debug, Clone)]
pub struct ValidationConfig {
    pub strict: bool,
    pub fix: bool,
    /// `--rotate-weak-secrets`: let `--fix` replace a weak secret that holds a
    /// **real value**, not only a placeholder.
    ///
    /// ⛔ Off by default, and that default is the whole of S1. See the flag's
    /// own documentation in `cli.rs`.
    pub rotate_weak_secrets: bool,
    /// The URL, port and email checks by variable name. On by default (as
    /// warnings); `--no-formats` or `[validate] validate_formats = false`
    /// turn them off.
    pub validate_formats: bool,
    /// `--fix --dry-run`: work the fixes out, write nothing.
    pub dry_run: bool,
    /// Issue types the caller asked to suppress, from `--ignore`.
    pub ignore_issues: std::collections::HashSet<String>,
}

impl Default for ValidationConfig {
    fn default() -> Self {
        Self {
            strict: false,
            fix: false,
            rotate_weak_secrets: false,
            validate_formats: true,
            dry_run: false,
            ignore_issues: Default::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// JSON, `--ignore` and the docs all use `as_str`; serde must agree (B2 P2).
    #[test]
    fn p2_issue_types_serialise_as_their_names() {
        for t in IssueType::ALL {
            assert_eq!(serde_json::to_value(t).unwrap(), t.as_str());
        }
        assert_eq!(serde_json::to_value(Severity::Warning).unwrap(), "warning");
    }
}
