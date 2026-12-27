//! Architecture rules for the shared modules (T-SHARE-01, A-10).
//!
//! One concept, one module: commands keep orchestration, and the decisions
//! about what a value *is* live in `core`. These tests read the source, so a
//! second copy of a shared rule fails here rather than drifting quietly — the
//! shape that produced the placeholder defined four ways (U3 survey: 32 of 56
//! values judged differently).

use std::path::Path;

fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn src() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

/// `core` never depends on a command.
#[test]
fn t_share_01_core_does_not_import_commands() {
    let mut files = Vec::new();
    rust_files(&src().join("core"), &mut files);
    let offenders: Vec<String> = files
        .iter()
        .filter(|f| {
            std::fs::read_to_string(f)
                .unwrap()
                .lines()
                .any(|l| !l.trim_start().starts_with("//") && l.contains("crate::commands::"))
        })
        .map(|f| f.display().to_string())
        .collect();
    assert!(
        offenders.is_empty(),
        "core imports a command: {offenders:?}"
    );
}

/// A placeholder or mask function outside `core` only asks `core`. A body that
/// does anything else is a second definition.
#[test]
fn t_share_01_placeholder_and_mask_have_one_definition() {
    let mut files = Vec::new();
    rust_files(&src(), &mut files);
    let mut offenders = Vec::new();
    for f in files.iter().filter(|f| !f.starts_with(src().join("core"))) {
        let text = std::fs::read_to_string(f).unwrap();
        // F6 (DEC-G14): the secret-name rules too — `validate` kept its own.
        for name in [
            "fn is_placeholder(",
            "fn mask(",
            "fn disclose(",
            "fn is_sensitive_key(",
            "fn is_secret_shaped(",
            "fn is_secret_name(",
        ] {
            let mut rest = text.as_str();
            while let Some(at) = rest.find(name) {
                let body = &rest[at..];
                let end = body.find("\n}\n").unwrap_or(body.len());
                let body = &body[..end];
                let delegates = body.contains("core::classify::") || body.contains("core::mask::");
                if !delegates {
                    offenders.push(format!("{} {}", f.display(), name));
                }
                rest = &rest[at + name.len()..];
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "second definitions outside core: {offenders:?}"
    );
}

/// Nothing in `src/` ends the process itself but the two places that cannot
/// return (WP-9, RUST-2): `utils/term.rs` (a broken pipe, exit 141, from a panic
/// hook) and `core/inject.rs`, which allows it but no longer uses it (WP-11a: the
/// child's code returns through `main`, so destructors run). Everything else
/// returns a `Verdict` or an error, and `main` alone turns it into a code
/// (`core::error::report`): a `process::exit` inside a command skips `main`, so
/// its error got its own wording and, under `sync --check`, the wrong code
/// (U4, I-116).
///
/// Formerly `t_u4_verdict_commands_do_not_exit_themselves`, which covered only
/// `commands/sync` and `commands/migrate`.
#[test]
fn t_u4_only_term_and_inject_call_process_exit() {
    let allowed = [
        Path::new("utils").join("term.rs"),
        Path::new("core").join("inject.rs"),
    ];
    let mut offenders = Vec::new();
    let mut files = Vec::new();
    rust_files(&src(), &mut files);
    for f in files {
        let rel = f.strip_prefix(src()).unwrap().to_path_buf();
        if allowed.contains(&rel) {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap();
        for (n, l) in text.lines().enumerate() {
            if !l.trim_start().starts_with("//") && l.contains("process::exit(") {
                offenders.push(format!("{}:{}", rel.display(), n + 1));
            }
        }
    }
    assert!(offenders.is_empty(), "exits outside main: {offenders:?}");
}

/// Every `.env` line evnx writes goes through `core::envfile::line` (U5,
/// I-114): a raw `KEY=value` lost everything after ` #`.
#[test]
fn t_i114_env_lines_have_one_writer() {
    let mut offenders = Vec::new();
    for dir in ["commands/sync", "commands/add", "schema"] {
        let mut files = Vec::new();
        rust_files(&src().join(dir), &mut files);
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            for (n, l) in text.lines().enumerate() {
                let code = !l.trim_start().starts_with("//");
                let raw = l.contains(r#"format!("{}={}"#)
                    || l.contains(r#"format!("{name}={"#)
                    || l.contains(r#"format!("{key}={"#);
                if code && raw {
                    offenders.push(format!("{}:{}", f.display(), n + 1));
                }
            }
        }
    }
    assert!(offenders.is_empty(), "raw KEY=value writes: {offenders:?}");
}

/// Only `commands/remove` deletes entries from env files (R1, plan §13.4).
/// Its editor is `remove::edit::cut_entries`, which finds spans with the
/// parser and checks the result; a second deleter, written with a regex or by
/// filtering lines, is what loses a multiline value. Any other file that names
/// the editor, or filters a document's entries by span, is a second one.
#[test]
fn r1_only_remove_deletes_env_entries() {
    let mut files = Vec::new();
    rust_files(&src(), &mut files);
    let mut offenders = Vec::new();
    for f in files {
        if f.starts_with(src().join("commands/remove")) {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap();
        for (n, l) in text.lines().enumerate() {
            let code = !l.trim_start().starts_with("//");
            if code
                && (l.contains("cut_entries")
                    || l.contains("span.end_line") && l.contains("retain"))
            {
                offenders.push(format!("{}:{}", f.display(), n + 1));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "env-entry deleters outside commands/remove: {offenders:?}"
    );
}

/// Every cloud request path is built by `cloud::client::api_path`, which keeps
/// each value inside its own segment and refuses `.`/`..` (U7, I-217, A-43).
/// A `format!("/api/v1/…{x}")` let `org uninvite "../members/u-bob"` reach
/// `DELETE /orgs/o/members/u-bob`.
#[test]
fn t_i217_cloud_paths_have_one_builder() {
    let mut files = Vec::new();
    rust_files(&src().join("cloud"), &mut files);
    let mut offenders = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        for (n, l) in text.lines().enumerate() {
            let code = !l.trim_start().starts_with("//");
            // `/api/v1/probe/` is a client test's own fake route.
            // ⚠️ The path text, not `format!("/api/v1`: six calls had `format!(`
            // on one line and the path on the next, and passed the first version
            // of this test. A `"/api/v1…{…}"` literal is a hand-built path
            // however it is laid out.
            let literal_with_placeholder = l
                .split('"')
                .skip(1)
                .step_by(2)
                .any(|s| s.starts_with("/api/v1") && s.contains('{'));
            if code && literal_with_placeholder && !l.contains("/api/v1/probe/") {
                offenders.push(format!("{}:{}", f.display(), n + 1));
            }
        }
    }
    assert!(offenders.is_empty(), "hand-built API paths: {offenders:?}");
}

/// Whether a credential may do something is decided in one place:
/// `Client::require_user_session` (no API token) or `Client::require_credential`
/// (U7, A-37, DEC-AU3). Five copies plus a sixth that accepted tokens are how
/// `delete-account` reached the server with `EVNX_TOKEN` set (I-211).
#[test]
fn t_i211_one_credential_guard() {
    let mut files = Vec::new();
    rust_files(&src().join("cloud"), &mut files);
    let mut offenders = Vec::new();
    for f in files.iter().filter(|f| !f.ends_with("client.rs")) {
        let text = std::fs::read_to_string(f).unwrap();
        if text.contains("fn require_session(") {
            offenders.push(format!("{}: fn require_session", f.display()));
        }
        let mut rest = text.as_str();
        while let Some(at) = rest.find("fn require_login(") {
            let body = &rest[at..];
            let body = &body[..body.find("\n}\n").unwrap_or(body.len())];
            if !body.contains(".require_user_session(") || body.contains("is_api_token") {
                offenders.push(format!("{}: require_login decides itself", f.display()));
            }
            rest = &rest[at + 1..];
        }
    }
    assert!(offenders.is_empty(), "{offenders:?}");
}

/// `.evnx.toml` is located by `core::config::project_file` / `find` and written
/// by `core::config::save` only (R-spec, A-31). Three writers — `spec init`, the
/// `[vars]` writeback and `cloud link` — each used `std::fs::write`, none
/// atomically, and only one refused text that does not parse.
#[test]
fn t_i177_evnx_toml_has_one_writer_and_one_vars_check() {
    let mut files = Vec::new();
    rust_files(&src(), &mut files);
    let mut offenders = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        let code: String = text
            .split("#[cfg(test)]")
            .next()
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        let in_config = f.ends_with("core/config.rs");
        let locates = [
            "PROJECT_FILE",
            "CONFIG_FILE",
            "config::find",
            "config::load",
            "project_file",
        ]
        .iter()
        .any(|n| code.contains(n));
        if !in_config && locates && code.contains("fs::write(") {
            offenders.push(format!("{}: fs::write beside a config lookup", f.display()));
        }
        // DEC-SP7: one `has_vars_section`; I-190 (DEC-SP14): spec's own
        // secret-name list is gone for `core::classify`.
        for name in ["fn has_vars_section(", "fn looks_secret(", "SECRET_WORDS"] {
            if code.contains(name) && !(in_config && name == "fn has_vars_section(") {
                offenders.push(format!("{} {name}", f.display()));
            }
        }
    }
    assert!(offenders.is_empty(), "second definitions: {offenders:?}");
}

/// Source lines outside comments and the `#[cfg(test)]` tail of a file.
fn code_lines(text: &str) -> Vec<(usize, &str)> {
    text.split("#[cfg(test)]")
        .next()
        .unwrap_or_default()
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim_start().starts_with("//"))
        .collect()
}

/// T-SF-50, A-35, DEC-SF9: one place builds an HTTP client and words a
/// transport failure. `update --check` and `cloud` each had a builder and a
/// `transport_reason`, so a fix for the proxy CA (I-192) would have had to be
/// made twice and could land once.
///
/// `Client::new()` counts too: `migrate`'s GitHub destination built one per
/// request, with no timeout, until R-migrate moved it here (DEC-MG3, I-112).
#[test]
fn t_sf50_one_http_client_builder_and_one_transport_reason() {
    let mut files = Vec::new();
    rust_files(&src(), &mut files);
    let mut offenders = Vec::new();
    for f in files.iter().filter(|f| !f.ends_with("core/http.rs")) {
        let text = std::fs::read_to_string(f).unwrap();
        for (n, l) in code_lines(&text) {
            if l.contains("Client::builder(")
                // reqwest's, which takes nothing; `cloud::Client::new(server)`
                // is evnx's own wrapper over the shared builder.
                || l.contains("Client::new()")
                || l.contains("fn transport_reason(")
            {
                offenders.push(format!("{}:{}", f.display(), n + 1));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "HTTP clients outside core::http: {offenders:?}"
    );
}

/// DEC-SF2, DEC-SF11, I-199: every `cargo install evnx` command evnx prints
/// builds every feature. Five copies carried three flag sets, and the upgrade
/// one (`--features cloud`) dropped `migrate` and `backup`. A bare
/// `` `cargo install evnx` `` (naming the default build) is not a command
/// evnx tells anyone to run, and stays allowed.
#[test]
fn t_dec_sf11_every_cargo_line_builds_every_feature() {
    let mut files = Vec::new();
    rust_files(&src(), &mut files);
    let mut offenders = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        for (n, l) in code_lines(&text) {
            let mut rest = l;
            while let Some(at) = rest.find("cargo install evnx --") {
                rest = &rest[at + "cargo install evnx --".len()..];
                if !rest.starts_with("all-features") {
                    offenders.push(format!("{}:{}: {}", f.display(), n + 1, l.trim()));
                }
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "cargo lines without --all-features: {offenders:?}"
    );
}

/// A-13, I-090: one glob matcher. `core/converter.rs` carried a second one
/// that handled `*` only at the ends and took its arguments the other way
/// round, so `convert --include` and `migrate --include` matched different
/// names for the same pattern.
#[test]
fn t_a13_one_glob_matcher() {
    let mut files = Vec::new();
    rust_files(&src(), &mut files);
    let offenders: Vec<String> = files
        .iter()
        .filter(|f| !f.ends_with("core/glob.rs"))
        .filter(|f| {
            let text = std::fs::read_to_string(f).unwrap();
            code_lines(&text)
                .iter()
                .any(|(_, l)| l.contains("fn glob_match"))
        })
        .map(|f| f.display().to_string())
        .collect();
    assert!(
        offenders.is_empty(),
        "glob matching outside core::glob: {offenders:?}"
    );
}

/// I-264, I-265: one yes/no prompt, `utils::prompt::yes_no`. dialoguer's
/// `Confirm` either answered on the first key — so the Enter after `y`
/// answered the next question (N-09) — or, waiting for Enter, never showed
/// the key pressed. Twelve questions still built their own.
#[test]
fn t_i265_one_yes_no_prompt() {
    let mut files = Vec::new();
    rust_files(&src(), &mut files);
    let mut offenders = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        for (n, l) in code_lines(&text) {
            if l.contains("Confirm::new") || l.contains("Confirm::with_theme") {
                offenders.push(format!("{}:{}: {}", f.display(), n + 1, l.trim()));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "yes/no prompts outside utils::prompt::yes_no: {offenders:?}"
    );
}

/// A vault target is turned into a vault in one place (A-301, DEC-VL10). Six
/// commands listed the vaults and picked one themselves, so `vault members` by
/// id with a vault-scoped token failed at a list call `cloud pull` had long
/// stopped making (I-309), and a refused list was reported bare.
///
/// Counted in `vault.rs`, where `resolve` lives: a call of `resolve` itself (not
/// `fetch_and_resolve`) that picks from a list by the user's `target`. Its unit
/// tests call it with literals, and `token.rs` and `session.rs` have resolvers of
/// their own for other things.
#[test]
fn t_a301_a_vault_target_is_resolved_in_one_place() {
    let path = src().join("cloud").join("vault.rs");
    let text = std::fs::read_to_string(&path).unwrap();
    let calls_resolve = |l: &str| {
        l.match_indices("resolve(&").any(|(i, _)| {
            !l[..i]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
        })
    };
    let sites: Vec<usize> = text
        .lines()
        .enumerate()
        .filter(|(_, l)| {
            !l.trim_start().starts_with("//") && calls_resolve(l) && l.contains("target)")
        })
        .map(|(n, _)| n + 1)
        .collect();
    assert_eq!(
        sites.len(),
        1,
        "vault.rs resolves a target at lines {sites:?}"
    );
}

/// The master password is proven in one place (A-302, I-316, DEC-VL7):
/// `auth::unlock` derives the key and opens the account's sealed keypair with
/// it, so a wrong password is caught before anything uses the key.
/// `derive_master_key_for_account` derived without checking, and three more
/// copies opened the keypair on their own, each with its own message.
///
/// Allowed elsewhere: `auth.rs` itself (register, unlock, the login backfill)
/// and `rotate.rs`, which derives the *new* key and re-opens what it sealed —
/// but proves the *current* password through `auth::unlock_with`.
#[test]
fn t_a302_the_master_password_is_proven_in_one_place() {
    let mut files = Vec::new();
    rust_files(&src().join("cloud"), &mut files);
    let mut offenders = Vec::new();
    for f in &files {
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        let text = std::fs::read_to_string(f).unwrap();
        if text.contains("fn derive_master_key_for_account") {
            offenders.push(format!("{name}: fn derive_master_key_for_account"));
        }
        if name == "rotate.rs" && !text.contains("auth::unlock_with(") {
            offenders.push("rotate.rs: does not use auth::unlock_with".into());
        }
        if name == "auth.rs" || name == "rotate.rs" {
            continue;
        }
        for (n, l) in text.lines().enumerate() {
            let code = !l.trim_start().starts_with("//");
            if code && (l.contains("derive_master_key(") || l.contains("decrypt_private_key(")) {
                offenders.push(format!("{name}:{}", n + 1));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "the master key outside auth::unlock: {offenders:?}"
    );
}

/// WP-9b: one writer for JSON on stdout. `core::json::emit` puts the `run`
/// header first and is the only code that prints a JSON document.
///
/// Two checks. (1) No `print!`/`println!` line formats a `serde_json` result or
/// a pretty `Value` (`{doc:#}`). (2) `serde_json::to_string*`/`to_vec*`/
/// `to_writer*` appear in non-test code only in files on the list below, each a
/// documented non-stdout use: a file written, a request body, a data conversion.
#[test]
fn t_wp9b_json_on_stdout_goes_through_core_json() {
    // File (relative to src/) -> why it may serialise.
    let allowed: &[(&str, &str)] = &[
        ("core/json.rs", "the writer"),
        ("platform/vercel/state.rs", "state file"),
        ("platform/vercel/api.rs", "request body"),
        ("formats/", "converted file contents"),
        ("cloud/creds.rs", "credentials file"),
        ("cloud/client.rs", "request bodies"),
        ("cloud/highwater.rs", "state file"),
        ("cloud/rotate.rs", "recovery file"),
        ("cloud/export.rs", "export files"),
        ("cloud/keybundle.rs", "encoded bundle"),
        ("cloud/auth.rs", "account export file"),
        ("core/backups.rs", "backup registry file"),
        ("core/pushes.rs", "push record file"),
        ("commands/scan/runner.rs", "baseline file"),
        ("commands/scan/history_state.rs", "state file in .git"),
        ("commands/template.rs", "rendered value, not an envelope"),
        ("commands/backup/core.rs", "backup file"),
        ("commands/migrate/destinations/", "request bodies"),
    ];
    let mut files = Vec::new();
    rust_files(&src(), &mut files);
    let mut offenders = Vec::new();
    for f in files {
        let rel = f
            .strip_prefix(src())
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let text = std::fs::read_to_string(&f).unwrap();
        for (n, l) in code_lines(&text) {
            let serialises = l.contains("serde_json::to_string")
                || l.contains("serde_json::to_vec")
                || l.contains("serde_json::to_writer");
            let prints = l.contains("println!(") || l.contains("print!(");
            let pretty_value = prints && (l.contains("{doc:#}") || l.contains("{json}"));
            if rel != "core/json.rs" && prints && serialises {
                offenders.push(format!("{rel}:{} prints serde_json output", n + 1));
            }
            if pretty_value {
                offenders.push(format!("{rel}:{} prints a pretty Value", n + 1));
            }
            if serialises && !allowed.iter().any(|(p, _)| rel.starts_with(p)) {
                offenders.push(format!("{rel}:{} serialises outside the allow-list", n + 1));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "route JSON stdout through core::json::emit:\n{}",
        offenders.join("\n")
    );
}

/// Files (relative to `src/`, one entry per file) that may call
/// `expose()`, `serialize_exposed` or `exposed_map`, each with the reason.
///
/// WP-17: a value is a `core::secret::Secret`; reading its text is a deliberate
/// act. A command's renderer is not on this list: it gets lengths and
/// disclosures, never the text. Adding a line here is the review checkpoint.
const EXPOSE_ALLOW: &[(&str, &str)] = &[
    ("core/secret.rs", "the type and its serde bridges"),
    (
        "core/converter.rs",
        "writes values in another syntax (shell, JSON, YAML quoting)",
    ),
    (
        "core/dialect.rs",
        "re-reads a raw line under another dialect's rules to tell where they differ",
    ),
    (
        "core/env_set.rs",
        "turns parsed entries into plain values for the set and unset operations",
    ),
    (
        "core/inject.rs",
        "hands values to the child process in its environment block",
    ),
    (
        "core/layout.rs",
        "compares raw line text to keep a file's layout when it writes back",
    ),
    (
        "core/parser/document.rs",
        "the parsed document stores and re-emits the value text",
    ),
    (
        "core/parser/expand.rs",
        "`${VAR}` expansion substitutes one value into another",
    ),
    (
        "core/pushes.rs",
        "hashes each value with this machine's key, to see later whether it changed",
    ),
    (
        "core/secretscan/engine.rs",
        "the scanner reads values to match rules and to compare shadowed duplicates; findings carry fingerprints, not text",
    ),
    (
        "platform/vercel/api.rs",
        "the bearer token goes in a header and request bodies carry the values pushed",
    ),
    (
        "platform/vercel/plan.rs",
        "classifies a value (secret or config) to plan a push",
    ),
    (
        "platform/vercel/pull.rs",
        "writes the values Vercel can return into the local file",
    ),
    (
        "platform/vercel/push.rs",
        "sends the changed values to Vercel",
    ),
    (
        "cloud/creds.rs",
        "the credentials file stores the session tokens (serde bridge)",
    ),
    (
        "cloud/merge.rs",
        "writes the merged vault values out as .env text",
    ),
    (
        "cloud/rotate.rs",
        "checks that re-wrapped key material unwraps to the same key",
    ),
    (
        "commands/get.rs",
        "get --reveal prints the one value asked for; --json carries it",
    ),
    (
        "commands/parse.rs",
        "parse reports a value's length, class and, with --values, the value",
    ),
    (
        "commands/remove/edit.rs",
        "remove reads values to find references to a removed key",
    ),
    (
        "commands/restore/core.rs",
        "restore reads a refused line to name the key it looks like",
    ),
    (
        "core/import/mod.rs",
        "add import writes the imported values into .env and spots a `$` or a secret by its value",
    ),
    (
        "core/import/text.rs",
        "add import reads env-like and properties files into Secret values",
    ),
    (
        "core/value_file.rs",
        "--from-file checks a value read from a file (size, lines, binary) before it is stored",
    ),
    (
        "commands/add/custom.rs",
        "add custom hands a --from-file value to the writer",
    ),
    (
        "commands/fill.rs",
        "set --fill reads a value to tell a placeholder from a real one; answers go straight into a Secret",
    ),
    (
        "commands/set.rs",
        "set hands a --from-file value to the in-place writer",
    ),
    (
        "commands/add/shared.rs",
        "add compares an existing example value and writes .env and .env.example",
    ),
    (
        "commands/init/shared.rs",
        "init reads the kept template's values to infer `required` and to warn about a live credential",
    ),
    (
        "commands/migrate/destinations/aws.rs",
        "sends values to AWS Secrets Manager (a terminal gets <hidden>)",
    ),
    (
        "commands/migrate/destinations/azure.rs",
        "sends values to Azure Key Vault",
    ),
    (
        "commands/migrate/destinations/doppler.rs",
        "sends values to Doppler",
    ),
    (
        "commands/migrate/destinations/gcp.rs",
        "sends values to Google Secret Manager",
    ),
    (
        "commands/migrate/destinations/github.rs",
        "encrypts values for GitHub Actions secrets",
    ),
    (
        "commands/migrate/destinations/heroku.rs",
        "sends values to Heroku config vars",
    ),
    (
        "commands/migrate/destinations/infisical.rs",
        "sends values to Infisical",
    ),
    (
        "commands/migrate/destinations/modal.rs",
        "writes values to the private file `modal secret create` reads, and takes them out of its errors",
    ),
    (
        "commands/migrate/destinations/railway.rs",
        "sends values to Railway",
    ),
    (
        "commands/migrate/destinations/vercel.rs",
        "sends values to Vercel",
    ),
    (
        "commands/diff.rs",
        "diff --show-values, --format patch and the interactive merge write values",
    ),
    (
        "commands/sync/executor.rs",
        "sync writes .env and .env.example and refuses a credential in a template",
    ),
    (
        "commands/validate/checks.rs",
        "checks read values for shape, length and placeholders; findings name keys only",
    ),
    (
        "commands/validate/fixer.rs",
        "the fixer writes repaired values to .env",
    ),
    (
        "commands/validate/mod.rs",
        "--fix reads the old value and masks what it reports",
    ),
    (
        "commands/template.rs",
        "template renders values into the output",
    ),
    (
        "commands/init/adopt.rs",
        "adoption writes a template from an env file (0.16.2, F29-a): each value goes through generate_placeholder, which keeps a placeholder, 0 or false, never the value",
    ),
];

/// `expose()` is the only way to read a `Secret`. It may appear only in files
/// on the allow-list, so a renderer cannot grow a value by accident.
#[test]
fn t_wp17_expose_only_in_allow_list() {
    let mut files = Vec::new();
    rust_files(&src(), &mut files);
    let mut offenders = Vec::new();
    for f in files {
        let rel = f
            .strip_prefix(src())
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if EXPOSE_ALLOW.iter().any(|(p, _)| rel == *p) || rel.ends_with("/tests.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap();
        for (n, l) in code_lines(&text) {
            if l.contains(".expose()")
                || l.contains("serialize_exposed")
                || l.contains("exposed_map")
            {
                offenders.push(format!("{rel}:{}: {}", n + 1, l.trim()));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "expose() outside the allow-list; add the file with a reason to EXPOSE_ALLOW if it is a real value writer:\n{}\nallow-list:\n{}",
        offenders.join("\n"),
        EXPOSE_ALLOW
            .iter()
            .map(|(p, why)| format!("  {p}: {why}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// Every allow-list entry names a file that exists and really calls `expose()`
/// (or the serde bridges) outside its test module, so the list cannot keep a
/// file that no longer needs the permission.
#[test]
fn t_wp17_expose_allow_list_has_no_stale_entries() {
    let mut stale = Vec::new();
    for (rel, _) in EXPOSE_ALLOW {
        let path = src().join(rel);
        let Ok(text) = std::fs::read_to_string(&path) else {
            stale.push(format!("{rel}: no such file"));
            continue;
        };
        let calls = code_lines(&text).iter().any(|(_, l)| {
            l.contains(".expose()") || l.contains("serialize_exposed") || l.contains("exposed_map")
        });
        if !calls {
            stale.push(format!("{rel}: does not call expose()"));
        }
    }
    assert!(
        stale.is_empty(),
        "remove these from EXPOSE_ALLOW:\n{}",
        stale.join("\n")
    );
}

/// Files on the allow-list for `expose()` on a line that also prints or
/// formats, because printing the value is their purpose.
const EXPOSE_PRINT_ALLOW: &[(&str, &str)] = &[
    ("commands/get.rs", "get --reveal"),
    ("commands/parse.rs", "parse --values"),
    ("formats/", "converted file contents"),
    ("commands/template.rs", "rendered value"),
    ("commands/restore/", "restore - writes values to stdout"),
    ("core/safe_write.rs", "the one .env writer"),
    ("core/envfile.rs", "the .env line formatter"),
    ("core/converter.rs", "shell quoting helpers"),
];

/// `expose()` never shares a line with a print or format macro, except in the
/// few files whose job is to print values. Everywhere else the text goes
/// through a named variable on its own line, so the call is visible in review.
#[test]
fn t_wp17_no_expose_on_a_print_line() {
    let macros = [
        "println!(",
        "eprintln!(",
        "print!(",
        "eprint!(",
        "format!(",
        "write!(",
        "writeln!(",
        "panic!(",
        "dbg!(",
    ];
    let mut files = Vec::new();
    rust_files(&src(), &mut files);
    let mut offenders = Vec::new();
    for f in files {
        let rel = f
            .strip_prefix(src())
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if EXPOSE_PRINT_ALLOW.iter().any(|(p, _)| rel.starts_with(p)) || rel.ends_with("/tests.rs")
        {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap();
        for (n, l) in code_lines(&text) {
            if l.contains(".expose()") && macros.iter().any(|m| l.contains(m)) {
                offenders.push(format!("{rel}:{}: {}", n + 1, l.trim()));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "expose() on a print/format line:\n{}",
        offenders.join("\n")
    );
}

/// `core/secret.rs` keeps the type closed: no `Display`, `Serialize`, `Deref`
/// or `AsRef<str>` (any of them would make a silent exposure possible).
#[test]
fn t_wp17_secret_has_no_display_serialize_deref_or_asref() {
    let text = std::fs::read_to_string(src().join("core/secret.rs")).unwrap();
    for (n, l) in code_lines(&text) {
        for banned in [
            "impl fmt::Display",
            "impl std::fmt::Display",
            "impl Display",
            "Serialize for Secret",
            "Deref for Secret",
            "AsRef<str> for Secret",
            "derive(Serialize",
        ] {
            assert!(!l.contains(banned), "core/secret.rs:{}: {banned}", n + 1);
        }
    }
}

/// A report struct holds names, counts, lengths and text that is already
/// masked, never a `Secret` or a `Vars` map (WP-17, RUST-8). The report files
/// of the five commands, and the renderer itself, name neither type in shipped
/// code; a value the fixer or the writer needs lives in its own internal type
/// (`sync::executor::VarChange`) or in the map it writes.
#[test]
fn t_wp17_report_structs_hold_no_secret() {
    let mut files = Vec::new();
    rust_files(&src(), &mut files);
    let mut offenders = Vec::new();
    let mut checked = 0;
    for f in files {
        let rel = f
            .strip_prefix(src())
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let name = rel.rsplit('/').next().unwrap_or("");
        let in_five = ["init", "add", "validate", "sync", "scan"]
            .iter()
            .any(|c| rel.starts_with(&format!("commands/{c}/")));
        let report_file = ["output.rs", "report.rs", "models.rs", "types.rs"].contains(&name);
        if !(rel == "core/output.rs" || (in_five && report_file)) {
            continue;
        }
        checked += 1;
        let text = std::fs::read_to_string(&f).unwrap();
        for (n, l) in code_lines(&text) {
            // Types only: not a comment, not a string literal.
            let code = l.split("//").next().unwrap_or("");
            let code: String = code
                .split('"')
                .enumerate()
                .filter(|(i, _)| i % 2 == 0)
                .map(|(_, part)| part)
                .collect::<Vec<_>>()
                .join(" ");
            let words = code
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .collect::<Vec<_>>();
            if words.contains(&"Secret")
                || words.contains(&"Vars")
                || words.contains(&"SecretString")
            {
                offenders.push(format!("{rel}:{}: {}", n + 1, l.trim()));
            }
        }
    }
    assert!(checked >= 6, "the report files moved; update this test");
    assert!(
        offenders.is_empty(),
        "a report struct holds a Secret or Vars; keep the value in an internal type and report its masked text or length:\n{}",
        offenders.join("\n")
    );
}
