//! The `modal` command line, for `migrate --to modal` and
//! `platform status --modal`.
//!
//! evnx runs `modal` rather than call its API: it already knows the profile,
//! the environment and the token. Read against modal 1.7.1: `secret create`
//! takes `--from-json PATH` (no python-dotenv, no values in argv), `--force`
//! replaces the **whole** Secret, and `secret list --json` prints
//! `[{"name": …}]` with names only. Modal never gives a value back.

use anyhow::{Context, Result, anyhow, bail};
use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;

use super::targets::ModalSecret;

/// The file Ctrl+C must remove: `Drop` does not run when a signal ends evnx.
static PENDING: Mutex<Option<PathBuf>> = Mutex::new(None);

/// `--env E --profile P`, as this Secret needs them.
pub fn scope(s: &ModalSecret) -> Vec<String> {
    let mut out = Vec::new();
    for (flag, value) in [("--env", &s.environment), ("--profile", &s.profile)] {
        if let Some(v) = value {
            out.extend([flag.to_string(), v.clone()]);
        }
    }
    out
}

fn run(args: &[String]) -> Result<Output> {
    match Command::new("modal")
        .args(args)
        .stdin(Stdio::null())
        .output()
    {
        Ok(out) => Ok(out),
        Err(e) if e.kind() == ErrorKind::NotFound => Err(super::verdict::stopped(
            "the `modal` command is not on PATH, and evnx uses it to reach Modal.\n\n  \
             Install it: pipx install modal\n  Then sign in: modal setup",
        )),
        Err(e) => Err(e).context("running `modal`"),
    }
}

/// Whether `modal` failed because nobody is signed in (its own sentences, 1.7.1).
fn signed_out(stderr: &str) -> bool {
    [
        "Token missing",
        "modal token new",
        "Token validation failed",
        "Token ID and secret must",
    ]
    .iter()
    .any(|m| stderr.contains(m))
}

fn failure(what: &str, stderr: &str) -> anyhow::Error {
    let said = stderr.trim();
    if signed_out(said) {
        #[cfg(feature = "net")]
        return crate::platform::error::PlatformError::ModalSignedOut(said.to_string()).into();
    }
    anyhow!("`{what}` failed:\n{said}")
}

/// The names of the Secrets in `s`'s environment.
pub fn list(s: &ModalSecret) -> Result<Vec<String>> {
    let mut args: Vec<String> = ["secret", "list", "--json"].map(String::from).to_vec();
    args.extend(scope(s));
    let out = run(&args)?;
    if !out.status.success() {
        return Err(failure(
            "modal secret list",
            &String::from_utf8_lossy(&out.stderr),
        ));
    }
    names(&String::from_utf8_lossy(&out.stdout))
}

/// ⚠️ An answer without names is an error, never "no Secrets": evnx would then
/// treat one that exists as new.
fn names(json: &str) -> Result<Vec<String>> {
    let rows: Vec<serde_json::Value> =
        serde_json::from_str(json).context("reading `modal secret list --json`")?;
    rows.iter()
        .map(|r| {
            let name = r.get("name").or_else(|| r.get("Name"));
            name.and_then(|n| n.as_str())
                .map(String::from)
                .context("`modal secret list --json` has an entry with no name")
        })
        .collect()
}

/// Create the Secret from `json`, a flat object of strings; `replace` passes
/// `--force`. The file is private, in `$XDG_RUNTIME_DIR` (memory, on most Linux
/// systems) when there is one, and removed whatever happens next.
///
/// `Some` is what `modal` said when it refused, through `redact`, which takes
/// the values out. An `Err` is a run that would fail the same way for every
/// Secret: no `modal`, nobody signed in, no temporary file.
pub fn create(
    s: &ModalSecret,
    json: &str,
    replace: bool,
    redact: impl Fn(String) -> String,
) -> Result<Option<String>> {
    // shortcut: Ctrl+C only; SIGTERM leaves the 0600 file behind. Handle it
    // when `ctrlc`'s `termination` feature is wanted for `init` as well.
    crate::utils::term::exit_on_interrupt(|| {
        if let Some(path) = PENDING.lock().ok().and_then(|mut p| p.take()) {
            let _ = std::fs::remove_file(path);
        }
        "Interrupted. Check in Modal whether the Secret was changed."
    });
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|d| d.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    // 0600 and O_EXCL are what `tempfile` does by default.
    let mut file = tempfile::Builder::new()
        .prefix(".evnx-modal-")
        .suffix(".json")
        .tempfile_in(&dir)
        .with_context(|| format!("creating a private file in {}", dir.display()))?;
    *pending = Some(file.path().to_path_buf());
    drop(pending);
    file.write_all(json.as_bytes())
        .and_then(|()| file.flush())
        .context("writing the private file for `modal`")?;
    // Closed before `modal` opens it, as Windows needs.
    let path = file.into_temp_path();

    let mut args: Vec<String> = ["secret", "create"].map(String::from).to_vec();
    args.push(s.secret.clone());
    args.push("--from-json".into());
    let Some(shown) = path.to_str() else {
        bail!(
            "the temporary folder's path is not UTF-8: {}",
            dir.display()
        );
    };
    args.push(shown.to_string());
    if replace {
        args.push("--force".into());
    }
    args.extend(scope(s));
    let out = run(&args);
    let removed = path.close();
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let out = out?;
    if !out.status.success() {
        let said = redact(String::from_utf8_lossy(&out.stderr).into_owned());
        if signed_out(&said) {
            return Err(failure("modal secret create", &said));
        }
        return Ok(Some(said.trim().to_string()));
    }
    removed.context("removing the private file that held the values")?;
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modal_f2_the_list_is_read_by_name() {
        let got = names(r#"[{"name": "a", "created_by": "x"}, {"Name": "b"}]"#).unwrap();
        assert_eq!(got, ["a", "b"]);
        assert!(names("[]").unwrap().is_empty());
        assert!(names(r#"[{"id": "a"}]"#).is_err());
        assert!(names("No secrets").is_err());
    }
}
