//! `evnx platform`: two-way sync with a hosting platform's environment
//! variables. Vercel is the first; others (Netlify, Fly, Railway, Render) slot in
//! as another `--to` value and another module beside `vercel`.
//!
//! `status` is Modal's: its values cannot be read, so it compares with evnx's
//! record of the last push.
//!
//! `diff` and `pull` only read the platform; `push` creates and updates variables
//! on it (never an upsert, never a delete). Behind the `net` feature, like
//! everything that opens a socket.
//!
//! # Never
//!
//! Print a value. Write a value into a log or the state file. Keep the token
//! anywhere but the one request header.

use anyhow::Result;

use crate::cli::PlatformCommands;
use crate::core::verdict::Verdict;

pub mod error;
pub mod local;
pub mod modal;
pub mod secret;
pub mod vercel;

pub use error::exit_code_of;

/// Platforms `--to` accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Platform {
    /// Vercel project environment variables.
    Vercel,
}

/// Run a `platform` subcommand. `diff` answers with a verdict (1 when they
/// differ); `pull` is `Clean` or an error, `Declined` among them; `push` is the
/// same, with `Findings` (1) when Vercel refused some of the variables.
pub fn run(command: PlatformCommands) -> Result<Verdict> {
    match command {
        PlatformCommands::Diff(a) => match a.common.to {
            Platform::Vercel => vercel::diff::run(&a),
        },
        PlatformCommands::Pull(a) => match a.common.to {
            Platform::Vercel => vercel::pull::run(&a).map(|()| Verdict::Clean),
        },
        PlatformCommands::Push(a) => match a.common.to {
            Platform::Vercel => vercel::push::run(&a),
        },
        PlatformCommands::Status(a) => modal::run(&a),
    }
}
