//! CLI argument parsing for evnx.
//!
//! Uses clap derive macros for type-safe argument handling.

use crate::docs;

pub mod args;
pub mod exit_help;
pub mod groups;
pub mod removed;
use clap::{Args, Parser, Subcommand, ValueEnum};

// ─────────────────────────────────────────────────────────────
// AddTarget: Subcommands for `evnx add`
// ─────────────────────────────────────────────────────────────

/// Target for adding environment variables.
#[derive(Subcommand, Debug, Clone)]
pub enum AddTarget {
    /// Add variables for a service, infrastructure target or framework.
    ///
    /// Takes any id `evnx init --with` takes, aliases included: a service
    /// (postgresql, redis, stripe), an infrastructure target (vercel, docker)
    /// or a framework (nextjs). `add infra` is the same command.
    ///
    /// Example: evnx add service postgresql
    #[command(visible_alias = "infra")]
    Service {
        /// Catalogue id (e.g., "postgresql", "vercel"). `evnx add --list` lists
        /// them. Leave it out in a terminal to pick one.
        #[arg()]
        service: Option<String>,
    },

    /// Add variables for a framework.
    ///
    /// Framework ids are unique across languages, so `--language` is optional;
    /// when given it is checked.
    ///
    /// Example: evnx add framework nextjs
    Framework {
        /// Language id (e.g., "python", "javascript_typescript"). Optional.
        #[arg(long, short)]
        language: Option<String>,

        /// Framework id (e.g., "django", "nextjs", "axum_actix"). Leave it out
        /// in a terminal to pick one.
        #[arg()]
        framework: Option<String>,
    },

    /// Add variables from a stack blueprint (without overwriting existing).
    ///
    /// Example: evnx add blueprint t3_modern
    Blueprint {
        /// Blueprint id (e.g., "t3_modern", "rust_high_perf"). Leave it out in
        /// a terminal to pick one.
        #[arg()]
        blueprint: Option<String>,
    },

    /// Add your own variables: as arguments, or one prompt at a time.
    ///
    /// Examples:
    ///   evnx add custom API_URL=https://api.example.com DEBUG=false --yes
    ///   evnx add custom STRIPE_WEBHOOK_SECRET --desc "Stripe webhook signing secret" --required
    ///   evnx add custom GOOGLE_CREDENTIALS --from-file service-account.json --yes
    ///   evnx add custom            (asks for each variable)
    ///
    /// `--from-file PATH` (or `-` for standard input) reads one value from a
    /// file: a certificate, a key, a service-account JSON. It takes exactly one
    /// NAME and no `=value`. At most 64 KiB of text; a binary file needs
    /// `--base64`. The value is never printed: a dry run says its size.
    ///
    /// A name without `=value` gets a placeholder. When it looks like a secret
    /// (`*_SECRET`, `*_TOKEN`, `*_KEY`, `*_PASSWORD`, `*_PWD`, …) and there is a
    /// terminal, its value is asked for without echo instead. A value given as
    /// an argument lands in your shell history.
    #[command(
        verbatim_doc_comment,
        about = "Add your own variables: as arguments, or one prompt at a time"
    )]
    Custom {
        /// Variables, as `NAME=value` or `NAME`. None: ask one at a time.
        #[arg(value_name = "NAME[=VALUE]")]
        vars: Vec<String>,

        /// A description comment for every variable given.
        #[arg(long)]
        desc: Option<String>,

        /// A category for every variable given: Application, Security,
        /// Database, Authentication, Service or Other.
        #[arg(long)]
        category: Option<String>,

        /// Mark every variable given as required.
        #[arg(long)]
        required: bool,

        /// Mark every variable given as optional.
        ///
        /// With a `[vars]` contract in `.evnx.toml` this writes
        /// `required = false` for each name (what `add custom` declares by
        /// default; the flag says so). `.env.example` alone cannot say
        /// "optional": without a contract the variables are still added, and
        /// the run says how to make them optional (`evnx spec init`).
        #[arg(long, conflicts_with = "required")]
        optional: bool,

        #[command(flatten)]
        file: args::FromFileArgs,
    },

    /// Add many variables from one file: .env, .properties, INI, JSON, YAML, CSV or web.config.
    ///
    /// Names are made UPPER_SNAKE (`db.host` and `db-host` both become
    /// DB_HOST); nested JSON and YAML keys are joined with `__`. The values go
    /// to `.env`, and `.env.example` gets placeholders. A name `.env` already
    /// has is kept, and reported.
    ///
    /// Formats follow the extension, or --from: env, properties, ini, json,
    /// yaml, csv, web-config. YAML and JSON know a Kubernetes Secret (its
    /// base64 `data` is decoded), a docker-compose `environment:` and a GitHub
    /// Actions `env:`. A web.config gives its `<appSettings>` `add` entries
    /// (`clear` and `remove` applied). Reading standard input (`-`) needs
    /// --from.
    ///
    /// Two sources that make one name, an array, a binary value or a name that
    /// cannot be made valid are refused, and nothing is written; narrow the
    /// import with --only and --exclude. `--dry-run` prints the mapping from
    /// each source key to its name, and never a value.
    ///
    /// Examples:
    ///   evnx add import secrets.json --dry-run
    ///   evnx add import k8s-secret.yaml --yes
    ///   evnx add import compose.yaml --section web --env-name staging
    ///   cat settings.ini | evnx add import - --from ini --only 'DB_*'
    #[command(
        verbatim_doc_comment,
        about = "Add many variables from one file: .env, .properties, INI, JSON, YAML, CSV or web.config"
    )]
    Import {
        /// The file to read, or `-` for standard input.
        #[arg(value_name = "FILE|-")]
        file: String,

        /// The file's format, when its extension does not say (always needed
        /// for standard input).
        #[arg(long, value_name = "FORMAT", value_enum)]
        from: Option<args::ImportFormat>,

        /// Import one section only: an INI section, a top-level JSON or YAML
        /// key, a compose service or a GitHub Actions job. Its name is not
        /// part of the variable names.
        #[arg(long, value_name = "NAME")]
        section: Option<String>,

        /// Only names matching these globs (comma-separated or repeated).
        #[arg(long, value_name = "GLOB", value_delimiter = ',')]
        only: Vec<String>,

        /// Leave out names matching these globs (comma-separated or repeated).
        #[arg(long, value_name = "GLOB", value_delimiter = ',')]
        exclude: Vec<String>,
    },
}

// ------------------------------------
// sync related Enum and implementation
// -------------------------------------

/// Direction for sync operation
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum SyncDirection {
    /// Sync .env → .env.example (add new vars to template)
    #[default]
    Forward,
    /// Sync .env.example → .env (add missing vars to local env)
    Reverse,
}

impl std::fmt::Display for SyncDirection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SyncDirection::Forward => write!(f, "forward"),
            SyncDirection::Reverse => write!(f, "reverse"),
        }
    }
}

/// `evnx align`'s flags. A struct of their own, as `sync`'s are: clap builds
/// it in its own function, so the `Commands` parser's debug-build stack frame
/// does not grow with them (the unit tests that build the whole command tree
/// run on 2 MB threads; see CONTRIBUTING.md).
#[derive(Args, Debug)]
pub struct AlignArgs {
    /// The template whose layout every file follows. Without it, each file
    /// follows its own: `.env.<name>.example` for `.env.<name>` when there
    /// is one, else `[defaults] example`, else `.env.example`.
    #[arg(long, value_name = "FILE")]
    pub example: Option<String>,

    /// A file to align. Repeat for several: every one is checked before
    /// any is written. Defaults to `[defaults] env_name`, else `.env`.
    #[arg(long, value_name = "FILE")]
    pub env: Vec<String>,

    /// Align `.env.<NAME>`. Repeatable, and combines with --env.
    #[arg(long, value_name = "NAME")]
    pub env_name: Vec<String>,

    /// Show what would move, what is missing and what is extra; write nothing.
    #[arg(long, short = 'n')]
    pub dry_run: bool,

    /// Report alignment through the exit code; write nothing.
    ///
    ///   0  every file already has the template's layout (`evnx sync --check`
    ///      is what reports keys with no value)
    ///   1  a file is out of alignment
    ///   2  no verdict — a file is missing, will not parse, or is the
    ///      same file as another one named
    #[arg(long, verbatim_doc_comment)]
    pub check: bool,

    #[command(flatten)]
    pub output: args::OutputArgs,

    /// Keep no `.bak` copy of a file before replacing it.
    ///
    /// Without it, each changed file is kept as a private `.bak` (git-ignored,
    /// listed by `evnx history`, put back by `evnx undo`).
    #[arg(long)]
    pub no_backup: bool,

    /// With no env file, skip (exit 0) and say so.
    ///
    /// For pre-commit hooks: a fresh clone has a template and no `.env`, and
    /// a missing file is otherwise exit 2, which would block every new
    /// contributor's first commit. Not for CI, where a check that never ran
    /// must not pass.
    #[arg(long)]
    pub skip_without_env: bool,
}

/// Which side of the pair `sync` fills, named by what it writes.
///
/// A spelling of `--direction` that says the file instead of the arrow:
/// `--to example` is `--direction forward`, `--to env` is `--direction reverse`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SyncTo {
    /// Add the names `.env` has and the template lacks to the template (forward)
    Example,
    /// Add the names the template has and `.env` lacks to `.env` (reverse)
    Env,
}

impl From<SyncTo> for SyncDirection {
    fn from(to: SyncTo) -> Self {
        match to {
            SyncTo::Example => SyncDirection::Forward,
            SyncTo::Env => SyncDirection::Reverse,
        }
    }
}

/// Keep .env and .env.example in sync.
#[derive(Args, Debug)]
pub struct SyncArgs {
    #[command(flatten)]
    pub files: args::FileArgs,

    /// Which file to fill: forward (the default) adds to the template,
    /// reverse adds to `.env`.
    ///
    /// With only a template (a fresh clone), reverse creates `.env` from it.
    ///
    /// Leaving it out also decides how far `--check` looks. Without
    /// it the check is two-way, for a developer's own pair: a name only the
    /// template has is drift as well. Naming a direction makes the check
    /// one-way — only names the target lacks — which is how CI and the
    /// pre-commit hook ask: `evnx sync --check --direction forward`.
    #[arg(long, value_enum)]
    pub direction: Option<SyncDirection>,

    /// The file to fill: `example` is `--direction forward`, `env` is
    /// `--direction reverse`.
    ///
    /// Another spelling of `--direction`; give one or the other.
    #[arg(long, value_enum, conflicts_with = "direction")]
    pub to: Option<SyncTo>,

    #[command(flatten)]
    pub dry: args::DryRunArgs,

    /// Report whether the files are in step through the exit code.
    ///
    /// `validate` checks everything; `spec check` and `sync --check` are fast name-only checks for hooks.
    ///
    /// Implies --dry-run: nothing is ever written. This is the CI gate.
    ///
    ///   0  in sync
    ///   1  out of sync — the message names the command that fixes each side
    ///   2  no verdict — a file is missing or will not parse, the config is
    ///      wrong, or (forward) .env is empty beside a populated template
    ///
    /// Without --direction it looks both ways: names the template lacks, and
    /// names only the template has. With --direction it looks one way, as CI
    /// and the pre-commit hook should:
    ///
    ///   evnx sync --check --direction forward
    ///
    /// With no .env, the template is checked against the required `[vars]` in
    /// .evnx.toml. The three codes follow `diff` and `grep`. Plain --dry-run
    /// previews and always exits 0.
    #[arg(long, verbatim_doc_comment)]
    pub check: bool,

    #[command(flatten)]
    pub output: args::OutputArgs,

    #[command(flatten)]
    pub confirm: args::ConfirmArgs,

    /// With no `.env` and nothing else to compare, skip (exit 0) and say so.
    ///
    /// For pre-commit hooks: a fresh clone has a template and no `.env`, and a
    /// hook that exits 2 there blocks every new contributor's first commit.
    /// A contract (`[vars]` in `.evnx.toml`) is still checked. Forward only.
    ///
    /// Not for CI: without it, `--check` with nothing to compare exits 2, so
    /// a gate cannot pass on a check that never ran.
    #[arg(long)]
    pub skip_without_env: bool,

    /// A JSON file of placeholder rules: `patterns`, `default`, `allow_actual`.
    ///
    /// An unknown key is an error naming the accepted ones, so a misspelt
    /// setting cannot be silently off.
    #[arg(long, value_name = "PATH")]
    pub template_config: Option<std::path::PathBuf>,

    /// Remove from the template the names that no environment file has.
    ///
    /// Compares the template with `.env` and every `.env.<NAME>`, lists what
    /// goes, and asks. A name declared in `.evnx.toml [vars]` is kept. Only the
    /// template is written (git holds its history; no `.bak`). Refused when no
    /// environment file exists or all are empty.
    ///
    /// Works on its own: it cannot be combined with the options that pick
    /// one environment file or another mode (env, env-name, direction, check,
    /// format, json, to, skip-without-env, template-config,
    /// naming-policy). Use --example for another template and --dry-run to
    /// preview.
    ///
    ///   0  pruned, nothing to prune, or a dry run
    ///   2  refused (no environment file, a file it cannot read, changed
    ///      while running)
    ///   4  you answered no, or no terminal without --yes
    #[arg(
        long,
        verbatim_doc_comment,
        conflicts_with_all = [
            "env", "env_name", "direction", "to", "check", "format", "json",
            "skip_without_env", "template_config", "naming_policy",
        ]
    )]
    pub prune: bool,

    /// What to do with a name that is not UPPER_SNAKE_CASE.
    ///
    /// Defaults to `[sync] naming_policy` in .evnx.toml, else `warn`. `error`
    /// stops the run with no verdict (exit 2), in every mode.
    #[arg(long, value_enum)]
    pub naming_policy: Option<NamingPolicy>,
}

/// Policy for handling non-standard environment variable names
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum, Default)]
pub enum NamingPolicy {
    /// Warn but continue (default)
    #[default]
    Warn,
    /// Treat non-standard names as errors
    Error,
    /// Ignore naming conventions entirely
    Ignore,
}

impl NamingPolicy {
    /// `[sync] naming_policy` from `.evnx.toml`: a value the flag accepts, or
    /// an error naming them (I-121, DEC-S11). The shared rule for a value from
    /// a fixed list, as `[validate] fail_on` uses.
    ///
    /// An unknown value used to fall through to `warn` without a word, so
    /// `naming_policy = "eror"` switched off the protection it was written to
    /// turn on.
    pub fn from_config(value: &str) -> anyhow::Result<Self> {
        crate::core::args::one_of(
            "naming policy",
            value,
            &[
                ("warn", Self::Warn),
                ("error", Self::Error),
                ("ignore", Self::Ignore),
            ],
            &["warn", "error", "ignore"],
        )
    }
}

// ─────────────────────────────────────────────────────────────
// MigrateOptions: flattened struct for the Migrate subcommand
//
// Extracted from the inline variant fields so the Commands enum
// variant becomes Migrate(Box<MigrateOptions>) — a single pointer
// (~8 bytes) instead of ~435 bytes inline, eliminating the
// large_enum_variant clippy warning without boxing individual fields.
// ─────────────────────────────────────────────────────────────

/// Where `evnx migrate` reads from.
#[cfg(feature = "migrate")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum MigrateSource {
    EnvFile,
    Environment,
}

#[cfg(feature = "migrate")]
impl MigrateSource {
    /// The identifier `commands::migrate` keys on.
    pub fn slug(self) -> &'static str {
        match self {
            Self::EnvFile => "env-file",
            Self::Environment => "environment",
        }
    }
}

/// Where `evnx migrate` sends the secrets.
#[cfg(feature = "migrate")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum MigrateTarget {
    Github,
    #[value(aliases = ["aws-secrets", "aws"])]
    AwsSecretsManager,
    Doppler,
    Infisical,
    #[value(aliases = ["gcp-secrets", "gcp"])]
    GcpSecretManager,
    #[value(aliases = ["azure", "azure-key-vault"])]
    AzureKeyvault,
    Vercel,
    Heroku,
    Railway,
    Modal,
}

#[cfg(feature = "migrate")]
impl MigrateTarget {
    /// The identifier `commands::migrate::destinations` keys on.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Github => "github",
            Self::AwsSecretsManager => "aws-secrets-manager",
            Self::Doppler => "doppler",
            Self::Infisical => "infisical",
            Self::GcpSecretManager => "gcp-secret-manager",
            Self::AzureKeyvault => "azure-keyvault",
            Self::Vercel => "vercel",
            Self::Heroku => "heroku",
            Self::Railway => "railway",
            Self::Modal => "modal",
        }
    }
}

#[cfg(feature = "migrate")]
#[derive(Args, Debug)]
pub struct MigrateOptions {
    // ── Source ────────────────────────────────────────────────────────────────
    /// Source system: `env-file` or `environment`
    ///
    /// Without --from it is `env-file`. Only a bare `evnx migrate` in a terminal,
    /// with no `--to` either, asks.
    /// `environment` requires `--include`: a shell's or CI job's environment holds
    /// tokens you did not mean to send. evnx lists the names it will send.
    #[arg(long, value_enum)]
    pub from: Option<MigrateSource>,

    #[command(flatten)]
    pub files: args::EnvArgs,

    // ── Destination ───────────────────────────────────────────────────────────
    /// Destination system: github | aws-secrets-manager | doppler | infisical |
    /// gcp-secret-manager | azure-keyvault | vercel | heroku | railway
    /// (experimental) | modal
    ///
    /// `github` and `modal` upload; the others print the commands to run.
    ///
    /// The names `convert --to` takes work too: aws and aws-secrets for
    /// aws-secrets-manager, gcp and gcp-secrets for gcp-secret-manager, azure
    /// for azure-keyvault.
    #[arg(long, value_enum)]
    pub to: Option<MigrateTarget>,

    // ── Behaviour ─────────────────────────────────────────────────────────────
    #[command(flatten)]
    pub dry_run: args::DryRunArgs,

    /// Write only the commands to stdout, with the real values; everything
    /// else goes to stderr.
    ///
    /// `evnx migrate --to heroku --heroku-app my-app --print-only | sh` runs
    /// them. In a terminal, without --print-only or --output, the values are
    /// shown as `<hidden>`; when stdout is not a terminal (a pipe, a file) and
    /// neither flag is given, the real values are printed, so pipelines keep
    /// working. Not for github, which uploads instead of printing.
    #[arg(long, conflicts_with_all = ["dry_run", "output"])]
    pub print_only: bool,

    /// Write the commands, with the real values, to FILE (mode 0600).
    ///
    /// `evnx migrate --to gcp-secret-manager --project p -o upload.sh` saves a
    /// script you can read, then run. An existing FILE is refused without
    /// --force. Not for github, which uploads instead of printing.
    #[arg(long, short = 'o', value_name = "FILE", conflicts_with = "dry_run")]
    pub output: Option<String>,

    /// Replace FILE when it already exists (with --output).
    #[arg(long, requires = "output")]
    pub force: bool,

    /// Add the --output file to .gitignore without asking (no prompt).
    #[arg(long, requires = "output", conflicts_with = "no_gitignore")]
    pub gitignore: bool,

    /// Skip the .gitignore check for the --output file.
    #[arg(long, requires = "output", conflicts_with = "gitignore")]
    pub no_gitignore: bool,

    /// Skip secrets that already exist at the destination
    #[arg(long)]
    pub skip_existing: bool,

    /// Overwrite secrets that already exist without prompting
    ///
    /// For `--to vercel` the printed commands carry `--force`, so Vercel
    /// replaces a variable that exists. Without it Vercel refuses to.
    #[arg(long)]
    pub overwrite: bool,

    #[command(flatten)]
    pub confirm: args::ConfirmArgs,

    // ── Filtering / key transforms ────────────────────────────────────────────
    /// Comma-separated glob patterns — only migrate matching keys.
    /// Example: --include "DB_*,AWS_*"
    #[arg(long, value_delimiter = ',')]
    pub include: Option<Vec<String>>,

    /// Comma-separated glob patterns — skip matching keys.
    /// Example: --exclude "*_LOCAL,*_TEST"
    #[arg(long, value_delimiter = ',')]
    pub exclude: Option<Vec<String>>,

    /// Strip this prefix from key names before uploading.
    /// Example: --strip-prefix "APP_"  →  APP_DB_URL becomes DB_URL
    #[arg(long)]
    pub strip_prefix: Option<String>,

    /// Add this prefix to key names before uploading.
    /// Example: --add-prefix "PROD_"
    #[arg(long)]
    pub add_prefix: Option<String>,

    /// When two names become one, keep the last value.
    ///
    /// `--strip-prefix` and `--add-prefix` can merge names (`API_X` and `X`
    /// under `--strip-prefix API_`), and Azure Key Vault and GitHub ignore case.
    /// Without this flag that is an error naming both, exit 2.
    #[arg(long)]
    pub allow_collisions: bool,

    // ── GitHub Actions ────────────────────────────────────────────────────────
    /// GitHub repository in owner/repo format
    #[arg(long)]
    pub repo: Option<String>,

    // ⛔ `hide_env_values` is not optional here, and this note is a `//` comment
    // rather than a `///` one **on purpose**: clap renders doc comments into
    // `--help`, so an explanation that quotes the leak reproduces it.
    //
    // By default clap prints the *current value* of an `env =` fallback. With
    // GITHUB_TOKEN exported — which is exactly how CI runs — `evnx migrate
    // --help` printed `[env: GITHUB_TOKEN=<the real token>]`. With this set it
    // prints `[env: GITHUB_TOKEN]`, so the variable stays discoverable and its
    // value does not.
    //
    // ⚠️ Passing the token as `--github-token` also puts it in argv, visible in
    // `ps` and in shell history (I-108). evnx warns when the flag is used, which
    // is why there is no `env = "GITHUB_TOKEN"` here any more: with it, clap
    // filled this field from the variable too, and a warning could not tell a
    // typed token from an exported one. The registry reads GITHUB_TOKEN itself.
    // That also retires the `hide_env_values` guard: nothing here can print the
    // variable's value now.
    /// GitHub token. Prefer exporting GITHUB_TOKEN: evnx reads it when this flag
    /// is absent, and a flag value lands in shell history
    #[arg(long, hide = true)]
    pub github_token: Option<String>,

    // ── AWS Secrets Manager ───────────────────────────────────────────────────
    /// AWS Secrets Manager secret name, e.g. prod/myapp/config
    #[arg(long)]
    pub secret_name: Option<String>,

    /// AWS CLI named profile
    #[arg(long)]
    pub aws_profile: Option<String>,

    // ── Doppler / Infisical ───────────────────────────────────────────────────
    /// Doppler project, Infisical project ID, or GCP project ID (required for
    /// gcp-secret-manager)
    #[arg(long)]
    pub project: Option<String>,

    /// Doppler config name (dev / staging / prd)
    #[arg(long)]
    pub doppler_config: Option<String>,

    /// Infisical environment name (dev / staging / prod)
    #[arg(long)]
    pub infisical_env: Option<String>,

    // ── Azure Key Vault ───────────────────────────────────────────────────────
    /// Azure Key Vault name
    #[arg(long)]
    pub vault_name: Option<String>,

    // ── Heroku ────────────────────────────────────────────────────────────────
    /// Heroku application name
    #[arg(long)]
    pub heroku_app: Option<String>,

    // ── Vercel ────────────────────────────────────────────────────────────────
    /// Vercel project ID or name (default: the linked project)
    #[arg(long)]
    pub vercel_project: Option<String>,

    // ── Railway ───────────────────────────────────────────────────────────────
    /// Railway project ID (default: the linked project). Needs
    /// --railway-environment, as Railway does
    #[arg(long)]
    pub railway_project: Option<String>,

    /// Railway environment, e.g. production
    #[arg(long)]
    pub railway_environment: Option<String>,

    /// Railway service (default: the linked service, or the project's only one)
    #[arg(long)]
    pub railway_service: Option<String>,

    // ── Modal ─────────────────────────────────────────────────────────────────
    /// Modal Secret to create (default: every one under [targets.modal])
    ///
    /// evnx runs `modal secret create` with the values in a private temporary
    /// file, never on its command line. A Secret that exists is replaced only
    /// with --overwrite, and then whole: a name not sent is gone from it.
    #[arg(long, value_name = "NAME")]
    pub modal_secret: Option<String>,

    /// Modal environment (default: [targets.modal], then Modal's active one)
    #[arg(long, value_name = "ENV")]
    pub modal_env: Option<String>,

    /// Profile in ~/.modal.toml (default: [targets.modal], then the active one)
    #[arg(long, value_name = "PROFILE")]
    pub modal_profile: Option<String>,

    /// Send to Modal without checking the variables first, as `evnx validate`
    /// would.
    #[arg(long)]
    pub no_validate: bool,
}

// ─────────────────────────────────────────────────────────────
// platform: diff, pull and push against a hosting platform
// ─────────────────────────────────────────────────────────────

/// Subcommands for `evnx platform`.
#[cfg(feature = "net")]
#[derive(Subcommand, Debug)]
pub enum PlatformCommands {
    /// Say whether a Modal Secret holds what the env file has now.
    ///
    /// Modal never returns a value, so evnx compares the file with its own
    /// record of the last `evnx migrate --to modal` from this machine
    /// (`.evnx/targets.json`: names and keyed digests, never a value), and asks
    /// Modal which Secrets exist. A change made in Modal's dashboard, or a push
    /// from another machine, is not seen.
    #[command(after_help = "\
Examples:
  evnx platform status --modal                     every Secret under [targets.modal]
  evnx platform status --modal --target my-app     one of them
  evnx platform status --modal --format json       names and states, never a value

Full guide: https://docs.evnx.dev/cli/commands/platform")]
    Status(PlatformStatusArgs),

    /// Show what differs between a local .env and a Vercel environment.
    ///
    /// Prints keys, types and actions, never a value. A Config variable's value
    /// is compared; a Secret's cannot be (Vercel never returns it), so one that
    /// exists on both sides is shown as `= present` (write-only, not compared)
    /// and is not a difference. --strict counts it as one.
    ///
    #[command(after_help = "\
Examples:
  evnx platform diff --to vercel                         .env.development (or .env) vs development
  evnx platform diff --to vercel --target production   .env.production (or .env) vs production
  evnx platform diff --to vercel --format json           machine-readable: keys and actions only
  evnx platform diff --to vercel --strict                a Secret on both sides counts as a difference
  evnx platform diff --to vercel --project prj_123 --team team_456 --token-file ~/.vercel-token

Legend: + create (local only)   ~ update (on both sides)   = unchanged
        = present (a Secret on both sides: write-only, not compared; a difference only with --strict)
        ! remote only (Vercel has it, the file does not)   ! type differs (not changed)

Full guide: https://docs.evnx.dev/cli/commands/platform")]
    Diff(PlatformDiffArgs),

    /// Write Vercel's readable values into the local file.
    ///
    /// Config values are written: an existing line keeps its place, its comments
    /// and its formatting; a new key goes at the end. A Secret is write-only on
    /// Vercel, so it cannot be fetched: a key that already has a local value
    /// keeps it, and one the file lacks is written as `KEY=` and listed. Keys only
    /// the local file has are kept.
    ///
    /// Shows what will change (never a value) and asks first. The replaced file is
    /// kept as a .bak copy. Without a terminal, --yes is required.
    /// --dry-run shows the plan and writes nothing.
    ///
    /// After a pull, `.evnx/platform/vercel.json` records each variable's id,
    /// targets, type and updatedAt. It holds no values and no hashes.
    #[command(after_help = "\
Examples:
  evnx platform pull --to vercel --dry-run               what would change, nothing written
  evnx platform pull --to vercel                         update .env.development (or .env), after asking
  evnx platform pull --to vercel --target preview --yes   no question (CI)
  evnx platform pull --to vercel --env .env.local        write a file of your choice

Full guide: https://docs.evnx.dev/cli/commands/platform")]
    Pull(PlatformPullArgs),

    /// Create and update Vercel variables from the local file.
    ///
    /// Shows the plan (never a value) and asks first. A key Vercel lacks is
    /// created (a Secret or Config by the same rule `migrate` uses; a public
    /// prefix such as NEXT_PUBLIC_ is always Config; --type overrides the rest).
    /// A Config whose value differs is updated. A Secret already on Vercel
    /// cannot be compared, so it counts as an update; --only-new skips those.
    /// An existing variable keeps its type. Keys only Vercel has are kept; with --prune they are deleted (a variable shared with other environments only loses this one).
    ///
    /// Never an upsert: a variable shared with other environments is split, so
    /// only this environment changes. A key with an empty value is not pushed.
    ///
    /// Before writing, each variable is checked against `.evnx/platform/vercel.json`
    /// (written by `pull` and `push`). If Vercel changed it since, evnx asks:
    /// stop, leave it, or replace it. In CI, --on-conflict answers; without it
    /// nothing is written and the exit code is 14. Without a terminal, --yes is
    /// required.
    /// When Vercel refused some variables the exit code is 1 (the rest stays
    /// applied). --dry-run shows the plan and sends nothing.
    #[command(after_help = "Examples:
  evnx platform push --to vercel --dry-run                   the plan, nothing sent
  evnx platform push --to vercel                             .env.development (or .env), after asking
  evnx platform push --to vercel --target production --yes   no question (CI)
  evnx platform push --to vercel --only-new                  create new keys, leave existing secrets alone
  evnx platform push --to vercel --type secret               new keys become secrets (public prefixes stay config)
  evnx platform push --to vercel --yes --on-conflict skip    CI: leave what changed on Vercel, send the rest

Legend: + create   ~ update   = unchanged   - skipped (empty value)   ! conflict (changed on Vercel, not sent)
        ! type differs (not changed)   ! remote only (kept unless --prune)

Full guide: https://docs.evnx.dev/cli/commands/platform")]
    Push(PlatformPushArgs),
}

/// What every `platform` subcommand needs to find its project, token and file.
#[cfg(feature = "net")]
#[derive(Args, Debug, Clone)]
pub struct PlatformCommon {
    /// The platform to talk to. Only `vercel` for now.
    #[arg(long, value_enum, value_name = "PLATFORM")]
    pub to: crate::platform::Platform,

    /// Vercel project id (`prj_…`) or name.
    ///
    /// Otherwise VERCEL_PROJECT_ID, then `.vercel/project.json` (`vercel link`).
    #[arg(long, value_name = "ID")]
    pub project: Option<String>,

    /// Vercel team id (`team_…`) or slug, for a team's project.
    ///
    /// Otherwise VERCEL_ORG_ID, then the `orgId` in `.vercel/project.json` when
    /// the project came from there too.
    #[arg(long, value_name = "ID")]
    pub team: Option<String>,

    /// Read the Vercel token from this file (only the token, one line).
    ///
    /// Otherwise VERCEL_TOKEN. There is no `--token <value>` flag: it would land
    /// in shell history.
    #[arg(long, value_name = "PATH")]
    pub token_file: Option<std::path::PathBuf>,

    /// The Vercel environment (Vercel calls it the target): `production`,
    /// `preview`, `development` (default), or the slug of a custom environment.
    ///
    /// A custom environment is looked up in the project
    /// (`GET /v9/projects/<id>/custom-environments`); its variables are the
    /// entries whose `customEnvironmentIds` include it, and a new one is created
    /// with `customEnvironmentIds` and no `target`. Also picks the local file:
    /// `.env.<environment>` when it exists, else `.env`, as `cloud push` does. The
    /// file used is always printed.
    #[arg(
        long,
        value_name = "ENV",
        value_parser = crate::platform::vercel::plan::Environment::parse
    )]
    pub target: Option<crate::platform::vercel::plan::Environment>,

    /// A preview branch: work on the variables for this git branch only.
    ///
    /// Only with `--target preview` (anything else exits 2). A key with an
    /// entry for the branch uses it; a key without one falls back to its
    /// all-branches preview entry, read-only and labelled in the plan, and a
    /// push that must change it creates a branch entry instead. New variables
    /// are created with `gitBranch` set. Without it, branch-scoped preview
    /// variables are skipped (with a warning).
    #[arg(long, value_name = "BRANCH")]
    pub git_branch: Option<String>,

    /// The local file, instead of `.env.<environment>` or `.env`.
    #[arg(long, value_name = "FILE", help_heading = "Files")]
    pub env: Option<std::path::PathBuf>,

    /// The Vercel API address (for testing against a local server).
    #[arg(long, hide = true, env = "EVNX_VERCEL_API_URL", value_name = "URL")]
    pub api_url: Option<String>,
}

#[cfg(feature = "net")]
impl PlatformCommon {
    /// `--target`, else `development`.
    pub fn environment(&self) -> crate::platform::vercel::plan::Environment {
        self.target
            .clone()
            .unwrap_or(crate::platform::vercel::plan::Environment::Development)
    }
}

/// Arguments of `evnx platform status`.
#[cfg(feature = "net")]
#[derive(Args, Debug, Clone)]
pub struct PlatformStatusArgs {
    /// The Secrets under [targets.modal] in .evnx.toml.
    #[arg(long, required = true)]
    pub modal: bool,

    /// One Secret, when .evnx.toml has several (default: all of them).
    #[arg(long, value_name = "SECRET")]
    pub target: Option<String>,

    /// Env file to compare (default: the one that was sent).
    #[arg(long, value_name = "FILE")]
    pub env: Option<String>,

    /// Modal environment (default: [targets.modal], then Modal's active one).
    #[arg(long, value_name = "ENV")]
    pub modal_env: Option<String>,

    /// Profile in ~/.modal.toml (default: [targets.modal], then the active one).
    #[arg(long, value_name = "PROFILE")]
    pub modal_profile: Option<String>,

    #[command(flatten)]
    pub output: args::OutputArgs,
}

/// Arguments of `evnx platform diff`.
#[cfg(feature = "net")]
#[derive(Args, Debug, Clone)]
pub struct PlatformDiffArgs {
    #[command(flatten)]
    pub common: PlatformCommon,

    #[command(flatten)]
    pub output: args::OutputArgs,

    /// Count a Secret present on both sides as a difference (exit 1).
    ///
    /// Vercel never returns a Secret's value, so evnx cannot tell whether it
    /// changed. By default such a variable shows as `= present` and is not a
    /// difference, which keeps `diff` usable as a CI gate. With --strict it is
    /// an update that cannot be compared, and the exit code is 1.
    #[arg(long)]
    pub strict: bool,
}

#[cfg(feature = "net")]
impl PlatformDiffArgs {
    /// Whether `--format json` was given.
    pub fn json(&self) -> bool {
        self.output.resolved() == args::Format::Json
    }
}

/// Arguments of `evnx platform pull`.
#[cfg(feature = "net")]
#[derive(Args, Debug, Clone)]
#[command(mut_arg("yes", |a| a.help("Change the file without asking").long_help("Change the file without asking.\n\nThe replaced file is kept beside it as a .bak copy. Without it, and without a terminal, the pull stops (exit 4). Declining the question exits 4.")))]
#[command(mut_arg("dry_run", |a| a.help("Show what would change and write nothing (the file or the state)")))]
pub struct PlatformPullArgs {
    #[command(flatten)]
    pub common: PlatformCommon,

    #[command(flatten)]
    pub confirm: args::ConfirmArgs,

    #[command(flatten)]
    pub dry: args::DryRunArgs,

    /// Add the pulled file to .gitignore without asking (no prompt).
    #[arg(long, conflicts_with = "no_gitignore")]
    pub gitignore: bool,

    /// Skip the .gitignore check for the pulled file.
    #[arg(long, conflicts_with = "gitignore")]
    pub no_gitignore: bool,
}

/// Arguments of `evnx platform push`.
#[cfg(feature = "net")]
#[derive(Args, Debug, Clone)]
#[command(mut_arg("yes", |a| a.help("Send the changes without asking").long_help("Send the changes without asking.\n\nWithout it, and without a terminal, the push stops (exit 4). Declining the question exits 4.")))]
#[command(mut_arg("dry_run", |a| a.help("Show the plan and send nothing: no request carries a value")))]
pub struct PlatformPushArgs {
    #[command(flatten)]
    pub common: PlatformCommon,

    #[command(flatten)]
    pub confirm: args::ConfirmArgs,

    #[command(flatten)]
    pub dry: args::DryRunArgs,

    /// Leave existing Secrets alone; create new keys and update Config only.
    ///
    /// A Secret that is on both sides cannot be compared, so push otherwise
    /// counts it as an update and overwrites it.
    #[arg(long)]
    pub only_new: bool,

    /// Also delete the variables only Vercel has, in this environment.
    ///
    /// They are listed in the plan as deletions and removed (by id) after the
    /// confirmation. Without a terminal it needs --yes. A variable shared with
    /// other environments is not deleted: this environment is taken out of its
    /// targets instead. A key that is in the local file with an empty value
    /// (`KEY=`) is not remote-only and is never pruned.
    ///
    /// When that would remove more than half of the variables in this
    /// environment (and there are at least 4), it stops unless --prune-all is
    /// also given: a wrong project or target would otherwise wipe it.
    #[arg(long)]
    pub prune: bool,

    /// Allow --prune to remove more than half of the remote variables.
    #[arg(long, requires = "prune")]
    pub prune_all: bool,

    /// The type of a variable that does not exist on Vercel yet.
    ///
    /// Overrides the classifier for new variables only; an existing variable
    /// keeps its type, and a public prefix (NEXT_PUBLIC_, VITE_, …) is always
    /// Config.
    #[arg(long = "type", value_enum, value_name = "TYPE")]
    pub type_: Option<PlatformVarType>,

    /// When Vercel changed a variable since your last pull or push.
    ///
    /// evnx knows from the `updatedAt` Vercel gives each variable, compared with
    /// the one it recorded. Without this flag it asks about each one on a
    /// terminal, and stops (exit 14) with --yes, --dry-run, JSON output or no
    /// terminal. --yes alone never replaces such a change.
    #[arg(long, value_enum, value_name = "ACTION")]
    pub on_conflict: Option<OnConflict>,

    #[command(flatten)]
    pub output: args::OutputArgs,

    /// Add `.evnx/platform/` to .gitignore without asking (no prompt).
    #[arg(long, conflicts_with = "no_gitignore")]
    pub gitignore: bool,

    /// Skip the .gitignore check for `.evnx/platform/`.
    #[arg(long, conflicts_with = "gitignore")]
    pub no_gitignore: bool,
}

#[cfg(feature = "net")]
impl PlatformPushArgs {
    /// Whether `--format json` was given.
    pub fn json(&self) -> bool {
        self.output.resolved() == args::Format::Json
    }
}

/// `--on-conflict` of `platform push`.
#[cfg(feature = "net")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OnConflict {
    /// Send nothing, exit 14.
    Stop,
    /// Leave those variables as they are on Vercel, send the rest.
    Skip,
    /// Replace Vercel's change with what the local file says.
    Overwrite,
}

/// `--type` of `platform push`.
#[cfg(feature = "net")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PlatformVarType {
    /// Readable on Vercel (`encrypted`).
    Config,
    /// Write-only on Vercel (`sensitive`).
    Secret,
}

#[cfg(feature = "net")]
impl From<PlatformVarType> for crate::platform::vercel::api::Kind {
    fn from(t: PlatformVarType) -> Self {
        match t {
            PlatformVarType::Config => Self::Config,
            PlatformVarType::Secret => Self::Secret,
        }
    }
}

// ─────────────────────────────────────────────────────────────
// Cli: Top-level CLI structure
// ─────────────────────────────────────────────────────────────

/// Subcommands for `evnx auth`.
/// Organisations — billing and a directory.
///
/// An organisation does not give anyone access to a vault. It owns a plan
/// and a set of seats; a seat holder gets that plan's limits. The server cannot
/// wrap a vault key, so no membership, role or seat can grant vault access —
/// sharing is `evnx vault share`, done by someone who holds the key.
#[cfg(feature = "cloud")]
#[derive(Subcommand, Debug)]
pub enum OrgCommands {
    /// Create an organisation. You become its owner.
    ///
    /// You hold no seat at first, deliberately: a seat can only be held in one
    /// organisation at a time, and a new organisation is on the free plan, so a
    /// seat would change nothing until billing is set up.
    Create {
        /// Display name, e.g. "Acme Corp".
        name: String,

        /// Short handle used by `--org`, e.g. `acme`. Lowercase letters, digits
        /// and hyphens.
        #[arg(long, value_name = "SLUG")]
        slug: String,
    },

    /// List the organisations this account belongs to.
    List {
        #[command(flatten)]
        output: args::OutputArgs,
    },

    /// Who is in an organisation, and who holds a seat.
    Members {
        /// Organisation slug, e.g. `acme`. Needed only when you belong to more than one.
        #[arg(long, value_name = "SLUG")]
        org: Option<String>,

        #[command(flatten)]
        output: args::OutputArgs,
    },

    /// Invite someone by email.
    ///
    /// They will not gain access to any vault. The invitation decides which
    /// plan's limits apply to them once an administrator assigns a seat.
    Invite {
        /// Email address to invite.
        email: String,

        /// `member` (default) or `admin`. `owner` cannot be granted — an
        /// organisation has exactly one, set when it is created.
        #[arg(long, value_name = "ROLE")]
        role: Option<String>,

        /// Organisation slug, e.g. `acme`. Needed only when you belong to more than one.

        #[arg(long, value_name = "SLUG")]
        org: Option<String>,
    },

    /// Invitations sent but not yet redeemed.
    Invites {
        /// Organisation slug, e.g. `acme`. Needed only when you belong to more than one.
        #[arg(long, value_name = "SLUG")]
        org: Option<String>,

        #[command(flatten)]
        output: args::OutputArgs,
    },

    /// Withdraw an invitation.
    Uninvite {
        /// Invitation id, from `evnx org invites`.
        invite_id: String,

        /// Organisation slug, e.g. `acme`. Needed only when you belong to more than one.

        #[arg(long, value_name = "SLUG")]
        org: Option<String>,
    },

    /// Redeem an invitation token.
    ///
    /// Takes no `--org`: the token names the organisation, and you are not a
    /// member yet. Only the invited address can redeem it.
    ///
    /// Give the token on stdin (`--token-stdin`) or type it at the prompt: a
    /// token on the command line stays in shell history and shows in `ps`.
    Accept {
        /// The `evnx_inv_…` token. Deprecated here: prefer --token-stdin or the prompt.
        #[arg(conflicts_with = "token_stdin")]
        token: Option<String>,

        /// Read the token from stdin (one line) instead of the command line.
        #[arg(long)]
        token_stdin: bool,
    },

    /// What this organisation is on, and until when.
    ///
    /// Read-only. Changing a plan, a seat count or a payment method happens in
    /// the browser — a card form does not belong in a terminal, and Paddle is
    /// the merchant of record for the transaction either way. This answers the
    /// question a terminal is actually the right place for: why are my limits
    /// what they are?
    Billing {
        /// Organisation slug, e.g. `acme`. Needed only when you belong to more than one.
        #[arg(long, value_name = "SLUG")]
        org: Option<String>,

        #[command(flatten)]
        output: args::OutputArgs,
    },

    /// Show or set how many seats are purchased.
    ///
    /// Bare, it shows. Setting the count is owner-only — it is what an invoice
    /// is computed from — so --set and --unlimited show the change and ask
    /// first (default No). Without a terminal they need --yes.
    Seats {
        /// Set the purchased seat count.
        #[arg(long, value_name = "N")]
        set: Option<i64>,

        /// No seat limit.
        #[arg(long)]
        unlimited: bool,

        #[command(flatten)]
        confirm: args::ConfirmArgs,

        /// Organisation slug, e.g. `acme`. Needed only when you belong to more than one.

        #[arg(long, value_name = "SLUG")]
        org: Option<String>,
    },

    /// Give someone a seat.
    ///
    /// A seat is a plan change: their limits become this organisation's.
    Assign {
        /// Email address, or user id.
        who: String,

        /// Organisation slug, e.g. `acme`. Needed only when you belong to more than one.

        #[arg(long, value_name = "SLUG")]
        org: Option<String>,
    },

    /// Take a seat back.
    ///
    /// Their limits drop to their own plan. Nothing is deleted — a vault over
    /// the new limit stays readable, and the next push to it is refused.
    Release {
        /// Email address, or user id.
        who: String,

        /// Organisation slug, e.g. `acme`. Needed only when you belong to more than one.

        #[arg(long, value_name = "SLUG")]
        org: Option<String>,
    },

    /// Change someone's role.
    Role {
        /// Email address, or user id.
        who: String,

        /// `member` or `admin`.
        #[arg(long, value_name = "ROLE")]
        set: String,

        /// Organisation slug, e.g. `acme`. Needed only when you belong to more than one.

        #[arg(long, value_name = "SLUG")]
        org: Option<String>,
    },

    /// Remove someone from an organisation.
    Remove {
        /// Email address, or user id.
        who: String,

        /// Skip the confirmation prompt.
        #[arg(long, short = 'y')]
        yes: bool,

        /// Organisation slug, e.g. `acme`. Needed only when you belong to more than one.

        #[arg(long, value_name = "SLUG")]
        org: Option<String>,
    },

    /// Delete an organisation.
    ///
    /// Every seat holder drops back to their own plan. No vault is touched and
    /// nothing anyone already pulled is recalled.
    ///
    /// Owner-only. This is also the release valve for account deletion, which is
    /// blocked while you own an organisation.
    Delete {
        /// Delete even though seats are assigned.
        #[arg(long)]
        force: bool,

        /// Skip the confirmation prompt.
        #[arg(long, short = 'y')]
        yes: bool,

        /// Organisation slug, e.g. `acme`. Needed only when you belong to more than one.

        #[arg(long, value_name = "SLUG")]
        org: Option<String>,
    },

    /// Leave an organisation.
    ///
    /// An owner cannot leave their own — transfer ownership or delete it.
    Leave {
        /// Skip the confirmation prompt.
        #[arg(long, short = 'y')]
        yes: bool,

        /// Organisation slug, e.g. `acme`. Needed only when you belong to more than one.

        #[arg(long, value_name = "SLUG")]
        org: Option<String>,
    },
}

#[cfg(feature = "cloud")]
#[derive(Subcommand, Debug)]
pub enum AuthCommands {
    /// Create an evnx cloud account.
    ///
    /// Keys are derived on this machine. The master password is never sent —
    /// the server receives an SRP verifier, two salts, three public keys
    /// (Ed25519, X25519 and ML-KEM-768), and the private key sealed under the
    /// master key.
    Register {
        /// Email address. Prompted for when omitted.
        #[arg(long, value_name = "EMAIL")]
        email: Option<String>,

        /// Read the master password from stdin instead of prompting.
        ///
        /// For scripts and the end-to-end test harness. The password is taken up
        /// to the first newline; spaces are kept, because a passphrase may
        /// contain them.
        #[arg(long)]
        password_stdin: bool,
    },

    /// Sign in to evnx cloud.
    ///
    /// Runs the SRP-6a exchange: the password is never sent, and the server has
    /// to prove it holds your verifier before any session is stored.
    ///
    /// For CI and other unattended jobs, use an API token instead: create one
    /// with `evnx auth token create` and set it as `EVNX_TOKEN`. A login can ask
    /// for a two-factor code, which no pipeline can type.
    // DEC-AU11: no unattended second factor; the help says CI uses API tokens.
    Login {
        /// Email address. Prompted for when omitted.
        #[arg(long, value_name = "EMAIL")]
        email: Option<String>,

        /// Read the master password from stdin instead of prompting.
        #[arg(long)]
        password_stdin: bool,
    },

    /// Sign out of evnx cloud.
    ///
    /// Local credentials are removed even if the server cannot be reached, so
    /// `logout` on a borrowed machine always clears that disk.
    Logout,

    /// Send the email-verification link again.
    ///
    /// For a signed-in account whose email is not verified yet: the first
    /// message was lost, filtered, or its link expired (they last 24 hours).
    /// Sending a new one makes the earlier links stop working. If the account is
    /// already verified, nothing is sent.
    ///
    /// The server allows 3 per hour per address; past that it says when to
    /// try again. An API token cannot do this: sign in with `evnx auth login`.
    ///
    #[command(name = "resend-verification")]
    ResendVerification,

    /// Print the CI key bundle: your sealed key material, for EVNX_KEY_BUNDLE.
    ///
    /// An API token authenticates but does not decrypt, and the server does not
    /// hand key material to API tokens. CI therefore reads the bundle from its
    /// own secret `EVNX_KEY_BUNDLE` (or the first line of the file named by
    /// `EVNX_KEY_BUNDLE_FILE`), alongside `EVNX_TOKEN` and `EVNX_MASTER_PASSWORD`.
    ///
    /// The bundle holds no plaintext secret: it is the same sealed material the
    /// server stores, still requiring the master password to open. Store it like
    /// the token, and do not commit it or print it into logs. Run it on a
    /// signed-in machine, again after a master-password change, or to rotate CI.
    ///
    /// `--format json` prints `{"key_bundle": "..."}` and nothing else; `-o FILE`
    /// writes the bundle (or that JSON) to FILE with mode 0600 instead of
    /// printing it, so it can go straight to a secret store.
    #[command(name = "key-bundle")]
    #[command(mut_arg("format", |a| a.help("`pretty` (default) or `json`: {\"key_bundle\": \"...\"} and nothing else")))]
    KeyBundle {
        #[command(flatten)]
        fmt: args::OutputArgs,

        /// Write to FILE (mode 0600) instead of stdout.
        #[arg(long, short = 'o', value_name = "FILE")]
        output: Option<String>,

        /// Replace FILE when it already exists (with --output).
        #[arg(long, requires = "output")]
        force: bool,
    },

    /// Manage API tokens for CI/CD.
    Token {
        #[command(subcommand)]
        command: TokenCommands,
    },

    /// Manage two-factor authentication.
    ///
    /// Two-factor applies to `evnx auth login`. Unattended jobs use an API token
    /// (`evnx auth token create`, then `EVNX_TOKEN`), which never asks for a
    /// code — a second factor cannot be scripted, by design.
    // DEC-AU11, as on `Login`.
    Totp {
        #[command(subcommand)]
        command: TotpCommands,
    },

    /// List and revoke active sessions.
    Sessions {
        #[command(subcommand)]
        command: SessionCommands,
    },

    /// Networks and browsers this account has signed in from.
    ///
    /// Not the same as `sessions`. A session is a live credential you can
    /// revoke; a device is somewhere you have signed in from, which may have no
    /// session left at all.
    ///
    /// There is no location in this. evnx stores a keyed hash of the client
    /// address and the user agent, never the values, so it cannot tell where
    /// you were — a device that looks new can simply be a phone that
    /// reconnected.
    Devices {
        #[command(subcommand)]
        command: DeviceCommands,
    },

    /// Show your account as the server sees it.
    ///
    /// Makes an authenticated request. For local state without a network call,
    /// use `evnx cloud status`.
    Status {
        /// Exit 10 when signed out and 0 when signed in, for scripts.
        #[arg(long)]
        check: bool,

        #[command(flatten)]
        output: args::OutputArgs,
    },

    /// Change your master password.
    ///
    /// Not a settings toggle. The master key is derived from the password,
    /// so changing it re-derives the key and every vault key wrapped under it is
    /// re-wrapped here, on this machine, in the same command. The server receives
    /// a new verifier and a set of blobs it cannot read.
    ///
    /// What it does: signs out every other device; re-wraps the vault keys you
    /// hold under your own master key. What it does not: touch vaults shared
    /// with you (those are wrapped to your keypair, which this re-seals rather
    /// than replaces), and it does not re-key a vault — a former member who kept
    /// a key is unaffected. Rotating a vault key is what `evnx vault rekey`
    /// does, and what `evnx vault revoke` does when it removes someone.
    ///
    /// API tokens keep working, but CI breaks. A token authenticates; it
    /// does not decrypt. Any pipeline holding your master password as a secret
    /// fails until that secret is updated.
    ///
    /// Before sending anything this writes the previous wraps to a 0600 file in
    /// your config directory, and afterwards confirms every key still opens.
    RotateMasterPassword {
        /// Read both passwords from stdin: the current one on the first line,
        /// the new one on the second.
        ///
        /// For scripts and the end-to-end harness. Each is taken up to its
        /// newline; spaces are kept, because a passphrase may contain them.
        /// Implies `--yes`, since there is nobody to prompt.
        #[arg(long)]
        password_stdin: bool,

        /// The current password is believed to be in someone else's hands.
        ///
        /// Keeps no undo at all: no server-side undo window, and no local
        /// recovery file. The change takes effect immediately and cannot be
        /// reversed. Both of those are redeemed with the OLD password, which is
        /// the thing you are saying leaked.
        ///
        /// This rotates the password, not your keys. Your identity
        /// keypair and every vault key are re-wrapped under the new password,
        /// not replaced — so anyone who already extracted a vault key still has
        /// it. Follow this with `evnx vault rekey <vault>` for each vault that
        /// was exposed; that is what gives the old key nothing left to open.
        #[arg(long)]
        compromised: bool,

        /// Skip the confirmation prompt.
        #[arg(long, short = 'y')]
        yes: bool,
    },

    /// Undo a master password change, by proving the previous password.
    ///
    /// Does not need a session — whoever needs this is whoever the change
    /// locked out, and a session is exactly what they do not have. The only
    /// credential it asks for is the old master password.
    ///
    /// Only available for a window after the change, and only when the change
    /// kept one: `--compromised` keeps none.
    UndoPasswordChange {
        /// Email address. Taken from the stored session, or prompted for.
        #[arg(long, value_name = "EMAIL")]
        email: Option<String>,

        /// Read the previous master password from stdin instead of prompting.
        #[arg(long)]
        password_stdin: bool,
    },

    /// Download everything the server holds about your account, as JSON.
    ///
    /// Which vaults exist, who can reach them, what each version contained by
    /// variable NAME, your API tokens by name and scope, and your activity.
    ///
    /// Your secrets are not in it, and cannot be. They are encrypted on
    /// your machine under a key derived from your master password, and the
    /// server has never held that password, that key, or any plaintext value.
    /// To get the secrets themselves, run `evnx cloud pull` for each vault. The
    /// file says this too, so it is still clear months later.
    ///
    /// Nothing that could be used as a credential is included — not your SRP
    /// verifier, not your 2FA secret, not your API token values.
    ///
    /// The file still describes the SHAPE of your configuration: variable
    /// names, vault names, and the email of everyone you share with. Treat it
    /// as sensitive even though no secret value appears in it.
    ///
    /// To get your secrets out, use `evnx cloud export`: it writes every vault's
    /// secrets, decrypted, to disk. This command never does.
    DownloadData {
        /// Where to write it. Defaults to `evnx-account-data-<date>.json` here.
        #[arg(long, short = 'o', value_name = "PATH")]
        output: Option<std::path::PathBuf>,

        /// Overwrite the file if it already exists.
        #[arg(long)]
        force: bool,
    },

    /// Delete your account and everything only you can reach.
    ///
    /// Irreversible, and it is not a logout. The account, its sessions,
    /// its API tokens, its 2FA enrolment and every vault you are the only member
    /// of are destroyed, ciphertext included. There is no undo and no support
    /// path back — the server never held anything that could rebuild them.
    ///
    /// Vaults you own that other people are members of block the deletion,
    /// and are named when they do. Deleting the account would delete those vaults
    /// and everyone else's access with them, so the choice is left to you: remove
    /// the other members, or delete the vaults.
    ///
    /// Your email must be typed back to confirm, and a 2FA code is required when
    /// 2FA is enabled.
    DeleteAccount {
        /// Read the confirmation email from stdin instead of prompting.
        ///
        /// For the rare scripted case. There is no `--yes`: a flag that
        /// deletes an account is one typo in a shell history away from doing it,
        /// and the whole point of the typed confirmation is that it cannot be
        /// supplied by accident.
        #[arg(long)]
        confirm_stdin: bool,
    },
}

/// Subcommands for `evnx auth token`.
#[cfg(feature = "cloud")]
#[derive(Subcommand, Debug)]
pub enum TokenCommands {
    /// Mint a token. Shown once, then only revocable.
    ///
    /// A token authenticates API requests; it does not decrypt. A pipeline also
    /// needs the master password, so scope the token tightly.
    ///
    /// Alongside the token it prints a CI key bundle (your sealed key material,
    /// with no plaintext secret in it) to store as `EVNX_KEY_BUNDLE`. Both are
    /// shown once here. Under `-q` only the token is printed; use
    /// `evnx auth key-bundle` for the bundle.
    #[command(mut_arg("format", |a| a.help("`pretty` (default) or `json`").long_help("`pretty` (default) or `json`.\n\n`json` prints one document with `name`, `token`, `scope`, `vault`, `expires_at` and `key_bundle` (null with --no-key-bundle) and no other text, for a script to pass on to a secret store.")))]
    Create {
        /// A name you will recognise later, e.g. "github-actions".
        name: String,

        /// `read` or `read_write`.
        #[arg(long, default_value = "read")]
        scope: String,

        /// Restrict the token to one vault. Required unless --all-vaults is given.
        #[arg(long, value_name = "VAULT", conflicts_with = "all_vaults")]
        vault: Option<String>,

        /// Let the token reach every vault on the account.
        ///
        /// A leaked token then exposes all of them. Prefer --vault.
        #[arg(long)]
        all_vaults: bool,

        /// Expire after this many days, 1 to 3650. Default 90.
        #[arg(long, value_name = "DAYS", value_parser = crate::core::args::parse_days, allow_hyphen_values = true, conflicts_with = "no_expiry")]
        expires_in_days: Option<i64>,

        /// Create a token that never expires.
        ///
        /// Without this and without --expires-in-days a token expires in 90 days.
        #[arg(long)]
        no_expiry: bool,

        /// Do not print a CI key bundle with the token.
        ///
        /// Print it later with `evnx auth key-bundle`.
        #[arg(long)]
        no_key_bundle: bool,

        #[command(flatten)]
        fmt: args::OutputArgs,

        /// Write the token to FILE (mode 0600) instead of printing it.
        ///
        /// With `--format json` the file holds the whole document, the key
        /// bundle included; without it, only the token (one line).
        #[arg(long, short = 'o', value_name = "FILE")]
        output: Option<String>,

        /// Replace FILE when it already exists (with --output).
        #[arg(long, requires = "output")]
        force: bool,
    },

    /// List the account's live tokens.
    List,

    /// Revoke a token by name or id.
    Revoke {
        /// Token name or id.
        target: String,

        /// Skip the confirmation prompt.
        #[arg(long, short = 'y')]
        yes: bool,
    },
}

/// Subcommands for `evnx auth totp`.
#[cfg(feature = "cloud")]
#[derive(Subcommand, Debug)]
pub enum TotpCommands {
    /// Turn on two-factor authentication.
    ///
    /// Shows a QR code to scan, then issues ten single-use recovery codes.
    /// Save them: the server holds only ciphertext, so a lost authenticator
    /// with no recovery code is an account nobody can restore.
    Enable,

    /// Turn two-factor authentication off.
    ///
    /// Requires a current code, not just a live session, so a stolen session
    /// cannot strip the second factor off your account.
    Disable,

    /// Issue a fresh set of recovery codes, invalidating the old ones.
    RecoveryCodes,
}

/// Subcommands for `evnx auth sessions`.
#[cfg(feature = "cloud")]
#[derive(Subcommand, Debug)]
pub enum SessionCommands {
    /// List active sessions.
    List {
        #[command(flatten)]
        output: args::OutputArgs,
    },

    /// Revoke one session by id, or by the short form the listing shows.
    Revoke {
        /// Session id, or enough of its start to be unambiguous.
        target: String,

        /// Skip the confirmation prompt.
        #[arg(long, short = 'y')]
        yes: bool,
    },

    /// Revoke every session except this one.
    RevokeOthers {
        /// Skip the confirmation prompt.
        #[arg(long, short = 'y')]
        yes: bool,
    },
}

/// Subcommands for `evnx auth devices`.
#[cfg(feature = "cloud")]
#[derive(Subcommand, Debug)]
pub enum DeviceCommands {
    /// List the networks and browsers this account has signed in from.
    List {
        #[command(flatten)]
        output: args::OutputArgs,
    },

    /// Report that a device was not you.
    ///
    /// Records the judgement, signs out every session including this one,
    /// and tells you to change your master password — which is the part that
    /// actually protects your vaults.
    Disavow {
        /// Device id, from `evnx auth devices list`.
        device_id: String,

        /// Skip the confirmation prompt.
        #[arg(long, short = 'y')]
        yes: bool,
    },
}

/// Subcommands for `evnx vault`.
#[cfg(feature = "cloud")]
#[derive(Subcommand, Debug)]
pub enum VaultCommands {
    /// Create a vault.
    ///
    /// A fresh 256-bit key is generated here and wrapped under your master key
    /// before it leaves the machine. The server stores only the wrapped form.
    Create {
        /// Vault name — lower-case letters, digits and hyphens.
        name: String,

        /// One of: production, staging, development, test.
        #[arg(long, default_value = "development")]
        environment: String,

        /// Read the master password from stdin instead of prompting.
        #[arg(long)]
        password_stdin: bool,
    },

    /// List the vaults you can reach.
    List {
        #[command(flatten)]
        output: args::OutputArgs,
    },

    /// Delete a vault and every version in it.
    ///
    /// Asks you to type the vault's full `name/environment` before it deletes.
    /// With --yes there is no question, so the target must be the full
    /// `name/environment` or an id, not a short name.
    Delete {
        /// Vault to delete: `name/environment`, or an id. A short name is
        /// accepted only at the prompt.
        target: String,

        /// Skip the question. Needs the full `name/environment` or an id.
        #[arg(long, short = 'y')]
        yes: bool,
    },

    /// Share a vault with another evnx account.
    ///
    /// Your master password opens the vault key on this machine, and it is
    /// re-wrapped to the recipient's public keys before it leaves. The server
    /// never sees the key unwrapped.
    ///
    /// Note: the recipient's public keys are supplied by the server and are
    /// not yet verified independently. See SECURITY.md.
    ///
    /// The wrap is hybrid X25519 + ML-KEM-768, so it holds even against an
    /// adversary recording it today for a quantum computer later.
    Share {
        /// Vault to share: `name`, `name/environment`, or an id.
        target: String,

        /// Email address of the evnx account to share with.
        ///
        /// `--user` is accepted too, as `revoke` and `role` take it for the same
        /// thing, the member's email.
        #[arg(long, visible_alias = "user")]
        with: String,

        /// Permission level: viewer, developer, or admin. Default viewer.
        #[arg(long, default_value = "viewer")]
        role: String,

        /// Read the master password from stdin instead of prompting.
        #[arg(long)]
        password_stdin: bool,
    },

    /// List who can reach a vault.
    ///
    /// Shows every member, their role, and whether they hold a post-quantum
    /// sharing key. Any member can run this — seeing who else holds a key to a
    /// vault you hold a key to is how you notice a grant that should not be
    /// there.
    Members {
        /// Vault to inspect: `name`, `name/environment`, or an id.
        target: String,

        #[command(flatten)]
        output: args::OutputArgs,
    },

    /// Change a member's role.
    ///
    /// You can only set a role below your own, and only for someone you already
    /// outrank — so an admin can move people between viewer and developer, and
    /// only the owner can make or unmake an admin.
    Role {
        /// Vault: `name`, `name/environment`, or an id.
        target: String,

        /// Email address of the member whose role is changing.
        ///
        /// `--with` is accepted too — see `vault share`.
        #[arg(long, visible_alias = "with")]
        user: String,

        /// New role: viewer, developer, or admin.
        #[arg(long)]
        role: String,
    },

    /// Revoke a member's access, rotating the vault key.
    ///
    /// This re-encrypts every version of the vault under a fresh key and
    /// re-wraps it for everyone who stays. It is not a quick operation and it is
    /// not reversible.
    ///
    /// What it achieves: the removed member can no longer read anything pushed
    /// from now on. What it cannot: recall copies of what they could already
    /// read. Rotate those secrets at their source.
    ///
    /// With --all-vaults instead of a vault: every vault where you can see the
    /// member, after one confirmation that names them all and one master
    /// password. Vaults where you cannot remove them (your role, or theirs) are
    /// skipped and named before the question. It stops at the first failure
    /// and says which vaults were done. Exits 1 when a vault was skipped, so
    /// the member still has access there.
    Revoke {
        /// Vault: `name`, `name/environment`, or an id. Leave it out with
        /// --all-vaults.
        #[arg(required_unless_present = "all_vaults")]
        target: Option<String>,

        /// Every vault where you can see the member, instead of one.
        #[arg(long, conflicts_with = "target")]
        all_vaults: bool,

        /// Email address of the member to remove.
        ///
        /// `--with` is accepted too — see `vault share`.
        #[arg(long, visible_alias = "with")]
        user: String,

        /// Skip the confirmation prompt.
        #[arg(long, short = 'y')]
        yes: bool,

        /// Remove the member WITHOUT rotating the vault key.
        ///
        /// They keep the ability to decrypt every version they already had
        /// access to, including ones pushed after this. Only use it when you are
        /// re-keying separately, or when the member never held the key.
        #[arg(long)]
        no_rekey: bool,

        /// Read the master password from stdin instead of prompting.
        #[arg(long)]
        password_stdin: bool,

        #[command(flatten)]
        dry_run: args::DryRunArgs,

        #[command(flatten)]
        output: args::OutputArgs,
    },

    /// Rotate a vault's key without removing anyone.
    ///
    /// Re-encrypts every version under a fresh key and re-wraps it for every
    /// current member. Nobody loses access and nobody is signed out — members
    /// pick up the new key on their next command.
    ///
    /// Use it when a key may have been exposed but the team has not changed: a
    /// lost laptop with a signed-in CLI, a compromised CI runner that held the
    /// master password, an account breach where the person stays.
    ///
    /// This fixes the future, not the past. Anyone who could already read a
    /// version may still hold a copy of it, and no rotation recalls that. Rotate
    /// those secrets at their source.
    ///
    /// Removing a member rotates the key too — that is `vault revoke`.
    Rekey {
        /// Vault: `name`, `name/environment`, or an id.
        target: String,

        /// Skip the confirmation prompt.
        #[arg(long, short = 'y')]
        yes: bool,

        /// Read the master password from stdin instead of prompting.
        #[arg(long)]
        password_stdin: bool,
    },

    /// Leave a vault that was shared with you.
    ///
    /// Deletes your copy of its key from the server. Anything you already
    /// pulled stays on this machine, and the vault key is not rotated — someone
    /// who stays can run `vault rekey`. The owner cannot leave; delete the vault
    /// instead.
    Leave {
        /// Vault: `name`, `name/environment`, or an id.
        target: String,

        /// Skip the confirmation prompt.
        #[arg(long, short = 'y')]
        yes: bool,
    },
}

/// Subcommands for `evnx cloud`.
///
/// Only `status` exists so far. Push, pull and history arrive with the sync
/// commands; account and vault management live under `evnx auth` and
/// `evnx vault` rather than here, matching the server's own route grouping.
#[cfg(feature = "cloud")]
#[derive(Subcommand, Debug)]
pub enum CloudCommands {
    /// Encrypt a .env and upload it as a new version.
    ///
    /// The file is encrypted here, byte for byte — comments, ordering and
    /// quoting all survive. Only the key names are sent in the clear, so the
    /// dashboard can list what a vault holds.
    ///
    /// When the file drops more than half of the previous version's keys (and
    /// that version had at least 4), the names are listed and you are asked
    /// first. Without a terminal that needs --yes.
    Push {
        /// Vault to push to: `name`, `name/environment`, or an id.
        ///
        /// Optional in a directory bound with `evnx cloud link`.
        // No short form: `-V` collides with clap's auto-generated `--version`,
        // and `-v` is already `--verbose`. The collision is a debug assertion
        // that fires only when the parser is built, so it panics for the user
        // rather than failing the build — see the `cli_definition_is_valid` test.
        #[arg(long, value_name = "VAULT")]
        vault: Option<String>,

        /// File to push.
        ///
        /// Defaults to `.env.<environment>` when the vault names one and that
        /// file exists — pushing `app/production` picks up `.env.production` —
        /// and to `.env` otherwise. The file chosen is always printed.
        #[arg(long, value_name = "FILE", help_heading = "Files")]
        env: Option<std::path::PathBuf>,

        /// Use `.env.<NAME>` instead of the derived or default file.
        ///
        /// A name whose file does not exist is an error listing the ones that do.
        #[arg(
            long,
            value_name = "NAME",
            conflicts_with = "env",
            help_heading = "Files"
        )]
        env_name: Option<String>,

        /// Read the master password from stdin instead of prompting.
        #[arg(long)]
        password_stdin: bool,

        /// Do not ask: push the default `.env` into a production vault, or a
        /// file that removes more than half of the keys.
        ///
        /// A file named with --env or --env-name is never asked about for
        /// production, but a large removal is asked about whichever file it is.
        #[arg(long, short = 'y')]
        yes: bool,
    },

    /// Download a version and decrypt it.
    ///
    /// `--version` here means the vault version, so clap's auto-generated
    /// `--version` is disabled on this subcommand. Use `evnx --version` for the
    /// program version.
    #[command(disable_version_flag = true)]
    Pull {
        /// Vault to pull from: `name`, `name/environment`, or an id.
        ///
        /// Optional in a directory bound with `evnx cloud link`.
        ///
        /// Repeatable: with several, one master-password unlock opens them all
        /// and they are merged left to right into the one file. A key in more
        /// than one of them is refused (nothing is written) unless
        /// `--allow-override` is given. `--version` belongs to one vault, so it
        /// is refused with more than one.
        #[arg(long, value_name = "VAULT")]
        vault: Vec<String>,

        /// With several `--vault`, let the later vault win a key both hold.
        ///
        /// Each overlap is named on stderr (key and winning vault, never a
        /// value). Without it an overlap stops the pull. Does nothing with one
        /// vault.
        #[arg(long)]
        allow_override: bool,

        /// Where to write the decrypted file.
        ///
        /// Defaults to `.env.<environment>` when the vault names one and that
        /// file already exists, and to `.env` otherwise — a first pull into a
        /// fresh checkout writes `.env`. The file chosen is always printed.
        ///
        /// `-` writes it to stdout instead, and no file is created; the status
        /// lines go to stderr, so stdout holds only the `.env` text.
        #[arg(long, value_name = "FILE", help_heading = "Files")]
        env: Option<std::path::PathBuf>,

        /// Use `.env.<NAME>` instead of the derived or default file.
        ///
        /// A name whose file does not exist is an error listing the ones that do.
        #[arg(
            long,
            value_name = "NAME",
            conflicts_with = "env",
            help_heading = "Files"
        )]
        env_name: Option<String>,

        /// Version to pull. Defaults to the latest.
        #[arg(long, value_name = "N", value_parser = clap::value_parser!(i32).range(1..))]
        version: Option<i32>,

        /// Overwrite the target without asking.
        ///
        /// The replaced file is kept beside it as a .bak copy. Without it, and
        /// without a terminal, a different existing file stops the run (exit 4).
        /// Declining the question exits 4, as `restore` does.
        #[arg(long = "yes", short = 'y')]
        force: bool,

        /// Read the master password from stdin instead of prompting.
        #[arg(long)]
        password_stdin: bool,

        /// Add the pulled file to .gitignore without asking (no prompt).
        #[arg(long, conflicts_with = "no_gitignore")]
        gitignore: bool,

        /// Skip the .gitignore check for the pulled file.
        #[arg(long, conflicts_with = "gitignore")]
        no_gitignore: bool,
    },

    /// Run a command with a vault's variables in its environment.
    ///
    /// The secrets are decrypted in memory and handed to the child process.
    /// Nothing is written to disk, nothing enters your shell history, and
    /// nothing appears in `ps` — values travel in the environment block, never
    /// in the argument vector.
    ///
    /// Every key in the vault is injected, on top of the environment evnx
    /// itself was started with (which the command also inherits, minus evnx's
    /// own `EVNX_*` settings). To hand the command only what it needs, name it
    /// with `--include` (and `--exclude`).
    ///
    /// This removes the plaintext file, not the master password. The vault
    /// key is wrapped under your master key, so decryption needs it wherever
    /// this runs; in CI, feed it with --password-stdin.
    ///
    /// The command runs directly, not through a shell. For a pipeline or a
    /// shell builtin, ask for one: `-- sh -c 'a | b'`.
    ///
    /// Masking does not cover values the command transforms, files it writes,
    /// core dumps, `/proc/<pid>/environ` (readable by the same user) or
    /// programs that log their own environment. It pipes stdout and stderr, so
    /// the command sees no terminal: colour and progress output turn off, and
    /// Python holds its output in a buffer, so set `PYTHONUNBUFFERED=1`.
    /// Without a terminal, `--password-stdin` is required.
    ///
    /// Names that start a program or load code (`EDITOR`, `PAGER`,
    /// `GIT_ASKPASS`, `npm_config_*`, ...) are refused unless
    /// `--allow-unsafe-names`; proxy and certificate names only warn.
    ///
    /// Once the command has started, evnx exits with the command's own exit
    /// code. The codes 10–15 listed in `evnx cloud --help` apply only to a
    /// failure before it starts (not signed in, server unreachable, …).
    ///
    /// `--version` here means the vault version, so clap's auto-generated
    /// `--version` is disabled on this subcommand, as it is on `pull`. Use
    /// `evnx --version` for the program version.
    #[command(disable_version_flag = true)]
    #[command(override_usage = "evnx cloud run [OPTIONS] -- <COMMAND>...")]
    Run {
        /// Vault to read: `name`, `name/environment`, or an id.
        ///
        /// Optional in a directory bound with `evnx cloud link`.
        ///
        /// Repeatable: with several, one master-password unlock opens them all
        /// and they are merged left to right. A key in more than one of them
        /// is refused (the command does not run) unless `--allow-override` is
        /// given. `--version` belongs to one vault, so it is refused with more
        /// than one. `--include`/`--exclude` apply to the merged result.
        #[arg(long, value_name = "VAULT")]
        vault: Vec<String>,

        /// With several `--vault`, let the later vault win a key both hold.
        ///
        /// Each overlap is named on stderr (key and winning vault, never a
        /// value). Without it an overlap stops the run. Does nothing with one
        /// vault.
        #[arg(long)]
        allow_override: bool,

        /// Version to inject. Defaults to the latest.
        #[arg(long, value_name = "N", value_parser = clap::value_parser!(i32).range(1..))]
        version: Option<i32>,

        /// Refuse to run when a vault is below this version.
        ///
        /// Checked for each vault before the master password is asked for:
        /// a server that serves an old version (a rollback) must not quietly
        /// run a deploy with stale secrets. Exits 2 and the command does not
        /// run. With `--version V`, V below N is refused without any request.
        /// Also read from `EVNX_MIN_VERSION`, which the command does not
        /// inherit.
        #[arg(
            long,
            value_name = "N",
            env = "EVNX_MIN_VERSION",
            value_parser = clap::value_parser!(i32).range(1..)
        )]
        min_version: Option<i32>,

        /// Inject only variables whose name matches one of these globs.
        ///
        /// Example: --include "DB_*,AWS_*"
        ///
        /// Least privilege for a subprocess: a build step that needs only
        /// `NEXT_PUBLIC_*` has no reason to be handed your database password.
        #[arg(long, value_delimiter = ',', value_name = "GLOB")]
        include: Option<Vec<String>>,

        /// Skip variables whose name matches one of these globs.
        ///
        /// Example: --exclude "*_LOCAL,*_TEST"
        ///
        /// Applied after --include, so a name matching both is skipped.
        #[arg(long, value_delimiter = ',', value_name = "GLOB")]
        exclude: Option<Vec<String>>,

        /// Read the master password from stdin instead of prompting.
        ///
        /// Only the first line is consumed; the child inherits the rest of
        /// stdin.
        #[arg(long)]
        password_stdin: bool,

        /// Inject variables that make a program load or run other code.
        ///
        /// `PATH`, `LD_*`, `DYLD_*`, `NODE_OPTIONS`, `BASH_ENV`, `EDITOR`, `PAGER`,
        /// `GIT_ASKPASS`, `npm_config_*` and similar are refused by default: anyone who can push to the vault could use them
        /// to run code in your process. Pass this only if the vault is meant to
        /// set them.
        #[arg(long)]
        allow_unsafe_names: bool,

        /// Mask secret values in the command's output as `***`.
        ///
        /// On by default when output is not a terminal (a CI log, an agent),
        /// where what is printed is kept. Only values the classifier calls
        /// secret (by name or by value) are masked. It prevents accidents, not
        /// exfiltration: a command that transforms a value gets past it.
        #[arg(long, conflicts_with = "no_mask")]
        mask: bool,

        /// Never mask the command's output.
        #[arg(long)]
        no_mask: bool,

        /// Which side wins when a variable is set both in your environment and
        /// in the vault: `vault` (default) or `env`.
        ///
        /// `vault` lets the vault replace what your environment holds (today's
        /// behaviour).
        /// `env` keeps a variable your environment already holds, even an
        /// empty one, and only fills the names it leaves unset: for testing with
        /// a local value over a shared one. A line on stderr names what was
        /// kept, never a value. Names are checked either way; a kept value is
        /// not masked, since evnx did not inject it.
        #[arg(long, value_enum, value_name = "SIDE", default_value = "vault")]
        prefer: crate::core::inject::Prefer,

        /// The command to run, after `--`.
        ///
        /// `last = true` makes the separator mandatory, so a flag meant for the
        /// child — `-- npm run build --prod` — cannot be mistaken for one of
        /// evnx's own.
        #[arg(last = true, allow_hyphen_values = true, value_name = "COMMAND")]
        command: Vec<String>,
    },

    /// List a vault's versions, newest first.
    ///
    /// Read-only: no password, no decryption, no blob download.
    History {
        /// Vault to inspect. Optional in a bound directory.
        #[arg(long, value_name = "VAULT")]
        vault: Option<String>,

        /// How many versions to show.
        #[arg(long, default_value_t = 20)]
        limit: usize,

        #[command(flatten)]
        output: args::OutputArgs,
    },

    /// Watch a vault and report when someone pushes a new version.
    ///
    /// Runs in the foreground until Ctrl-C, like `tail -f`.
    ///
    /// It never pulls. Two reasons: overwriting your `.env` because a
    /// teammate pushed would destroy local edits with no undo, and pulling needs
    /// the master password — a watcher that auto-pulled would hold the vault key
    /// in memory for hours. Taking a change stays a deliberate `evnx cloud pull`.
    ///
    /// Polls metadata only: no password, no decryption, no blob download. What
    /// it buys you is finding out a teammate changed a secret before your
    /// next deploy picks it up silently.
    Watch {
        /// Vault to watch. Optional in a bound directory.
        #[arg(long, value_name = "VAULT")]
        vault: Option<String>,

        /// Seconds between polls. Minimum 5.
        #[arg(long, value_name = "SECONDS", default_value_t = 15)]
        interval: u64,

        /// Check once and exit instead of looping. For scripts and tests.
        #[arg(long)]
        once: bool,

        /// Report your own pushes too. By default only someone else's are shown.
        #[arg(long)]
        include_mine: bool,

        /// Run the command after `--` once for each reported change.
        ///
        /// It runs directly, not through a shell, as `evnx run` does; for a
        /// pipeline ask for one: `-- sh -c 'a | b'`. It gets `EVNX_WATCH_VAULT`
        /// and `EVNX_WATCH_VERSION` (names and numbers, never values), and no
        /// other `EVNX_*` variable. It runs to the end before the next poll, so
        /// changes that arrive meanwhile are one call afterwards. A non-zero exit
        /// prints one warning and watching goes on. With `--once` it runs when
        /// the vault has a change this machine has not seen yet. It cannot pull:
        /// `evnx cloud pull` inside the command asks for the master password.
        #[arg(long, requires = "command")]
        on_change: bool,

        /// The command to run, after `--`.
        #[arg(
            last = true,
            allow_hyphen_values = true,
            value_name = "COMMAND",
            requires = "on_change"
        )]
        command: Vec<String>,
    },

    /// What changed between two versions — key names only, never values.
    ///
    /// `+` here means "added in the newer version", which is the opposite
    /// of `evnx diff`, where `+` means "missing from .env". The direction is
    /// printed above the list so the two cannot be confused.
    ///
    /// Defaults to the two newest versions, which is usually the question:
    /// what did that last push change?
    ///
    /// A changed value is invisible to this command. The server holds key
    /// names and ciphertext and has never held a value, so rotating a secret
    /// without renaming it produces two versions with identical key sets. When
    /// that happens the blob hashes are compared and the answer says so, rather
    /// than reporting "no changes".
    ///
    /// Read-only: one request, no blob download, no password. `--local`
    /// compares the local file with a version instead, values included; that
    /// needs the master password and decrypts in memory.
    ///
    /// `--version` here means the vault version (with `--local`), so clap's
    /// auto-generated `--version` is disabled; `evnx --version` still works.
    #[command(disable_version_flag = true)]
    Diff {
        /// Vault to inspect. Optional in a bound directory.
        #[arg(long, value_name = "VAULT")]
        vault: Option<String>,

        /// Older version number. Defaults to the second-newest.
        #[arg(long, value_name = "N")]
        from: Option<i32>,

        /// Newer version number. Defaults to the newest.
        #[arg(long, value_name = "N")]
        to: Option<i32>,

        /// Compare the local file with a version instead: key names added,
        /// removed and changed, never values. Exit 0 when they match, 1 when
        /// they differ.
        ///
        /// Decrypted in memory, so it needs the master password; nothing is
        /// written. The file is chosen as `cloud pull` chooses it (`--env`,
        /// `--env-name`, `[cloud] file`, then `.env`).
        #[arg(long, conflicts_with_all = ["from", "to"])]
        local: bool,

        /// With --local: the version to compare with. Defaults to the newest.
        #[arg(long, value_name = "N", requires = "local", value_parser = clap::value_parser!(i32).range(1..))]
        version: Option<i32>,

        /// With --local: the local file.
        #[arg(long, value_name = "FILE", requires = "local", help_heading = "Files")]
        env: Option<std::path::PathBuf>,

        /// With --local: use `.env.<NAME>`.
        #[arg(
            long,
            value_name = "NAME",
            requires = "local",
            conflicts_with = "env",
            help_heading = "Files"
        )]
        env_name: Option<String>,

        /// With --local: read the master password from stdin.
        #[arg(long, requires = "local")]
        password_stdin: bool,

        #[command(flatten)]
        output: args::OutputArgs,
    },

    /// Who did what to a vault, newest first.
    ///
    /// Pushes, pulls, member changes, re-keys and token creation. Any member can
    /// read it — the trail is how a team notices something it did not expect.
    ///
    /// `--last` filters what the server already returned, and the server
    /// trims by plan first. On a plan with seven days of visibility,
    /// `--last 30d` still shows seven; the output says so rather than implying
    /// the vault was quiet.
    ///
    /// Retention is a visibility limit, not deletion. The events table is
    /// append-only and nothing prunes it; the plan decides how far back the API
    /// will show.
    ///
    /// Read-only: no password, no decryption.
    Audit {
        /// Vault to inspect. Optional in a bound directory.
        #[arg(long, value_name = "VAULT")]
        vault: Option<String>,

        /// How far back to show: `7d`, `30d`, or `all`.
        #[arg(long, value_name = "WINDOW", default_value = "all")]
        last: String,

        /// Show only this event type, e.g. `pull`.
        #[arg(long, value_name = "TYPE")]
        event: Option<String>,

        #[command(flatten)]
        output: args::OutputArgs,
    },

    /// Delete one version of a vault, and its encrypted blob.
    ///
    /// Permanent. The blob is removed from storage and the server has never
    /// held anything that could rebuild it.
    ///
    /// Deleting the latest version needs `--latest`, because `evnx cloud pull`
    /// and `evnx cloud run` fetch it: the version before it becomes the
    /// latest, and every consumer of the vault gets that one from then on. The
    /// prompt names the version that takes over and asks for the full vault
    /// name; `--yes` skips it, for CI. A vault with one version cannot be
    /// emptied this way: delete the whole vault instead.
    ///
    /// Needs admin on the vault: a developer can push new versions but not
    /// remove old ones. Use `evnx cloud history` to see what a vault holds.
    DeleteVersion {
        /// Version number to delete, as `evnx cloud history` shows it.
        #[arg(
            value_name = "VERSION",
            value_parser = clap::value_parser!(i32).range(1..),
            required_unless_present = "latest",
            conflicts_with = "latest"
        )]
        version_num: Option<i32>,

        /// Delete the latest version instead of naming a number.
        #[arg(long)]
        latest: bool,

        /// Vault to act on. Optional in a bound directory.
        #[arg(long, value_name = "VAULT")]
        vault: Option<String>,

        /// Skip the confirmation prompt.
        #[arg(long, short = 'y')]
        yes: bool,
    },

    /// Bind this directory to a vault, so push and pull need no --vault.
    ///
    /// Writes `[cloud] vault` into .evnx.toml, preserving everything else in
    /// the file. Safe to commit: a vault name is not a secret.
    Link {
        /// Vault to bind: `name`, `name/environment`, or an id.
        vault: String,

        /// The file push and pull use with this vault, from any folder below
        /// the binding (`--env deploy/.env`). Stored as `[cloud] file`,
        /// relative to the folder the `.evnx.toml` is in, so it names the
        /// same file wherever the command runs. `--env` and `--env-name` on
        /// push and pull still win.
        #[arg(long, value_name = "FILE", help_heading = "Files")]
        env: Option<std::path::PathBuf>,
    },

    /// Remove this directory's vault binding.
    Unlink,

    /// Write a vault's secrets to a directory, decrypted — the way out.
    ///
    /// This is the one evnx command whose purpose is to put plaintext
    /// secrets on a filesystem. Everything else works to avoid that: `cloud
    /// pull` writes a single file and asks first, and `cloud run` writes none
    /// at all. Use this to leave, to archive, or to prove you can — not as part
    /// of a pipeline.
    ///
    /// With no --to the files are the bytes that were pushed, verbatim:
    /// comments, ordering and quoting all survive, because that is how they
    /// were encrypted. --to converts instead, through the same 15 formats
    /// `evnx convert` offers, and a conversion keeps only keys and values.
    ///
    /// Not the same as `evnx auth download-data`, which writes account
    /// metadata and contains no secrets at all.
    Export {
        /// Vault to export: `name`, `name/environment`, or an id.
        ///
        /// Optional in a directory bound with `evnx cloud link`.
        #[arg(long, value_name = "VAULT")]
        vault: Option<String>,

        /// Directory to write into. Defaults to ./evnx-export
        ///
        /// A per-vault subdirectory is created inside it, so exporting two
        /// vaults into one place does not mix them up.
        ///
        /// Point this outside your working tree. An export inside a
        /// repository is one `git add .` away from being committed.
        #[arg(long, short, value_name = "DIR")]
        output: Option<std::path::PathBuf>,

        /// Export every version, not just the latest.
        ///
        /// Files are named by version — v1.env, v2.env — and manifest.json
        /// records which one was current.
        #[arg(long)]
        all_versions: bool,

        /// Convert to one of `evnx convert`'s formats instead of writing the
        /// file as it was pushed.
        ///
        /// Supported: json, yaml, shell, aws-secrets, gcp-secrets,
        /// azure-keyvault, github, docker-compose, kubernetes,
        /// terraform, doppler, heroku, vercel, railway (experimental)
        #[arg(long, value_enum, value_name = "FORMAT")]
        to: Option<args::ConvertTarget>,

        /// Google Cloud project for --to gcp-secrets (required there)
        #[arg(long, requires = "to", value_name = "PROJECT")]
        project: Option<String>,

        /// Azure Key Vault for --to azure-keyvault (required there)
        #[arg(long, requires = "to", value_name = "NAME")]
        vault_name: Option<String>,

        /// Heroku app for --to heroku (required there)
        #[arg(long, requires = "to", value_name = "APP")]
        heroku_app: Option<String>,

        /// Name of the Kubernetes Secret for --to kubernetes (required there)
        #[arg(long, requires = "to", value_name = "NAME")]
        name: Option<String>,

        /// Kubernetes namespace for --to kubernetes (optional)
        #[arg(long, requires = "to", value_name = "NAMESPACE")]
        namespace: Option<String>,

        /// With --to: when two names become one in the target, keep the last
        /// value instead of refusing.
        #[arg(long, requires = "to")]
        allow_collisions: bool,

        /// Overwrite a directory that already holds an export.
        ///
        /// Without it a non-empty directory is refused before the master
        /// password is asked for, so the refusal costs nothing.
        #[arg(long)]
        force: bool,

        /// Read the master password from stdin instead of prompting.
        #[arg(long)]
        password_stdin: bool,
    },

    /// Show whether this machine is set up for cloud sync.
    Status {
        /// Also check that the server is reachable.
        ///
        /// Without this, `status` reads local files only and works offline.
        /// With it, the command exits non-zero when the server cannot be
        /// reached, so it can be used as a health check in a script.
        #[arg(long)]
        ping: bool,

        /// Exit 10 when signed out and 0 when signed in, for scripts.
        #[arg(long)]
        check: bool,

        #[command(flatten)]
        output: args::OutputArgs,
    },
}

/// evnx — Manage .env files with validation, secret scanning, and format conversion.
#[derive(Parser)]
#[command(
    name = "evnx",
    about = "Manage .env files — validation, secret scanning, and format conversion",
    version,
    author,
    propagate_version = true,
    arg_required_else_help = true
)]
// ⚠️ Shown only by a build that is actually missing something, so the prebuilt
// binaries — which are all `--all-features` — never carry it.
//
// `backup`, `restore`, `migrate`, `auth`, `vault` and `cloud` are `#[cfg]`-gated
// out of the `Commands` enum, so a default build answers `evnx backup` with
// clap's bare "unrecognized subcommand" and no hint at all. Each command module
// contains a "feature not enabled" stub written for exactly this case, and all
// three are unreachable: there is no variant left to dispatch to.
//
// It matters because `cargo install evnx` is the only channel that builds with
// `default = []`, and it is the canonical one.
//
// ⚠️ One cargo line, `--all-features` (DEC-SF11): a line per feature told
// someone missing `cloud` to rebuild without `migrate` and `backup`. The table
// names what each feature adds; `evnx commands` says which this build has.
#[cfg_attr(
    not(all(feature = "backup", feature = "migrate", feature = "cloud")),
    command(after_help = "\
This binary was built without some optional features (`evnx commands` lists
what it has). What each one adds:
  backup     backup, restore
  migrate    migrate
  cloud      auth, org, vault, cloud
  net        platform (and `update --check`)

`cargo install evnx` compiles with no features. For all of them:
  cargo install evnx --all-features

Every prebuilt binary — Homebrew, Scoop, winget, npm, PyPI and the GitHub
Release — already includes all of them.")
)]
pub struct Cli {
    /// Subcommand to execute.
    #[command(subcommand)]
    pub command: Commands,

    /// Enable verbose output.
    #[arg(short, long, global = true, display_order = 900)]
    pub verbose: bool,

    /// Print nothing on success. Findings, warnings, errors and requested data still print.
    #[arg(short, long, global = true, display_order = 900)]
    pub quiet: bool,

    /// Disable colored output.
    #[arg(long, global = true, display_order = 900)]
    pub no_color: bool,
}

// ─────────────────────────────────────────────────────────────
// Commands: All available subcommands
// ─────────────────────────────────────────────────────────────

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Interactive project setup — the template, .env and the .evnx.toml contract.
    ///
    /// Choose what goes in the template:
    ///   (nothing named)   a menu: blank files, a blueprint, or step by step
    ///   --blueprint <id>  a named stack (`t3_modern`, `rust_high_perf`)
    ///   --with <a,b,c>    components (list them: --list-components)
    ///   --detect          what package.json, compose files and friends declare
    ///   --from-source     the variables the code reads
    ///
    /// Writes into the template the project uses (`[defaults] example`, else
    /// .env.example, .env.sample or .env.template), creates `.env` from it,
    /// protects `.env` in `.gitignore`, and writes `.evnx.toml` with a [vars]
    /// entry per variable. A folder without its own `.evnx.toml` gets one,
    /// even inside a repository whose root has one. An existing `.env` is
    /// never replaced, and when `init` keeps a template you already have it
    /// leaves `.env` as it is: run `evnx sync --direction reverse` to add the
    /// names `.env` lacks.
    ///
    /// Cancelling a question (Esc, q, or No) writes nothing and exits 0.
    #[command(verbatim_doc_comment)]
    // Explicit: verbatim keeps the doc comment's final period in the summary,
    // and no command's summary ends with one (B1).
    #[command(about = "Interactive project setup — the template, .env and the .evnx.toml contract")]
    #[command(after_help = docs::INIT.after_help)]
    #[command(mut_arg("dir", |a| a.help("The folder to set up: the template, .env, .gitignore and .evnx.toml are written there. It must exist. Defaults to the current folder")))]
    #[command(mut_arg("yes", |a| a.help("Ask nothing. With nothing named: blank files, or, beside an existing template, .env from it. With --blueprint, --with or --detect: that stack.")))]
    #[command(mut_arg("dry_run", |a| a.help("Show what would be written — the template, `.env`, `.gitignore` and `.evnx.toml` — and write nothing. Asks no confirmation; a menu is still shown when nothing was named, and with no terminal it stops (exit 4): name what to preview (--yes, --with, --blueprint).")))]
    #[command(mut_arg("json", |a| a.help("Print the result as one JSON document on stdout (needs --yes or --dry-run: it never asks). The same fields as `evnx add --json`.")))]
    Init(Box<InitArgs>),

    /// Add environment variables to existing .env files.
    ///
    /// Subcommands:
    ///   service (or infra)  variables for any catalogue id (postgresql, vercel)
    ///   framework           variables for a framework (django)
    ///   blueprint           variables from a stack blueprint
    ///   custom              your own variables, as arguments or one prompt at a time
    ///   import              many variables from one file (.env, JSON, YAML, INI, …)
    ///
    /// Backing out of a menu or a custom question (Esc) ends the run with
    /// nothing written. Without a terminal, --yes is required for the write.
    // ⚠️ Not `args_conflicts_with_subcommands`: that also refuses every flag
    // written before the subcommand (`evnx add --path api service redis`),
    // which has always worked. `--list` with a subcommand is refused in `run`.
    #[command(
        after_help = docs::ADD.after_help,
        arg_required_else_help = true,
        verbatim_doc_comment
    )]
    #[command(mut_arg("dir", |a| a.global(true).help("Output path (default: current directory)")))]
    #[command(mut_arg("yes", |a| a.global(true)))]
    #[command(mut_arg("dry_run", |a| a.global(true).help("Show what would be added, skipped and kept; write nothing. Needs no terminal.")))]
    #[command(mut_arg("json", |a| a.global(true).help("Print the result as one JSON document on stdout (needs --yes or --dry-run: it never asks).")))]
    #[command(mut_arg("format", |a| a.global(true)))]
    Add(Box<AddArgs>),

    /// Remove variables from the env file, and the template and contract too.
    ///
    /// By default only the env file changes: `--env` or `--env-name`, else
    /// `[defaults] env_name`, else `.env`. The run then lists where each name
    /// still is, with the flag that clears it. Every byte that is not part of a
    /// removed entry stays as it was; the env file is kept as a `.bak` copy
    /// first.
    ///
    /// With --check, the exit code is 1 when a name is still somewhere.
    #[command(
        visible_alias = "rm",
        after_help = docs::REMOVE.after_help,
        arg_required_else_help = true
    )]
    #[command(mut_arg("dry_run", |a| a.help("Show what would be removed; write nothing. Needs no terminal.")))]
    #[command(mut_arg("json", |a| a.help("Print the result as one JSON document (needs --yes or --dry-run; with --check it never asks, so neither is needed).")))]
    Remove(Box<RemoveArgs>),

    /// Rename a variable where it stands, keeping its value and comments.
    ///
    /// Only the name changes: the line keeps its place, quotes, comments and
    /// `export`, and `${OLD}` in another value becomes `${NEW}`. By default
    /// one env file changes; `--all` takes every env file, the template and
    /// `[vars.OLD]` in `.evnx.toml`. Each file is kept as a `.bak` copy first.
    #[command(after_help = docs::RENAME.after_help, arg_required_else_help = true)]
    Rename(Box<RenameArgs>),

    /// Set one variable in the env file, in place.
    ///
    /// Only that line changes: its position, comments, `export` prefix and
    /// quoting stay. A name that is not in the file fills its `# NAME=`
    /// placeholder (the one `evnx align` writes) in place, or is added at the
    /// end. The file is written atomically, keeps its mode, and is kept as a
    /// `.bak` copy first; in a git repository `*.bak` is added to `.gitignore`
    /// when it is not covered. No template or contract is touched.
    ///
    /// Without a value, it is read from standard input when that is piped, and
    /// asked for when there is a terminal. A name that looks secret
    /// (`API_TOKEN`, `DB_PASSWORD`) is asked for with no echo, and a value
    /// typed on the command line works but warns: your shell keeps it.
    ///
    /// `--from-file PATH` (or `-` for standard input) reads the value from a
    /// file: a certificate, a key, a service-account JSON. Several lines are
    /// fine; the value is never printed.
    ///
    /// `--generate` makes a new random value for a secret the project makes
    /// itself (`SESSION_SECRET`, a password) and never prints it. A name
    /// someone else issues a value for is refused.
    ///
    /// `--fill` goes through every name in the file whose value is empty or a
    /// placeholder (`YOUR_KEY_HERE`, `changeme`) and asks for each one: a
    /// secret-looking name with no echo, Enter to skip. Nothing is written
    /// until the last answer, in one write with one `.bak`. It needs a
    /// terminal (exit 4 without one); `--dry-run` lists the names it would
    /// ask for. It sets names that are in the file; one that is only in the
    /// template is added by `evnx sync --direction reverse`.
    ///
    /// A value that is replaced is confirmed first, unless --yes. With no
    /// terminal and no value on stdin, the exit code is 4.
    #[command(after_help = docs::SET.after_help, arg_required_else_help = true)]
    #[command(mut_arg("dry_run", |a| a.help("Show what would change; write nothing. Needs no terminal.")))]
    #[command(mut_arg("json", |a| a.help("Print the result as JSON: names and statuses, never a value.")))]
    #[command(mut_arg("from_file", |a| a.conflicts_with("fill")))]
    Set(Box<SetArgs>),

    /// Print one variable's value, without sourcing the file.
    ///
    /// The value is printed alone, so `PORT=$(evnx get PORT)` works. It is
    /// read as `evnx run` would pass it on: quotes removed, escapes resolved,
    /// `${NAME}` expanded.
    ///
    /// A name that looks secret (`API_TOKEN`, `DB_PASSWORD`), or a value that
    /// looks like a credential, is refused without --reveal, also when the
    /// output is piped. `evnx get NAME --exists` prints nothing and says in
    /// the exit code whether the name is there, secret or not.
    ///
    /// A name that is not in the file exits 1.
    #[command(after_help = docs::GET.after_help, arg_required_else_help = true)]
    #[command(mut_arg("json", |a| a.help("Print the result as JSON. A secret value is left out unless --reveal.")))]
    Get {
        /// The variable to print.
        #[arg(value_name = "NAME")]
        name: String,

        #[command(flatten)]
        env: args::EnvArgs,

        #[command(flatten)]
        dir: args::DirArgs,

        /// Print nothing; exit 0 when the name is in the file, 1 when it is not.
        #[arg(long, conflicts_with_all = ["format", "json", "reveal"])]
        exists: bool,

        /// Print the value even when the name looks secret.
        #[arg(long)]
        reveal: bool,

        #[command(flatten)]
        output: args::OutputArgs,
    },

    /// Check .env against .env.example, find issues.
    ///
    /// `validate` checks everything; `spec check` and `sync --check` are fast name-only checks for hooks.
    #[command(after_help = docs::VALIDATE.after_help)]
    #[command(mut_arg("env", |a| a.help("Path to the environment file to check, or `-` to read stdin. Defaults to `.env`, or `[defaults] env_name` from `.evnx.toml`")))]
    #[command(mut_arg("example", |a| a.help("The template to compare against. Defaults to `.env.example`, or `[defaults] example` from `.evnx.toml`")))]
    #[command(mut_arg("format", |a| a.ignore_case(true).long_help("Output format. `json` is the machine-readable form, with a `summary` object for `jq`. `github` emits `::error` annotations that appear inline on a pull request.")))]
    #[command(mut_arg("dry_run", |a| a.help("With `--fix`, show what it would change and write nothing").long_help("With `--fix`, show what it would change and write nothing.\n\nNo `.env` change and no backup. The report and the exit code are those of the file as it stands; a secret `--fix` would generate is not shown, because the real run makes a new one.").requires("fix")))]
    #[command(mut_arg("yes", |a| a.help("With `--fix`, apply the fixes without asking").long_help("With `--fix`, apply the fixes without asking.\n\n`--fix` never stops to ask, so this changes nothing today; it is accepted so a script can say so, and holds if a confirmation is ever added.").requires("fix")))]
    Validate(Box<ValidateArgs>),

    /// Detect secrets that look real (AWS keys, tokens, etc.).
    ///
    /// `evnx scan rules …` manages rule files and `evnx scan hook …` a git
    /// pre-commit hook. A folder literally named `rules` or `hook` is scanned
    /// as `evnx scan ./rules`.
    #[command(after_help = docs::SCAN.after_help, args_conflicts_with_subcommands = true)]
    #[command(mut_arg("format", |a| a.ignore_case(true).long_help("Output format: `pretty`, `json`, `sarif` or `github`.\n\n`sarif` uploads to GitHub's Security tab; `github` emits `::error` annotations inline on a pull request; `json` carries a `summary` object for `jq`.")))]
    #[command(mut_arg("json", |a| a.help("Same as --format json: one JSON document with a `summary` object for `jq`.")))]
    Scan(Box<ScanArgs>),

    /// Compare two env files: keys missing or extra, and values between environments.
    ///
    /// Against a template (`.env.example`) only key names are compared; between
    /// two environments (`--against`) values are compared too.
    //
    // ⚠️ The first line said "Compare .env vs .env.example — show missing/extra
    // vars", and the command compared values against the template as well, so
    // a filled-in `.env` exited 1 on every real project (I-078). The rule is
    // in `after_help` (`docs::DIFF`), where clap prints it as written.
    #[command(after_help = docs::DIFF.after_help)]
    #[command(mut_arg("env", |a| a.help("The env file on the left of the comparison. Defaults to `.env`, or `[defaults] env_name` from `.evnx.toml`")))]
    #[command(mut_arg("example", |a| a.help("The template on the right: key names only, unless `--values` is given. Defaults to `.env.example`, or `[defaults] example`")))]
    #[command(mut_arg("format", |a| a.long_help("Output format. `patch` is a unified diff of the left file that `patch -p1` applies: it adds the missing names and, when values are compared, replaces the different ones. Keys only in the left file are kept and named in comment lines.")))]
    Diff(Box<DiffArgs>),

    /// Transform `.env` files into multiple output formats.
    ///
    /// Supports 15 formats including JSON, YAML, cloud configs,
    /// CI/CD variables, and infrastructure-as-code. It writes a file or prints
    /// one; `evnx migrate` is the command that deals with a provider.
    //
    // ⚠️ The examples live in `after_help` below, not here. clap strips the
    // markdown fence and collapses newlines in a doc comment, so a fenced block
    // renders as one unusable line with the backslash continuations inline and
    // the fence markers still visible. `after_help` is passed through verbatim.
    // (These are `//` comments on purpose: a `///` line here was printed by
    // `--help`, I-082.)
    #[command(after_help = "\
Examples:
  # Basic JSON conversion
  evnx convert --to json

  # Kubernetes secret with transformations
  evnx convert \\
    --to kubernetes --name myapp-env \\
    --include \"PROD_*\" \\
    --prefix \"MYAPP_\" \\
    --transform uppercase \\
    --output k8s-secret.yaml

  # A script that creates or updates every secret in a GCP project
  evnx convert --to gcp-secrets --project my-gcp-project -o upload.sh

  # A Kubernetes Secret for the secrets and a ConfigMap for the rest
  evnx convert --to kubernetes --name myapp --kind split -o k8s.yaml

  # A JSON file back into a .env, and a pipe in place of a file
  evnx convert --from json --to dotenv --env vars.json -o .env
  cat vars.json | evnx convert --from json --to dotenv --env -

  # Interactive mode (opens the format selector)
  evnx convert

convert writes a file; migrate prints a provider's own commands, or uploads to GitHub or Modal.

Supported formats:
  Generic:        json, yaml, shell, dotenv
  Cloud:          aws-secrets (JSON for create-secret),
                  gcp-secrets (--project), azure-keyvault (--vault-name)
  CI/CD:          github (text to paste into the GitHub web form)
  Containers:     docker-compose, kubernetes (--name, optional --namespace)
  IaC:            terraform (.tfvars; --terraform-declarations for variable blocks)
  Secret Managers: doppler, heroku (--heroku-app), vercel,
                  railway (experimental)

Aliases:
  k8s → kubernetes, tf → terraform, yml → yaml, env → dotenv
  compose → docker-compose

Use 'evnx convert' without --to for interactive format selection.

Full guide: https://docs.evnx.dev/cli/commands/convert
")]
    #[command(mut_arg("env", |a| a.help("Input file, or `-` to read standard input. Defaults to `.env`, or `[defaults] env_name` from `.evnx.toml`")))]
    #[command(mut_arg("yes", |a| a.help("Add the --output file to .gitignore without asking; with no --to, fail instead of showing the menu").long_help("Do not ask: add the --output file to .gitignore without the prompt (as `--gitignore`). With no `--to` it is an error naming `--to`, because the format menu is a question too.")))]
    #[command(mut_arg("dry_run", |a| a.help("With --output, check everything and say what would be written, but write nothing").requires("output")))]
    Convert(Box<ConvertArgs>),

    /// Move a .env into a secret manager: print the commands, or upload to GitHub or Modal.
    ///
    /// For eight destinations evnx prints the commands for you to run and
    /// contacts nothing; github uploads over the GitHub API, and modal through
    /// the `modal` command.
    /// `convert` writes a file; `migrate` prints a provider's own commands, or uploads to GitHub or Modal.
    // ⚠️ The first line said "Full migration workflow to secret managers", and
    // the banner "Generate destination commands" — true for eight of nine
    // (D-59). The examples were a `///` block, which clap folded into one line
    // (D-60, as convert's I-082); `after_help` is printed as written.
    #[cfg(feature = "migrate")]
    #[command(after_help = "\
Examples:
  # Print the commands, read them, then run them
  evnx migrate --to heroku --heroku-app my-app

  # Save the commands as a private script (0600), values included
  evnx migrate --to gcp-secret-manager --project my-gcp-project -o upload.sh

  # Run them straight away
  evnx migrate --to heroku --heroku-app my-app --print-only | sh

  # Another environment: .env.production
  evnx migrate --env-name production --to azure-keyvault --vault-name prod-vault

  # Upload to GitHub Actions from CI (token from GITHUB_TOKEN)
  evnx migrate --to github --repo owner/repo --yes --skip-existing

  # Preview: no commands printed, nothing uploaded. The target flags
  # (--heroku-app and the like) are optional here; a real run needs them.
  evnx migrate --to doppler --project myapp --doppler-config dev --dry-run
  evnx migrate --to heroku --dry-run

  # Vercel: the commands fail on a variable that exists unless --overwrite
  evnx migrate --to vercel --overwrite

Destinations:
  Prints commands: aws-secrets-manager (--secret-name), gcp-secret-manager (--project),
                   azure-keyvault (--vault-name), heroku (--heroku-app), vercel,
                   doppler, infisical, railway (experimental)
  Uploads:         github (--repo; GITHUB_TOKEN)

TLS (GitHub upload): evnx trusts its bundled root certificates plus any in the PEM bundle
named by SSL_CERT_FILE or the directory named by SSL_CERT_DIR. Behind a TLS-inspecting
proxy, set SSL_CERT_FILE to your organisation's CA bundle.

Full guide: https://docs.evnx.dev/cli/commands/migrate
")]
    #[command(mut_arg("env", |a| a.help("The .env file to read (default: .env, or `[defaults] env_name`)")))]
    #[command(mut_arg("env_name", |a| a.help("Read `.env.<NAME>` instead of `.env`.").long_help("Read `.env.<NAME>` instead of `.env`.\n\n`--env-name production` reads `.env.production`. A name whose file does not exist is an error listing the environments that do. Without it, `[defaults] env_name` in `.evnx.toml` applies, as for the other commands.")))]
    #[command(mut_arg("dry_run", |a| a.help("Preview what would be migrated without making any changes")))]
    #[command(mut_arg("yes", |a| a.help("Upload without asking \"Proceed with migration?\" (github).").long_help("Upload without asking \"Proceed with migration?\" (github).\n\nFor CI. Without a terminal and without `--yes` the upload stops before contacting GitHub (exit 4). It does not answer \"overwrite?\": a secret that already exists still needs `--overwrite` or `--skip-existing`.")))]
    Migrate(Box<MigrateOptions>),

    /// Keep .env and .env.example in sync.
    #[command(after_help = docs::SYNC.after_help)]
    #[command(mut_arg("env", |a| a.help("The environment file to sync from (forward) or into (reverse). Defaults to `.env`, or `[defaults] env_name` from `.evnx.toml`")))]
    #[command(mut_arg("example", |a| a.help("The template to sync into (forward) or from (reverse). Defaults to `.env.example`, or `[defaults] example`")))]
    #[command(mut_arg("format", |a| a.long_help("Output format, in every mode.\n\n`json` prints the `--check` report on stdout and nothing else. A run that writes (or, with `--dry-run`, would write) adds an `added` array: the names added to the target, sorted. A run that would stop to ask needs `--yes` or `--dry-run`.")))]
    #[command(mut_arg("yes", |a| a.help("Skip the prompts and add placeholder values; with `--prune`, also remove without asking").long_help("Skip the prompts and add placeholder values.\n\nWithout a terminal, or with CI set, sync does this anyway and says so. With `--prune` it also confirms the removal.")))]
    Sync {
        #[command(flatten)]
        args: SyncArgs,
    },

    /// Give .env files the template's sections, comments and key order, keeping their values.
    ///
    /// Each assignment is moved exactly as written; a key the file lacks gets a
    /// `# KEY=` placeholder, and keys the template lacks are kept at the end.
    /// Prints file names, key names and line numbers, never a value.
    #[command(after_help = docs::ALIGN.after_help)]
    Align {
        #[command(flatten)]
        args: AlignArgs,
    },

    /// Generate config files from templates.
    #[command(after_help = docs::TEMPLATE.after_help)]
    #[command(
        override_usage = "evnx template [OPTIONS] <INPUT> <OUTPUT>\n       evnx template [OPTIONS] --input <FILE> --output <FILE>"
    )]
    #[command(mut_arg("env", |a| a.help("The environment file to take values from. Defaults to `.env`, or `[defaults] env_name` from `.evnx.toml`")))]
    #[command(mut_arg("dry_run", |a| a.long_help("Render and report what would be written, and write nothing.\n\nFails where the real run would (an unknown filter, an unresolved placeholder without `--allow-unresolved`, a missing directory without `--mkdir`). Never prints the rendered text, and leaves `.gitignore` alone.")))]
    #[command(mut_arg("yes", |a| a.help("Add the output file to .gitignore without asking").long_help("Do not ask: add the output file to .gitignore without the prompt (as `--gitignore`). An explicit `--no-gitignore` wins.")))]
    Template(Box<TemplateArgs>),

    /// Create encrypted backup of .env.
    #[cfg(feature = "backup")]
    #[command(after_help = docs::BACKUP.after_help)]
    Backup {
        /// Path to the .env file to back up.
        env: Option<String>,

        /// Back up `.env.<NAME>` instead.
        ///
        /// `--env-name production` resolves to `.env.production`. A name whose
        /// file does not exist is an error listing the environments that do.
        #[arg(long, value_name = "NAME", conflicts_with = "env")]
        env_name: Option<String>,

        /// Destination path for the encrypted backup (default: <env>.backup).
        #[arg(long)]
        output: Option<String>,

        /// Path to a file holding the passphrase.
        ///
        /// Enables non-interactive / CI usage. The file's contents are read and
        /// fed into Argon2id in place of a typed passphrase. UTF-8 content is
        /// used with leading and trailing whitespace trimmed; binary content is
        /// Base64-encoded first. It must come to at least 8 characters, as a
        /// typed passphrase must.
        ///
        /// `evnx restore` takes the same flag, so one file round-trips.
        /// EVNX_PASSWORD is honoured too, at lower priority, so a scheduled
        /// backup needs no passphrase on disk; when both are set, the file
        /// wins and a warning says so.
        ///
        /// Examples:
        ///   evnx backup --key-file /run/secrets/evnx-pass
        ///   EVNX_PASSWORD=$PASS evnx backup
        #[arg(long = "key-file", alias = "password-file", value_name = "PATH")]
        password_file: Option<String>,

        /// Number of previous backups to retain alongside the new one.
        ///
        /// Once the new backup is written, existing ones shift up one place:
        /// <output> → <output>.1 → … → <output>.N. The one already at <output>.N
        /// is replaced by the shift (with a warning); files past it are never
        /// touched. Set to 0 to disable rotation (overwrite silently).
        /// Defaults to `3`, or `[backup] keep` from `.evnx.toml`.
        #[arg(long, value_name = "N")]
        keep: Option<u32>,

        /// Re-decrypt the backup after writing and verify content integrity.
        ///
        /// Costs one more Argon2id round (a fraction of a second to about a
        /// second, depending on the machine) but proves the backup is readable
        /// before you discard the source file. A failed check exits 2.
        #[arg(long)]
        verify: bool,

        /// Add the backup file to .gitignore, without asking.
        ///
        /// The backup is encrypted: committing it is as safe as its
        /// passphrase. Without this flag or --no-gitignore, .gitignore is left
        /// alone.
        #[arg(long, conflicts_with = "no_gitignore")]
        gitignore: bool,

        /// Leave .gitignore alone and skip the reminder about committing the backup.
        #[arg(long, conflicts_with = "gitignore")]
        no_gitignore: bool,
    },

    /// Restore from encrypted backup.
    #[cfg(feature = "backup")]
    #[command(after_help = docs::RESTORE.after_help)]
    Restore(Box<RestoreArgs>),

    /// Manage your evnx cloud account.
    #[cfg(feature = "cloud")]
    #[command(after_help = docs::AUTH.after_help)]
    Auth {
        #[command(subcommand)]
        command: Box<AuthCommands>,

        /// evnx server to talk to. Overrides EVNX_SERVER and config.toml.
        #[arg(long, value_name = "URL", global = true)]
        server: Option<String>,
    },

    /// Manage organisations — billing and a directory.
    ///
    /// An organisation does not give anyone access to a vault. It owns a
    /// plan and a set of seats; a seat decides which plan's limits apply to the
    /// holder. Sharing a vault is `evnx vault share`, and only someone who holds
    /// the key can do it.
    #[cfg(feature = "cloud")]
    #[command(after_help = docs::ORG.after_help)]
    Org {
        #[command(subcommand)]
        command: OrgCommands,

        /// evnx server to talk to. Overrides EVNX_SERVER and config.toml.
        #[arg(long, value_name = "URL", global = true)]
        server: Option<String>,
    },

    /// Manage encrypted vaults.
    #[cfg(feature = "cloud")]
    #[command(after_help = docs::VAULT.after_help)]
    Vault {
        #[command(subcommand)]
        command: VaultCommands,

        /// evnx server to talk to. Overrides EVNX_SERVER and config.toml.
        #[arg(long, value_name = "URL", global = true)]
        server: Option<String>,
    },

    /// Sync encrypted .env files with evnx cloud.
    ///
    /// Secrets are encrypted on this machine before upload. The server stores
    /// ciphertext and cannot read them.
    ///
    /// A failed request to the server has its own exit code (10-15), the same
    /// for `evnx auth`, `evnx vault` and `evnx org`; `evnx cloud run` returns the
    /// command's own code once it has started. See the table below.
    ///
    /// TLS: evnx trusts its bundled root certificates plus any in the PEM
    /// bundle named by SSL_CERT_FILE or the directory named by SSL_CERT_DIR
    /// (files ending .pem or .crt, or hashed names like a1b2c3d4.0). Behind a
    /// TLS-inspecting proxy, set SSL_CERT_FILE to your organisation's CA
    /// bundle. A variable that names a missing path or a file with no
    /// certificate is an error, exit 13.
    // `verbatim_doc_comment` keeps the line breaks of the paragraph above.
    #[cfg(feature = "cloud")]
    // `about` without the period: `verbatim_doc_comment` would keep it, and no
    // other line of `evnx commands` or `--help` ends with one.
    #[command(
        verbatim_doc_comment,
        about = "Sync encrypted .env files with evnx cloud",
        after_help = docs::CLOUD.after_help
    )]
    Cloud {
        #[command(subcommand)]
        command: Box<CloudCommands>,

        /// evnx server to talk to. Overrides EVNX_SERVER and config.toml.
        ///
        /// Plain http:// is refused for anything but a loopback address, because
        /// the access and refresh tokens travel in request headers.
        #[arg(long, value_name = "URL", global = true)]
        server: Option<String>,
    },

    /// Compare or sync .env with a hosting platform's variables (Vercel).
    ///
    /// `diff` shows what differs between a local .env and a Vercel environment;
    /// `pull` writes Vercel's readable values into the local file. Vercel has two
    /// kinds of variable: a Config value can be read back, a Secret never can, so
    /// `diff` cannot compare Secrets and `pull` cannot fetch them. Values are
    /// never printed.
    ///
    /// Needs a Vercel token in VERCEL_TOKEN (or --token-file) and a project
    /// (--project, VERCEL_PROJECT_ID, or .vercel/project.json from `vercel link`).
    ///
    /// A failed Vercel request has its own exit code (10, 11, 13, 15; 14 when
    /// `push` finds a variable changed on Vercel). See the table below.
    // `verbatim_doc_comment` keeps the line breaks of the paragraph above.
    #[cfg(feature = "net")]
    #[command(
        verbatim_doc_comment,
        about = "Compare or sync .env with a hosting platform's variables (Vercel)",
        after_help = docs::PLATFORM.after_help
    )]
    Platform {
        #[command(subcommand)]
        command: Box<PlatformCommands>,
    },

    /// Diagnose common setup issues.
    #[command(about = "Check .env files, Git config, project structure, and security")]
    #[command(after_help = docs::DOCTOR.after_help)]
    #[command(mut_arg("dir", |a| a.help("Project directory to analyze (same as the positional argument). Giving both is an error rather than a silent preference.")))]
    #[command(mut_arg("format", |a| a.ignore_case(true).long_help("Output format: `pretty` or `json`.\n\n`EVNX_OUTPUT_JSON=1` does the same thing. `--format` and `--json` win when given.\n\nUnknown values are an error, not a silent fall back to `pretty`: a typo in a CI step must not quietly turn a JSON contract into prose that the next `jq` in the pipeline cannot read.")))]
    #[command(mut_arg("json", |a| a.help("Same as --format json.")))]
    Doctor {
        /// Project directory to analyze
        #[arg(default_value = ".", index = 1, conflicts_with = "dir")]
        path: String,

        #[command(flatten)]
        dir: args::DirArgs,

        /// Repair what can be repaired, instead of only reporting it.
        ///
        /// Fixes are conservative and local: `.gitignore` gains the `.env` and `.env.*`
        /// entries `evnx init` writes, and every env file other users can read
        /// is set to 0600 — a symlinked one only when its target is inside the
        /// project. Every fix is checked again afterwards; one that did not
        /// work says "not fixed". Nothing is deleted, nothing is committed, and
        /// no file's contents are edited (but see `--modal`).
        ///
        /// With `--all` it repairs the same things and nothing more: it never
        /// runs `validate --fix`.
        #[arg(long)]
        fix: bool,

        /// Accepted with --fix, as on every other command that writes:
        /// `doctor --fix` asks nothing, so there is nothing to confirm.
        #[arg(short = 'y', long, requires = "fix")]
        yes: bool,

        /// Also run `validate`, `sync --check` and `scan`, in one report.
        ///
        /// Each part is the command of that name with its defaults, read from
        /// this project's `.evnx.toml`. `validate` runs when there is an env
        /// file and either a template or a `[vars]` contract in `.evnx.toml`
        /// (a project with only the contract is still validated).
        /// `sync --check` looks both ways and is skipped, with a note, when
        /// there is no template. The verdict is the
        /// worst of the parts: 1 if any found something, 2 if any could not run.
        /// With `--format json`, the document has a `sections` object with
        /// `doctor`, `validate`, `sync` and `scan` (`run.schema_version` 2).
        #[arg(long)]
        all: bool,

        /// Also check the Modal app: settings read at import, secrets on a
        /// command line, `required_keys` and more (M001 to M009).
        ///
        /// Reads `app_file` under `[targets.modal]` in `.evnx.toml`, or every
        /// `*.py` in the project folder that imports `modal`. Contacts nothing.
        /// With `--fix` it adds `required_keys` to `Secret.from_name` calls that
        /// fit on one line, and changes nothing else in the file.
        #[arg(long, conflicts_with = "all")]
        modal: bool,

        /// Count warnings as problems, so they affect the exit code.
        ///
        /// Without it, warnings are reported and exit 0 — a missing
        /// `.env.example` should not fail a build that never asked it to.
        #[arg(long)]
        strict: bool,

        /// With no env file, skip (exit 0) and say so.
        ///
        /// For pre-commit hooks: a fresh clone has a template and no `.env`,
        /// and doctor calls that an error, which would block every new
        /// contributor's first commit. Not for CI, where a check that never
        /// ran must not pass.
        #[arg(long)]
        skip_without_env: bool,

        #[command(flatten)]
        output: args::OutputArgs,

        /// Show detailed diagnostic output
        #[arg(short, long)]
        verbose: bool,
    },

    /// Declare what each variable is: required, format, secret.
    ///
    /// Writes `[vars.*]` into `.evnx.toml` — the contract `.env.example` cannot
    /// express. A project with no contract behaves exactly as it does today.
    #[command(after_help = docs::SPEC.after_help)]
    Spec {
        #[command(subcommand)]
        action: SpecAction,
    },

    /// List the copies evnx kept before changing a file: which file, which
    /// command, when.
    ///
    /// `set`, `add`, `remove`, `align`, `sync`, `validate --fix`,
    /// `diff --format patch --interactive`, `restore`, `cloud pull` and
    /// `platform pull` keep the file as it was in `<file>.bak` (one per file)
    /// and record it in `.evnx/backups.json`. Never shows a value.
    #[command(after_help = docs::HISTORY.after_help)]
    #[command(mut_arg("json", |a| a.help("One JSON document on stdout.")))]
    History {
        #[command(flatten)]
        output: args::OutputArgs,
    },

    /// Show every effective setting and where it came from.
    ///
    /// One row per setting: the key, its value and its source, which is
    /// `default`, a line of `.evnx.toml`, an environment variable, a flag or a
    /// policy file. Credentials are shown only as `set (hidden)` or `not set`.
    /// Settings that belong to one run, such as `scan --severity`, are flags of
    /// that command and are not listed.
    #[command(after_help = docs::CONFIG.after_help, arg_required_else_help = true)]
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },

    /// Put a file back as it was before evnx last changed it.
    ///
    /// Swaps the file and its `<file>.bak`, so running it again puts the newer
    /// text back. Shows what changes by name, never a value, and asks first.
    /// `--clear` deletes the copies instead. Not for `evnx backup` archives:
    /// those are `evnx restore`.
    #[command(after_help = docs::UNDO.after_help)]
    Undo {
        /// The file to put back, e.g. `.env`. Default: the only one with a copy.
        file: Option<String>,

        #[command(flatten)]
        confirm: args::ConfirmArgs,

        #[command(flatten)]
        dry: args::DryRunArgs,

        /// Delete the copies (all, or FILE's) instead of putting one back.
        #[arg(long)]
        clear: bool,
    },

    /// List what evnx reads from a `.env`: line, key and flags, never a value.
    ///
    /// Flags say whether each value is empty, a placeholder or a secret, and
    /// whether the line is exported, spans several lines, is overridden by a
    /// later line (`duplicate`) or holds a `${NAME}` reference (`expands`). The
    /// JSON adds how it is quoted and the value's length. Every problem in the
    /// file is listed, and the exit code is 1 when there is one. A file saved
    /// by PowerShell's `>` is refused (exit 2): save it as UTF-8.
    /// `--format json` is what `evnx validate --input-format json` reads.
    #[command(after_help = docs::PARSE.after_help)]
    Parse {
        /// The file to read, or `-` for stdin. Defaults to `.env`, or
        /// `[defaults] env_name`.
        #[arg(long)]
        env: Option<String>,

        /// Read `.env.<NAME>` instead of `.env`.
        #[arg(long, value_name = "NAME", conflicts_with = "env")]
        env_name: Option<String>,

        #[command(flatten)]
        output: args::OutputArgs,

        /// Print each value too, in plain text.
        ///
        /// Refused when stdout is a terminal, unless --show-values: a value
        /// printed there stays in the scrollback.
        #[arg(long)]
        values: bool,

        /// Print the values to a terminal anyway. Implies --values.
        #[arg(long)]
        show_values: bool,
    },

    /// Run a command with a `.env`'s variables in its environment.
    ///
    /// The local `evnx cloud run`: the file is read and handed to the child
    /// process in its environment block, never its arguments, so `ps` shows
    /// the command and not the values, and the command never reads `.env`
    /// itself. evnx's own `EVNX_*` settings are not passed on.
    ///
    /// The command runs directly, not through a shell. For a pipeline or a
    /// builtin, ask for one: `-- sh -c 'a | b'`. Exits with the command's code.
    #[command(after_help = docs::RUN.after_help)]
    #[command(override_usage = "evnx run [OPTIONS] -- <COMMAND>...")]
    Run(Box<RunArgs>),

    /// Every command this build has, and which features it was compiled with.
    ///
    /// "This build" is the point. `cloud`, `migrate` and `backup` are
    /// optional features, so two binaries of the same version can have very
    /// different command sets — and nothing else tells you which one you have.
    /// The version number alone does not say which commands a binary has.
    ///
    /// `-q` has no effect: the list is the answer.
    ///
    /// `surface` is accepted as another name for `commands`.
    #[command(name = "commands", visible_alias = "surface", after_help = docs::COMMANDS.after_help)]
    #[command(mut_arg("format", |a| a.long_help("Output format. `json` is the whole command tree, for tooling.\n\nVersioned by a `schema` field, so the shape can change without breaking anyone. The plain output carries no such promise — do not parse it.")))]
    #[command(mut_arg("json", |a| a.help("The whole command tree as JSON, for tooling. Same as --format json.")))]
    Surface {
        #[command(flatten)]
        output: args::OutputArgs,

        /// One line instead of indented JSON. Requires `--format json` (or `--json`).
        #[arg(long)]
        compact: bool,
    },

    /// Generate shell completions.
    ///
    /// The script is written to stdout and covers the commands this build has.
    /// `-q` has no effect: the script is the answer.
    #[command(after_help = docs::COMPLETIONS.after_help)]
    Completions {
        /// The shell to write the script for, in any case.
        #[arg(value_enum, ignore_case = true)]
        shell: clap_complete::Shell,
    },

    /// Show how to upgrade, and optionally whether a newer release exists.
    ///
    /// Without `--check` this contacts nothing: it reads the path of the running
    /// binary, and the files pip leaves beside it, to work out which channel
    /// installed it — cargo, Homebrew, Scoop, winget, npm, pip, pipx or the install
    /// script — and prints that channel's upgrade command. Where the install
    /// script and pip share a folder and nothing tells them apart, it prints
    /// both; where it cannot tell at all, every channel's.
    ///
    /// evnx never replaces its own binary. Each package manager owns the file
    /// it installed, and a self-updating binary fights it — Homebrew and winget
    /// would then report a version they did not install.
    ///
    /// `--check` trusts evnx's bundled root certificates plus any in the PEM
    /// bundle named by SSL_CERT_FILE or the directory named by SSL_CERT_DIR.
    /// Behind a TLS-inspecting proxy, set SSL_CERT_FILE to your organisation's
    /// CA bundle.
    #[command(after_help = docs::UPDATE.after_help)]
    #[command(mut_arg("format", |a| a.long_help("With `--check` or `--list`: the answer as JSON on stdout.\n\n`--check`: `schema` (1), `installed`, `latest`, `status` (`current`, `behind` or `ahead`), `channel`, `command` (null when evnx cannot name one), `release_url` and `other_copies`. `--list`: `schema` (1), `count` and `copies`. The exit code is the same as without it.")))]
    #[command(mut_arg("json", |a| a.help("With `--check` or `--list`: the answer as JSON on stdout. Same as --format json.")))]
    Update {
        /// Ask api.github.com for the latest release.
        ///
        /// The only network request this command makes, and it is made only when
        /// you pass this flag. Nothing is sent but the request itself.
        ///
        /// Needs a build with network support (`cloud`, `migrate` or `net`); a bare
        /// `cargo install evnx` has none, and says so.
        #[arg(long)]
        check: bool,

        /// List every copy of evnx on this machine, and which one runs.
        ///
        /// Looks on PATH, in order, then in the folders installers use (cargo,
        /// npm, pipx, Homebrew, ~/.local/bin). Versions are read from what the
        /// installer left; a copy with none is run with `--version`, for at most
        /// two seconds, and the output says so. No network. Exits 0 however
        /// many copies there are; `--json` gives `count` for a script to decide.
        #[arg(long, conflicts_with = "check")]
        list: bool,

        #[command(flatten)]
        output: args::OutputArgs,
    },
}

/// The options of `evnx init`, boxed in [`Commands::Init`] so the enum stays small (RUST-16).
#[derive(Args, Debug)]
pub struct InitArgs {
    #[command(flatten)]
    pub dir: args::DirArgs,

    #[command(flatten)]
    pub confirm: args::ConfirmArgs,

    /// Generate from a named stack blueprint, e.g. `t3_modern`.
    ///
    /// Selects Blueprint mode without prompting. An unknown id is an error
    /// that lists the valid ones, so this doubles as the way to see them.
    ///
    /// A blueprint is a shorthand for a component list — `t3_modern` is
    /// `--with nextjs,postgresql,clerk,aws_s3,stripe,github_actions,vercel`.
    #[arg(long, value_name = "ID", conflicts_with = "with")]
    pub blueprint: Option<String>,

    /// Name the components directly, e.g. `--with nextjs,postgresql,stripe`.
    ///
    /// Ten fixed blueprints cannot span the stacks people have — "Django +
    /// Kafka + Clerk" needed someone to add a `django_kafka_clerk` stack
    /// before it could be expressed. This names the pieces instead.
    ///
    /// Repeatable and comma-separated: `--with a,b --with c` is the same as
    /// `--with a,b,c`. An unknown name is an error that suggests near
    /// matches; `--list-components` prints them all.
    #[arg(long, value_name = "LIST", value_delimiter = ',', num_args = 1..)]
    pub with: Vec<String>,

    /// Print every component `--with` accepts, and exit.
    ///
    /// With --json, the list as one JSON document. `--yes` is accepted and
    /// changes nothing: listing never asks.
    // ⚠️ `--yes` was a conflict, so a CI script that adds `--yes` out of habit
    // got an argument error for a listing (F04-b).
    #[arg(long, conflicts_with_all = ["with", "blueprint"])]
    pub list_components: bool,

    /// Print every blueprint `--blueprint` accepts, with its components,
    /// and exit.
    ///
    /// With --json, the list as one JSON document. Each blueprint is a
    /// shorthand for a `--with` list, shown beside it.
    // E5 (F03-a, F12-e): the only way to see the ids was a wrong id.
    #[arg(long, conflicts_with_all = ["with", "blueprint", "list_components"])]
    pub list_blueprints: bool,

    /// Accept what the project declares, without asking.
    ///
    /// Run interactively with no flags, `init` reads `package.json`,
    /// `docker-compose.yml` and friends and proposes what it finds. This is
    /// how a script says yes to that proposal.
    ///
    /// Detection is a heuristic — a `stripe` dependency in a test fixture
    /// looks exactly like one in a checkout flow. Prefer `--with` where the
    /// answer is known; this is for bootstrapping a project you trust.
    // ⚠️ No longer conflicts with `--yes`. `--detect` already implies it —
    // `init/mod.rs` passes `yes: yes || detect_flag`, because accepting the
    // proposal without asking is what detection is for. Rejecting the
    // combination meant a CI script that passes `--yes` out of habit got an
    // argument error for asking twice for the same thing.
    #[arg(long, conflicts_with_all = ["with", "blueprint"])]
    pub detect: bool,

    /// Build the template from the variables the code actually reads.
    ///
    /// Scans the project's source and compares it to `.env.example`, so it
    /// finds both what is missing and what is declared but named nowhere —
    /// the second being something no other evnx command can tell you, since
    /// they all treat `.env.example` as the definition of "required".
    ///
    /// A heuristic. Variables consumed entirely inside a library, and
    /// dynamic access like `process.env[key]`, are invisible in principle.
    ///
    /// Only ever appends, so it cannot be combined with --force.
    // `force` used to be accepted here and silently ignored (I-012).
    #[arg(long, conflicts_with_all = ["with", "blueprint", "detect", "list_components", "force"])]
    pub from_source: bool,

    /// Overwrite the existing template (.env.example, or the one
    /// `[defaults] example` names).
    ///
    /// The template is normally a tracked, hand-maintained file, so init
    /// asks before replacing it and refuses outright under --yes. This is how
    /// a script says it meant to replace it. `.env` is never overwritten.
    /// Not valid with --from-source, which only appends.
    #[arg(long)]
    pub force: bool,

    /// Write `.env.<NAME>` instead of `.env`.
    ///
    /// `--env-name production` creates or fills `.env.production` from the
    /// template; the template and `.gitignore` are the project's, as without
    /// it. Defaults to `[defaults] env_name` from `.evnx.toml`.
    #[arg(long, value_name = "NAME")]
    pub env_name: Option<String>,

    #[command(flatten)]
    pub dry: args::DryRunArgs,

    #[command(flatten)]
    pub output: args::OutputArgs,

    /// Make this folder a project of its own: write `.evnx.toml` here,
    /// even when the repository's root already has one, and take no
    /// `[defaults]` from it. This is what init does anyway for
    /// a folder without its own `.evnx.toml`; the flag is kept for scripts.
    #[arg(long)]
    pub here: bool,

    /// Write no `[vars]` contract into `.evnx.toml`: only the env files and
    /// `.gitignore`, as `cp .env.example .env` would. The contract is what
    /// `evnx validate` checks names and formats against; it is safe to
    /// delete, and `evnx spec init` writes one later. When init adopts named
    /// env files it still sets `[defaults] env_name`.
    #[arg(long)]
    pub no_contract: bool,
}

/// The options of `evnx add`, boxed in [`Commands::Add`] so the enum stays small (RUST-16).
#[derive(Args, Debug)]
pub struct AddArgs {
    #[command(subcommand)]
    pub target: Option<AddTarget>,

    /// List every id `add` takes: services, infrastructure, frameworks
    /// and blueprints.
    #[arg(long)]
    pub list: bool,

    #[command(flatten)]
    pub dry: args::DryRunArgs,

    #[command(flatten)]
    pub output: args::OutputArgs,

    #[command(flatten)]
    pub dir: args::DirArgs,

    #[command(flatten)]
    pub confirm: args::ConfirmArgs,

    /// Write to `.env.<NAME>` instead of `.env` (one file per run; loop
    /// over names for several). `prod` and `.env.prod` both work.
    /// Defaults to `[defaults] env_name`.
    #[arg(long, value_name = "NAME", global = true)]
    pub env_name: Option<String>,

    /// The template to add names to, from the project folder. Default:
    /// the environment's own (`.env.<NAME>.example`) when there is one,
    /// else `[defaults] example`, else `.env.example`.
    #[arg(long, value_name = "FILE", global = true)]
    pub example: Option<String>,

    /// Write only the env file: no names into the template, and no
    /// template created. For a server that keeps `.env.prod` alone.
    #[arg(long, global = true, conflicts_with = "example")]
    pub no_template: bool,
}

/// The options of `evnx set`, boxed in [`Commands::Set`] so the enum stays small (RUST-16).
#[derive(Args, Debug)]
pub struct SetArgs {
    /// The variable, as NAME or NAME=VALUE.
    #[arg(
        value_name = "NAME[=VALUE]",
        required_unless_present = "fill",
        conflicts_with = "fill"
    )]
    pub assignment: Option<String>,

    #[command(flatten)]
    pub env: args::EnvArgs,

    #[command(flatten)]
    pub dir: args::DirArgs,

    /// Do nothing when the name is already in the file.
    #[arg(long, conflicts_with = "fill")]
    pub if_missing: bool,

    /// Ask for every name whose value is empty or a placeholder.
    #[arg(long)]
    pub fill: bool,

    /// With --fill: only names matching these globs (comma-separated or repeated).
    #[arg(long, value_name = "GLOB", value_delimiter = ',', requires = "fill")]
    pub only: Vec<String>,

    #[command(flatten)]
    pub file: args::FromFileArgs,

    /// Make a new random value: 32 bytes, as 64 hex characters.
    ///
    /// For secrets the project makes itself: `SECRET_KEY`, `JWT_SECRET`,
    /// `SESSION_SECRET` and the like, and passwords. A name someone else
    /// issues a value for (`STRIPE_KEY`) is refused, unless `.evnx.toml` has
    /// `generate = "hex"` under `[vars.NAME]`. BYTES is 16 to 128. The value
    /// is never printed. With --fill, every empty or placeholder name that
    /// may be generated gets one, with no questions.
    #[arg(
        long,
        value_name = "BYTES",
        num_args = 0..=1,
        require_equals = true,
        value_parser = clap::value_parser!(u16).range(16..=128),
        conflicts_with_all = ["from_file", "base64", "keep_trailing_newline"],
        help_heading = "Value"
    )]
    pub generate: Option<Option<u16>>,

    #[command(flatten)]
    pub dry: args::DryRunArgs,

    #[command(flatten)]
    pub confirm: args::ConfirmArgs,

    #[command(flatten)]
    pub output: args::OutputArgs,
}

/// The options of `evnx remove`, boxed in [`Commands::Remove`] so the enum stays small (RUST-16).
#[derive(Args, Debug)]
pub struct RemoveArgs {
    /// Variable names, or quoted globs (`'TEST_*'`). Case-sensitive.
    #[arg(required = true, value_name = "NAME")]
    pub names: Vec<String>,

    #[command(flatten)]
    pub dir: args::DirArgs,

    #[command(flatten)]
    pub dry: args::DryRunArgs,

    #[command(flatten)]
    pub confirm: args::ConfirmArgs,

    #[command(flatten)]
    pub output: args::OutputArgs,

    /// Remove from this env file instead of `.env`.
    #[arg(long, value_name = "FILE", conflicts_with_all = ["env_name", "all"])]
    pub env: Option<String>,

    /// Remove from `.env.<NAME>` instead of `.env`. Defaults to
    /// `[defaults] env_name`.
    #[arg(long, value_name = "NAME", conflicts_with = "all")]
    pub env_name: Option<String>,

    /// Also remove from the template (`.env.example`, or `[defaults] example`).
    #[arg(long)]
    pub template: bool,

    /// Also remove the `[vars.NAME]` declaration from `.evnx.toml`.
    #[arg(long)]
    pub contract: bool,

    /// Remove from every environment file, the template and the contract.
    #[arg(long)]
    pub all: bool,

    /// A name found nowhere is not an error (for scripts that run twice).
    #[arg(long)]
    pub ignore_missing: bool,

    /// Keep no `.bak` copy of the env files (needs --yes; refused for a
    /// file git tracks).
    #[arg(long)]
    pub no_backup: bool,

    /// Remove a name even when a line that stays refers to it
    /// (`URL=http://h/${PORT}`). Without it, remove names those lines and
    /// changes nothing.
    #[arg(long)]
    pub allow_dangling: bool,

    /// Let a pattern remove every variable in a file (`remove '*'`). Needed
    /// with --yes or without a terminal; in a terminal, typing the count
    /// does the same.
    #[arg(long)]
    pub all_names: bool,

    /// Only look: exit 1 if any NAME is still in an environment file, the
    /// template or `.evnx.toml`, listing where; 0 if it is gone everywhere.
    ///
    /// Read-only, for CI. Always looks everywhere (`.env`, every
    /// `.env.<NAME>`, the template, `[vars]`), so it takes no scope flags.
    /// Exit 2 means no verdict: a file it cannot read whole.
    #[arg(
        long,
        conflicts_with_all = [
            "template", "contract", "all", "env", "env_name", "dry_run", "yes",
            "ignore_missing", "no_backup", "allow_dangling", "all_names",
        ]
    )]
    pub check: bool,
}

/// The options of `evnx rename`, boxed in [`Commands::Rename`] so the enum stays small (RUST-16).
#[derive(Args, Debug)]
pub struct RenameArgs {
    /// The name now. Case-sensitive.
    pub old: String,

    /// The name it should have.
    pub new: String,

    #[command(flatten)]
    pub dir: args::DirArgs,

    #[command(flatten)]
    pub files: args::EnvArgs,

    #[command(flatten)]
    pub dry: args::DryRunArgs,

    #[command(flatten)]
    pub confirm: args::ConfirmArgs,

    /// Rename in every environment file, the template and the contract.
    #[arg(long, conflicts_with_all = ["env", "env_name"])]
    pub all: bool,

    /// Rename even though NEW is already there: its line stays and OLD's goes.
    #[arg(long)]
    pub force: bool,

    /// Also list the source lines that still say OLD. Code is never edited.
    #[arg(long)]
    pub code: bool,
}

/// The options of `evnx validate`, boxed in [`Commands::Validate`] so the enum stays small (RUST-16).
#[derive(Args, Debug)]
pub struct ValidateArgs {
    #[command(flatten)]
    pub files: args::FileArgs,

    /// How to read `--env`: `dotenv` or `json`.
    ///
    /// `json` takes a flat `{"KEY": "value"}` object, or what
    /// `evnx parse --format json --values` prints. It is never guessed:
    /// `.env` text may start with `{`.
    #[arg(long, value_enum, value_name = "FORMAT", default_value = "dotenv")]
    pub input_format: crate::commands::validate::InputFormat,

    /// Also report variables that are present but not declared.
    ///
    /// Measured against `.env.example`, or against `[vars]` when the project
    /// has a contract. Without it, an undeclared variable is not mentioned.
    #[arg(long)]
    pub strict: bool,

    /// Repair what can be repaired, instead of only reporting it.
    ///
    /// Fills missing variables, replaces placeholder values and corrects
    /// boolean traps. Only `.env` is written, the template is never touched,
    /// and the original is kept beside it as `.env.bak`.
    ///
    /// A missing variable gets the template's value. A new secret is
    /// generated only for one the app holds alone — its own signing key
    /// (`SECRET_KEY`, `JWT_SECRET`, `SESSION_SECRET`, …) or a password; a
    /// key a provider issues (`STRIPE_KEY`, an AWS secret, a token) gets a
    /// placeholder, because evnx cannot invent it. Those are listed under
    /// "Needs your input", not as fixed, and the run exits 1 until they are
    /// filled in.
    ///
    /// It will not overwrite a value that is not a placeholder. A
    /// weak secret with a real value behind it is reported and left alone —
    /// see `--rotate-weak-secrets`.
    #[arg(long)]
    pub fix: bool,

    #[command(flatten)]
    pub dry: args::DryRunArgs,

    #[command(flatten)]
    pub confirm: args::ConfirmArgs,

    /// With `--fix`, also replace weak secrets that hold a real value.
    ///
    /// This destroys credentials, and that is what it is for:
    /// `DATABASE_PASSWORD="p@ss word#1"` becomes `DATABASE_PASSWORD=ad0da713…c508`.
    /// Without this flag, `--fix` leaves a weak secret with a real value alone.
    ///
    /// The check behind it judges length and wording. It cannot tell a
    /// placeholder nobody filled in from the real password, short because
    /// someone chose a short one — and the second is the common case,
    /// because shortness is what trips it. Whether anything else holds
    /// the credential is not a fact in the file, so evnx cannot decide it;
    /// you can.
    ///
    /// Rotate at the provider first. A new value here that the provider
    /// does not have is an outage, not a repair — so a key a provider
    /// issues is never replaced, even with this flag: only the app's own
    /// secrets and passwords are.
    #[arg(long, requires = "fix")]
    pub rotate_weak_secrets: bool,

    #[command(flatten)]
    pub output: args::OutputArgs<args::ValidateFormat>,

    /// Always exit 0, even when problems are found.
    ///
    /// For a step that should report without failing the build. It
    /// suppresses the findings exit code only — a file that cannot be read
    /// still exits 2, because "I found nothing" and "I could not look" are
    /// different answers.
    #[arg(long)]
    pub exit_zero: bool,

    /// Comma-separated list of issue types to ignore
    ///
    /// Added to `[validate] ignore` in `.evnx.toml`. An unknown type is an
    /// error that lists the valid ones, so a typo cannot silence nothing.
    #[arg(long, value_delimiter = ',')]
    pub ignore: Vec<String>,

    /// Accepted and ignored: the URL, port and email checks are on by default.
    #[arg(long, hide = true)]
    pub validate_formats: bool,

    /// Turn off the URL, port and email checks by variable name.
    ///
    /// They are on by default and always warnings: a name ending in `_URL`,
    /// `_URI` or `_ENDPOINT` should hold a URL, one with `PORT` a port from 1
    /// to 65535, one with `EMAIL` an address. A variable declared in `[vars]`
    /// is checked against its declared `format` instead, with or without
    /// this flag. `[validate] validate_formats = false` in `.evnx.toml` does
    /// the same for the project.
    #[arg(long)]
    pub no_formats: bool,

    /// The lowest severity that fails the run: `error` or `warning`.
    ///
    /// Defaults to `error`, or `[validate] fail_on` from `.evnx.toml`.
    /// `warning` makes warnings exit 1 too, for gates that want them
    /// fixed. `--exit-zero` still wins.
    #[arg(long, value_enum, value_name = "LEVEL")]
    pub fail_on: Option<crate::commands::validate::FailOn>,

    /// With no env file, skip (exit 0) and say so.
    ///
    /// For pre-commit hooks: a fresh clone has a template and no `.env`, and
    /// a missing file is otherwise exit 2, which would block every new
    /// contributor's first commit. Not for CI, where a check that never ran
    /// must not pass.
    #[arg(long)]
    pub skip_without_env: bool,
}

/// The options of `evnx scan`, boxed in [`Commands::Scan`] so the enum stays small (RUST-16).
#[derive(Args, Debug)]
pub struct ScanArgs {
    #[command(subcommand)]
    pub action: Option<ScanAction>,

    /// Files or folders to scan. Repeatable; defaults to the current folder.
    ///
    /// A folder is walked. A file named here is always read — whatever
    /// `--exclude`, `--extensions` or the size limit say — and always
    /// reported in full, even one git ignores. `-` reads stdin, in memory
    /// (`git diff | evnx scan -`): as a `.env` when it parses as one,
    /// otherwise as text. Empty stdin is an error, not a clean result.
    #[arg(default_value = ".")]
    pub path: Vec<String>,

    /// Skip paths in a folder walk. Repeatable; adds to `[scan] exclude`.
    ///
    /// A value with `*`, `?` or `[` is a glob, matched against the path
    /// from the folder and against the file name: `'fixtures/**'`,
    /// `'*.log'`. Any other value matches a whole path component, or
    /// several in a row: `--exclude test` skips `test/` and a file named
    /// `test`, not `latest/` or `contest.py`; `third_party/cache` skips that
    /// folder wherever it is.
    ///
    /// This narrows the scan. Below the folder scanned, `.git`,
    /// `node_modules`, `target`, `dist`, `build`, `.next`, `.nuxt`,
    /// `.turbo`, `__pycache__`, `.mypy_cache`, `.pytest_cache`, `.ruff_cache`,
    /// `.tox`, Python virtualenvs (a
    /// `venv` or `.venv` holding `pyvenv.cfg`) and dependency `vendor`
    /// folders (beside `go.mod`, `composer.json` or `Gemfile`, or holding
    /// `modules.txt`) are skipped, unless git tracks files inside them, and
    /// so is the `.env.example` family (`.env.sample`, `.env.template`
    /// too), whether `--exclude` is given or not; `--include-dir` walks a
    /// skipped folder. A file named on the command line is read regardless.
    #[arg(long, default_value = ".env.example", hide_default_value = true)]
    pub exclude: Vec<String>,

    /// Skip walked files larger than this: `500K`, `5MB`, `2MiB`.
    ///
    /// Defaults to 1 MiB, or `[scan] max_file_size` from `.evnx.toml`. A
    /// skipped file is counted and, with `-v`, listed. A file named on the
    /// command line is read whatever its size.
    #[arg(long, value_name = "SIZE", value_parser = crate::core::args::parse_size, allow_hyphen_values = true)]
    pub max_file_size: Option<u64>,

    /// Read only files with these extensions in folders (comma-separated:
    /// `env,yml,json`). By default every file is read, and binary or very
    /// large files are skipped with a note.
    ///
    /// This narrows the scan, and the run says so. A file named on the
    /// command line is read whatever this says. `[scan] extensions` in
    /// `.evnx.toml` sets the same thing for a project.
    #[arg(long, value_delimiter = ',', value_name = "EXT")]
    pub extensions: Option<Vec<String>>,

    /// Also report values matching this regular expression. Repeatable.
    ///
    /// For the formats evnx does not ship with — an internal token, a
    /// vendor key shape. `--pattern 'ACME-[A-Z0-9]{32}'` reports matches as
    /// `Custom pattern 1`, numbered in the order the flags are given.
    ///
    /// It takes an expression and nothing else. For a name that means
    /// something, and for a rule the whole team scans with, declare it under
    /// `[[scan.patterns]]` in `.evnx.toml` instead; both sets apply
    /// together.
    ///
    /// An expression that does not compile exits 2 — no verdict — rather
    /// than reporting a clean scan it never ran.
    #[arg(long, value_name = "REGEX")]
    pub pattern: Vec<String>,

    /// Skip values evnx recognises as filler.
    ///
    /// `changeme`, `your_api_key_here`, `xxx` and similar. Useful on a first
    /// run over a template-heavy repository; prefer `--severity high` if the
    /// goal is simply less noise.
    #[arg(long, overrides_with = "no_ignore_placeholders")]
    pub ignore_placeholders: bool,

    /// Report filler-looking values even when `[scan] ignore_placeholders`
    /// is `true`. The last of the two flags wins.
    #[arg(long, overrides_with = "ignore_placeholders")]
    pub no_ignore_placeholders: bool,

    /// Lowest severity worth reporting: critical, high, medium or low.
    ///
    /// Severity is how bad a finding is if it is real: `critical` for
    /// cloud, payment and AI keys and private keys, `high` for account
    /// tokens, database passwords and variables named like a secret, `low`
    /// for test keys and keys meant to ship in a web page. Filters what is
    /// reported, counted and exited on. `--severity high` is the usual
    /// blocking CI gate. Until 0.13.0 this filtered on confidence; that
    /// is now `--confidence`. Defaults to `low` (report everything), or
    /// `[scan] severity` from `.evnx.toml`.
    #[arg(long, value_name = "LEVEL", value_enum, ignore_case = true)]
    pub severity: Option<ScanSeverity>,

    /// A rule file for this run, on top of `.evnx/rules/` and your personal
    /// rules. Repeatable. Same format as those: see `evnx scan rules new`.
    #[arg(long = "rules", value_name = "FILE")]
    pub rule_files: Vec<String>,

    /// Findings accepted earlier: matching ones are reported as `known`
    /// and do not fail the run.
    ///
    /// Defaults to `.evnx/baseline.json` when it exists. Write it with
    /// `--update-baseline`. It holds a fingerprint, a rule and a file per
    /// finding, never a value, so it is safe to commit.
    #[arg(long, value_name = "FILE")]
    pub baseline: Option<String>,

    /// Write this run's findings to the baseline (`--baseline`, or
    /// `.evnx/baseline.json`) and exit 0. Run it once to accept what a
    /// project already has; new findings fail from then on.
    ///
    /// An entry this run did not report is removed only when the run read
    /// its file with no `--severity`/`--confidence` floor, or the file is
    /// gone. A narrower run (some paths, a floor, `--staged`, `--history`)
    /// adds to the baseline and keeps the rest.
    #[arg(long)]
    pub update_baseline: bool,

    /// Why the findings `--update-baseline` adds are accepted: `used-in-tests`,
    /// `false-positive` or `fix-later`.
    ///
    /// Stored in the baseline for the entries added by this run; entries
    /// already there keep their reason. The summary counts allowed and known
    /// findings by it. Inline, write `evnx:allow <rule> reason=used-in-tests`.
    #[arg(long, value_name = "CODE", requires = "update_baseline")]
    pub reason: Option<String>,

    /// Lowest confidence worth reporting: high, medium or low.
    ///
    /// Confidence is how sure evnx is that a match is a real credential of
    /// that kind. Combine with `--severity`: both must pass. Defaults to
    /// `low`, or `[scan] confidence` from `.evnx.toml`.
    #[arg(long, value_name = "LEVEL", value_enum, ignore_case = true)]
    pub confidence: Option<ScanConfidence>,

    #[command(flatten)]
    pub output: args::OutputArgs<args::ScanFormat>,

    /// Always exit 0, even when secrets are found.
    ///
    /// Suppresses exit 1 only. A scan that could not run still exits 2 —
    /// the flag means "do not fail my build over findings", not "never tell
    /// me the scan was impossible" (an invalid `--exclude`, a path that does
    /// not exist, nothing to scan). Files that could not be read are listed and
    /// counted but are findings-class (exit 1), so this flag lets them pass.
    #[arg(long)]
    pub exit_zero: bool,

    /// Report findings in files git ignores and does not track.
    ///
    /// In a git repository a folder walk counts what git would commit: a
    /// filled-in `.env` that `.gitignore` covers is where secrets belong, so
    /// its findings are summarised in one line and do not fail the run. This
    /// lists them as findings instead. A file named on the command line, and
    /// any folder outside a repository, is always reported in full.
    #[arg(long)]
    pub include_ignored: bool,

    /// Scan what is staged for the next commit, read from the git index.
    ///
    /// A file staged and then edited on disk is scanned as staged, because
    /// that is what the commit records. Paths limit it to staged files
    /// under them. Nothing staged exits 0. `evnx scan hook install` runs
    /// this before every commit.
    #[arg(long, conflicts_with = "history")]
    pub staged: bool,

    /// Scan the files git history added or changed, not the files on disk.
    ///
    /// Takes any revision range: `--history origin/main..HEAD`,
    /// `--history v0.15.0..`. Bare `--history` is everything reachable from
    /// `HEAD`, and `--history all` every ref. Each distinct file version is
    /// read once, whole (so a name rule sees its key), and reported against
    /// the oldest commit that has it: `path@abc1234:LINE`. A secret that was
    /// added and later removed is still found: rotate it, then rewrite
    /// history. Paths limit it to files under them. Exits 2 outside a
    /// repository.
    #[arg(long, value_name = "RANGE", num_args = 0..=1, default_missing_value = "")]
    pub history: Option<String>,

    /// With a bare `--history`: scan all of history again.
    ///
    /// A bare `--history` builds on the last clean scan of this clone (kept in
    /// `.git/evnx/history.json`, never committed) and reads only the commits
    /// made since, unless the rules or the scan settings changed. `--full`
    /// reads everything.
    #[arg(long, requires = "history")]
    pub full: bool,

    /// Ignore the repository's `.evnx.toml` and use the built-in defaults.
    ///
    /// For a CI gate that must not depend on settings the scanned change
    /// can edit: no disabled rules, no severity floor, no excludes, no
    /// default `.evnx/baseline.json`. A `--baseline` you name is still
    /// read.
    ///
    /// Still in force: rule files in `.evnx/rules/`, your personal rules
    /// and `--rules` files, which can only add rules (a rule's own
    /// `allow` lists apply to that rule alone; none can disable or
    /// replace one of evnx's), and `evnx:allow` comments inside the
    /// scanned files, which silence the line they sit on (`-v` lists
    /// them).
    #[arg(long)]
    pub no_config: bool,

    /// Walk a folder the scan skips by default, by name. Repeatable.
    ///
    /// `--include-dir vendor` reads a `vendor/` folder, `--include-dir
    /// .venv` a virtualenv. Needed only for the folders the run lists as
    /// "skipped dependency folders", or `.next` and the like.
    #[arg(long, value_name = "NAME")]
    pub include_dir: Vec<String>,

    /// Read a symlinked file in a folder walk when its target is inside
    /// the scanned folder.
    ///
    /// By default a symlink is skipped and counted. A link to a file
    /// outside the folder, or to a folder, is skipped either way.
    #[arg(long)]
    pub follow_symlinks: bool,

    /// A policy file the repository's `.evnx.toml` cannot lower.
    ///
    /// Read after `.evnx.toml`, and also with `--no-config`. TOML with
    /// three optional keys: `required_rules` (detectors that may not be
    /// disabled), `max_severity_floor` (the highest `--severity` or
    /// `[scan] severity` allowed) and `allow_disable` (`false`, or the
    /// only detectors a repository may disable). A setting that conflicts
    /// exits 2 before any file is read, naming the key and this file. A
    /// missing or invalid file exits 2. Also read from `EVNX_POLICY`; the
    /// flag wins. A hook installed by `evnx scan hook install` honours
    /// `EVNX_POLICY` too.
    #[arg(long, value_name = "FILE", env = "EVNX_POLICY")]
    pub policy: Option<String>,

    /// Treat an unknown key in `.evnx.toml` as an error (exit 2).
    ///
    /// Without it an unknown key is a warning, with a "did you mean"
    /// when it is close to a known one, and the key is ignored. A
    /// misspelt `severty` then lowers nothing and raises nothing; for a
    /// CI gate that is better stopped.
    #[arg(long)]
    pub strict: bool,

    /// Print nothing; the exit code is the answer: 0 clean, 1 findings,
    /// 2 could not run.
    ///
    /// Not even an error message or the config line: for a script that
    /// only branches on the code. The global `-q` still prints findings.
    /// Cannot be combined with `--format` or `--json`. A usage error from
    /// the command line itself is still printed.
    #[arg(long, conflicts_with_all = ["format", "json"])]
    pub exit_only: bool,
}

/// What `evnx config` can do.
#[derive(Subcommand, Debug)]
pub enum ConfigAction {
    /// Print each setting with the value in force and its source.
    ///
    /// Unknown keys in `.evnx.toml` are listed as warnings. A file that does
    /// not parse exits 2.
    Show {
        #[command(flatten)]
        output: args::OutputArgs,
    },
}

/// The options of `evnx diff`, boxed in [`Commands::Diff`] so the enum stays small (RUST-16).
#[derive(Args, Debug)]
pub struct DiffArgs {
    /// The file on the left. With a second file, the two are compared
    /// key by key and value by value.
    ///
    /// `evnx diff .env.staging .env.production`. With one file, it is
    /// compared with the template (key names only). Instead of the
    /// positionals, `--env`, `--env-name`, `--example` and `--against` name
    /// the files.
    #[arg(
        value_name = "A",
        conflicts_with_all = ["env", "env_name", "example", "against"]
    )]
    pub left: Option<String>,

    /// The file on the right.
    #[arg(
        value_name = "B",
        requires = "left",
        conflicts_with_all = ["env", "env_name", "example", "against"]
    )]
    pub right: Option<String>,

    #[command(flatten)]
    pub files: args::FileArgs,

    /// Compare against the environment `.env.<NAME>`: keys and values.
    ///
    /// `evnx diff --env-name production --against staging` lists the keys
    /// one environment lacks and the keys whose values differ (values are
    /// shown only with `--show-values`).
    #[arg(long, value_name = "NAME", conflicts_with = "example")]
    pub against: Option<String>,

    /// Compare values against a template too, not only key names.
    ///
    /// Every filled-in value differs from its placeholder, so expect each
    /// one to be listed. `--against` compares values without it.
    #[arg(long)]
    pub values: bool,

    /// Print the values, not just which keys differ.
    ///
    /// In `pretty` and `json` a secret stays masked: by its name, or by the
    /// value itself (`postgres://admin:***@db`). A `patch` that carries
    /// real values (`--values`, `--against`, `--reverse`) needs this flag,
    /// and then has the exact values so it applies; `--interactive` shows
    /// `<withheld>` in its questions without it.
    ///
    /// With `patch` and `--interactive` this puts real secrets on your
    /// terminal and into its scrollback, and into any CI log.
    #[arg(long)]
    pub show_values: bool,

    #[command(flatten)]
    pub output: args::OutputArgs<args::DiffFormat>,

    /// Swap the two sides: compare the example against the environment.
    #[arg(long)]
    pub reverse: bool,

    /// Leave these keys out of the comparison (comma-separated, exact case).
    ///
    /// Added to `[diff] ignore_keys` from `.evnx.toml`. The summary says how
    /// many keys were ignored; `-v` lists names that matched nothing.
    #[arg(long, value_delimiter = ',', value_name = "KEYS")]
    pub ignore_keys: Vec<String>,

    /// What fails the run (exit 1): `missing`, `extra`, `different`.
    ///
    /// Comma-separated; all three by default. Only the exit code changes —
    /// the report lists everything. `--fail-on missing` fails only when the
    /// left file lacks a key the right one has. `different` needs values to
    /// be compared (`--against`, or `--values`).
    #[arg(
        long,
        value_delimiter = ',',
        value_name = "WHAT",
        value_parser = ["missing", "extra", "different"]
    )]
    pub fail_on: Vec<String>,

    /// With no `.env`, skip (exit 0) and say so.
    ///
    /// For pre-commit hooks: a fresh clone has a template and no `.env`, and
    /// a hook that exits 2 there blocks every new contributor's first
    /// commit. Only the left file is skipped; a missing template is still
    /// an error. Not for CI, where a check that never ran must not pass.
    #[arg(long)]
    pub skip_without_env: bool,

    /// Add a `stats` object to the JSON (`--format json` only).
    #[arg(long, default_value_t = false)]
    pub with_stats: bool,

    /// Prompt for each change and write the chosen ones (`--format patch`
    /// only).
    ///
    /// The previous file is kept as `.bak`. Needs a terminal. Not with
    /// `--reverse`, which would write `.env`'s values into the template.
    #[arg(short, long, default_value_t = false)]
    pub interactive: bool,
}

/// The options of `evnx convert`, boxed in [`Commands::Convert`] so the enum stays small (RUST-16).
#[derive(Args, Debug)]
pub struct ConvertArgs {
    #[command(flatten)]
    pub env: args::EnvArgs,

    /// What the input is: `dotenv` (default) or `json`
    ///
    /// `json` reads a flat `{"KEY": "value"}` object, the same shape
    /// `validate --input-format json` reads. Every value must be a string.
    #[arg(long, value_enum, value_name = "FORMAT", default_value = "dotenv")]
    pub from: args::ConvertFrom,

    /// Target output format (omit for interactive selection)
    ///
    /// Supported: json, yaml, shell, dotenv, aws-secrets, gcp-secrets,
    /// azure-keyvault, github, docker-compose, kubernetes,
    /// terraform, doppler, heroku, vercel, railway (experimental)
    #[arg(long, value_enum, value_name = "FORMAT", ignore_case = true)]
    pub to: Option<args::ConvertTarget>,

    /// Write output to file instead of stdout
    #[arg(long, short, value_name = "FILE")]
    pub output: Option<String>,

    /// Replace FILE when it already exists (with --output).
    ///
    /// Without it an existing output is refused and nothing is written.
    /// The input file is never replaced, even with --force.
    #[arg(long, requires = "output")]
    pub force: bool,

    /// Add the --output file to .gitignore without asking (no prompt).
    ///
    /// The file holds every value from the .env. Without this flag evnx
    /// asks when there is a terminal, and warns when there is not.
    #[arg(long, requires = "output", conflicts_with = "no_gitignore")]
    pub gitignore: bool,

    /// Skip the .gitignore check for the --output file.
    #[arg(long, requires = "output", conflicts_with = "gitignore")]
    pub no_gitignore: bool,

    /// Include only variables whose name matches a glob pattern
    ///
    /// `*` matches any run of characters, `?` exactly one; case-sensitive.
    /// Repeat the flag or separate patterns with commas.
    /// Examples: "AWS_*", "*_URL", "DB_*_URL", "PORT,API_*"
    #[arg(long, value_name = "PATTERN", value_delimiter = ',')]
    pub include: Vec<String>,

    /// Exclude variables whose name matches a glob pattern
    ///
    /// Same patterns as --include; exclude wins over include.
    /// Examples: "*_DEBUG", "TEST_*"
    #[arg(long, value_name = "PATTERN", value_delimiter = ',')]
    pub exclude: Vec<String>,

    /// Keep only the secrets, or only the rest
    ///
    /// A variable is a secret when its name says so (`*_PASSWORD`,
    /// `*_SECRET`, `*_TOKEN`, …) or its value does (a provider key, a
    /// private key, a URL with a password). Applied with --include and
    /// --exclude. For example, public values to a build system and secrets
    /// to a secret manager.
    #[arg(long, value_enum, value_name = "WHICH")]
    pub only: Option<crate::core::converter::Only>,

    /// Convert even when no variable is left (an empty .env, or filters
    /// that match nothing). Without it that is an error, exit 2.
    #[arg(long)]
    pub allow_empty: bool,

    /// When two names become one name in the output, keep the last value.
    ///
    /// `--transform` can merge names (`Api` and `API` under uppercase), and
    /// so can a format's own naming: gcp-secrets lowercases and uses `-`,
    /// and Azure Key Vault and GitHub ignore case.
    /// Without this flag that is an error naming both, exit 2.
    #[arg(long)]
    pub allow_collisions: bool,

    /// Base64-encode all values before output.
    ///
    /// For `kubernetes` this chooses the field: with the flag values are
    /// base64 under `data:`; without it they are literal under
    /// `stringData:`, which Kubernetes encodes itself on apply.
    #[arg(long)]
    pub base64: bool,

    /// Prefix to prepend to all variable names
    ///
    /// Example: --prefix "APP_" transforms "KEY" → "APP_KEY"
    /// Applied before key casing transformation
    ///
    /// Letters, digits and `_`, not starting with a digit, so every name
    /// stays a variable name.
    #[arg(long, value_name = "PREFIX")]
    pub prefix: Option<String>,

    /// Transform variable name casing
    ///
    /// Options: uppercase, lowercase, camelCase, snake_case
    ///
    /// Examples:
    ///   "database_url" --transform uppercase → "DATABASE_URL"
    ///   "DATABASE_URL" --transform camelCase → "databaseUrl"
    ///   "DatabaseURL" --transform snake_case → "database_url"
    #[arg(long, value_name = "MODE")]
    pub transform: Option<String>,

    /// Google Cloud project for --to gcp-secrets (required there)
    #[arg(long, value_name = "PROJECT")]
    pub project: Option<String>,

    /// Azure Key Vault for --to azure-keyvault (required there)
    #[arg(long, value_name = "NAME")]
    pub vault_name: Option<String>,

    /// Heroku app for --to heroku (required there)
    #[arg(long, value_name = "APP")]
    pub heroku_app: Option<String>,

    /// Name of the Kubernetes Secret for --to kubernetes (required there)
    #[arg(long, value_name = "NAME")]
    pub name: Option<String>,

    /// Kubernetes namespace for --to kubernetes (optional)
    #[arg(long, value_name = "NAMESPACE")]
    pub namespace: Option<String>,

    /// What --to kubernetes writes: `secret` (default), `configmap`, or `split`
    ///
    /// `configmap` writes every variable as plain text (not with --base64).
    /// `split` writes two documents: a Secret for the variables that look
    /// secret and a ConfigMap named `<name>-config` for the rest.
    #[arg(long, value_enum, value_name = "KIND")]
    pub kind: Option<crate::formats::KubeKind>,

    /// With --to terraform, write a .tf of `variable` blocks instead of
    /// the .tfvars values.
    ///
    /// A secret-looking variable gets `sensitive = true` and no default;
    /// supply its value from the .tfvars output or TF_VAR_<name>. Others
    /// keep their value as the default.
    #[arg(long)]
    pub terraform_declarations: bool,

    #[command(flatten)]
    pub confirm: args::ConfirmArgs,

    #[command(flatten)]
    pub dry: args::DryRunArgs,
}

/// The options of `evnx template`, boxed in [`Commands::Template`] so the enum stays small (RUST-16).
#[derive(Args, Debug)]
pub struct TemplateArgs {
    /// The template to render. `{{VAR}}`, `${VAR}` and `$VAR` are
    /// substituted; filters are listed below.
    #[arg(value_name = "INPUT", index = 1, required_unless_present = "input_flag", conflicts_with_all = ["input_flag", "output_flag"])]
    pub input: Option<String>,

    /// Where to write the rendered file, or `-` for stdout.
    ///
    /// The result usually contains real values — see `--gitignore`. A
    /// new file is created readable by you only (0600). An existing file is
    /// only replaced with `--force`, and keeps its mode. The template and
    /// the env file are never overwritten.
    #[arg(value_name = "OUTPUT", index = 2, required_unless_present = "output_flag", conflicts_with_all = ["input_flag", "output_flag"])]
    pub output: Option<String>,

    /// The template to render: the same as the INPUT argument.
    ///
    /// Give the two arguments or the two flags, not a mix.
    #[arg(long = "input", value_name = "FILE", conflicts_with_all = ["input", "output"])]
    pub input_flag: Option<String>,

    /// Where to write the rendered file, or `-` for stdout: the same as the
    /// OUTPUT argument.
    #[arg(long = "output", value_name = "FILE", conflicts_with_all = ["input", "output"])]
    pub output_flag: Option<String>,

    /// Replace an existing output file.
    #[arg(long)]
    pub force: bool,

    /// Write through an output that is a symlink to a file outside this
    /// folder. Without it, such an output is refused.
    #[arg(long)]
    pub follow_symlinks: bool,

    /// File mode for the output, in octal (e.g. 0640). Applied to a new or
    /// an existing file. Without it a new file is 0600.
    #[arg(long, value_name = "MODE", value_parser = parse_mode)]
    pub mode: Option<u32>,

    /// Create the output's missing directories, readable by you only (0700).
    #[arg(long)]
    pub mkdir: bool,

    #[command(flatten)]
    pub dry: args::DryRunArgs,

    #[command(flatten)]
    pub env: args::EnvArgs,

    #[command(flatten)]
    pub confirm: args::ConfirmArgs,

    /// Automatically add the output file to .gitignore (no prompt).
    /// Useful in CI scripts. Mutually exclusive with --no-gitignore.
    #[arg(long, conflicts_with = "no_gitignore")]
    pub gitignore: bool,

    /// Skip all .gitignore checks and warnings.
    /// Use when you manage .gitignore externally. Mutually exclusive with --gitignore.
    #[arg(long, conflicts_with = "gitignore")]
    pub no_gitignore: bool,

    /// Write an unresolved placeholder through literally and exit 0.
    ///
    /// A placeholder with no value is an error: nothing is
    /// written, every unresolved name is listed, and the exit code is 2. An
    /// unresolved `{{DATABASE_URL}}` in a generated config is read by
    /// whatever runs next as the literal setting. Give a variable a fallback
    /// with `{{NAME|default:value}}` to keep it optional.
    #[arg(long, conflicts_with = "strict")]
    pub allow_unresolved: bool,

    /// Accepted for scripts that pass it; it changes nothing, and it goes away in 1.0.
    #[arg(long)]
    pub strict: bool,
}

/// The options of `evnx restore`, boxed in [`Commands::Restore`] so the enum stays small (RUST-16).
#[derive(Args, Debug)]
pub struct RestoreArgs {
    /// The backup file to decrypt, as written by `evnx backup`.
    ///
    /// A file on disk. For a vault in evnx cloud, use `evnx cloud pull`.
    pub backup: String,

    /// Where to write the restored file.
    ///
    /// Defaults to the file the backup was made from — `.env.staging` for a
    /// backup of `.env.staging` — in the current folder. A recorded name that is not `.env` or `.env.<name>`
    /// restores to `.env`.
    ///
    /// An existing file is never replaced silently: evnx asks, or takes
    /// --yes, and keeps the replaced file as <output>.bak. Content that is
    /// not a .env evnx can read goes to <output>.restored instead (exit 5);
    /// that file is private (0600) and holds plaintext secrets.
    ///
    /// `-` prints the decrypted text to stdout, and every status line goes to
    /// stderr. Nothing is written, so there is no .bak and no .gitignore
    /// question. On a terminal it is refused unless --show-values.
    #[arg(long)]
    pub output: Option<String>,

    /// Print the decrypted text to a terminal anyway, with `--output -`.
    ///
    /// A value printed there stays in the scrollback. Piped, it is not needed.
    #[arg(long)]
    pub show_values: bool,

    /// Replace an existing --output without asking.
    ///
    /// For scripts and CI, where there is no terminal to ask on. The file
    /// it replaces is kept beside it as <output>.bak (replacing the previous
    /// copy). Without it, and without a terminal, an existing output
    /// stops the run (exit 4).
    #[arg(long, short = 'y')]
    pub yes: bool,

    /// Add the restored file to .gitignore without asking (no prompt).
    #[arg(long, conflicts_with = "no_gitignore")]
    pub gitignore: bool,

    /// Skip the .gitignore check for the restored file.
    #[arg(long, conflicts_with = "gitignore")]
    pub no_gitignore: bool,

    /// Decrypt and validate but do not write any files.
    #[arg(short = 'n', long)]
    pub dry_run: bool,
    /// List variable names (never values) without writing any files.
    ///
    /// Decrypts the backup and prints each key name to stdout.
    /// Values are never displayed. No files are written and no overwrite
    /// prompt is shown. Use this to answer "what keys are in this backup?"
    /// before committing to a full restore.
    ///
    /// Example:
    ///   evnx restore .env.backup --inspect
    #[arg(long)]
    pub inspect: bool,

    /// Read the passphrase from a file instead of prompting.
    ///
    /// The file should contain only the passphrase; leading and trailing
    /// whitespace, such as a final newline, is trimmed. Intended for CI/CD
    /// pipelines where interactive prompts are not possible.
    ///
    /// Security: less secure than the interactive prompt. The file path
    /// may appear in process listings and shell history. Use a secrets
    /// manager or a tmpfs-backed path (e.g. /run/secrets/) in production.
    ///
    /// EVNX_PASSWORD environment variable is also accepted and takes
    /// lower priority than --key-file; when both are set, the file
    /// wins and a warning says so.
    ///
    /// `evnx backup` takes the same flag, so one file round-trips.
    ///
    /// Examples:
    ///   evnx restore .env.backup --key-file /run/secrets/evnx-pass
    ///   EVNX_PASSWORD=mypass evnx restore .env.backup
    #[arg(long = "key-file", alias = "password-file", value_name = "PATH")]
    pub password_file: Option<String>,
}

/// The options of `evnx run`, boxed in [`Commands::Run`] so the enum stays small (RUST-16).
#[derive(Args, Debug)]
pub struct RunArgs {
    /// The file to read. Defaults to `.env`, or `[defaults] env_name`.
    #[arg(long)]
    pub env: Option<String>,

    /// Read `.env.<NAME>` instead of `.env`.
    #[arg(long, value_name = "NAME", conflicts_with = "env")]
    pub env_name: Option<String>,

    /// Inject only variables whose name matches one of these globs.
    #[arg(long, value_delimiter = ',', value_name = "GLOB")]
    pub include: Option<Vec<String>>,

    /// Skip variables whose name matches one of these globs.
    #[arg(long, value_delimiter = ',', value_name = "GLOB")]
    pub exclude: Option<Vec<String>>,

    /// Inject variables that make a program load or run other code
    /// (`PATH`, `LD_*`, `NODE_OPTIONS`, `EDITOR`, `PAGER`, `GIT_ASKPASS`,
    /// `npm_config_*`, …), refused by default.
    #[arg(long)]
    pub allow_unsafe_names: bool,

    /// Mask secret values in the command's output as `***`.
    ///
    /// On by default when output is not a terminal (a CI log, an agent),
    /// where what is printed is kept. Only values the classifier calls
    /// secret (by name or by value) are masked. It prevents accidents, not
    /// exfiltration: a command that transforms a value gets past it.
    #[arg(long, conflicts_with = "no_mask")]
    pub mask: bool,

    /// Never mask the command's output.
    #[arg(long)]
    pub no_mask: bool,

    /// Which side wins when a variable is set both in your environment and
    /// in the env file: `vault` (default) or `env`.
    ///
    /// `vault` lets the vault or env file replace what your environment holds
    /// (today's behaviour).
    /// `env` keeps a variable your environment already holds, even an
    /// empty one, and only fills the names it leaves unset: for testing with
    /// a local value over a shared one. A line on stderr names what was
    /// kept, never a value. Names are checked either way; a kept value is
    /// not masked, since evnx did not inject it.
    #[arg(long, value_enum, value_name = "SIDE", default_value = "vault")]
    pub prefer: crate::core::inject::Prefer,

    /// The command to run, after `--`.
    #[arg(last = true, allow_hyphen_values = true, value_name = "COMMAND")]
    pub command: Vec<String>,
}

/// `evnx scan` subcommands (C6; `hook` follows in C9).
#[derive(Subcommand, Debug)]
pub enum ScanAction {
    /// Your own scan rules: list, create and test them.
    Rules {
        #[command(subcommand)]
        command: RulesCommand,
    },
    /// A git `pre-commit` hook that runs `evnx scan --staged`, or a `pre-push`
    /// hook that scans the commits being pushed.
    ///
    /// Using pre-commit or prek? Add the `evnx-scan` hook id (or
    /// `evnx-scan-push`) to `.pre-commit-config.yaml` instead.
    Hook {
        #[command(subcommand)]
        command: HookCommand,
    },
}

/// `evnx scan hook` subcommands (C9, S11).
#[derive(Subcommand, Debug)]
pub enum HookCommand {
    /// Add the evnx block to this repository's `pre-commit` hook.
    ///
    /// Lines the hook already has are kept, and a reinstall replaces the
    /// block. The hooks folder honours `core.hooksPath`. A hook that
    /// pre-commit or prek generated is left alone: add the
    /// `evnx-scan-installed` hook to `.pre-commit-config.yaml` instead.
    /// A commit is blocked when secrets are staged, when the scan cannot
    /// run, and when evnx is not on `PATH`. `git config hooks.evnx-scan
    /// false` turns it off; `git commit --no-verify` skips it once.
    ///
    /// With `--pre-push` the block goes into the `pre-push` hook instead and
    /// scans the commits being pushed (`evnx scan --history`, over what each
    /// ref adds beyond the remote). A push is blocked for secrets in them, and
    /// when the scan cannot run. `EVNX_SCAN_BYPASS="<reason>" git push` pushes
    /// anyway: a reason is required, and it is logged with the time and the
    /// commits to `.git/evnx/bypass.log`.
    Install {
        /// Install in the `pre-push` hook, not `pre-commit`.
        #[arg(long)]
        pre_push: bool,
    },
    /// Remove the evnx block, and nothing else, from the `pre-commit` hook.
    Uninstall {
        /// Remove it from the `pre-push` hook instead.
        #[arg(long)]
        pre_push: bool,
    },
    /// Whether the hook is installed here, and whether it is turned off.
    Status {
        /// Report on the `pre-push` hook instead.
        #[arg(long)]
        pre_push: bool,
    },
}

/// The lowest severity `evnx scan --severity` reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ScanSeverity {
    Critical,
    High,
    #[value(alias = "med")]
    Medium,
    #[value(alias = "all")]
    Low,
}

impl ScanSeverity {
    /// The name `core::secretscan::Severity` parses, and `[scan] severity` uses.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Critical => "critical",
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }
}

/// The lowest confidence `evnx scan --confidence` reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ScanConfidence {
    High,
    #[value(alias = "med")]
    Medium,
    #[value(alias = "all")]
    Low,
}

impl ScanConfidence {
    /// The name `Confidence` parses, and `[scan] confidence` uses.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }
}

/// What `evnx scan rules add` reads its source as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum PackFormat {
    #[default]
    Evnx,
    Gitleaks,
}

impl PackFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Evnx => "evnx",
            Self::Gitleaks => "gitleaks",
        }
    }
}

/// `evnx scan rules` subcommands (C6, S3).
#[derive(Subcommand, Debug)]
pub enum RulesCommand {
    /// Every rule a scan here would use: evnx's own, `.evnx/rules/`, your
    /// personal rules and `[[scan.patterns]]`, with id, source, severity and
    /// confidence, grouped by category with each rule's provider.
    #[command(mut_arg("json", |a| a.help("One JSON document on stdout; each rule carries `provider` and `category` (null when unset).")))]
    List {
        /// Show only this category: cloud, source-ci, ai, payments,
        /// databases-backends, auth, messaging-email, observability,
        /// infra-secrets, saas, keys-certificates or generic.
        #[arg(long, value_name = "NAME")]
        category: Option<String>,
        #[command(flatten)]
        output: args::OutputArgs,
    },
    /// Write a rule file to fill in: `.evnx/rules/<ID>.toml`, committed so the
    /// team shares it.
    New {
        /// The rule's id: lowercase letters, digits and `-`.
        id: String,
        /// Write it to your personal rules instead (never committed).
        #[arg(long)]
        personal: bool,
    },
    /// Check each rule against its own `positive` and `near_miss` values, and
    /// report every failure. Exit 1 if any fails.
    Test {
        /// One rule file. Default: `.evnx/rules/` and your personal rules.
        file: Option<String>,
    },
    /// Add a rule pack: a catalogue name, an https URL, or a path.
    ///
    /// Written to `.evnx/rules/<NAME>.toml` and recorded with its sha256 in
    /// `.evnx/rules.lock`; commit both. A scan refuses a pack that no longer
    /// matches the lock, and never downloads anything itself. A catalogue
    /// pack must match the sha256 its index lists.
    ///
    /// Downloads trust SSL_CERT_FILE / SSL_CERT_DIR as well as the bundled root
    /// certificates; behind a TLS-inspecting proxy set SSL_CERT_FILE to your
    /// organisation's CA bundle.
    Add {
        /// A catalogue pack name (`gitleaks`), an https URL, or a file.
        source: String,
        /// What the source is written in. `gitleaks` converts it; rules whose
        /// regex Rust cannot compile are listed and left out.
        #[arg(long, value_enum, default_value_t = PackFormat::Evnx)]
        from: PackFormat,
        /// Add it to your personal rules instead (never committed).
        #[arg(long)]
        personal: bool,
    },
    /// Fetch added packs again, show the rules added and removed, and ask
    /// before replacing each.
    Update {
        /// One pack. Default: every pack added here.
        name: Option<String>,
        /// Your personal packs instead.
        #[arg(long)]
        personal: bool,
        #[command(flatten)]
        confirm: args::ConfirmArgs,
    },
    /// Remove an added pack and its lock entry.
    Remove {
        /// The pack's name.
        name: String,
        /// Your personal packs instead.
        #[arg(long)]
        personal: bool,
    },
}

/// `evnx spec` subcommands.
#[derive(Subcommand, Debug)]
pub enum SpecAction {
    /// Generate a first contract from this project, or from named components.
    #[command(after_help = SPEC_INIT_EXIT_CODES)]
    #[command(mut_arg("env", |a| a.help("The environment file to read sample values from. Defaults to `.env`, or `[defaults] env_name` from `.evnx.toml`. A file named here must exist.")))]
    #[command(mut_arg("env_name", |a| a.help("Read sample values from `.env.<NAME>` instead of `.env`.").long_help("Read sample values from `.env.<NAME>` instead of `.env`.\n\n`--env-name production` reads `.env.production`. A name whose file does not exist is an error listing the environments that do.")))]
    #[command(mut_arg("example", |a| a.help("The template that decides which variables are in the contract. Defaults to `.env.example`, or `[defaults] example` from `.evnx.toml`. A file named here must exist.")))]
    Init {
        /// Build from the component catalogue instead of the project's files.
        ///
        /// Example: --with django,postgres,redis
        #[arg(long, value_delimiter = ',', conflicts_with_all = ["env", "env_name", "example"])]
        with: Option<Vec<String>>,

        #[command(flatten)]
        files: args::FileArgs,

        /// Print the generated block instead of writing it.
        ///
        /// Only TOML goes to stdout, so `> contract.toml` gives a file every
        /// command can read; notes and warnings go to stderr. `-n` and
        /// `--dry-run` are the same, as on the other commands: nothing is
        /// written.
        #[arg(long, short = 'n', visible_alias = "dry-run")]
        stdout: bool,

        /// Add only the variables `[vars]` does not declare yet.
        ///
        /// Every existing entry, and everything else in `.evnx.toml`, is kept
        /// byte for byte. Nothing is written unless the result parses.
        #[arg(long, conflicts_with = "stdout")]
        merge: bool,

        /// Write only the inferred fields, without the commented-out
        /// suggestions under each variable.
        ///
        /// By default every table lists the fields it does not set, commented
        /// out, as `sshd_config` does: `# format = "url"`, `# secret = true`.
        /// Uncomment one to make it so. `[spec] hints = false` in `.evnx.toml`
        /// turns them off for `init`, `spec init` and `add`.
        #[arg(long)]
        no_hints: bool,

        /// Removed (I-178): it appended a second `[vars]` that TOML refuses.
        /// Kept hidden so the error can point at `--merge`.
        #[arg(long, hide = true)]
        force: bool,
    },

    /// Change fields of one variable in the contract, and nothing else.
    ///
    /// Every other byte of `.evnx.toml` stays, comments and order included.
    /// The result must load as a contract, or nothing is written.
    ///
    /// Fields: `required` and `secret` (true or false), `format` (url, int,
    /// port, bool, email or regex:PATTERN), `description`, and `environments`
    /// (names separated by commas).
    ///
    /// Example: evnx spec set API_URL required=true format=url --unset secret
    Set {
        /// The variable, as declared in `[vars]`.
        name: String,

        /// What to set: `required=true`, `format=url`.
        #[arg(value_name = "FIELD=VALUE")]
        fields: Vec<String>,

        /// Take a field out, so its default applies. Repeatable.
        #[arg(long, value_name = "FIELD")]
        unset: Vec<String>,

        /// Declare the variable when `[vars]` does not have it.
        #[arg(long)]
        create: bool,

        #[command(flatten)]
        dry: args::DryRunArgs,
    },

    /// Print the contract in a form another tool reads.
    ///
    /// Example: evnx spec export --modal-required-keys
    Export {
        /// The names a Modal Secret holds, as a Python list for
        /// `modal.Secret.from_name("…", required_keys=[…])`.
        ///
        /// From `include` under [targets.modal]; a pattern there stands for
        /// the names in [vars] it matches.
        #[arg(long, required = true)]
        modal_required_keys: bool,

        /// Which Secret, when .evnx.toml has several (default: the first).
        #[arg(long, value_name = "SECRET")]
        target: Option<String>,
    },

    /// Check the contract against `.env.example`, and `.env` when there is
    /// one. Read-only; suited to a pre-commit hook and to CI.
    ///
    /// `validate` checks everything; `spec check` and `sync --check` are fast name-only checks for hooks.
    ///
    /// Every variable `[vars]` declares for every environment must be in the
    /// template, and every name in the template must be declared. When `.env`
    /// exists, every required variable must be in it. A project without
    /// `[vars]` is skipped, and says so.
    #[command(after_help = SPEC_CHECK_EXIT_CODES)]
    #[command(mut_arg("env", |a| a.help("The environment file to check. Defaults to `.env`, or `[defaults] env_name`. Skipped when it does not exist, unless named.")))]
    #[command(mut_arg("example", |a| a.help("The template to check. Defaults to `.env.example`, or `[defaults] example` from `.evnx.toml`.")))]
    #[command(mut_arg("env_name", |a| a.help("Check `.env.<NAME>` instead of `.env`.")))]
    #[command(mut_arg("json", |a| a.help("Output as one JSON document on stdout (names only, never a value).")))]
    Check {
        #[command(flatten)]
        files: args::FileArgs,

        #[command(flatten)]
        output: args::OutputArgs,

        /// Skip the env file named with `--env` or `--env-name` when it does
        /// not exist, as an unnamed `.env` is skipped, instead of exiting 2.
        ///
        /// For pre-commit hooks on a fresh clone. Not for CI, where a check
        /// that never ran must not pass.
        #[arg(long)]
        skip_without_env: bool,
    },
}

/// `spec check --help`: what is a finding and what is no verdict (RM-41). The
/// codes themselves are the generated "Exit codes" block (`core::exit_table`).
const SPEC_CHECK_EXIT_CODES: &str = "\
Findings: a name missing from the template, one it has that [vars] does not
declare, a required variable missing from .env, or a value in .env that
breaks the `format` declared for it. With no [vars] there is nothing to
check: it is skipped, and the answer is clean.

No verdict: the template is missing or does not parse, or a file named by
--env or --env-name does not exist.";

/// `spec init --help`: when nothing is written (D-131).
const SPEC_INIT_EXIT_CODES: &str = "\
Clean: the contract was written, printed, or every variable was already
declared. Nothing is written when there are no variables to read, nothing to
write, a file named by --env or --example does not exist, a file does not
parse, [vars] is already present without --merge, or a component is unknown.

The project's one .evnx.toml is written: the one in force (found at or above
this directory), else a new one at the git root.";

/// `--mode` for `template`: an octal file mode, at most 0777 (DEC-T6).
fn parse_mode(s: &str) -> Result<u32, String> {
    let digits = s.strip_prefix("0o").unwrap_or(s);
    match u32::from_str_radix(digits, 8) {
        Ok(m) if m <= 0o777 => Ok(m),
        _ => Err(format!(
            "'{s}' is not a file mode; use octal digits such as 0600 or 0640"
        )),
    }
}

#[cfg(test)]
mod tests {
    /// RUST-16: `Commands` is built and moved on the stack before any command
    /// runs. A variant with many inline fields made the whole enum large (it was
    /// the Windows debug stack problem's most visible suspect), so the big ones
    /// are boxed; this keeps a new one from undoing that.
    #[test]
    fn commands_enum_stays_small() {
        let size = std::mem::size_of::<super::Commands>();
        assert!(
            size <= 128,
            "size_of::<Commands>() is {size}; box the new variant"
        );
    }

    use super::*;
    use clap::CommandFactory;

    /// F14-7: `vault share` takes `--user` as well as `--with`, as `role` and
    /// `revoke` do, and both spellings parse to the same recipient.
    #[cfg(feature = "cloud")]
    #[test]
    fn vault_share_takes_user_and_with() {
        for flag in ["--user", "--with"] {
            let cli =
                Cli::try_parse_from(["evnx", "vault", "share", "app", flag, "bob@example.com"])
                    .unwrap_or_else(|e| panic!("{flag}: {e}"));
            match cli.command {
                Commands::Vault {
                    command: VaultCommands::Share { with, .. },
                    ..
                } => assert_eq!(with, "bob@example.com", "{flag}"),
                other => panic!("{flag}: {other:?}"),
            }
        }
    }

    /// Build the entire command tree and run clap's own consistency checks.
    ///
    /// clap validates argument definitions with debug assertions that fire when
    /// the parser is *constructed*, not when the crate is compiled. So a
    /// duplicated short flag, a bad default, or a conflicting group compiles
    /// cleanly, passes clippy, passes every other test — and then panics for the
    /// user on their first invocation.
    ///
    /// That is exactly what happened: `--vault -V` collided with clap's
    /// auto-generated `--version`, and nothing caught it until the command was
    /// actually run. This test builds the tree so the next one fails here.
    /// Every command describes itself, and no two siblings describe themselves
    /// the same way.
    ///
    /// This exists because of a real mistake that every other gate missed. A
    /// variant was inserted between a doc comment and the variant that comment
    /// belonged to, so `rotate-master-password` inherited "Delete your account
    /// and everything only you can reach" and `delete-account` was left blank.
    /// It compiled, passed clippy, passed 663 tests and `debug_assert()` — and
    /// `evnx auth --help` told people the wrong thing about the most destructive
    /// command in the tool. Nothing but running it would have shown it, so this
    /// runs it.
    #[test]
    fn every_command_describes_itself_distinctly() {
        fn walk(cmd: &clap::Command, path: &str) {
            let mut seen: std::collections::HashMap<String, String> = Default::default();
            for sub in cmd.get_subcommands() {
                let name = sub.get_name();
                let here = if path.is_empty() {
                    name.to_string()
                } else {
                    format!("{path} {name}")
                };

                // `help` is clap's own, and carries no description of ours.
                if name == "help" {
                    continue;
                }

                let about = sub
                    .get_about()
                    .map(|a| a.to_string())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                assert!(
                    !about.is_empty(),
                    "`evnx {here}` has no description — a doc comment is probably \
                     attached to the wrong variant"
                );
                if let Some(other) = seen.insert(about.clone(), here.clone()) {
                    panic!(
                        "`evnx {here}` and `evnx {other}` share a description ({about:?}), \
                         which means one of them has the other's doc comment"
                    );
                }
                walk(sub, &here);
            }
        }
        walk(&Cli::command(), "");
    }

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }
}
