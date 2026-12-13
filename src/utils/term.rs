//! Process-wide terminal behaviour, installed once at start-up from `main`.
//!
//! The first two pieces of the planned `core::term` (C-02): what evnx does when
//! its stdout goes away, and what it leaves on the terminal when interrupted.
//! Both apply to every command.

/// Point stdout and stderr at the null device for the rest of the process
/// (`scan --exit-only`, WP-13). Nothing evnx or a dependency prints afterwards
/// can reach the terminal, whichever helper prints it, and the exit code still
/// carries the answer.
///
/// Best effort: if the null device cannot be opened the streams are left alone.
#[cfg(unix)]
pub fn silence_output() {
    use std::os::unix::io::AsRawFd;
    if let Ok(null) = std::fs::OpenOptions::new().write(true).open("/dev/null") {
        // SAFETY: `dup2` on three valid descriptors; the original is closed by
        // `null` dropping after both targets hold their own copy.
        unsafe {
            libc::dup2(null.as_raw_fd(), libc::STDOUT_FILENO);
            libc::dup2(null.as_raw_fd(), libc::STDERR_FILENO);
        }
    }
}

/// See the Unix version. Rust's stdout and stderr ask Windows for the standard
/// handle on every write, so replacing it with `NUL` takes effect at once.
#[cfg(windows)]
pub fn silence_output() {
    use std::os::windows::io::IntoRawHandle;
    unsafe extern "system" {
        fn SetStdHandle(which: u32, handle: *mut std::ffi::c_void) -> i32;
    }
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const STD_ERROR_HANDLE: u32 = -12i32 as u32;
    if let Ok(null) = std::fs::OpenOptions::new().write(true).open("NUL") {
        // The handle is leaked on purpose: it must outlive the process's prints.
        let handle = null.into_raw_handle();
        // SAFETY: a valid, open handle, set as the process's standard output
        // and error.
        unsafe {
            SetStdHandle(STD_OUTPUT_HANDLE, handle);
            SetStdHandle(STD_ERROR_HANDLE, handle);
        }
    }
}

/// Exit status for "the reader of stdout went away": 128 + SIGPIPE, the value a
/// shell reports for `yes | head -1`, so scripts and CI read it as they would
/// for any other well-behaved tool.
pub const BROKEN_PIPE_EXIT: i32 = 141;

/// Exit quietly when stdout or stderr is a closed pipe.
///
/// `println!` panics when its write fails, so `evnx … | head -n 3` used to end
/// with `thread 'main' panicked … failed printing to stdout: Broken pipe` and
/// exit 101 (I-008, I-185). The reader has already got what it wanted; there is
/// nothing to report, so this exits with [`BROKEN_PIPE_EXIT`] and no message.
///
/// ⚠️ A panic hook scoped to this one failure, **not** `signal(SIGPIPE,
/// SIG_DFL)`. SIGPIPE is also raised by a write to a network socket the server
/// has closed, and resetting it would turn such a write, in any dependency that
/// does not guard its sockets, into a silent kill instead of an error. Every
/// other panic, and every other print failure (a full disk, say), goes to the
/// default hook unchanged.
pub fn exit_quietly_on_broken_pipe() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let message = payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .unwrap_or("");
        if is_broken_pipe_panic(message) {
            std::process::exit(BROKEN_PIPE_EXIT);
        }
        default_hook(info);
    }));
}

/// Whether a panic message is std's "failed printing to stdout/stderr" for a
/// closed pipe: `Broken pipe (os error 32)` on Unix, `os error 232` ("The pipe
/// is being closed") on Windows.
fn is_broken_pipe_panic(message: &str) -> bool {
    message.starts_with("failed printing to std")
        && (message.contains("Broken pipe") || message.contains("os error 232"))
}

/// Write a command's answer to stdout in full, ending quietly with
/// [`BROKEN_PIPE_EXIT`] if the reader has gone.
///
/// For output that does not pass through `println!`, whose panic the hook
/// above matches. clap_complete wrote completion scripts to stdout itself and
/// panicked with its own message, "failed to write completion file: Broken
/// pipe", so `evnx completions bash | head -1` still exited 101 after the hook
/// was in (I-185). Build the bytes, then write them here.
pub fn write_stdout(bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    match out.write_all(bytes).and_then(|()| out.flush()) {
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {
            std::process::exit(BROKEN_PIPE_EXIT)
        }
        other => other,
    }
}

/// Give the cursor back if the user presses Ctrl-C at a prompt.
///
/// dialoguer hides the cursor while a menu is open and shows it again when the
/// menu returns. Ctrl-C ends the process before that, so the shell was left with
/// no visible cursor (N-07). This handler writes the "show cursor" sequence and
/// then re-raises SIGINT with the default action, so the process still ends the
/// way an interrupted process always has (shell status 130, nothing written).
///
/// Installed only when stderr, where dialoguer draws, is a terminal: in CI or a
/// pipe there is no cursor to restore, and the escape sequence would only add
/// noise to a log. Unix only; the Windows console restores its own cursor.
#[cfg(unix)]
pub fn restore_cursor_on_interrupt() {
    use std::io::IsTerminal;
    if !std::io::stderr().is_terminal() {
        return;
    }

    extern "C" fn on_interrupt(signal: libc::c_int) {
        const SHOW_CURSOR: &[u8] = b"\x1b[?25h";
        // SAFETY: `write` and `raise` are async-signal-safe, and nothing else
        // happens in this handler. `SA_RESETHAND` (below) already put the
        // default action back before the handler started, so the `raise` ends
        // the process the way an uncaught SIGINT does: the signal is blocked
        // while the handler runs and is delivered, with `SIG_DFL`, on return.
        unsafe {
            libc::write(2, SHOW_CURSOR.as_ptr().cast(), SHOW_CURSOR.len());
            libc::raise(signal);
        }
    }

    install_reset_handler(libc::SIGINT, on_interrupt);
}

/// Install `handler` for `signal` with `sigaction` and `SA_RESETHAND`: the
/// kernel puts the default action back as the handler starts, so the handler
/// never has to call `signal` itself.
#[cfg(unix)]
fn install_reset_handler(signal: libc::c_int, handler: extern "C" fn(libc::c_int)) {
    // SAFETY: a zeroed `sigaction` is a valid starting value (empty mask, no
    // flags); the fields that matter are set below.
    let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
    action.sa_sigaction = handler as libc::sighandler_t;
    action.sa_flags = libc::SA_RESETHAND;
    // SAFETY: `action.sa_mask` is a valid `sigset_t` to initialise.
    unsafe {
        libc::sigemptyset(&mut action.sa_mask);
    }
    // SAFETY: `action` is fully initialised, a null old-action pointer is
    // allowed, and the handlers passed in only call async-signal-safe functions.
    unsafe {
        libc::sigaction(signal, &action, std::ptr::null_mut());
    }
}

/// No-op off Unix.
#[cfg(not(unix))]
pub fn restore_cursor_on_interrupt() {}

/// `cmd`'s `-`: what is piped in, as UTF-8 text. Refused from a terminal, and
/// when empty: `cat missing | evnx … -` pipes nothing, and reading that as
/// an empty file would pass.
pub fn read_piped(cmd: &str) -> anyhow::Result<String> {
    use anyhow::Context as _;
    use std::io::Read as _;
    if interactive() {
        anyhow::bail!("`{cmd}` reads what is piped into it, and nothing is: `cat .env | {cmd}`");
    }
    let mut text = String::new();
    std::io::stdin()
        .lock()
        .read_to_string(&mut text)
        .context("reading stdin (it must be UTF-8 text)")?;
    if text.is_empty() {
        anyhow::bail!(
            "nothing was piped into `{cmd}`, so nothing was read. \
             Check the command before the pipe."
        );
    }
    Ok(text)
}

/// Whether evnx may ask the person a question: stdin is a terminal.
///
/// One definition for every command (C-02). Ten call sites each asked
/// `std::io::stdin().is_terminal()` themselves; a rule that changes (a
/// `--no-input` flag, `CI=true`) now changes in one place.
///
/// `std::io::IsTerminal`, stable since Rust 1.70, rather than the `atty` crate,
/// which is unmaintained and carries RUSTSEC-2021-0145.
pub fn interactive() -> bool {
    use std::io::IsTerminal;
    std::io::stdin().is_terminal()
}

/// Whether a prompt can be **shown and answered**: stdin is a terminal (the
/// answer comes from it) and so is stderr (dialoguer draws the prompt there).
///
/// ⚠️ [`interactive`] checks stdin only, so `evnx sync 2>log` at a terminal
/// reached a prompt it could not draw and failed "IO error: not a terminal"
/// (I-280). Used by `sync`, `init` and the cloud password prompt; the other
/// callers of [`interactive`] are recorded in their R- notes.
pub fn can_prompt() -> bool {
    use std::io::IsTerminal;
    interactive() && std::io::stderr().is_terminal()
}

/// Whether the run is in a CI job: `CI` is set to anything but empty, `0` or
/// `false` (any case). GitHub Actions, GitLab CI, CircleCI, Buildkite and
/// Travis all set `CI=true`.
///
/// ⚠️ **Read by `sync` and `init` only** (DEC-S9, DEC-S18; `init` since
/// 0.10.16), where `CI=1` has been documented as "non-interactive, like
/// `--force`" since before 0.10 and was never implemented (D-74). It is not folded into [`interactive`]: that would
/// stop every other command's prompts under `CI=1` even at a terminal, a
/// change no other command's review has decided.
pub fn ci() -> bool {
    std::env::var("CI").is_ok_and(|v| is_ci_value(&v))
}

/// Whether a `CI` value means "this is CI". Empty and the usual ways of
/// saying no (`0`, `false`, `no`, `off`, any case) do not.
///
/// ⚠️ `no` and `off` counted as CI: `CI=no evnx init` refused with "CI is
/// set" while `CI=0` and `CI=false` showed the menu (F38-a).
fn is_ci_value(v: &str) -> bool {
    let v = v.trim();
    !v.is_empty()
        && !["0", "false", "no", "off"]
            .iter()
            .any(|off| v.eq_ignore_ascii_case(off))
}

/// On Ctrl+C: show the cursor a prompt hid, print `message()` on stderr, and
/// exit 130 (128 + SIGINT, what a shell reports for an interrupt). For `init`
/// (0.16.2, F05-a). Installed once per process; a second call does nothing.
pub fn exit_on_interrupt(message: fn() -> &'static str) {
    use colored::Colorize;
    let _ = ctrlc::set_handler(move || {
        eprintln!("\x1b[?25h");
        eprintln!("{}", message().yellow());
        std::process::exit(130);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ci_is_set_by_any_value_but_empty_zero_false_no_or_off() {
        for v in ["true", "1", "yes", "TRUE", "on"] {
            assert!(is_ci_value(v), "{v}");
        }
        for v in ["", " ", "0", "false", "False", "no", "NO", "off", "Off"] {
            assert!(!is_ci_value(v), "{v:?}");
        }
    }

    /// RUST-9: the handler is installed with `sigaction` and `SA_RESETHAND`, so
    /// the kernel, not the handler, restores the default action. Tested by
    /// behaviour, not by reading `sa_flags` back: macOS honours
    /// `SA_RESETHAND` but does not report it in the flags it returns.
    #[cfg(unix)]
    #[test]
    fn the_cursor_handler_resets_itself_on_entry() {
        use std::mem::MaybeUninit;
        use std::sync::atomic::Ordering;
        // The handler is only installed on a terminal, so test a signal we own,
        // installed the same way.
        let mut old = MaybeUninit::<libc::sigaction>::uninit();
        // SAFETY: reads SIGUSR2's current action into `old`.
        let rc = unsafe { libc::sigaction(libc::SIGUSR2, std::ptr::null(), old.as_mut_ptr()) };
        assert_eq!(rc, 0);
        // SAFETY: initialised by the successful call above.
        let old = unsafe { old.assume_init() };

        RAN.store(false, Ordering::SeqCst);
        install_reset_handler(libc::SIGUSR2, flag_handler);
        // SAFETY: `raise` delivers SIGUSR2 to this thread before it returns;
        // the handler installed above only stores to an atomic.
        unsafe { libc::raise(libc::SIGUSR2) };
        assert!(RAN.load(Ordering::SeqCst), "the handler ran once");

        let mut now = MaybeUninit::<libc::sigaction>::uninit();
        // SAFETY: as above.
        unsafe { libc::sigaction(libc::SIGUSR2, std::ptr::null(), now.as_mut_ptr()) };
        // SAFETY: initialised by the call above.
        let now = unsafe { now.assume_init() };
        let reset = now.sa_sigaction == libc::SIG_DFL;
        // SAFETY: puts back what was there.
        unsafe { libc::sigaction(libc::SIGUSR2, &old, std::ptr::null_mut()) };
        assert!(reset, "after one delivery the action is the default again");
    }

    #[cfg(unix)]
    static RAN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    #[cfg(unix)]
    extern "C" fn flag_handler(_: libc::c_int) {
        RAN.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    #[test]
    fn only_a_closed_pipe_is_treated_as_quiet() {
        assert!(is_broken_pipe_panic(
            "failed printing to stdout: Broken pipe (os error 32)"
        ));
        assert!(is_broken_pipe_panic(
            "failed printing to stderr: Broken pipe (os error 32)"
        ));
        assert!(is_broken_pipe_panic(
            "failed printing to stdout: The pipe is being closed. (os error 232)"
        ));
        // A full disk is a real error and must still be reported.
        assert!(!is_broken_pipe_panic(
            "failed printing to stdout: No space left on device (os error 28)"
        ));
        assert!(!is_broken_pipe_panic("index out of bounds: Broken pipe"));
    }
}
