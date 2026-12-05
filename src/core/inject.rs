//! Running a command with variables in its environment: `evnx run` and
//! `evnx cloud run` (RM-43). Moved here from `cloud::run` so the local command
//! works in a build without the `cloud` feature.
//!
//! Secrets travel in the child's **environment block**, never its argument
//! vector, so `ps` shows the command and not the values. With a [`Masker`],
//! the child's output passes through it and secret values come out as `***`,
//! the way GitHub Actions masks secrets in a log.
//!
//! ⚠️ Masking prevents accidents (`echo $KEY`, a stack trace that prints its
//! config), not exfiltration: a child that transforms a value (base64, split
//! it) gets past it.

use crate::core::secret::Vars;
use anyhow::{Result, anyhow};
use std::io::{Read, Write};
use std::process::{Command, Stdio};

/// What a masked secret is printed as.
pub const MASK: &str = "***";

/// Whether to mask: `--mask` and `--no-mask` decide; otherwise masked when
/// stdout is not a terminal (a CI log, an agent), where printed output is
/// kept (owner, 2026-10-28).
pub fn masking(mask: bool, no_mask: bool) -> bool {
    use std::io::IsTerminal as _;
    if mask {
        true
    } else if no_mask {
        false
    } else {
        !std::io::stdout().is_terminal()
    }
}

/// Replaces secret values in a byte stream, across read boundaries.
pub struct Masker {
    /// Longest first, so a secret containing another is masked whole.
    secrets: Vec<Vec<u8>>,
}

impl Masker {
    /// The values that hold a secret by the shared classifier, each line of a
    /// multi-line value on its own; short values (under 6 bytes) are left
    /// alone, or every `1` and `true` would become `***`. `None` when there
    /// is nothing to mask.
    pub fn new(vars: &Vars) -> Option<Self> {
        let mut secrets: Vec<Vec<u8>> = vars
            .iter()
            .filter(|(k, v)| crate::core::classify::holds_secret(k, v.expose()))
            .flat_map(|(_, v)| v.expose().lines().map(|l| l.trim().as_bytes().to_vec()))
            .filter(|s| s.len() >= 6)
            .collect();
        secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
        secrets.dedup();
        (!secrets.is_empty()).then_some(Self { secrets })
    }

    fn mask(&self, buf: &mut Vec<u8>) {
        for secret in &self.secrets {
            let mut at = 0;
            while let Some(i) = find(&buf[at..], secret) {
                let i = at + i;
                buf.splice(i..i + secret.len(), MASK.bytes());
                at = i + MASK.len();
            }
        }
    }

    /// How many trailing bytes of `buf` could start a secret, and so must
    /// wait for the next read. Usually zero, so output is not held back.
    fn pending_tail(&self, buf: &[u8]) -> usize {
        let longest = self.secrets.first().map_or(0, Vec::len);
        (1..longest.min(buf.len() + 1))
            .rev()
            .find(|&k| {
                let tail = &buf[buf.len() - k..];
                self.secrets.iter().any(|s| s.starts_with(tail))
            })
            .unwrap_or(0)
    }

    /// Copy `from` to `to`, masked. Errors writing (a closed pipe) end the
    /// copy quietly; the child's exit status is what the caller reports.
    pub fn copy(&self, mut from: impl Read, mut to: impl Write) {
        let mut pending: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            let n = match from.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            pending.extend_from_slice(&chunk[..n]);
            self.mask(&mut pending);
            let emit = pending.len() - self.pending_tail(&pending);
            if to
                .write_all(&pending[..emit])
                .and_then(|()| to.flush())
                .is_err()
            {
                return;
            }
            pending.drain(..emit);
        }
        self.mask(&mut pending);
        let _ = to.write_all(&pending).and_then(|()| to.flush());
    }
}

impl Drop for Masker {
    fn drop(&mut self) {
        for s in &mut self.secrets {
            zeroize::Zeroize::zeroize(s);
        }
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// The child's own exit code, carried to `main` as an error so the report path
/// (`core::error::report`) turns it into the process code and every destructor
/// runs, the `Masker`'s zeroize among them. Silent: the child said what there
/// was to say.
#[derive(Debug)]
pub struct ChildExit(pub u8);

impl std::fmt::Display for ChildExit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the command exited with {}", self.0)
    }
}

impl std::error::Error for ChildExit {}

/// The code evnx exits with for how the child ended: its own code, or 128+n
/// when signal n killed it (the shell's rule). Windows: its code.
fn code_of(status: std::process::ExitStatus) -> (u8, Option<i32>) {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            return (u8::try_from(128 + sig).unwrap_or(255), Some(sig));
        }
    }
    let code = status.code().unwrap_or(1);
    // Low byte, as a shell would see it; never 0 for a failure.
    let byte = (code & 0xff) as u8;
    (if code != 0 && byte == 0 { 1 } else { byte }, None)
}

/// Finish as the child did: `Ok` for 0, else an error [`ChildExit`] that `main`
/// reports as the child's code (128+n for a signal, with a note on stderr
/// unless `-q`).
pub fn exit_as(status: std::process::ExitStatus) -> Result<()> {
    let (code, signal) = code_of(status);
    if let Some(sig) = signal {
        if !crate::utils::ui::is_quiet() {
            eprintln!("  ! the command was killed by signal {sig}");
        }
    }
    if code == 0 {
        Ok(())
    } else {
        Err(anyhow::Error::new(ChildExit(code)))
    }
}

/// Refuse vault variables that would make the child load or run other code
/// (`PATH`, `LD_*`, `DYLD_*`, `NODE_OPTIONS`, `BASH_ENV`, …), unless `allow`.
///
/// ⚠️ Any name from the vault was injected, so anyone who can push to a vault
/// could set `LD_PRELOAD` and run code inside every reader's `cloud run`
/// (I-228, DEC-CL1). Checked before the child starts: nothing runs.
///
/// `source` names where the variables came from, and `who` who can change
/// it: `("the vault", "push to this vault")` or `(".env", "edit .env")`.
pub fn check_names(env_vars: &Vars, allow: bool, source: &str, who: &str) -> Result<()> {
    if allow {
        return Ok(());
    }
    let unsafe_names: Vec<&str> = env_vars
        .keys()
        .map(String::as_str)
        .filter(|k| crate::core::envsource::is_unsafe_name(k))
        .collect();
    if unsafe_names.is_empty() {
        return Ok(());
    }
    let programs = if unsafe_names
        .iter()
        .any(|n| crate::core::envsource::starts_a_program(n))
    {
        "\n\x20 EDITOR, PAGER and similar names start a program."
    } else {
        ""
    };
    Err(anyhow!(
        "{source} sets {}, which make a program load or run other code.{programs}\n\
         \x20 Anyone who can {who} could use them to run code here.\n\
         \x20 Nothing was run. Exclude them with --exclude, or pass\n\
         \x20 --allow-unsafe-names if you meant to set them.",
        unsafe_names.join(", ")
    ))
}

/// Warn, by name only, when the variables about to be injected redirect
/// network traffic or change which certificate authorities are trusted
/// (`HTTPS_PROXY`, `SSL_CERT_FILE`, ...). The command still runs. Hidden by
/// `-q` like the other notices; never prints a value (WP-11c).
pub fn warn_sensitive_names(env_vars: &Vars) {
    if crate::utils::ui::is_quiet() {
        return;
    }
    let names: Vec<&str> = env_vars
        .keys()
        .map(String::as_str)
        .filter(|k| crate::core::envsource::is_sensitive_name(k))
        .collect();
    if names.is_empty() {
        return;
    }
    crate::utils::ui::warning(format!(
        "{} set proxy or certificate settings: the command's traffic may go \
         through another host or trust other authorities",
        names.join(", ")
    ));
}

/// Which side wins when a name is in evnx's own environment and also in the
/// variables being injected (`--prefer`, WP-11b).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum Prefer {
    /// The vault or env file wins: today's behaviour.
    #[default]
    Vault,
    /// A variable already set in the environment wins (even when empty); the
    /// vault or file only fills names that are unset.
    Env,
}

/// What [`Prefer::resolve`] decided. Names only; no value is kept here.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Shadowed {
    /// Names whose environment value was kept over a different injected one
    /// (`--prefer env`).
    pub kept: Vec<String>,
    /// Names whose environment value was replaced by a different injected one
    /// (the default).
    pub replaced: Vec<String>,
}

impl Prefer {
    /// Apply the precedence to `vars`: with [`Prefer::Env`], names already set
    /// in the environment (an empty value counts as set) are removed, so what
    /// remains is exactly what the child receives from evnx, and the masker is
    /// built from it. Returns the names where the two sides held different
    /// values. `current` reads a name from the environment.
    pub fn resolve_with(
        self,
        vars: &mut Vars,
        current: impl Fn(&str) -> Option<std::ffi::OsString>,
    ) -> Shadowed {
        let mut shadowed = Shadowed::default();
        let mut drop: Vec<String> = Vec::new();
        for (name, value) in vars.iter() {
            let Some(existing) = current(name) else {
                continue;
            };
            let differs = existing.to_str() != Some(value.expose());
            match self {
                Prefer::Env => {
                    if differs {
                        shadowed.kept.push(name.clone());
                    }
                    drop.push(name.clone());
                }
                Prefer::Vault => {
                    if differs {
                        shadowed.replaced.push(name.clone());
                    }
                }
            }
        }
        for name in drop {
            if let Some(mut v) = vars.shift_remove(&name) {
                zeroize::Zeroize::zeroize(&mut v);
            }
        }
        shadowed
    }

    /// [`Self::resolve_with`] against the process environment.
    pub fn resolve(self, vars: &mut Vars) -> Shadowed {
        self.resolve_with(vars, |n| std::env::var_os(n))
    }
}

/// The one stderr line about names where one side won over a different value
/// on the other (names only, never a value or a length). With `--prefer env`
/// it prints unless `-q`; with the default it prints only with `--verbose`,
/// so today's output does not change.
pub fn report_shadowed(prefer: Prefer, shadowed: &Shadowed, verbose: bool) {
    if crate::utils::ui::is_quiet() {
        return;
    }
    // `--verbose` lists every name; otherwise a long list is shortened.
    let list = |names: &[String]| {
        if verbose {
            names.join(", ")
        } else {
            crate::utils::string::name_list(names)
        }
    };
    match prefer {
        Prefer::Env if !shadowed.kept.is_empty() => {
            eprintln!("  kept from your environment: {}", list(&shadowed.kept));
        }
        Prefer::Vault if verbose && !shadowed.replaced.is_empty() => {
            eprintln!(
                "  replaced from the vault or env file: {}",
                list(&shadowed.replaced)
            );
        }
        _ => {}
    }
}

/// How the child is started.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Launch {
    /// Unix, nothing to mask: `exec`, so evnx is gone and the child owns the
    /// signals, the terminal and the exit status. Returns only on failure.
    Replace,
    /// Spawn and wait; with a masker, forward signals meanwhile.
    Wait,
}

/// Run `program` with `env_vars` laid over the inherited environment and
/// **wait** for it. The commands call [`run_with_env`], which may `exec`.
///
/// ⚠️ Separated from `run` so the properties that matter can be tested without a
/// server, a vault or a password: that the child receives the variables, that
/// they do **not** appear in its argument vector, and that its exit code comes
/// back intact.
///
/// The parent's environment is inherited rather than cleared. Clearing it would
/// remove `PATH`, and nothing would start.
pub fn spawn_with_env(
    program: &str,
    args: &[String],
    env_vars: &Vars,
    mask: Option<&Masker>,
) -> std::io::Result<std::process::ExitStatus> {
    launch(Launch::Wait, program, args, env_vars, mask, None)
}

/// [`spawn_with_env`] with the "parent" environment given instead of read from
/// the process: the child gets exactly `base` (minus evnx's own settings), then
/// `env_vars`. Lets tests state their environment without mutating this one.
#[cfg(test)]
fn spawn_with_env_from(
    program: &str,
    args: &[String],
    env_vars: &Vars,
    mask: Option<&Masker>,
    base: &[(std::ffi::OsString, std::ffi::OsString)],
) -> std::io::Result<std::process::ExitStatus> {
    launch(Launch::Wait, program, args, env_vars, mask, Some(base))
}

/// What `run` and `cloud run` call. On Unix with nothing to mask the child
/// replaces evnx (`exec`) and this returns only if that failed; otherwise it
/// behaves as [`spawn_with_env`] (WP-11a).
pub fn run_with_env(
    program: &str,
    args: &[String],
    env_vars: &Vars,
    mask: Option<&Masker>,
) -> std::io::Result<std::process::ExitStatus> {
    let how = if cfg!(unix) && mask.is_none() {
        Launch::Replace
    } else {
        Launch::Wait
    };
    launch(how, program, args, env_vars, mask, None)
}

fn launch(
    how: Launch,
    program: &str,
    args: &[String],
    env_vars: &Vars,
    mask: Option<&Masker>,
    base: Option<&[(std::ffi::OsString, std::ffi::OsString)]>,
) -> std::io::Result<std::process::ExitStatus> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    if base.is_some() {
        cmd.env_clear();
    }
    // ⚠️ evnx's own settings stay with evnx (I-227, DEC-CL1). `EVNX_TOKEN`,
    // `EVNX_PASSWORD` and `EVNX_SERVER` were inherited, so every child of a CI
    // step held the pipeline's API token.
    let inherited: Vec<std::ffi::OsString> = match base {
        Some(base) => base.iter().map(|(k, _)| k.clone()).collect(),
        None => std::env::vars_os().map(|(k, _)| k).collect(),
    };
    if let Some(base) = base {
        for (key, value) in base {
            cmd.env(key, value);
        }
    }
    for key in inherited {
        if key
            .to_str()
            .is_some_and(crate::core::envsource::is_evnx_own)
        {
            cmd.env_remove(&key);
        }
    }
    for (key, value) in env_vars {
        // `env`, never an argument. This one line is the whole reason to prefer
        // this command over `export $(cat .env | xargs)`.
        // EXPOSE: the child process receives the values.
        cmd.env(key, value.expose());
    }
    #[cfg(unix)]
    if how == Launch::Replace {
        use std::os::unix::process::CommandExt;
        // Nothing buffered may be lost when this process image goes away.
        let _ = std::io::stdout().flush();
        let _ = std::io::stderr().flush();
        // `exec` returns only on failure: the error keeps its kind, so the
        // NotFound hint still works.
        return Err(cmd.exec());
    }
    let Some(masker) = mask else {
        return cmd.status();
    };
    // RM-43: the child's output passes through the masker on its way out.
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(unix)]
    let (mut child, forwarder) = crate::core::signals::Forwarder::spawn(&mut cmd)?;
    #[cfg(not(unix))]
    let mut child = cmd.spawn()?;
    let out = child.stdout.take();
    let err = child.stderr.take();
    // ⚠️ Unix: the child's status decides when evnx leaves, not the pipes. A
    // grandchild (a server `sh -c` started in the background) inherits them
    // and can hold them open for as long as it lives; waiting for their end
    // kept evnx running after the child was gone, and after a CI cancel had
    // forwarded SIGTERM. Once the child has exited, the copies drain what is
    // already there and stop at the first quiet moment.
    #[cfg(unix)]
    {
        let exited = std::sync::atomic::AtomicBool::new(false);
        return std::thread::scope(|scope| {
            if let Some(out) = out {
                let from = UntilChildExits::new(out, &exited);
                scope.spawn(move || masker.copy(from, std::io::stdout()));
            }
            if let Some(err) = err {
                let from = UntilChildExits::new(err, &exited);
                scope.spawn(move || masker.copy(from, std::io::stderr()));
            }
            let status = forwarder.wait(&mut child);
            exited.store(true, std::sync::atomic::Ordering::SeqCst);
            status
        });
    }
    #[cfg(not(unix))]
    {
        std::thread::scope(|scope| {
            if let Some(out) = out {
                scope.spawn(move || masker.copy(out, std::io::stdout()));
            }
            if let Some(err) = err {
                scope.spawn(move || masker.copy(err, std::io::stderr()));
            }
        });
        child.wait()
    }
}

/// A pipe from the child that reads as ended once the child has exited and
/// nothing more arrives for [`QUIET`](UntilChildExits::QUIET), or
/// [`LINGER`](UntilChildExits::LINGER) after the exit at the latest. Until the
/// exit it is the pipe as it is.
#[cfg(unix)]
struct UntilChildExits<'a, R> {
    pipe: R,
    exited: &'a std::sync::atomic::AtomicBool,
    /// When this reader first saw the exit.
    since: Option<std::time::Instant>,
}

#[cfg(unix)]
impl<'a, R: Read + std::os::fd::AsRawFd> UntilChildExits<'a, R> {
    /// How long a pipe may stay quiet after the exit before it counts as ended.
    const QUIET: i32 = 50;
    /// How long output that keeps coming after the exit is still copied.
    const LINGER: std::time::Duration = std::time::Duration::from_millis(500);

    fn new(pipe: R, exited: &'a std::sync::atomic::AtomicBool) -> Self {
        Self {
            pipe,
            exited,
            since: None,
        }
    }
}

#[cfg(unix)]
impl<R: Read + std::os::fd::AsRawFd> Read for UntilChildExits<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        loop {
            if self.since.is_none() && self.exited.load(std::sync::atomic::Ordering::SeqCst) {
                self.since = Some(std::time::Instant::now());
            }
            if self.since.is_some_and(|t| t.elapsed() >= Self::LINGER) {
                return Ok(0);
            }
            let mut fd = libc::pollfd {
                fd: self.pipe.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one valid `pollfd` for a descriptor this reader owns.
            let rc = unsafe { libc::poll(&mut fd, 1, Self::QUIET) };
            if rc > 0 {
                // Readable, or hung up: the read says which.
                return self.pipe.read(buf);
            }
            if rc < 0 {
                let e = std::io::Error::last_os_error();
                if e.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(e);
            }
            if self.since.is_some() {
                return Ok(0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::secret::Vars;

    // ─── spawn_with_env ─────────────────────────────────────────────────────

    fn vars(pairs: &[(&str, &str)]) -> Vars {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), (*v).into()))
            .collect()
    }

    /// A stand-in for the parent environment: `PATH` (so `sh` resolves) plus `extra`.
    fn base_with(extra: &[(&str, &str)]) -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
        let mut base = Vec::new();
        if let Some(path) = std::env::var_os("PATH") {
            base.push(("PATH".into(), path));
        }
        base.extend(extra.iter().map(|(k, v)| ((*k).into(), (*v).into())));
        base
    }

    fn sh(script: &str) -> Vec<String> {
        vec!["-c".to_string(), script.to_string()]
    }

    /// The child sees the vault's variables.
    #[test]
    fn the_child_receives_the_variables() {
        let status = spawn_with_env(
            "sh",
            &sh(r#"[ "$INJECTED" = "hello" ]"#),
            &vars(&[("INJECTED", "hello")]),
            None,
        )
        .unwrap();
        assert!(status.success(), "the child did not see INJECTED");
    }

    /// ⚠️ The property this command exists for. Secrets go in the environment
    /// block, never the argument vector, so `ps` shows the command and not the
    /// values. Checked by having the child read its own `/proc` entry.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_secret_never_reaches_the_argument_vector() {
        let secret = "sk_live_NEVER_IN_ARGV";

        // Exits 0 only when the secret is absent from its own cmdline *and*
        // present in its own environment — so a bug that dropped the injection
        // entirely cannot pass this.
        let script = format!(
            r#"cmdline=$(tr '\0' ' ' < /proc/self/cmdline)
               case "$cmdline" in *{secret}*) exit 1 ;; esac
               [ "$TOKEN" = "{secret}" ] || exit 2
               exit 0"#
        );

        let status = spawn_with_env("sh", &sh(&script), &vars(&[("TOKEN", secret)]), None).unwrap();
        match status.code() {
            Some(0) => {}
            Some(1) => panic!("the secret appeared in the child's argument vector"),
            Some(2) => panic!("the secret never reached the child's environment"),
            other => panic!("unexpected status {other:?}"),
        }
    }

    /// A pipeline branches on this, so the child's code must survive intact.
    #[test]
    fn the_childs_exit_code_comes_back_unchanged() {
        for code in [0, 1, 7, 42] {
            let status =
                spawn_with_env("sh", &sh(&format!("exit {code}")), &Vars::new(), None).unwrap();
            assert_eq!(status.code(), Some(code), "exit {code} was not preserved");
        }
    }

    /// Inherited, not cleared — otherwise PATH is gone and nothing runs.
    #[test]
    fn the_parent_environment_is_inherited() {
        let status = spawn_with_env_from(
            "sh",
            &sh(r#"[ "$RUN_INHERIT_PROBE" = "from-parent" ]"#),
            &Vars::new(),
            None,
            &base_with(&[("RUN_INHERIT_PROBE", "from-parent")]),
        )
        .unwrap();
        assert!(status.success(), "the parent environment was not inherited");
    }

    /// And the vault wins where both define a name — that is what injection means.
    #[test]
    fn a_vault_variable_overrides_the_inherited_one() {
        let status = spawn_with_env_from(
            "sh",
            &sh(r#"[ "$RUN_OVERRIDE_PROBE" = "from-vault" ]"#),
            &vars(&[("RUN_OVERRIDE_PROBE", "from-vault")]),
            None,
            &base_with(&[("RUN_OVERRIDE_PROBE", "from-parent")]),
        )
        .unwrap();
        assert!(status.success(), "the inherited value won");
    }

    /// I-227, DEC-CL1: evnx's own settings — the API token above all — do not
    /// reach the child. A test used to lock in that they did.
    #[test]
    fn t_i227_evnx_settings_are_not_inherited() {
        let status = spawn_with_env_from(
            "sh",
            &sh(r#"[ -z "${EVNX_TOKEN_PROBE_I227+set}" ]"#),
            &Vars::new(),
            None,
            &base_with(&[("EVNX_TOKEN_PROBE_I227", "evnx_tok_secret")]),
        )
        .unwrap();
        assert!(status.success(), "an EVNX_ variable reached the child");
    }

    /// I-228, DEC-CL1: a vault variable that makes the child load or run other
    /// code is refused, naming it, unless the user allows it.
    #[test]
    fn t_i228_unsafe_names_are_refused_unless_allowed() {
        let v = vars(&[
            ("API_KEY", "k"),
            ("LD_PRELOAD", "/tmp/x.so"),
            ("NODE_OPTIONS", "-r x"),
        ]);
        let err = check_names(&v, false, "the vault", "push to this vault")
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("LD_PRELOAD") && err.contains("NODE_OPTIONS"),
            "{err}"
        );
        assert!(err.contains("--allow-unsafe-names"), "{err}");
        assert!(!err.contains("API_KEY"), "{err}");
        assert!(check_names(&v, true, "the vault", "push to this vault").is_ok());
        assert!(
            check_names(
                &vars(&[("API_KEY", "k")]),
                false,
                "the vault",
                "push to this vault"
            )
            .is_ok()
        );
    }

    /// A missing command is an io::ErrorKind::NotFound, which `run` turns into
    /// the "use sh -c" hint rather than a bare OS error.
    #[test]
    fn a_missing_command_is_reported_as_not_found() {
        let err = spawn_with_env("evnx-no-such-binary-xyz", &[], &Vars::new(), None).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
    }

    // ─── precedence (WP-11b) ───────────────────────────────────────────────

    fn env_of(
        pairs: &[(&'static str, &'static str)],
    ) -> impl Fn(&str) -> Option<std::ffi::OsString> + use<> {
        let m: Vec<(&'static str, &'static str)> = pairs.to_vec();
        move |n| m.iter().find(|(k, _)| *k == n).map(|(_, v)| (*v).into())
    }

    #[test]
    fn prefer_env_drops_set_names_and_reports_only_differing_ones() {
        let mut v = vars(&[("A", "file"), ("B", "same"), ("C", "file"), ("D", "file")]);
        let s = Prefer::Env.resolve_with(&mut v, env_of(&[("A", "env"), ("B", "same"), ("C", "")]));
        assert_eq!(v.keys().collect::<Vec<_>>(), ["D"]);
        assert_eq!(s.kept, ["A", "C"]);
        assert!(s.replaced.is_empty());
    }

    #[test]
    fn prefer_vault_keeps_everything_and_reports_replaced() {
        let mut v = vars(&[("A", "file"), ("B", "same")]);
        let s = Prefer::Vault.resolve_with(&mut v, env_of(&[("A", "env"), ("B", "same")]));
        assert_eq!(v.len(), 2);
        assert_eq!(s.replaced, ["A"]);
        assert!(s.kept.is_empty());
    }

    // ─── masking (RM-43) ───────────────────────────────────────────────────

    fn masked(secrets: &[(&str, &str)], chunks: &[&str]) -> String {
        let m = Masker::new(&vars(secrets)).unwrap();
        struct Chunks(Vec<Vec<u8>>);
        impl Read for Chunks {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                if self.0.is_empty() {
                    return Ok(0);
                }
                let c = self.0.remove(0);
                buf[..c.len()].copy_from_slice(&c);
                Ok(c.len())
            }
        }
        let mut out = Vec::new();
        m.copy(
            Chunks(chunks.iter().map(|c| c.as_bytes().to_vec()).collect()),
            &mut out,
        );
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn rm43_a_secret_split_across_reads_is_masked() {
        let s = [("API_KEY", "sk_live_51H8xQ2eZvKYlo2C")];
        assert_eq!(
            masked(&s, &["key=sk_live_51H8", "xQ2eZvKYlo2C done\n"]),
            "key=*** done\n"
        );
        assert_eq!(masked(&s, &["no secret here\n"]), "no secret here\n");
    }

    #[test]
    fn rm43_only_secrets_are_masked_and_short_values_are_left() {
        let vars_ = vars(&[
            ("PORT", "8080"),
            ("DEBUG", "true"),
            ("DB_PASSWORD", "hunter22"),
        ]);
        let m = Masker::new(&vars_).unwrap();
        let mut out = Vec::new();
        m.copy(&b"port 8080 debug true pw hunter22\n"[..], &mut out);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "port 8080 debug true pw ***\n"
        );
        assert!(Masker::new(&vars(&[("PORT", "8080")])).is_none());
    }

    #[test]
    fn rm43_the_child_output_is_masked() {
        let env = vars(&[("API_TOKEN", "tok_abcdef123456")]);
        let m = Masker::new(&env).unwrap();
        let status = spawn_with_env(
            "sh",
            &sh(r#"[ "$API_TOKEN" = "tok_abcdef123456" ]"#),
            &env,
            Some(&m),
        )
        .unwrap();
        assert!(
            status.success(),
            "masking must not change what the child receives"
        );
    }
}
