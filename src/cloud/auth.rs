//! Account commands — `evnx auth …`.
//!
//! # Where the zero-knowledge boundary sits
//!
//! The master password never leaves this process, and neither does anything
//! derived from it that could open a vault. What goes to the server is:
//!
//! | Sent | Why it is safe to send |
//! |------|------------------------|
//! | `srp_verifier` | A one-way function of a *separately salted* Argon2id derivation. Proves knowledge of the password without revealing it. |
//! | `srp_salt`, `argon2_salt` | Salts are public by design; they exist to make precomputation useless. |
//! | `ed25519_public_key`, `x25519_public_key`, `mlkem_public_key` | Public halves. |
//! | `encrypted_private_key` | The Ed25519 seed sealed under the master key. Opaque without the password. |
//!
//! The two salts are deliberately different. Sharing one would mean a stolen SRP
//! verifier and the master key came from the same Argon2id output, so cracking
//! the verifier offline would hand over the vaults too. `evnx-crypto` also passes
//! a distinct domain tag into each derivation as Argon2's secret parameter.

use anyhow::{Context, Result, anyhow};
use colored::Colorize;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::client::{Client, jwt_exp, reword, reword_locked};
use super::config::CloudConfig;
use super::creds::{SecretString, Session, Store};
use crate::utils::secret_source::{MasterInputs, MasterSource, resolve_master};

/// Shortest master password accepted.
///
/// Not arbitrary, and not a copy of a web form's rule. Two properties of this
/// system make a weak master password worse than usual:
///
/// 1. **The verifier is on the server.** A breach hands an attacker material they
///    can attack offline, at their own pace, without rate limiting. Argon2id at
///    64 MiB makes each guess expensive, but not free.
/// 2. **There is no reset.** Nobody can recover the account — the server holds no
///    key. A weak password cannot be quietly upgraded after a leak the way a
///    normal login can.
pub const MIN_PASSWORD_LEN: usize = 12;

#[derive(Serialize)]
struct RegisterRequest {
    email: String,
    srp_verifier: String,
    srp_salt: String,
    argon2_salt: String,
    ed25519_public_key: String,
    x25519_public_key: String,
    /// ML-KEM-768 public key — 1580 base64 characters.
    ///
    /// Required since evnx-crypto 0.2. Derived from the same Ed25519 seed as the
    /// X25519 key, so producing it costs nothing extra, and an account without it
    /// cannot be shared with at all.
    mlkem_public_key: String,
    encrypted_private_key: String,
}

#[derive(Deserialize)]
struct RegisterResponse {
    user_id: String,
}

/// Create an account.
///
/// Every value the server receives is computed here first; the request is built
/// only once all of it exists, so a crypto failure never leaves a half-registered
/// account.
pub fn register(
    server_override: Option<&str>,
    email: Option<String>,
    password_stdin: bool,
    verbose: bool,
) -> Result<()> {
    // Resolve the server before prompting: a bad --server should fail instantly,
    // not after the user has typed a password twice.
    let server = CloudConfig::resolve_server(server_override)?;

    let email = match email {
        Some(e) => e,
        None => prompt_email()?,
    };
    validate_email(&email)?;
    let email = normalize_email(&email);

    let password = if password_stdin {
        read_password_from_stdin()?
    } else {
        prompt_new_password()?
    };

    register_with_password(&server, &email, &password, verbose)
}

/// [`register`] with the password already in hand.
///
/// Separated so the whole flow — derivation, request, server errors — is testable
/// without a terminal. `register` is then only prompting.
fn register_with_password(
    server: &str,
    email: &str,
    password: &Zeroizing<String>,
    verbose: bool,
) -> Result<()> {
    validate_email(email)?;
    check_password_strength(password)?;

    crate::say!();
    crate::say!("  Deriving keys on this machine…");
    if verbose {
        println!("  (Argon2id, 64 MiB, t=3, p=4 — twice, with separate salts)");
    }

    let body = build_registration(email, password)?;

    let client = Client::new(server.to_string())?;
    let resp: RegisterResponse = client.post_public("/api/v1/auth/register", &body)?;

    crate::say!("  {} account created on {server}", "✓".green());
    if verbose {
        println!("  user id   {}", resp.user_id);
    }
    crate::say!();
    crate::say!("  {} check your inbox", "Next:".bold());
    crate::say!("  A verification link was sent to {email}.");
    crate::say!("  Vault commands stay unavailable until you open it.");
    crate::say!();
    crate::say!("  Then sign in with:  {}", "evnx auth login".cyan());
    crate::say!();
    println!(
        "  {} your master password is the only thing that can open your vaults.",
        "Remember:".yellow().bold()
    );
    println!("  It is never sent anywhere and cannot be reset. If you lose it, the");
    println!("  data is gone — the server holds only ciphertext.");
    Ok(())
}

/// Everything the server needs, all derived locally.
///
/// Split out from [`register`] so the derivation can be tested without a server
/// or a terminal.
fn build_registration(email: &str, password: &Zeroizing<String>) -> Result<RegisterRequest> {
    use evnx_crypto::{
        compute_verifier, derive_master_key, derive_srp_password, encrypt_private_key,
        generate_keypair, generate_salt, salt_to_base64,
    };

    let pw = password.as_bytes();

    // Two independent salts. See the note on MIN_PASSWORD_LEN and the module docs
    // — reusing one would tie the SRP verifier and the master key to the same
    // Argon2id output.
    let srp_salt = generate_salt();
    let argon2_salt = generate_salt();

    let srp_password = derive_srp_password(pw, &srp_salt)
        .map_err(|e| anyhow!("deriving the SRP password: {e}"))?;
    let verifier = compute_verifier(email, srp_password, srp_salt)
        .map_err(|e| anyhow!("computing the SRP verifier: {e}"))?;

    let master_key =
        derive_master_key(pw, &argon2_salt).map_err(|e| anyhow!("deriving the master key: {e}"))?;

    let keypair = generate_keypair();
    let encrypted_private_key = encrypt_private_key(&keypair, &master_key)
        .map_err(|e| anyhow!("sealing the private key: {e}"))?;

    Ok(RegisterRequest {
        email: email.to_string(),
        srp_verifier: verifier.verifier_hex(),
        srp_salt: verifier.srp_salt_base64(),
        argon2_salt: salt_to_base64(&argon2_salt),
        ed25519_public_key: keypair.ed25519_public_base64(),
        x25519_public_key: keypair.x25519_public_base64(),
        mlkem_public_key: keypair.mlkem_public_base64(),
        encrypted_private_key: encrypted_private_key.to_base64(),
    })
}

/// Fold an address to the form the server stores, and to the SRP identity.
///
/// **This must match `evnx-server`'s normalisation exactly** — it trims and
/// lowercases in both `register` and `srp/init`. The reason is subtler than
/// tidiness: the email is the SRP *identity*, mixed into the verifier at
/// registration by this client. If someone registers as `Ajit@Example.com` and
/// later signs in as `ajit@example.com`, the proof is computed over a different
/// identity string and SRP fails — surfacing as "wrong password" for a password
/// that is perfectly correct. Normalising at both ends makes the two agree.
pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

pub(crate) fn prompt_email() -> Result<String> {
    // As for the password (I-330): dialoguer's own error names neither the
    // cause nor the flags.
    if !crate::utils::term::can_prompt() {
        return Err(anyhow!(
            "no terminal to ask for the email address: pass --email, with the \
             master password on --password-stdin\n\
             \x20 In CI, use a token instead: `evnx auth token create`, then set EVNX_TOKEN."
        ));
    }
    dialoguer::Input::<String>::new()
        .with_prompt("Email")
        .interact_text()
        .context("reading the email address")
}

/// Refuse before dialoguer does: with no terminal it fails "IO error: not a
/// terminal", which names neither the cause nor `--password-stdin` (I-330).
/// `can_prompt`, not `interactive`: the prompt is drawn on stderr (I-280).
fn require_password_terminal() -> Result<()> {
    if crate::utils::term::can_prompt() {
        return Ok(());
    }
    // `args_os`: `args` panics on an argument that is not UTF-8.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    Err(anyhow!(
        "no terminal to ask for the master password: pipe it with --password-stdin\n\n\
         \x20 {}",
        stdin_example(&args)
    ))
}

/// The command as typed with `--password-stdin` added, piped from `printf`.
///
/// Every flag is kept: dropping `--vault` made a copied hint act on the vault
/// bound by `cloud link` instead. Nothing after `--` (`cloud run`'s child
/// command) is echoed. `rotate-master-password` reads two lines, current then
/// new. `printf`, not `echo`: dash's `echo` rewrites backslashes.
fn stdin_example(args: &[String]) -> String {
    let (own, child) = match args.iter().position(|a| a == "--") {
        Some(i) => (&args[..i], " -- …"),
        None => (args, ""),
    };
    let feed = if own.iter().any(|a| a == "rotate-master-password") {
        r#"printf '%s\n%s\n' "$CURRENT_PASSWORD" "$NEW_PASSWORD""#
    } else {
        r#"printf '%s\n' "$EVNX_MASTER_PASSWORD""#
    };
    let command: Vec<String> = std::iter::once("evnx".to_string())
        .chain(own.iter().map(|a| crate::core::shell::word(a)))
        .chain(std::iter::once("--password-stdin".to_string()))
        .collect();
    format!("{feed} | {}{child}", command.join(" "))
}

/// ` --server <url>` as typed, for a suggested command; empty without the flag.
pub(crate) fn server_flag() -> String {
    let mut args = std::env::args().skip(1).take_while(|a| a != "--");
    while let Some(a) = args.next() {
        let url = match a.strip_prefix("--server=") {
            Some(v) => Some(v.to_string()),
            None if a == "--server" => args.next(),
            None => None,
        };
        if let Some(url) = url {
            return format!(" --server {}", crate::core::shell::word(&url));
        }
    }
    String::new()
}

/// Ask for the password twice, without echoing it.
pub(crate) fn prompt_new_password() -> Result<Zeroizing<String>> {
    require_password_terminal()?;
    let pw = dialoguer::Password::new()
        .with_prompt("Master password")
        .with_confirmation("Confirm master password", "The passwords did not match")
        .interact()
        .context("reading the master password")?;
    Ok(Zeroizing::new(pw))
}

/// Read the password from stdin, for scripts and the end-to-end test harness.
///
/// A trailing newline is stripped and nothing else is: leading and inner spaces
/// are part of the password, because a passphrase may legitimately contain them.
/// One reader for every source: `utils::secret_source`.
fn read_password_from_stdin() -> Result<Zeroizing<String>> {
    crate::utils::secret_source::first_line(&mut std::io::stdin().lock())
        .context("reading the password from stdin")
}

/// Reject an address the server would reject, before spending a second on Argon2id.
///
/// Deliberately loose. The server's validator is authoritative, and a client that
/// tries to out-clever it only invents new ways to refuse a valid address.
fn validate_email(email: &str) -> Result<()> {
    let trimmed = email.trim();
    if trimmed.len() > 254 {
        return Err(anyhow!(
            "that email address is too long (max 254 characters)"
        ));
    }
    // Whitespace anywhere, not just in the domain. The first version of this
    // checked only the domain and happily accepted "a b@example.com".
    if trimmed.chars().any(char::is_whitespace) {
        return Err(anyhow!("{trimmed:?} does not look like an email address"));
    }
    let Some((local, domain)) = trimmed.split_once('@') else {
        return Err(anyhow!("{trimmed:?} does not look like an email address"));
    };
    if local.is_empty() || domain.is_empty() || !domain.contains('.') {
        return Err(anyhow!("{trimmed:?} does not look like an email address"));
    }
    Ok(())
}

/// Refuse a master password too short to survive an offline attack.
pub(crate) fn check_password_strength(password: &Zeroizing<String>) -> Result<()> {
    let len = password.chars().count();
    if len < MIN_PASSWORD_LEN {
        return Err(anyhow!(
            "the master password must be at least {MIN_PASSWORD_LEN} characters (got {len}).\n\
             \x20 It is the only thing protecting your vaults, the server keeps a verifier that \
             an attacker could attack offline after a breach, and there is no reset.\n\
             \x20 A passphrase of four or five unrelated words is easier to remember and far \
             stronger than a short complex one."
        ));
    }
    Ok(())
}

/// Sign in and store a session for this server.
///
/// # The SRP exchange, and why M2 is checked
///
/// SRP-6a authenticates **both** directions. The client proves it knows the
/// password with M1; the server proves it holds the matching verifier with M2.
/// Skipping the M2 check throws away half the protocol: it is what stops an
/// impostor server — one that never had the verifier — from completing a login
/// and being trusted. It is checked here before a single token is written to
/// disk, in the TOTP branch as well as the plain one.
pub fn login(
    server_override: Option<&str>,
    email: Option<String>,
    password_stdin: bool,
    verbose: bool,
) -> Result<()> {
    let server = CloudConfig::resolve_server(server_override)?;

    let email = match email {
        Some(e) => e,
        None => prompt_email()?,
    };
    validate_email(&email)?;
    let email = normalize_email(&email);

    let password = read_password(password_stdin, "Master password")?;

    login_with_password(&server, &email, &password, verbose)
}

/// [`login`] with the password already in hand, so the exchange is testable.
fn login_with_password(
    server: &str,
    email: &str,
    password: &Zeroizing<String>,
    verbose: bool,
) -> Result<()> {
    use evnx_crypto::{
        compute_client_proof, derive_srp_password, generate_client_ephemeral, salt_from_base64,
        verify_server_proof,
    };

    let client = Client::new(server.to_string())?;

    // ── Step 1: our ephemeral A ──────────────────────────────────────────────
    let ephemeral =
        generate_client_ephemeral().map_err(|e| anyhow!("generating an SRP ephemeral: {e}"))?;

    let init: SrpInitResponse = client.post_public(
        "/api/v1/auth/srp/init",
        &SrpInitRequest {
            email: email.to_string(),
            client_public: hex::encode(&ephemeral.public_a),
        },
    )?;

    if verbose {
        println!("  srp session {}", init.session_id);
    }
    crate::say!("  Deriving your key on this machine…");

    // ── Step 2: prove we know the password ───────────────────────────────────
    let srp_salt = salt_from_base64(&init.srp_salt)
        .map_err(|e| anyhow!("the server sent an unusable srp_salt: {e}"))?;
    let server_public = hex::decode(&init.server_public)
        .context("the server sent an unusable ephemeral public key")?;

    let srp_password = derive_srp_password(password.as_bytes(), &srp_salt)
        .map_err(|e| anyhow!("deriving the SRP password: {e}"))?;
    let proof = compute_client_proof(email, srp_password, &srp_salt, &server_public, &ephemeral)
        .map_err(|e| anyhow!("computing the SRP proof: {e}"))?;

    let verify: SrpVerifyResponse = client
        .post_public(
            "/api/v1/auth/srp/verify",
            &SrpVerifyRequest {
                session_id: init.session_id.clone(),
                client_proof: hex::encode(&proof.client_proof),
            },
        )
        .map_err(sign_in_error)?;

    // ── Step 3: make the server prove itself, before trusting anything ───────
    let server_proof =
        hex::decode(&verify.server_proof).context("the server sent an unusable proof")?;
    verify_server_proof(&server_proof, &proof).map_err(|_| {
        anyhow!(
            "the server could not prove it holds your verifier, so this is not the \
             server you registered with. No session was saved.\n\
             \x20 Check --server, and treat the connection as untrusted."
        )
    })?;
    if verbose {
        println!("  server proof verified (mutual authentication)");
    }

    // ── Step 4: tokens, via TOTP if the account has it ───────────────────────
    let (access_token, refresh_token, remaining) = if verify.requires_totp {
        let pending = verify.totp_pending_token.ok_or_else(|| {
            anyhow!("the server asked for a second factor but sent no pending token")
        })?;
        let code = prompt_totp_code()?;
        let totp: TotpVerifyResponse = client
            .post_public(
                "/api/v1/auth/totp/verify",
                &TotpVerifyRequest {
                    totp_pending_token: pending,
                    totp_code: code.trim().to_string(),
                },
            )
            .map_err(second_factor_error)?;
        (
            totp.access_token,
            totp.refresh_token,
            totp.backup_codes_remaining,
        )
    } else {
        (
            verify
                .access_token
                .ok_or_else(|| anyhow!("the server completed SRP but sent no access token"))?,
            verify
                .refresh_token
                .ok_or_else(|| anyhow!("the server completed SRP but sent no refresh token"))?,
            None,
        )
    };

    // ── Step 5: persist ──────────────────────────────────────────────────────
    let expires_at = jwt_exp(&access_token).unwrap_or_else(|| chrono::Utc::now().timestamp());
    let mut store = Store::load()?;
    store.set_session(
        server,
        Session {
            email: email.to_string(),
            access_token: SecretString::new(access_token),
            access_expires_at: expires_at,
            refresh_token: SecretString::new(refresh_token),
        },
    );
    store.save()?;

    // One-time F1 migration for accounts created before evnx-crypto 0.2. Runs
    // after the session is saved on purpose: it needs an authenticated client,
    // and a failure here must not undo a successful login.
    //
    // ⚠️ A FRESH client, not the one above. `Client` loads the credential store
    // once at construction, so the instance that drove SRP still holds the
    // snapshot from before this session existed and would report "not signed in".
    if let Ok(authed) = Client::new(server.to_string()) {
        backfill_mlkem_key(&authed, password, verbose);
    }

    crate::say!("  {} signed in as {email}", "✓".green());
    if let Some(n) = remaining {
        // Warn while there is still time to act. Running out means the next lost
        // phone is a permanently locked account.
        let note = format!("  {n} recovery code(s) left");
        if n <= 3 {
            println!(
                "{} — reissue them with `evnx auth totp recovery-codes`",
                note.yellow()
            );
        } else if verbose {
            println!("{note}");
        }
    }
    Ok(())
}

/// End the session on the server, then remove it locally.
///
/// The local session is cleared **even when the server call fails**. Someone
/// typing `logout` on a shared or borrowed machine wants the credentials off that
/// disk; refusing because the network is down would leave a usable refresh token
/// behind, which is the opposite of what they asked for. The server-side failure
/// is reported so they know the session may still be live elsewhere.
pub fn logout(server_override: Option<&str>, verbose: bool) -> Result<()> {
    let server = CloudConfig::resolve_server(server_override)?;
    let mut store = Store::load()?;

    if store.session(&server).is_none() {
        // ⚠️ With only an API token there is nothing to sign out of, but
        // "nothing to do" read as if the credential had ended. A token stays
        // valid until it expires or is revoked (DEC-AU10, I-212).
        if std::env::var(super::client::ENV_TOKEN).is_ok_and(|t| !t.is_empty()) {
            println!("  Not signed in to {server} on this machine.");
            println!(
                "  {} is an API token, and logging out does not end it. Revoke it",
                super::client::ENV_TOKEN
            );
            println!("  from a signed-in machine with `evnx auth token revoke <name>`.");
        } else {
            crate::say!("  Not signed in to {server}; nothing to do.");
        }
        return Ok(());
    }

    let server_result = Client::new(server.clone()).and_then(|c| {
        c.post::<_, serde::de::IgnoredAny>("/api/v1/auth/logout", &())
            .map(|_| ())
    });

    store.remove_session(&server);
    store.save()?;

    match server_result {
        Ok(()) => crate::say!("  {} signed out of {server}", "✓".green()),
        Err(e) => {
            crate::say!("  {} local credentials removed", "✓".green());
            println!("  {} the server was not told: {e}", "warning:".yellow());
            println!("  The session may still be usable until it expires. Revoke it from");
            println!("  another signed-in machine with `evnx auth sessions list`.");
        }
    }
    if verbose {
        println!("  store: {}", super::config::credentials_path()?.display());
    }
    Ok(())
}

/// `auth status` for an API token the server knows but tells nothing about the
/// account: what the token itself can say.
fn print_token_status(server: &str, quiet: bool) {
    if !quiet {
        println!("{}", "evnx account".bold());
    }
    println!("  server    {server}");
    println!("  client    evnx {}", env!("CARGO_PKG_VERSION"));
    println!("  using     API token (from {})", super::client::ENV_TOKEN);
    println!(
        "  key bundle  {}",
        if std::env::var(super::keybundle::ENV_KEY_BUNDLE).is_ok_and(|v| !v.trim().is_empty()) {
            format!("set ({})", super::keybundle::ENV_KEY_BUNDLE)
        } else if std::env::var(super::keybundle::ENV_KEY_BUNDLE_FILE)
            .is_ok_and(|v| !v.trim().is_empty())
        {
            format!("from file ({})", super::keybundle::ENV_KEY_BUNDLE_FILE)
        } else {
            "not set".to_string()
        }
    );
    println!("  account   details need a signed-in session (`evnx auth login`)");
}

/// Show the account as the **server** sees it.
///
/// Distinct from `evnx cloud status`, which reports what is on this disk without
/// a network call. This one answers "is my email verified, is 2FA on" — questions
/// only the server can answer, and the first authenticated request the CLI makes.
pub fn status(
    server_override: Option<&str>,
    check_only: bool,
    json: bool,
    verbose: bool,
) -> Result<()> {
    let server = CloudConfig::resolve_server(server_override)?;
    if check_only || json {
        return super::status::check(&server, json, check_only);
    }
    let client = Client::new(server.clone())?;

    // `-q` (DEC-G3, I-225): the answer stays, the heading and hints go.
    let quiet = crate::utils::ui::is_quiet();

    if !client.is_signed_in() {
        if quiet {
            println!("  Not signed in to {server}.");
        } else {
            println!("  Not signed in to {server}. Run `evnx auth login`.");
        }
        return Ok(());
    }

    // ⚠️ An expired session is a **state to report**, not a failure to run.
    //
    // This used to propagate the error, so `evnx auth status` exited 2 when the
    // session had lapsed while exiting 0 when there were no credentials at
    // all — the strictly healthier state answering worse. A status command that
    // cannot be asked "are we signed in?" without failing is not a status
    // command, and `evnx cloud status` now sends people here to find out.
    //
    // Anything else — no network, a 500, a malformed body — is still an error,
    // because then the answer is genuinely unknown rather than "no".
    let me = match client.get::<MeAnswer>("/api/v1/auth/me") {
        Ok(MeAnswer::Account(me)) => me,
        // CG-4: a server that still serves key material to tokens
        // (`AUTH_ME_SESSION_ONLY=false`) answers one with that and nothing
        // else. The token works; this used to stop on `missing field user_id`.
        Ok(MeAnswer::Other(_)) if client.is_api_token() => {
            print_token_status(&server, quiet);
            return Ok(());
        }
        Ok(MeAnswer::Other(_)) => {
            return Err(anyhow!(
                "{server} answered without the account's details, so this evnx cannot show them"
            ));
        }
        Err(crate::cloud::client::ApiError::Unauthorized) => {
            if !quiet {
                println!("{}", "evnx account".bold());
            }
            println!("  server    {server}");
            println!("  client    evnx {}", env!("CARGO_PKG_VERSION"));
            println!("  status    {}", "session expired".yellow());
            if !quiet {
                println!("  Run `evnx auth login` to sign in again.");
            }
            return Ok(());
        }
        // I-302: the same, for an API token — it does not expire as a session
        // does, and the fix is a new token rather than a login.
        Err(crate::cloud::client::ApiError::TokenRejected) => {
            if !quiet {
                println!("{}", "evnx account".bold());
            }
            println!("  server    {server}");
            println!("  client    evnx {}", env!("CARGO_PKG_VERSION"));
            println!("  using     API token (from {})", super::client::ENV_TOKEN);
            println!("  status    {}", "API token refused".yellow());
            if !quiet {
                println!("  It has been revoked, has expired, or is mistyped. Create a new one");
                println!("  on a signed-in machine with `evnx auth token create`.");
            }
            return Ok(());
        }
        // A token is not told about the account: a 403 here means "not for
        // tokens", not "this token is bad". Show what the token itself says.
        Err(crate::cloud::client::ApiError::Forbidden { .. }) if client.is_api_token() => {
            print_token_status(&server, quiet);
            return Ok(());
        }
        Err(e) => return Err(anyhow::Error::from(e)),
    };

    if !quiet {
        println!("{}", "evnx account".bold());
    }
    println!("  server    {server}");
    println!("  client    evnx {}", env!("CARGO_PKG_VERSION"));
    // Which credential answered (DEC-AU10, I-212). An API token and a login
    // can do different things, and "signed in as ci@example.com" alone does not
    // say which one a pipeline is running with.
    println!(
        "  using     {}",
        if client.is_api_token() {
            format!("API token (from {})", super::client::ENV_TOKEN)
        } else {
            "signed in on this machine".to_string()
        }
    );
    println!("  email     {}", me.email);
    println!(
        "  verified  {}",
        if me.email_verified {
            "yes".green()
        } else {
            "no".yellow()
        }
    );
    println!(
        "  2FA       {}",
        if me.totp_enabled {
            "enabled".green()
        } else {
            "off".dimmed()
        }
    );
    if verbose {
        println!("  user id   {}", me.user_id);
    }

    if !me.email_verified && !quiet {
        println!();
        println!("  Vault commands stay unavailable until you open the verification");
        println!(
            "  link sent to {}. Lost it? `evnx auth resend-verification`.",
            me.email
        );
    }

    // ── Plan and usage ───────────────────────────────────────────────────────
    //
    // ⚠️ Best-effort. A server too old to have `/auth/usage` 404s, and that must
    // not turn a working `status` into a failure — this block is additive
    // information, not the answer the command exists to give. Printed after the
    // account block for the same reason: if it is missing, nothing above it
    // changes.
    if let Ok(u) = client.get::<UsageResponse>("/api/v1/auth/usage") {
        print_usage(&u);

        // Why a paid organisation is not raising that plan (I-321). Advice, so
        // `-q` drops it, and best-effort like the block above: `/orgs` failing
        // leaves the answer as it was rather than turning it into an error.
        if !quiet {
            if let Ok(orgs) = super::org::fetch_orgs(&client) {
                let via = u.plan_via.as_ref().map(|v| v.slug.as_str());
                for line in super::org::seat_notice(&orgs, &u.plan, via, &me.email) {
                    println!("{line}");
                }
            }
        }
    }

    Ok(())
}

/// `GET /auth/usage`. See the server's `routes::usage` for how each is counted.
#[derive(Deserialize)]
pub(crate) struct UsageResponse {
    pub plan: String,
    /// Which organisation supplied the plan, or `None` for the account's own.
    ///
    /// ⚠️ **`Option`, and the server sends `null` rather than omitting it.**
    /// Absent and null both deserialise to `None` here, so an older server that
    /// does not send the field at all still works — `plan` alone is what it
    /// always was.
    #[serde(default)]
    pub plan_via: Option<PlanVia>,
    pub vaults: UsageCount,
    pub api_tokens: UsageCount,
    pub versions_per_vault: VersionUsage,
}

/// The organisation whose seat supplied the plan.
///
/// ⓘ `slug` is what you type at a command line; `name` is what a person reads.
/// Both are carried because the answer to "why are my limits what they are?" is
/// read by a human and then acted on in a terminal.
#[derive(Deserialize)]
pub(crate) struct PlanVia {
    pub name: String,
    pub slug: String,
}

#[derive(Deserialize)]
pub(crate) struct UsageCount {
    pub used: i64,
    /// `None` means unlimited — absence rather than a sentinel, because a very
    /// large number is indistinguishable from a misconfiguration.
    pub limit: Option<i64>,
}

#[derive(Deserialize)]
pub(crate) struct VersionUsage {
    pub limit: Option<i64>,
    pub vaults: Vec<VaultVersionUsage>,
}

#[derive(Deserialize)]
pub(crate) struct VaultVersionUsage {
    pub name: String,
    pub environment: String,
    pub used: i64,
}

/// Render one `used / limit` pair.
///
/// ⚠️ **`used == limit` is FULL, not nearly full.** The server refuses at
/// `count >= limit`, so at three of three the next create is already rejected.
/// Rendering that as a neutral "3 / 3" would read as one remaining to anyone
/// used to progress bars, which is why it is coloured and labelled.
pub(crate) fn usage_line(used: i64, limit: Option<i64>) -> String {
    match limit {
        None => format!("{used} (unlimited)"),
        Some(l) if used >= l => format!("{} — full", format!("{used} / {l}").red()),
        // One slot left is the moment a warning is still actionable; at the
        // limit it is too late to be advice.
        Some(l) if used + 1 >= l => format!("{}", format!("{used} / {l}").yellow()),
        Some(l) => format!("{used} / {l}"),
    }
}

fn print_usage(u: &UsageResponse) {
    println!();
    // ⛔ "You are on team" and "you are on team because Acme pays for your seat"
    // are different sentences, and only the second tells you who to ask when a
    // limit is wrong. The server resolved this and used to discard it.
    match &u.plan_via {
        Some(org) => println!("{} ({} via {})", "plan".bold(), u.plan, org.slug.bold()),
        None => println!("{} ({})", "plan".bold(), u.plan),
    }
    if let Some(org) = &u.plan_via {
        // The readable name, dimmed, on its own line — the slug above is the
        // one you can paste into `evnx org billing --org …`.
        println!("  {}", format!("seat in {}", org.name).dimmed());
    }
    println!(
        "  vaults      {}",
        usage_line(u.vaults.used, u.vaults.limit)
    );
    println!(
        "  API tokens  {}",
        usage_line(u.api_tokens.used, u.api_tokens.limit)
    );

    // Per vault, because that is the shape of the limit — a total would be a
    // number corresponding to no limit anyone can hit.
    if let Some(limit) = u.versions_per_vault.limit {
        let at_risk: Vec<&VaultVersionUsage> = u
            .versions_per_vault
            .vaults
            .iter()
            .filter(|v| v.used + 1 >= limit)
            .collect();
        println!("  versions    {limit} per vault");
        if !at_risk.is_empty() {
            println!();
            for v in at_risk {
                println!(
                    "  {} {}/{} is at {}",
                    "!".yellow(),
                    v.name,
                    v.environment,
                    usage_line(v.used, Some(limit))
                );
            }
            println!(
                "  {}",
                "`evnx cloud history` lists them; `evnx cloud delete-version` removes one."
                    .dimmed()
            );
        }
    } else {
        println!("  versions    unlimited per vault");
    }
}

/// Read a master password, from stdin when asked or by prompting otherwise.
///
/// Shared with the vault and sync commands: every operation that touches a vault
/// key needs the master key, and the master key is never cached. Caching it on
/// disk would put a decryption key next to the ciphertext and undo the point of
/// the server never holding one.
///
/// Never from the environment: this is for a password being typed in earnest
/// (`login`, `rotate-master-password`'s current, previous and new). Unlocking is
/// [`read_master_password`].
pub(crate) fn read_password(from_stdin: bool, prompt: &str) -> Result<Zeroizing<String>> {
    read_from(from_stdin, false, prompt).map(|(pw, _)| pw)
}

/// The master password to unlock a vault: `--password-stdin`, then
/// `EVNX_MASTER_PASSWORD_FILE`, then `EVNX_MASTER_PASSWORD`, then a prompt (D4,
/// CLOUD-PW).
///
/// ⚠️ Its own variables, never `EVNX_PASSWORD`, which unlocks `backup` files:
/// one leaked variable must not open both. Every use of a variable or file is
/// announced on stderr, without the value. Only unlocking reads them; changing
/// or undoing a password (`rotate.rs`) always asks. A child process never
/// inherits them (`envsource::is_evnx_own`).
pub(crate) fn read_master_password(from_stdin: bool) -> Result<Zeroizing<String>> {
    read_from(from_stdin, true, "Master password").map(|(pw, _)| pw)
}

/// Run [`resolve_master`], locking standard input only for `--password-stdin`.
///
/// The prompt (`dialoguer`, through `console`) reads the terminal through
/// `std::io::stdin()` when stdin is a terminal. `Stdin`'s lock is not
/// re-entrant, so holding it across the prompt deadlocks: the prompt shows,
/// and the typed password is never read (0.14.0, every interactive cloud
/// command). Only the `--password-stdin` path reads stdin, so only it locks.
fn resolve_with_stdin(
    from_stdin: bool,
    allow_env: bool,
    env: &dyn Fn(&str) -> Option<std::ffi::OsString>,
    prompt: &mut dyn FnMut() -> Result<Zeroizing<String>>,
) -> Result<(Zeroizing<String>, MasterSource)> {
    if from_stdin {
        let stdin = std::io::stdin();
        let mut locked = stdin.lock();
        return resolve_master(MasterInputs {
            from_stdin,
            allow_env,
            stdin: &mut locked,
            env,
            prompt,
        });
    }
    resolve_master(MasterInputs {
        from_stdin,
        allow_env,
        stdin: &mut std::io::empty(),
        env,
        prompt,
    })
}

/// The one place the cloud commands read a password from, through
/// `utils::secret_source::resolve_master`, announcing a variable or file.
fn read_from(
    from_stdin: bool,
    allow_env: bool,
    prompt: &str,
) -> Result<(Zeroizing<String>, MasterSource)> {
    let env = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let mut ask = || {
        require_password_terminal()?;
        Ok(Zeroizing::new(
            dialoguer::Password::new()
                .with_prompt(prompt)
                .interact()
                .context("reading the master password")?,
        ))
    };
    let got = resolve_with_stdin(from_stdin, allow_env, &env, &mut ask).map_err(|e| {
        if from_stdin {
            e.context("reading the password from stdin")
        } else {
            e
        }
    })?;
    match &got.1 {
        MasterSource::Env => eprintln!("  {} {}", "!".yellow(), announce(MASTER_PASSWORD_ENV)),
        MasterSource::File(path) => {
            eprintln!(
                "  {} {}",
                "!".yellow(),
                announce(&format!("{MASTER_FILE_ENV} ({path})"))
            );
        }
        MasterSource::Stdin | MasterSource::Prompt => {}
    }
    Ok(got)
}

/// The stderr notice for a master password that did not come from a person.
fn announce(source: &str) -> String {
    format!(
        "using the master password from {source}. Any process that can read this \
         environment can read it; in CI, prefer an API token (EVNX_TOKEN)."
    )
}

/// The variable [`read_master_password`] reads.
pub(crate) const MASTER_PASSWORD_ENV: &str = crate::utils::secret_source::MASTER_ENV_VAR;

/// The file variable [`read_master_password`] reads first.
const MASTER_FILE_ENV: &str = crate::utils::secret_source::MASTER_FILE_ENV_VAR;

/// The master key, with the password behind it proven (A-302, I-316).
pub(crate) struct Unlocked {
    pub master_key: evnx_crypto::MasterKey,
    /// The account keypair, opened with the master key. Opening it is the
    /// proof; it also opens a vault key shared with you, whose hybrid wrap
    /// needs the keypair rather than the master key.
    pub keypair: evnx_crypto::UserKeypair,
}

/// What every command says when the master password is not this account's.
///
/// `rotate-master-password`'s sentence, which it said before any other command
/// checked the password at all.
const WRONG_PASSWORD: &str = "that master password did not open your keypair, so it is not the one \
     this account was registered with. Nothing has been changed.\n\
     \x20 If you have already changed it on another machine, use the new one.";

#[derive(Deserialize)]
struct MeSealed {
    argon2_salt: String,
    encrypted_private_key: String,
}

/// Derive this account's master key from `password` and prove it.
///
/// ⚠️ Derived and not checked, a wrong password went unnoticed until a vault
/// key would not open — and `vault create` opens none, so it sealed a new vault
/// under the typo: created, counted against the plan, and never openable with
/// the real password (I-316). The account's keypair is sealed under the master
/// key, so opening it proves the password before anything uses the key.
///
/// The Argon2id salt lives on the server — it is not a secret, and fetching it
/// means the CLI does not have to cache anything between commands. `/auth/me`
/// works before the email is verified, which is deliberate on the server side.
pub(crate) fn unlock(client: &Client, password: &Zeroizing<String>) -> Result<Unlocked> {
    if client.is_api_token() {
        return unlock_for_token(client, password);
    }
    let me: MeSealed = client.get("/api/v1/auth/me")?;
    unlock_with(&me.argon2_salt, &me.encrypted_private_key, password)
}

/// What a master password that does not open a **key bundle** means: the
/// bundle was made under an earlier password, or the password is mistyped.
const WRONG_PASSWORD_BUNDLE: &str = "that master password did not open the key bundle in EVNX_KEY_BUNDLE.\n\
     \x20 If the master password was changed after the bundle was made, the old bundle no \
     longer unlocks: regenerate the key bundle with `evnx auth key-bundle` on a signed-in \
     machine and replace the CI secret. Otherwise check the password.";

/// The message for a server that no longer gives key material to API tokens.
const NO_KEY_MATERIAL_FOR_TOKENS: &str = "this server no longer gives key material to API tokens: create a key bundle with \
     `evnx auth key-bundle` on a signed-in machine and store it as EVNX_KEY_BUNDLE";

/// [`unlock`] for an API token.
///
/// The key material comes from the key bundle (`EVNX_KEY_BUNDLE`, or the first
/// line of `EVNX_KEY_BUNDLE_FILE`), and `/auth/me` is not called. Only without a
/// bundle does it ask `/auth/me` once, for a server that still answers tokens.
///
/// The bundle's user id is not compared with the token's: the API has no
/// token-info endpoint a token may call. A bundle for another account fails
/// later, when that account's copy of the vault key does not open.
fn unlock_for_token(client: &Client, password: &Zeroizing<String>) -> Result<Unlocked> {
    use super::client::ApiError;

    if let Some(b) = super::keybundle::from_env()? {
        return unlock_with(&b.argon2_salt, &b.encrypted_private_key, password).map_err(|e| {
            if e.to_string() == WRONG_PASSWORD {
                anyhow!(WRONG_PASSWORD_BUNDLE)
            } else {
                e
            }
        });
    }
    match client.get::<MeSealed>("/api/v1/auth/me") {
        Ok(me) => unlock_with(&me.argon2_salt, &me.encrypted_private_key, password),
        Err(e @ ApiError::Forbidden { .. }) => {
            Err(reword(e.exit_code(), NO_KEY_MATERIAL_FOR_TOKENS))
        }
        Err(e) => Err(e.into()),
    }
}

/// [`unlock`], for a caller that already holds `/auth/me`'s salt and sealed
/// keypair (`rotate-master-password`).
pub(crate) fn unlock_with(
    argon2_salt: &str,
    encrypted_private_key: &str,
    password: &Zeroizing<String>,
) -> Result<Unlocked> {
    use evnx_crypto::{
        EncryptedPrivateKey, decrypt_private_key, derive_master_key, salt_from_base64,
    };

    let salt = salt_from_base64(argon2_salt)
        .map_err(|e| anyhow!("the server sent an unusable argon2_salt: {e}"))?;
    let master_key = derive_master_key(password.as_bytes(), &salt)
        .map_err(|e| anyhow!("deriving the master key: {e}"))?;
    let sealed = EncryptedPrivateKey::from_base64(encrypted_private_key)
        .map_err(|e| anyhow!("the server sent an unusable encrypted_private_key: {e}"))?;
    let keypair = decrypt_private_key(&sealed, &master_key).map_err(|_| anyhow!(WRONG_PASSWORD))?;
    Ok(Unlocked {
        master_key,
        keypair,
    })
}

/// Your own copy of a vault key would not open, with a password [`unlock`] has
/// proven. So it was sealed under another one: a typo at `vault create`, which
/// did not check the password before 0.10.18 (I-316, DEC-VL7).
pub(crate) fn own_copy_will_not_open(label: &str) -> anyhow::Error {
    anyhow!(
        "could not open your copy of the key for {label}, though your master password \
         is right.\n\
         \x20 It was most likely created with a mistyped password: evnx before 0.10.18 \
         did not check the password at `vault create`, so the vault is sealed under \
         the typo.\n\
         \x20 If nothing was pushed to it, delete it (`evnx vault delete {label}`) and \
         create it again. If something was, evnx 0.10.17 still opens it with that \
         same typo."
    )
}

#[derive(Deserialize)]
struct MeForBundle {
    user_id: String,
    argon2_salt: String,
    encrypted_private_key: String,
}

/// This account's key bundle, read from `/auth/me` with a signed-in session.
/// The caller has already refused an API token.
pub(crate) fn fetch_key_bundle(client: &Client) -> Result<super::keybundle::KeyBundle> {
    let me: MeForBundle = client
        .get("/api/v1/auth/me")
        .context("could not read the account's key material")?;
    Ok(super::keybundle::KeyBundle::new(
        &me.user_id,
        &me.argon2_salt,
        &me.encrypted_private_key,
    ))
}

/// Print the guidance that goes with a key bundle (not the bundle itself).
pub(crate) fn say_key_bundle_guidance() {
    crate::say!("  {}", "CI key bundle".bold());
    crate::say!(
        "  Store it as a CI secret named {}, next to EVNX_TOKEN and",
        super::keybundle::ENV_KEY_BUNDLE
    );
    crate::say!("  EVNX_MASTER_PASSWORD. It holds no plaintext secret: it is your sealed key");
    crate::say!("  material, and still needs the master password to open. Do not commit it");
    crate::say!("  or paste it into logs. After a master-password change, make a new one.");
}

/// Whether `path` can be written: its folder exists, and the file does not
/// unless `force`. Run before anything that cannot be redone (minting a token).
pub(crate) fn check_secret_target(path: &str, force: bool) -> Result<()> {
    let parent = std::path::Path::new(path)
        .parent()
        .filter(|p| !p.as_os_str().is_empty());
    if let Some(dir) = parent {
        if !dir.is_dir() {
            anyhow::bail!("the folder '{}' does not exist.", dir.display());
        }
    }
    if !force && std::fs::symlink_metadata(path).is_ok() {
        anyhow::bail!("'{path}' already exists. Pass --force to replace it.");
    }
    Ok(())
}

/// Write `content` to `path` as a private file (0600, atomic). An existing file
/// is refused without `force`: it may hold the token or bundle this replaces.
pub(crate) fn write_secret_file(path: &str, content: &str, force: bool) -> Result<()> {
    check_secret_target(path, force)?;
    let written = crate::core::safe_write::write_with_mode(
        path,
        content.as_bytes(),
        crate::core::permissions::PRIVATE,
    )
    .with_context(|| format!("Failed to write '{path}'"))?;
    crate::core::safe_write::report(&written);
    Ok(())
}

/// The document `--format json` prints for a key bundle.
fn key_bundle_json(bundle: &str) -> Result<String> {
    let doc = serde_json::json!({ "key_bundle": bundle });
    Ok(crate::core::json::render(&doc, 1, None, true)? + "\n")
}

/// `evnx auth key-bundle` — print the CI key bundle on its own.
pub fn key_bundle(
    server_override: Option<&str>,
    _verbose: bool,
    format: crate::cli::args::Format,
    output: Option<&str>,
    force: bool,
) -> Result<()> {
    let server = CloudConfig::resolve_server(server_override)?;
    let client = Client::new(server)?;
    client.require_user_session(
        "create a key bundle",
        "\x20 It is made from your account, on a machine you are signed in on.\n",
    )?;
    // Refuse before asking the server, so a refusal changes nothing.
    if let Some(path) = output {
        check_secret_target(path, force)?;
    }
    let bundle = fetch_key_bundle(&client)?;
    let json = format == crate::cli::args::Format::Json;
    if let Some(path) = output {
        let body = if json {
            key_bundle_json(&bundle.encode())?
        } else {
            format!("{}\n", bundle.encode())
        };
        write_secret_file(path, &body, force)?;
        crate::say!("  {} key bundle written to {path}", "✓".green());
        return Ok(());
    }
    if json {
        return crate::core::json::emit_rendered(&key_bundle_json(&bundle.encode())?);
    }
    say_key_bundle_guidance();
    crate::say!();
    println!("{}", bundle.encode());
    Ok(())
}

#[derive(serde::Serialize)]
struct ResendVerificationRequest<'a> {
    email: &'a str,
}

/// "42 minutes", "5 s": a wait the way a person says it.
fn human_wait(secs: u64) -> String {
    match secs {
        0..=119 => format!("{secs} s"),
        120..=7199 => format!("{} minutes", secs.div_ceil(60)),
        _ => format!("{} hours", secs.div_ceil(3600)),
    }
}

/// `evnx auth resend-verification` (N14-5): ask the server for a new
/// verification email for the signed-in account.
///
/// ⚠️ The server's endpoint takes an address and always answers 202, whether
/// the address is unknown, already verified or pending (so it cannot be used to
/// find out who has an account). It therefore cannot say "already verified".
/// This asks `/auth/me` first, which can, and which also gives the address
/// without prompting for it.
pub fn resend_verification(server_override: Option<&str>, _verbose: bool) -> Result<()> {
    let server = CloudConfig::resolve_server(server_override)?;
    let client = Client::new(server)?;
    // A token has no mailbox of its own to verify, and the server's own
    // account endpoints refuse it. Signed out is exit 10.
    client.require_user_session(
        "resend a verification email",
        "\x20 Verification belongs to the account you sign in with.\n",
    )?;

    let me: MeResponse = client.get("/api/v1/auth/me")?;
    if me.email_verified {
        crate::utils::ui::success(format!(
            "{} is already verified; nothing was sent.",
            me.email
        ));
        return Ok(());
    }

    let sent: Result<serde::de::IgnoredAny, _> = client.post_public(
        "/api/v1/auth/resend-verification",
        &ResendVerificationRequest { email: &me.email },
    );
    match sent {
        Ok(_) => {
            crate::utils::ui::success(format!("verification email sent to {}.", me.email));
            crate::say!("  Open the link in it within 24 hours; earlier links no longer work.");
            crate::say!("  Nothing there? Check spam, then run this again in a few minutes.");
            Ok(())
        }
        Err(crate::cloud::client::ApiError::RateLimited {
            message,
            retry_after,
        }) => {
            // The server allows 3 per address per hour.
            let message = match retry_after {
                Some(n) => format!(
                    "too many verification emails for {} (3 per hour). Try again in {} ({n} s).",
                    me.email,
                    human_wait(n)
                ),
                None => format!(
                    "too many verification emails for {} (3 per hour). {message}",
                    me.email
                ),
            };
            Err(crate::cloud::client::ApiError::RateLimited {
                message,
                retry_after,
            }
            .into())
        }
        Err(e) => Err(e.into()),
    }
}

/// What the F1 backfill needs from `/auth/me`.
#[derive(Deserialize)]
struct MeForBackfill {
    argon2_salt: String,
    encrypted_private_key: String,
    /// `false` on an account created before evnx-crypto 0.2.
    ///
    /// `#[serde(default)]` so this client still works against a server that
    /// predates the field — it reads as "no key", the backfill runs, and the
    /// server's 404 on the endpoint is handled below as "nothing to do".
    #[serde(default)]
    has_mlkem_key: bool,
}

#[derive(serde::Serialize)]
struct BackfillPublicKeysRequest {
    mlkem_public_key: String,
}

/// Upload this account's ML-KEM-768 public key if the server does not have it.
///
/// ─── Why this runs at login ─────────────────────────────────────────────────
///
/// The key is derived from the Ed25519 seed, and only a client holding the master
/// password can unseal that seed — the server cannot derive it. Login is the one
/// moment the password is already in hand, so it is the only place this can
/// happen without prompting for it again.
///
/// ─── Why it is conditional ──────────────────────────────────────────────────
///
/// Deriving the master key is a second Argon2id pass at 64 MB — roughly as
/// expensive as the SRP derivation login already pays. Doing it unconditionally
/// would double every login for a one-time migration. `has_mlkem_key` from
/// `/auth/me` costs nothing and is false exactly once per account.
///
/// ─── Why a failure here is not a failed login ───────────────────────────────
///
/// ⚠️ The session is already established and saved by the time this runs. If the
/// upload fails — old server, network blip, a 409 from a key already present —
/// the user is signed in and everything except *being shared with* works. Turning
/// that into a login error would be a strictly worse outcome, so this warns and
/// returns.
fn backfill_mlkem_key(client: &Client, password: &Zeroizing<String>, verbose: bool) {
    use evnx_crypto::{EncryptedPrivateKey, decrypt_private_key, salt_from_base64};

    // An API token is not given key material by `/auth/me`, and a login is the
    // only moment the password and a user session are both in hand.
    if client.is_api_token() {
        return;
    }

    let me: MeForBackfill = match client.get("/api/v1/auth/me") {
        Ok(m) => m,
        Err(e) => {
            if verbose {
                println!("  could not check for a post-quantum key: {e}");
            }
            return;
        }
    };

    if me.has_mlkem_key {
        return;
    }

    if verbose {
        println!("  deriving your post-quantum sharing key (one time)…");
    }

    let derived = (|| -> Result<String> {
        let salt =
            salt_from_base64(&me.argon2_salt).map_err(|e| anyhow!("unusable argon2_salt: {e}"))?;
        let master_key = evnx_crypto::derive_master_key(password.as_bytes(), &salt)
            .map_err(|e| anyhow!("deriving the master key: {e}"))?;
        let sealed = EncryptedPrivateKey::from_base64(&me.encrypted_private_key)
            .map_err(|e| anyhow!("unusable encrypted_private_key: {e}"))?;
        let keypair = decrypt_private_key(&sealed, &master_key)
            .map_err(|e| anyhow!("opening your keypair: {e}"))?;
        Ok(keypair.mlkem_public_base64())
    })();

    let mlkem_public_key = match derived {
        Ok(k) => k,
        Err(e) => {
            println!(
                "  {} could not derive your post-quantum sharing key: {e}",
                "!".yellow()
            );
            return;
        }
    };

    match client.put::<_, serde::de::IgnoredAny>(
        "/api/v1/auth/public-keys",
        &BackfillPublicKeysRequest { mlkem_public_key },
    ) {
        Ok(_) => {
            if verbose {
                println!("  post-quantum sharing key registered");
            }
        }
        Err(e) => {
            // Worth saying out loud: until this succeeds, nobody can share a
            // vault with this account. Everything else works.
            println!(
                "  {} your post-quantum sharing key could not be registered: {e}\n\
                 \x20 Vaults cannot be shared with you until it is. Signing in again will retry.",
                "!".yellow()
            );
        }
    }
}

/// Explain a rejected second factor in terms of the step the user is actually on.
///
/// The server answers 401 here, and the generic mapping for that is "your session
/// has expired — run `evnx auth login`", which is nonsense mid-login: it tells
/// someone to do the thing they are already doing. A wrong code at this point
/// means the code was wrong, the clock has drifted, or a recovery code has
/// already been spent.
/// Translate a failed `/srp/verify` into something that makes sense during a login.
///
/// [`ApiError::Unauthorized`]'s own message is *"your session has expired. Run
/// `evnx auth login` to sign in again"*, which is right nearly everywhere — a 401
/// on a vault command does mean the session died. During `auth login` it is
/// nonsense twice over: there was no session to expire, and it tells the user to
/// run the command they are already running.
///
/// # Why it cannot say which half was wrong
///
/// The server answers a rejected proof with 401 `UNAUTHORIZED` whether the
/// address has no account or the password is wrong, and `/srp/init` before it
/// returns a **fabricated** salt and verifier for an unknown address rather than
/// a 404. That is deliberate: a login must not become a way to discover who is
/// registered. So the client genuinely does not know, and saying "no such
/// account" would be both a guess and a leak. The message names both
/// possibilities and points at the likelier one.
fn sign_in_error(e: super::client::ApiError) -> anyhow::Error {
    use super::client::ApiError;
    let code = e.exit_code();
    match e {
        ApiError::Unauthorized => reword(
            code,
            "that email address and master password were not accepted.\n\
             \x20 Check the address for a typo first: that is the more common \
             mistake.\n\
             \x20 evnx cannot tell you which of the two was wrong — the server \
             deliberately answers an unknown address exactly as it answers a bad \
             password.\n\
             \x20 There is no password reset: the master password is what your \
             vaults are encrypted under, and evnx never receives it.",
        ),
        ApiError::Locked { message } => reword_locked(format!(
            "{message}\n\
             \x20 Too many failed sign-in attempts for this account. The lock \
             clears by itself — wait, then try again.\n\
             \x20 Nothing was changed, and your vaults are untouched."
        )),
        other => anyhow::Error::from(other),
    }
}

fn second_factor_error(e: super::client::ApiError) -> anyhow::Error {
    use super::client::ApiError;
    let code = e.exit_code();
    match e {
        ApiError::Unauthorized => reword(
            code,
            "that second factor was not accepted.\n\
             \x20 Authenticator codes last 30 seconds — try the next one. If they keep \
             failing, check this device's clock.\n\
             \x20 Recovery codes work once each: if you have used this one before, it \
             is spent.",
        ),
        ApiError::Locked { message } => reword_locked(format!(
            "{message}\n\
             \x20 Too many failed attempts. A recovery code still works during the \
             lockout if you have one left.",
        )),
        other => anyhow::Error::from(other),
    }
}

pub(crate) fn prompt_totp_code() -> Result<String> {
    dialoguer::Input::<String>::new()
        .with_prompt("Authenticator code (or a recovery code)")
        .interact_text()
        .context("reading the second factor")
}

#[derive(Serialize)]
struct SrpInitRequest {
    email: String,
    /// A, hex-encoded.
    client_public: String,
}

#[derive(Deserialize)]
struct SrpInitResponse {
    session_id: String,
    srp_salt: String,
    /// B, hex-encoded.
    server_public: String,
}

#[derive(Serialize)]
struct SrpVerifyRequest {
    session_id: String,
    /// M1, hex-encoded.
    client_proof: String,
}

#[derive(Deserialize)]
struct SrpVerifyResponse {
    /// M2, hex-encoded.
    server_proof: String,
    requires_totp: bool,
    totp_pending_token: Option<String>,
    access_token: Option<String>,
    refresh_token: Option<String>,
}

#[derive(Serialize)]
struct TotpVerifyRequest {
    totp_pending_token: String,
    /// A six-digit authenticator code, or a single-use recovery code — the
    /// server accepts either in this field.
    totp_code: String,
}

#[derive(Deserialize)]
struct TotpVerifyResponse {
    access_token: String,
    refresh_token: String,
    backup_codes_remaining: Option<u32>,
}

#[derive(Deserialize)]
struct MeResponse {
    user_id: String,
    email: String,
    email_verified: bool,
    totp_enabled: bool,
}

/// `/auth/me` for `auth status`, where an API token may get a shorter answer.
#[derive(Deserialize)]
#[serde(untagged)]
enum MeAnswer {
    Account(MeResponse),
    /// Valid JSON without the account's fields. Not kept: it can hold the
    /// sealed private key.
    Other(serde::de::IgnoredAny),
}

/// Delete the account, and everything only this account can reach.
///
/// ─── Why this cannot be a `--yes` flag ───────────────────────────────────────
///
/// ⚠️ The confirmation is the account's own email, **typed**. A boolean flag that
/// deletes an account is one shell-history recall away from doing it, and the
/// server enforces the typed form anyway — a client that skipped it would be the
/// client that deletes by accident.
///
/// It is honestly a guard against mistakes rather than attackers: anyone running
/// this already knows their own address. The 2FA code below is the security
/// control, and it is why an API token cannot reach this endpoint at all.
///
/// ─── What survives ───────────────────────────────────────────────────────────
///
/// Audit events stay, with their `user_id` nulled — the log keeps *that* an
/// account was deleted, not *whose*. Versions pushed to other people's vaults
/// stay too, with the pusher forgotten. Deleting your account must not delete
/// someone else's history.
pub fn delete_account(
    server_override: Option<&str>,
    confirm_stdin: bool,
    verbose: bool,
) -> Result<()> {
    let server = CloudConfig::resolve_server(server_override)?;
    let client = Client::new(server.clone())?;
    client.require_user_session(
        "delete the account",
        "\x20 A leaked CI token must not be able to destroy the account it was\n\x20 issued from.\n",
    )?;

    // Read the account first, so the prompt can name it and the 2FA question is
    // asked only when it applies. It is also the last chance to discover an
    // expired session before asking someone to type their address.
    let me: MeResponse = client
        .get("/api/v1/auth/me")
        .context("could not read the account")?;

    println!();
    println!("  {}", "This deletes your evnx account.".red().bold());
    println!("  account   {}", me.email);
    println!(
        "  {}",
        "Sessions, API tokens, 2FA and every vault you are the only member of go \
         with it — ciphertext included. There is no undo."
            .dimmed()
    );
    println!(
        "  {}",
        "Vaults you share with other people will block this, and be named.".dimmed()
    );
    println!();

    let typed = if confirm_stdin {
        let mut buf = String::new();
        std::io::stdin()
            .read_line(&mut buf)
            .context("reading the confirmation from stdin")?;
        buf.trim().to_string()
    } else {
        dialoguer::Input::<String>::new()
            .with_prompt(format!("  Type {} to confirm", me.email))
            .interact_text()
            .context("reading the confirmation")?
    };

    // Checked here as well as on the server so a mistyped address costs a
    // re-prompt rather than a round trip and a 422.
    if normalize_email(&typed) != normalize_email(&me.email) {
        println!(
            "  {}",
            "That is not the account's email. Nothing was deleted.".yellow()
        );
        return Err(crate::utils::prompt::Declined.into());
    }

    let totp_code = if me.totp_enabled {
        Some(
            dialoguer::Input::<String>::new()
                .with_prompt("  2FA code (or a recovery code)")
                .interact_text()
                .context("reading the 2FA code")?,
        )
    } else {
        None
    };

    let mut body = serde_json::json!({ "confirm_email": typed });
    if let Some(code) = totp_code {
        body["totp_code"] = serde_json::Value::String(code.trim().to_string());
    }

    match client.delete_with_body("/api/v1/auth/account", &body) {
        Ok(()) => {}
        // ⚠️ Surfaced as prose, not a status code. A 409 here means named vaults
        // are in the way and the message says which — reducing it to "conflict"
        // would strand someone with no idea what to do next.
        Err(e) => return Err(anyhow::Error::from(e)),
    }

    // The session is dead server-side; leaving the file would make the next
    // command fail confusingly against an account that no longer exists.
    let mut store = Store::load()?;
    store.remove_session(&server);
    store.save()?;

    crate::say!();
    crate::say!("  {} account deleted", "✓".green());
    crate::say!(
        "  {}",
        "Local credentials removed. Any secrets that were in those vaults should \
         be rotated at their source if anyone else ever held them."
            .dimmed()
    );
    if verbose {
        println!("  server: {server}");
    }
    Ok(())
}

/// Default file name when `--output` is not given.
///
/// Dated rather than fixed, so running it twice a month apart does not silently
/// replace the earlier one — and so the file still means something when it turns
/// up in a Downloads folder later.
pub(crate) fn default_data_filename(today: &str) -> String {
    format!("evnx-account-data-{today}.json")
}

/// Download everything the server holds about this account, as JSON.
///
/// ⚠️ **Named `download-data`, not `export`, deliberately.** `evnx cloud export`
/// is planned as the anti-lock-in escape hatch and writes every vault's secrets
/// **decrypted** to disk. Two commands called `export` with opposite risk
/// profiles would be a trap: the lesson learned here — "export holds no
/// secrets" — is exactly the wrong thing to carry to that one. The HTTP route is
/// still `/auth/account/export`, which nobody types.
///
/// ─── What this is for ────────────────────────────────────────────────────────
///
/// GDPR Article 20, and the other half of `evnx auth delete-account`: being able
/// to take your data with you before erasing it. Article 20 covers what the
/// controller holds, which for evnx is metadata plus opaque ciphertext.
///
/// ⚠️ **The secrets are not in it and cannot be.** The server has never held a
/// master password, a master key, a vault key, or a plaintext value, so there is
/// nothing on its side to decrypt them with. The file itself says so and names
/// `evnx cloud pull`, because a reader who finds no values needs to learn why
/// from the artefact rather than from a guide they may never find.
///
/// ─── Why it is written 0600 ──────────────────────────────────────────────────
///
/// No secret value appears in it, but it is not a file to leave world-readable:
/// it carries every vault name, every co-member's email address, and the
/// variable NAMES of every version — which describe the shape of a system even
/// without its contents. The credentials file is 0600 for a weaker reason than
/// this one.
pub fn download_data(
    server_override: Option<&str>,
    output: Option<std::path::PathBuf>,
    force: bool,
    verbose: bool,
) -> Result<()> {
    let server = CloudConfig::resolve_server(server_override)?;
    let client = Client::new(server.clone())?;
    client.require_user_session(
        "download the account's data",
        "\x20 The export holds the account's keys and every vault's history; a\n\x20 leaked CI token must not be able to take it.\n",
    )?;

    let path = output.unwrap_or_else(|| {
        std::path::PathBuf::from(default_data_filename(
            &chrono::Local::now().format("%Y-%m-%d").to_string(),
        ))
    });

    // ⚠️ Checked before the request, not after. Refusing once the body is in
    // memory would mean spending the round trip to then throw the answer away,
    // and — worse — a reader could reasonably assume a file had been written.
    if path.exists() && !force {
        return Err(anyhow!(
            "{} already exists. Pass --force to overwrite it, or -o to write \n\
             \x20 somewhere else.",
            path.display()
        ));
    }

    // Taken as a `Value` rather than a typed struct on purpose: this is a
    // verbatim copy of what the server holds, and a struct here would silently
    // drop any field the server adds later — turning "everything we hold" into
    // "everything this binary happened to know about". That is the one promise
    // the command makes.
    let body: serde_json::Value = client
        .get("/api/v1/auth/account/export")
        .context("could not fetch the export")?;

    let pretty = serde_json::to_string_pretty(&body).context("formatting the export")?;

    write_data_file(&path, pretty.as_bytes())?;

    let vaults = body["vaults"].as_array().map_or(0, |v| v.len());
    let tokens = body["api_tokens"].as_array().map_or(0, |v| v.len());
    let events = body["audit_events"].as_array().map_or(0, |v| v.len());

    crate::say!();
    crate::say!(
        "  {} wrote {}",
        "✓".green(),
        path.display().to_string().bold()
    );
    crate::say!("  {vaults} vault(s), {tokens} API token(s), {events} audit event(s)");
    println!();
    println!(
        "  {}",
        "Your secrets are NOT in this file — the server has never held them.".yellow()
    );
    println!(
        "  {}",
        "Run `evnx cloud pull` in each project to get the values themselves.".yellow()
    );
    println!();
    println!(
        "  {}",
        "It does describe the shape of your setup: vault names, variable names,".dimmed()
    );
    println!(
        "  {}",
        "and the email of everyone you share with. Written 0600 for that reason.".dimmed()
    );
    if body["audit_events_truncated"] == serde_json::Value::Bool(true) {
        println!();
        println!(
            "  {}",
            "⚠ The activity trail was truncated at the server's limit — older".yellow()
        );
        println!("  {}", "events exist but are not in this file.".yellow());
    }
    if verbose {
        println!();
        println!("  server: {server}");
    }
    Ok(())
}

/// Write the export, owner-only where the platform expresses that.
fn write_data_file(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;

    let mut f =
        std::fs::File::create(path).with_context(|| format!("creating {}", path.display()))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Set before the bytes are written, so there is no instant in which the
        // file exists with the process umask's permissions and real content in
        // it. The same ordering `creds.rs` uses.
        f.set_permissions(std::fs::Permissions::from_mode(0o600))
            .with_context(|| format!("restricting {} to 0600", path.display()))?;
    }

    f.write_all(bytes)
        .with_context(|| format!("writing {}", path.display()))?;
    f.sync_all()
        .with_context(|| format!("flushing {}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    /// Regression (0.14.0): the prompt path must not hold the stdin lock, or
    /// a prompt that reads the terminal through `std::io::stdin()` deadlocks.
    #[test]
    fn the_prompt_path_does_not_hold_the_stdin_lock() {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let env = |_: &str| None;
            let mut prompt = || {
                // What `console` does for a terminal: take stdin's lock.
                drop(std::io::stdin().lock());
                Ok(Zeroizing::new("typed".to_string()))
            };
            let got = resolve_with_stdin(false, true, &env, &mut prompt);
            let _ = tx.send(got.map(|(pw, src)| (pw.to_string(), src)));
        });
        let got = rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("the prompt deadlocked on the stdin lock");
        let (pw, src) = got.expect("prompt result");
        assert_eq!(pw, "typed");
        assert!(matches!(src, MasterSource::Prompt));
    }

    use super::*;
    use crate::cloud::testutil::ConfigDirGuard;

    #[test]
    fn i330_the_hint_is_the_command_as_typed_with_the_flag_added() {
        let hint = |a: &[&str]| stdin_example(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        const ONE: &str = r#"printf '%s\n' "$EVNX_MASTER_PASSWORD" | "#;
        // Every flag is kept: without `--vault` the copied line would act on
        // the vault `cloud link` bound here instead.
        assert_eq!(
            hint(&["-q", "cloud", "push", "--vault", "app/production"]),
            format!("{ONE}evnx -q cloud push --vault app/production --password-stdin")
        );
        assert_eq!(
            hint(&["vault", "share", "my app", "--with", "b@x.io"]),
            format!("{ONE}evnx vault share 'my app' --with b@x.io --password-stdin")
        );
        // `cloud run`'s child command is never echoed.
        assert_eq!(
            hint(&["cloud", "run", "--vault", "a", "--", "deploy", "TOKEN=x"]),
            format!("{ONE}evnx cloud run --vault a --password-stdin -- …")
        );
        assert_eq!(hint(&[]), format!("{ONE}evnx --password-stdin"));
        assert_eq!(
            hint(&["auth", "rotate-master-password"]),
            r#"printf '%s\n%s\n' "$CURRENT_PASSWORD" "$NEW_PASSWORD" | evnx auth rotate-master-password --password-stdin"#
        );
    }

    fn pw(s: &str) -> Zeroizing<String> {
        Zeroizing::new(s.to_string())
    }

    /// The F1 backfill needs a user session; under an API token it must not
    /// call `/auth/me` at all.
    #[test]
    fn the_backfill_is_skipped_under_an_api_token() {
        let _g = ConfigDirGuard::new();
        let mut server = mockito::Server::new();
        let m = server.mock("GET", "/api/v1/auth/me").expect(0).create();
        let client =
            Client::new_with_token(server.url(), Some(format!("evnx_tok_{}", "0".repeat(8))))
                .unwrap();
        assert!(client.is_api_token());
        backfill_mlkem_key(&client, &pw("unused"), true);
        m.assert();
    }

    /// I-316, A-302: `unlock_with` proves the password by opening the sealed
    /// keypair. A wrong one gets `rotate-master-password`'s sentence word for
    /// word — it moved here, and rotate must still say exactly that.
    #[test]
    fn t_i316_unlock_proves_the_password() {
        use evnx_crypto::{
            derive_master_key, encrypt_private_key, generate_keypair, generate_salt, salt_to_base64,
        };
        let salt = generate_salt();
        let master = derive_master_key(b"the right password", &salt).unwrap();
        let sealed = encrypt_private_key(&generate_keypair(), &master)
            .unwrap()
            .to_base64();
        let salt = salt_to_base64(&salt);

        assert!(unlock_with(&salt, &sealed, &pw("the right password")).is_ok());
        let e = unlock_with(&salt, &sealed, &pw("the wrong password"))
            .err()
            .unwrap()
            .to_string();
        assert_eq!(
            e,
            "that master password did not open your keypair, so it is not the one this \
             account was registered with. Nothing has been changed.\n  If you have \
             already changed it on another machine, use the new one."
        );
    }

    #[test]
    fn a_short_password_is_refused_with_the_reason() {
        let err = check_password_strength(&pw("short"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("at least 12"), "{err}");
        assert!(err.contains("no reset"), "the message must say why: {err}");
    }

    #[test]
    fn length_is_counted_in_characters_not_bytes() {
        // 12 emoji are 48 bytes but 12 characters. Counting bytes would let a
        // 3-character password through, and reject a legitimate 12-character one.
        assert!(check_password_strength(&pw(&"🔑".repeat(12))).is_ok());
        assert!(check_password_strength(&pw(&"é".repeat(11))).is_err());
        assert!(check_password_strength(&pw(&"é".repeat(12))).is_ok());
    }

    /// Dated, so running it twice does not silently replace the earlier file —
    /// and so the name still means something months later in a Downloads folder.
    /// ⚠️ The semantics the whole display hangs on. `check_*_limit` refuses at
    /// `count >= limit`, so three of three means the next one is ALREADY
    /// rejected — not that one remains. Rendering it as a neutral "3 / 3" would
    /// read as one left to anyone used to progress bars.
    #[test]
    fn being_at_the_limit_reads_as_full_not_as_one_remaining() {
        let full = usage_line(3, Some(3));
        assert!(
            full.contains("full"),
            "at the limit the line must say so, got {full:?}"
        );
        // Over the limit can happen if a limit is lowered under an existing
        // account; it is still full, not a negative remainder.
        assert!(usage_line(5, Some(3)).contains("full"));

        let room = usage_line(1, Some(3));
        assert!(
            !room.contains("full"),
            "1 of 3 must not say full, got {room:?}"
        );
    }

    /// Unlimited is absence, not a sentinel — a very large number would be
    /// indistinguishable from a misconfiguration.
    #[test]
    fn an_absent_limit_renders_as_unlimited() {
        let l = usage_line(42, None);
        assert!(l.contains("42") && l.contains("unlimited"), "{l:?}");
        assert!(!l.contains("full"));
    }

    /// ⚠️ **An older server does not send `plan_via` at all**, and a client that
    /// refused to parse that would break every existing deployment the moment
    /// this field was added. Absent and explicit-null must both mean "the
    /// account's own plan".
    #[test]
    fn a_response_without_plan_via_still_parses() {
        let without = r#"{
            "plan": "free",
            "vaults": {"used": 1, "limit": 3},
            "api_tokens": {"used": 0, "limit": 2},
            "versions_per_vault": {"limit": 5, "vaults": []}
        }"#;
        let u: UsageResponse = serde_json::from_str(without).expect("a server predating plan_via");
        assert_eq!(u.plan, "free");
        assert!(u.plan_via.is_none());

        let explicit_null = r#"{
            "plan": "free", "plan_via": null,
            "vaults": {"used": 1, "limit": 3},
            "api_tokens": {"used": 0, "limit": 2},
            "versions_per_vault": {"limit": 5, "vaults": []}
        }"#;
        let u: UsageResponse = serde_json::from_str(explicit_null).expect("explicit null");
        assert!(u.plan_via.is_none(), "null and absent must agree");
    }

    /// The whole point of the field: naming where a plan came from.
    #[test]
    fn plan_via_carries_both_the_slug_and_the_readable_name() {
        let body = r#"{
            "plan": "team",
            "plan_via": {"id": "0241e0a5-e4f9-4216-a7c6-592bce19f940", "name": "Acme Ltd", "slug": "acme"},
            "vaults": {"used": 4, "limit": null},
            "api_tokens": {"used": 1, "limit": null},
            "versions_per_vault": {"limit": null, "vaults": []}
        }"#;
        let u: UsageResponse = serde_json::from_str(body).expect("a seated account");
        let via = u.plan_via.expect("plan_via must be present");
        // ⓘ `slug` is what you paste into `--org`; `name` is what a person reads.
        assert_eq!(via.slug, "acme");
        assert_eq!(via.name, "Acme Ltd");
        // ⚠️ `id` is deliberately not a field here — nothing in the CLI has a
        // use for it, and parsing a value you do not render is how a struct
        // acquires fields nobody maintains.
    }

    #[test]
    fn the_default_data_filename_carries_the_date() {
        assert_eq!(
            default_data_filename("2026-10-01"),
            "evnx-account-data-2026-10-01.json"
        );
    }

    /// ⚠️ No secret value is in the export, but it carries every vault name,
    /// every co-member's email, and the variable NAMES of every version — the
    /// shape of a system without its contents. World-readable is the wrong
    /// default for that.
    #[cfg(unix)]
    #[test]
    fn the_data_file_is_written_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("export.json");

        write_data_file(&path, b"{\"hello\": \"world\"}").unwrap();

        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "the file was written {mode:o}, expected 600");
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "{\"hello\": \"world\"}"
        );
    }

    #[test]
    fn obviously_broken_emails_are_caught_before_a_second_of_argon2() {
        for bad in [
            "",
            "nope",
            "@example.com",
            "a@",
            "a@b",
            "a b@example.com",  // space in the local part
            "a@exa mple.com",   // space in the domain
            "a\tb@example.com", // tab
        ] {
            assert!(validate_email(bad).is_err(), "{bad:?} should be rejected");
        }
        for good in ["a@example.com", "first.last+tag@sub.example.co.uk"] {
            assert!(validate_email(good).is_ok(), "{good:?} should be accepted");
        }
    }

    #[test]
    fn registration_fields_match_every_server_validator() {
        // The server rejects on exact lengths. These are the same bounds as
        // RegisterRequest in evnx-server/src/routes/auth.rs, and the CLI is the
        // first client to send real values — the server's own tests use filler.
        let body =
            build_registration("a@example.com", &pw("correct horse battery staple")).unwrap();

        assert_eq!(body.srp_salt.len(), 44, "srp_salt must be 44 base64 chars");
        assert_eq!(body.argon2_salt.len(), 44, "argon2_salt must be 44");
        assert_eq!(body.ed25519_public_key.len(), 44, "ed25519 pub must be 44");
        assert_eq!(body.x25519_public_key.len(), 44, "x25519 pub must be 44");
        assert!(
            (256..=1024).contains(&body.srp_verifier.len()),
            "srp_verifier out of range: {}",
            body.srp_verifier.len()
        );
        assert!(
            (60..=300).contains(&body.encrypted_private_key.len()),
            "encrypted_private_key out of range: {}",
            body.encrypted_private_key.len()
        );
        assert!(
            body.srp_verifier.chars().all(|c| c.is_ascii_hexdigit()),
            "the verifier must be hex"
        );
    }

    #[test]
    fn the_two_salts_are_never_the_same() {
        // Sharing a salt would derive the SRP verifier and the master key from
        // one Argon2id output, so cracking the verifier offline would also yield
        // the vault keys.
        let body =
            build_registration("a@example.com", &pw("correct horse battery staple")).unwrap();
        assert_ne!(body.srp_salt, body.argon2_salt);
    }

    #[test]
    fn two_registrations_with_the_same_password_share_nothing() {
        // Fresh salts and a fresh keypair every time: two accounts with an
        // identical password must not produce an identical verifier, or the
        // server could tell that two users chose the same password.
        let a = build_registration("a@example.com", &pw("correct horse battery staple")).unwrap();
        let b = build_registration("b@example.com", &pw("correct horse battery staple")).unwrap();
        assert_ne!(a.srp_salt, b.srp_salt);
        assert_ne!(a.argon2_salt, b.argon2_salt);
        assert_ne!(a.srp_verifier, b.srp_verifier);
        assert_ne!(a.ed25519_public_key, b.ed25519_public_key);
        assert_ne!(a.encrypted_private_key, b.encrypted_private_key);
    }

    #[test]
    fn the_password_never_appears_in_the_request() {
        // The whole premise. If this ever fails, the product is broken.
        const SECRET: &str = "correct horse battery staple";
        let body = build_registration("a@example.com", &pw(SECRET)).unwrap();
        let json = serde_json::to_string(&body).unwrap();
        assert!(!json.contains(SECRET), "the password reached the wire");
        for word in SECRET.split(' ') {
            assert!(!json.contains(word), "{word:?} reached the wire");
        }
    }

    // ─── login ──────────────────────────────────────────────────────────────

    #[test]
    fn a_rejected_second_factor_does_not_tell_you_to_log_in_again() {
        // The server answers 401, whose generic mapping is "your session has
        // expired — run `evnx auth login`". Mid-login that is nonsense: it tells
        // someone to do the thing they are already doing. Caught live, during the
        // first test of the recovery-code branch.
        use crate::cloud::client::ApiError;
        let err = second_factor_error(ApiError::Unauthorized).to_string();
        assert!(!err.contains("evnx auth login"), "{err}");
        assert!(err.contains("30 seconds"), "{err}");
        assert!(err.contains("clock"), "{err}");
        assert!(
            err.contains("once each"),
            "recovery reuse should be named: {err}"
        );
    }

    #[test]
    fn a_lockout_still_points_at_recovery_codes() {
        use crate::cloud::client::ApiError;
        let err = second_factor_error(ApiError::Locked {
            message: "Account temporarily locked".into(),
        })
        .to_string();
        assert!(err.contains("Account temporarily locked"), "{err}");
        assert!(err.contains("recovery code"), "{err}");
    }

    /// D6. The same bug as `a_rejected_second_factor_does_not_tell_you_to_log_in_again`,
    /// in the branch two calls above it: that one was fixed when it was found and
    /// the password branch was left mapping 401 to "your session has expired".
    #[test]
    fn a_rejected_password_does_not_tell_you_to_log_in_again() {
        use crate::cloud::client::ApiError;
        let err = sign_in_error(ApiError::Unauthorized).to_string();

        // The whole defect, in one line: there was no session, and the advice is
        // to run the command that is already running.
        assert!(!err.contains("session has expired"), "{err}");
        assert!(!err.contains("evnx auth login"), "{err}");

        assert!(err.contains("email address and master password"), "{err}");
        // Both possibilities named, neither confirmed — the server answers the
        // same way for an unknown address and a bad password, on purpose.
        assert!(err.contains("unknown address"), "{err}");
        assert!(err.contains("typo"), "{err}");
        // A master password is not resettable, and someone who has genuinely lost
        // it should learn that here rather than after a support round trip.
        assert!(err.contains("no password reset"), "{err}");
    }

    #[test]
    fn a_sign_in_lockout_says_what_to_do_and_what_was_not_touched() {
        use crate::cloud::client::ApiError;
        let err = sign_in_error(ApiError::Locked {
            message: "Account temporarily locked".into(),
        });
        // CG-5: rewording must not turn a lock into a version conflict.
        assert!(err.chain().any(crate::cloud::client::is_locked));
        assert_eq!(crate::cloud::client::exit_code_of(&err), Some(14));
        let err = err.to_string();
        assert!(err.contains("Account temporarily locked"), "{err}");
        // The server's own message is those three words and nothing else — no
        // duration, no cause — so on its own it does not say the lock will lift.
        assert!(err.contains("clears by itself"), "{err}");
        assert!(!err.contains("evnx auth login"), "{err}");
    }

    #[test]
    fn the_srp_identity_is_normalised_the_same_way_the_server_normalises_email() {
        // The email is the SRP *identity*, mixed into the verifier by this client
        // at registration. evnx-server trims and lowercases before storing, so a
        // client that did not would compute the login proof over a different
        // identity and fail with what looks like a wrong password.
        assert_eq!(normalize_email("  Ajit@Example.COM "), "ajit@example.com");
        assert_eq!(normalize_email("a@b.co"), "a@b.co");
        // Register and login must land on the same string, whatever was typed.
        assert_eq!(
            normalize_email("Login@Example.Test"),
            normalize_email("login@example.test")
        );
    }

    /// A mock evnx-server that runs the real SRP-6a server half, so the login
    /// tests exercise a genuine exchange rather than canned bytes.
    ///
    /// `/srp/init` records the client ephemeral `A` from the request; `/srp/verify`
    /// reads it back to complete the exchange, which is what the real server does
    /// via its Valkey-backed SRP session. `tamper_m2` corrupts the server's proof,
    /// and is how the mutual-authentication check is proven to actually run.
    fn mock_srp_server(
        email: &str,
        password: &str,
        tamper_m2: bool,
    ) -> (mockito::ServerGuard, Vec<mockito::Mock>) {
        use evnx_crypto::{compute_verifier, derive_srp_password, generate_salt, salt_to_base64};
        use sha2::Sha256;
        use srp::groups::G_2048;
        use srp::server::SrpServer;
        use std::sync::{Arc, Mutex};

        let srp_salt = generate_salt();
        let argon2_salt = generate_salt();
        let srp_password = derive_srp_password(password.as_bytes(), &srp_salt).unwrap();
        let verifier = compute_verifier(email, srp_password, srp_salt).unwrap();
        let v = verifier.verifier.clone();

        // Fixed server private ephemeral so init and verify agree. Shared state
        // rather than a thread-local: mockito runs these closures on its own
        // server thread.
        let b = vec![7u8; 64];
        let a_pub: Arc<Mutex<Vec<u8>>> = Arc::new(Mutex::new(Vec::new()));

        let b_pub = SrpServer::<Sha256>::new(&G_2048).compute_public_ephemeral(&b, &v);

        let mut server = mockito::Server::new();

        let a_for_init = Arc::clone(&a_pub);
        let init_body = format!(
            r#"{{"session_id":"11111111-1111-1111-1111-111111111111","srp_salt":"{}","argon2_salt":"{}","server_public":"{}"}}"#,
            salt_to_base64(&srp_salt),
            salt_to_base64(&argon2_salt),
            hex::encode(&b_pub)
        );
        let init = server
            .mock("POST", "/api/v1/auth/srp/init")
            .with_status(200)
            .with_body_from_request(move |req| {
                let body: serde_json::Value = serde_json::from_slice(req.body().unwrap()).unwrap();
                let a = hex::decode(body["client_public"].as_str().unwrap()).unwrap();
                *a_for_init.lock().unwrap() = a;
                init_body.clone().into_bytes()
            })
            .create();

        // Run the server half of SRP over a request, yielding M2 when the client's
        // proof checks out and `None` when it does not.
        //
        // ⚠️ mockito builds the status and the body from **separate** callbacks,
        // and they must not disagree about whether the login succeeded. Both call
        // this, and `process_reply` is deterministic given the server's private
        // ephemeral `b`, so they cannot.
        fn m2_for(b: &[u8], v: &[u8], a: &[u8], req: &mockito::Request) -> Option<Vec<u8>> {
            let body: serde_json::Value = serde_json::from_slice(req.body().unwrap()).unwrap();
            let m1 = hex::decode(body["client_proof"].as_str().unwrap()).unwrap();
            let vf = SrpServer::<Sha256>::new(&G_2048)
                .process_reply(b, v, a)
                .expect("mock server: process_reply");
            vf.verify_client(&m1).ok()?;
            Some(vf.proof().to_vec())
        }

        let a_for_status = Arc::clone(&a_pub);
        let a_for_verify = Arc::clone(&a_pub);
        let (b_for_status, b_for_verify) = (b.clone(), b);
        let (v_for_status, v_for_verify) = (v.clone(), v);
        let verify = server
            .mock("POST", "/api/v1/auth/srp/verify")
            // The real server answers a bad M1 with 401 `UNAUTHORIZED`, so the
            // mock must too.
            //
            // ⚠️ This was a flat `.with_status(200)` until D6, while the body
            // switched to an error document — and the comment beside it claimed a
            // wrong password "produces a 401". It produced a 200 carrying an error
            // body, which the client reads as an unparseable success. So the
            // wrong-password test was asserting against `Malformed`, and the 401
            // mapping that a real failed login takes had no test at all.
            .with_status_code_from_request(move |req| {
                let a = a_for_status.lock().unwrap().clone();
                if m2_for(&b_for_status, &v_for_status, &a, req).is_some() {
                    200
                } else {
                    401
                }
            })
            .with_body_from_request(move |req| {
                let a = a_for_verify.lock().unwrap().clone();

                let Some(m2) = m2_for(&b_for_verify, &v_for_verify, &a, req) else {
                    return br#"{"error":"Authentication failed","code":"UNAUTHORIZED"}"#.to_vec();
                };

                let m2 = if tamper_m2 { vec![9u8; m2.len()] } else { m2 };

                format!(
                    r#"{{"server_proof":"{}","requires_totp":false,"access_token":"{}","refresh_token":"refresh-xyz"}}"#,
                    hex::encode(&m2),
                    jwt_with_exp(4_000_000_000)
                )
                .into_bytes()
            })
            .create();

        (server, vec![init, verify])
    }

    fn jwt_with_exp(exp: i64) -> String {
        use base64::Engine;
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(format!(r#"{{"exp":{exp},"scope":"user"}}"#));
        format!("eyJhbGciOiJIUzI1NiJ9.{payload}.sig")
    }

    #[test]
    fn a_real_srp_exchange_signs_in_and_stores_the_session() {
        // The happy path, against the genuine SRP server half — so CI covers it,
        // not only the live box.
        let _g = ConfigDirGuard::new();
        const PW: &str = "correct horse battery staple";
        let (server, _mocks) = mock_srp_server("a@example.com", PW, false);

        login_with_password(&server.url(), "a@example.com", &pw(PW), true).unwrap();

        let session = Store::load().unwrap();
        let session = session.session(&server.url()).expect("no session stored");
        assert_eq!(session.email, "a@example.com");
        assert_eq!(session.refresh_token.expose(), "refresh-xyz");
        assert_eq!(session.access_expires_at, 4_000_000_000);
    }

    #[test]
    fn a_wrong_password_fails_the_exchange_and_stores_nothing() {
        let _g = ConfigDirGuard::new();
        let (server, _mocks) = mock_srp_server("a@example.com", "the real passphrase", false);

        let err = login_with_password(
            &server.url(),
            "a@example.com",
            &pw("not the real passphrase"),
            false,
        )
        .unwrap_err();
        assert!(Store::load().unwrap().session(&server.url()).is_none());

        // ⚠️ Until D6 this test asserted only `is_err()`, and the mock answered a
        // bad proof with **200** carrying an error document — so the error it got
        // was `Malformed`, "could not read the server's response". The 401 path
        // that a real rejected login takes was never reached here, which is how
        // the expired-session message survived in this branch.
        //
        // This asserts through the whole login rather than on `sign_in_error`
        // directly, because the unit test above passes just as well when the
        // mapper is never wired to the request.
        let msg = format!("{err:#}");
        assert!(
            !msg.contains("session has expired"),
            "a rejected password is not an expired session: {msg}"
        );
        assert!(
            msg.contains("email address and master password"),
            "the login failure must name both possibilities: {msg}"
        );
    }

    #[test]
    fn a_tampered_server_proof_is_rejected_and_nothing_is_stored() {
        // The single most important test in this module. SRP authenticates both
        // directions; if M2 is not checked, an impostor server that never held
        // the verifier completes a login and is trusted. A corrupted M2 must
        // fail, and must leave no session behind.
        let _g = ConfigDirGuard::new();
        const PW: &str = "correct horse battery staple";
        let (server, _mocks) = mock_srp_server("a@example.com", PW, true);

        let err = format!(
            "{:#}",
            login_with_password(&server.url(), "a@example.com", &pw(PW), false).unwrap_err()
        );

        assert!(err.contains("could not prove"), "{err}");
        assert!(
            Store::load().unwrap().session(&server.url()).is_none(),
            "a session was stored despite a bad server proof"
        );
    }

    #[test]
    fn requires_totp_without_a_pending_token_is_a_clear_error() {
        let _g = ConfigDirGuard::new();
        let mut server = mockito::Server::new();
        let _i = server
            .mock("POST", "/api/v1/auth/srp/init")
            .with_status(200)
            .with_body(
                r#"{"session_id":"s","srp_salt":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
                    "argon2_salt":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
                    "server_public":"00"}"#,
            )
            .create();

        // Fails before the TOTP branch — a two-byte B is not a usable ephemeral —
        // but the point is that it fails loudly rather than storing a session.
        let err = login_with_password(
            &server.url(),
            "a@example.com",
            &pw("correct horse battery staple"),
            false,
        );
        assert!(err.is_err());
        assert!(Store::load().unwrap().session(&server.url()).is_none());
    }

    #[test]
    fn a_malformed_srp_salt_from_the_server_is_reported_not_panicked_on() {
        let _g = ConfigDirGuard::new();
        let mut server = mockito::Server::new();
        let _i = server
            .mock("POST", "/api/v1/auth/srp/init")
            .with_status(200)
            .with_body(
                r#"{"session_id":"s","srp_salt":"not-base64!","argon2_salt":"x",
                    "server_public":"00"}"#,
            )
            .create();

        let err = format!(
            "{:#}",
            login_with_password(
                &server.url(),
                "a@example.com",
                &pw("correct horse battery staple"),
                false
            )
            .unwrap_err()
        );
        assert!(err.contains("srp_salt"), "{err}");
    }

    // ─── logout ─────────────────────────────────────────────────────────────

    #[test]
    fn logout_without_a_session_makes_no_request() {
        let _g = ConfigDirGuard::new();
        let mut server = mockito::Server::new();
        let m = server
            .mock("POST", "/api/v1/auth/logout")
            .expect(0)
            .create();
        logout(Some(&server.url()), false).unwrap();
        m.assert();
    }

    #[test]
    fn logout_clears_local_credentials_even_when_the_server_is_unreachable() {
        // Someone typing `logout` on a borrowed machine wants the tokens off that
        // disk. Refusing because the network is down would leave a usable
        // refresh token behind — the opposite of what was asked for.
        let _g = ConfigDirGuard::new();
        let dead = "http://127.0.0.1:1";
        let mut store = Store::default();
        store.set_session(
            dead,
            Session {
                email: "a@example.com".into(),
                access_token: SecretString::new("a"),
                access_expires_at: 4_000_000_000,
                refresh_token: SecretString::new("r"),
            },
        );
        store.save().unwrap();

        logout(Some(dead), false).unwrap();

        assert!(
            Store::load().unwrap().session(dead).is_none(),
            "credentials survived a logout against an unreachable server"
        );
    }

    // ─── status ─────────────────────────────────────────────────────────────

    #[test]
    fn status_without_a_session_says_so_without_a_request() {
        let _g = ConfigDirGuard::new();
        let mut server = mockito::Server::new();
        let m = server.mock("GET", "/api/v1/auth/me").expect(0).create();
        status(Some(&server.url()), false, false, false).unwrap();
        m.assert();
    }

    #[test]
    fn status_reports_the_account_the_server_describes() {
        let _g = ConfigDirGuard::new();
        let mut server = mockito::Server::new();
        let mut store = Store::default();
        store.set_session(
            server.url(),
            Session {
                email: "a@example.com".into(),
                access_token: SecretString::new(jwt_with_exp(4_000_000_000)),
                access_expires_at: 4_000_000_000,
                refresh_token: SecretString::new("r"),
            },
        );
        store.save().unwrap();

        let m = server
            .mock("GET", "/api/v1/auth/me")
            .with_status(200)
            .with_body(
                r#"{"user_id":"u1","email":"a@example.com","email_verified":false,
                    "encrypted_private_key":"x","argon2_salt":"y","totp_enabled":true}"#,
            )
            .expect(1)
            .create();

        status(Some(&server.url()), false, false, true).unwrap();
        m.assert();
    }

    #[test]
    fn a_successful_registration_posts_the_derived_body() {
        let _g = ConfigDirGuard::new();
        let mut server = mockito::Server::new();
        let m = server
            .mock("POST", "/api/v1/auth/register")
            // The derived values are random by design and their shapes are
            // pinned by the length tests above, so this asserts only that the
            // right account is being registered.
            .match_body(mockito::Matcher::PartialJsonString(
                r#"{"email":"new@example.com"}"#.into(),
            ))
            .with_status(201)
            .with_body(r#"{"user_id":"7c9e6679-7425-40de-944b-e07fc1f90ae7","message":"ok"}"#)
            .create();

        register_with_password(
            &server.url(),
            "new@example.com",
            &pw("correct horse battery staple"),
            true,
        )
        .unwrap();
        drop(m);
    }

    #[test]
    fn a_duplicate_email_surfaces_the_servers_conflict() {
        let _g = ConfigDirGuard::new();
        let mut server = mockito::Server::new();
        let m = server
            .mock("POST", "/api/v1/auth/register")
            .with_status(409)
            .with_body(r#"{"error":"Email already registered","code":"CONFLICT"}"#)
            .expect(1)
            .create();

        let err = register_with_password(
            &server.url(),
            "taken@example.com",
            &pw("correct horse battery staple"),
            false,
        )
        .unwrap_err()
        .to_string();

        assert!(err.contains("already registered"), "{err}");
        m.assert();
    }

    #[test]
    fn a_weak_password_never_reaches_the_network() {
        // The strength check must run before the request, so a mock that would
        // fail the test if called proves it.
        let _g = ConfigDirGuard::new();
        let mut server = mockito::Server::new();
        let m = server
            .mock("POST", "/api/v1/auth/register")
            .expect(0)
            .create();

        let err = register_with_password(&server.url(), "a@example.com", &pw("short"), false)
            .unwrap_err()
            .to_string();
        assert!(err.contains("at least 12"), "{err}");
        m.assert();
    }

    #[test]
    fn an_unusable_server_url_fails_before_anything_is_derived() {
        let _g = ConfigDirGuard::new();
        let err = register(
            Some("http://api.evnx.dev"),
            Some("a@example.com".into()),
            false,
            false,
        )
        .unwrap_err();
        // `{:#}` renders the whole anyhow chain; `to_string()` shows only the
        // outermost context and would hide the reason entirely.
        let err = format!("{err:#}");
        assert!(err.contains("refusing plain http"), "{err}");
        // Resolved before any prompt: the failure is the URL, not a missing tty.
        assert!(!err.contains("stdin"), "{err}");
    }

    /// A key bundle made from sealed material round-trips into `unlock_with`:
    /// the right password opens it, a near miss does not.
    #[test]
    fn a_key_bundle_round_trips_into_unlock_with() {
        use crate::cloud::keybundle::KeyBundle;
        use evnx_crypto::{
            derive_master_key, encrypt_private_key, generate_keypair, generate_salt, salt_to_base64,
        };
        let right = pw(&["bundle", "test", "pass", "phrase"].join("-"));
        let wrong = pw(&["bundle", "test", "pass", "phrasf"].join("-"));
        let salt = generate_salt();
        let master = derive_master_key(right.as_bytes(), &salt).unwrap();
        let sealed = encrypt_private_key(&generate_keypair(), &master)
            .unwrap()
            .to_base64();
        let text = KeyBundle::new("u-1", &salt_to_base64(&salt), &sealed).encode();

        let b = KeyBundle::decode(&text).unwrap();
        assert!(unlock_with(&b.argon2_salt, &b.encrypted_private_key, &right).is_ok());
        let e = unlock_with(&b.argon2_salt, &b.encrypted_private_key, &wrong)
            .err()
            .expect("wrong password");
        assert_eq!(e.to_string(), WRONG_PASSWORD);
    }
}
