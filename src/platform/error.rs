//! How a platform request fails, and the exit code each failure asks for.
//!
//! The codes are `cloud`'s contract (X3): 10 the token was refused, 11 it may
//! not do that, 13 the server could not be reached, 15 the server failed or the
//! rate limit never cleared, 14 a variable changed on Vercel since the last
//! pull or push. Everything else keeps the usual 2.
//!
//! Nothing here carries a value: a message names a status, a key or an id, and
//! the one server sentence it may repeat (a 4xx `error.message`) is cut short.

/// Everything that can go wrong talking to a platform's API.
#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    /// No token was given: not signed in, exit 10 like a refused one.
    #[error(
        "no Vercel token.\n  \
         Set VERCEL_TOKEN, or pass --token-file <path> (a file holding only the token).\n  \
         There is no --token flag on purpose: a value on the command line lands in shell history.\n  \
         Create a token at https://vercel.com/account/tokens"
    )]
    NoToken,

    /// 401.
    #[error(
        "Vercel refused the token (HTTP 401): it is mistyped, expired or revoked.\n  \
         Create one at https://vercel.com/account/tokens and pass it in VERCEL_TOKEN \
         or --token-file."
    )]
    Unauthorized,

    /// 403 with `error.invalidToken: true`: the token itself is bad, which is
    /// what a 401 would say. Vercel answers some bad tokens this way.
    #[error(
        "Vercel refused the token (HTTP 403): the token is invalid or expired; \
         create one at vercel.com/account/tokens.\n  \
         Pass it in VERCEL_TOKEN or --token-file."
    )]
    InvalidToken,

    /// The `modal` command has no usable token; its own words.
    #[error(
        "Modal: nobody is signed in. Run `modal setup`, or set MODAL_TOKEN_ID and MODAL_TOKEN_SECRET in CI.\n  modal said: {0}"
    )]
    ModalSignedOut(String),

    /// GitHub answered 401 to the token (`migrate --to github`).
    #[error(
        "GitHub rejected the token (HTTP 401). Set GITHUB_TOKEN to a token that is valid \
         and may write this repository's secrets."
    )]
    GithubRejected,

    /// 403.
    #[error(
        "Vercel says this token may not read that (HTTP 403){}.\n  \
         The token needs access to the project, and to its team when it belongs to one \
         (--team / VERCEL_ORG_ID).",
        detail_suffix(detail.as_deref())
    )]
    Forbidden {
        /// The server's sentence, when it sent one.
        detail: Option<String>,
    },

    /// 404.
    #[error(
        "Vercel answered 404 for {what}.\n  \
         Check --project / VERCEL_PROJECT_ID, and --team / VERCEL_ORG_ID for a team project."
    )]
    NotFound {
        /// What was asked for.
        what: String,
    },

    /// Any other 4xx.
    #[error("Vercel refused the request (HTTP {status}){}", detail_suffix(detail.as_deref()))]
    Refused {
        /// Status returned.
        status: u16,
        /// The server's sentence, when it sent one.
        detail: Option<String>,
    },

    /// 5xx.
    #[error("Vercel reported a server error (HTTP {status}).")]
    ServerError {
        /// Status returned.
        status: u16,
    },

    /// 429, and still 429 after the last try.
    #[error(
        "Vercel's rate limit was still in force after {tries} tries. \
         Try again in a minute."
    )]
    RateLimited {
        /// How many requests were made.
        tries: u32,
    },

    /// A variable `push` was about to change is not as the last pull or push
    /// left it (D4): someone changed it on Vercel. Nothing was written.
    #[error(
        "{} changed on Vercel since the last pull or push: {}.\n  \
         Nothing was written. See what differs with `evnx platform diff --to vercel{flags}`, \
         then `evnx platform pull --to vercel{flags}` to take Vercel's state, and push again.\n  \
         Vercel never returns a Secret's value, so `pull` cannot take one: ask whoever changed \
         it, and put that value in the file.\n  \
         Then push with `--on-conflict overwrite` to replace Vercel's value with the file's, \
         or `--on-conflict skip` to leave it and send the rest.",
        if keys.len() == 1 { "this variable" } else { "these variables" },
        crate::utils::string::name_list(keys)
    )]
    Changed {
        /// The variables, by name.
        keys: Vec<String>,
        /// The push's own project, target and file flags, each with a leading
        /// space, so the commands look at what the push did: without
        /// `--target preview` they read development.
        flags: String,
    },

    /// The request never completed.
    #[error("could not reach {host}: {reason}")]
    Transport {
        /// Host that could not be reached.
        host: String,
        /// Shortest useful description (see `core::http::transport_reason`).
        reason: String,
    },

    /// A status this client does not interpret.
    #[error("unexpected response from Vercel: HTTP {status}")]
    Unexpected {
        /// Status returned.
        status: u16,
    },

    /// The body was not the JSON this client expects.
    #[error("could not read Vercel's response: {0}")]
    Malformed(String),
}

fn detail_suffix(detail: Option<&str>) -> String {
    match detail {
        Some(d) if !d.is_empty() => format!(": {d}"),
        _ => String::new(),
    }
}

impl PlatformError {
    /// The process exit code this failure asks for, or `None` for the usual 2.
    pub fn exit_code(&self) -> Option<i32> {
        match self {
            PlatformError::NoToken
            | PlatformError::Unauthorized
            | PlatformError::InvalidToken
            | PlatformError::ModalSignedOut(_)
            | PlatformError::GithubRejected => Some(10),
            PlatformError::Forbidden { .. } => Some(11),
            PlatformError::Changed { .. } => Some(14),
            PlatformError::Transport { .. } => Some(13),
            PlatformError::ServerError { .. } | PlatformError::RateLimited { .. } => Some(15),
            PlatformError::NotFound { .. }
            | PlatformError::Refused { .. }
            | PlatformError::Unexpected { .. }
            | PlatformError::Malformed(_) => None,
        }
    }
}

/// The exit code a platform failure asks for, found anywhere in the chain.
/// An unusable `SSL_CERT_FILE` is the same class as an unreachable server.
pub fn exit_code_of(err: &anyhow::Error) -> Option<i32> {
    err.chain().find_map(|c| {
        if let Some(p) = c.downcast_ref::<PlatformError>() {
            p.exit_code()
        } else if c.is::<crate::core::http::TlsRootsError>() {
            Some(13)
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_follow_the_cloud_contract() {
        assert_eq!(PlatformError::Unauthorized.exit_code(), Some(10));
        assert_eq!(PlatformError::InvalidToken.exit_code(), Some(10));
        assert_eq!(
            PlatformError::Changed {
                keys: vec!["A".into()],
                flags: String::new(),
            }
            .exit_code(),
            Some(14)
        );
        assert_eq!(
            PlatformError::Forbidden { detail: None }.exit_code(),
            Some(11)
        );
        assert_eq!(
            PlatformError::Transport {
                host: "h".into(),
                reason: "r".into()
            }
            .exit_code(),
            Some(13)
        );
        assert_eq!(
            PlatformError::ServerError { status: 500 }.exit_code(),
            Some(15)
        );
        assert_eq!(
            PlatformError::RateLimited { tries: 3 }.exit_code(),
            Some(15)
        );
        assert_eq!(
            PlatformError::NotFound { what: "x".into() }.exit_code(),
            None
        );
    }

    #[test]
    fn the_code_is_found_through_context() {
        let e = anyhow::Error::new(PlatformError::Unauthorized).context("listing variables");
        assert_eq!(exit_code_of(&e), Some(10));
        assert_eq!(exit_code_of(&anyhow::anyhow!("plain")), None);
    }
}
