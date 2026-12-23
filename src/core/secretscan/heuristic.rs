//! The checks that are not patterns: entropy, the AWS secret key gated on the
//! variable's name, the name rule, and the placeholder predicates scan uses
//! (C1, RM-45). Moved from `utils::patterns`, unchanged, except that they
//! answer in [`super::Confidence`]: the second `Confidence` enum is gone.

use super::Confidence;
use regex::Regex;
use std::sync::LazyLock;

/// AWS Secret Access Key — the one regex that is **not** a rule.
///
/// ⚠️ Every other provider pattern moved into [`builtin_rules`](super::rules::builtin_rules). This one
/// cannot: its shape is just 40 base64 characters, so on its own it matches
/// any 40-character token. It is only a finding when the variable's *name*
/// says AWS and the value's entropy is high, which a `PatternRule` has no way
/// to express — see [`detect_heuristic`].
///
/// The others were deleted rather than kept beside the rules. Keeping both
/// would have rebuilt the duplication this change removed: two copies of one
/// pattern, with unit tests asserting the copy production no longer reads.
pub static AWS_SECRET_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[0-9a-zA-Z/+=]{40}").unwrap());

/// Calculate Shannon entropy of a string (for detecting high-entropy secrets)
///
/// Returns a value between 0.0 and ~6.0
/// - < 3.0: Low entropy (probably not a secret)
/// - 3.0-4.5: Medium entropy (could be a secret)
/// - > 4.5: High entropy (likely a secret)
pub fn calculate_entropy(s: &str) -> f64 {
    if s.is_empty() {
        return 0.0;
    }

    let mut char_counts = std::collections::HashMap::new();
    for c in s.chars() {
        *char_counts.entry(c).or_insert(0) += 1;
    }

    // ⚠️ Characters, not bytes (C4 step 0). `s.len()` divided per-character
    // counts by bytes, so on multi-byte text the probabilities summed to less
    // than 1 and entropy came out too low.
    let len = s.chars().count() as f64;
    let mut entropy = 0.0;

    for count in char_counts.values() {
        let probability = (*count as f64) / len;
        entropy -= probability * probability.log2();
    }

    entropy
}

/// Whether `value` looks like a placeholder, with no key to go on — scan's
/// suppression list. The one definition now lives in
/// [`crate::core::classify::is_placeholder`] (C-05); this asks it at the
/// `Lenient` level with no key, which is exactly what this function answered
/// before.
///
/// ⚠️ Lenient, and named so (RM-46): it calls `dev` and `test` placeholders.
/// Never use it to decide that a value is safe to overwrite; that is
/// `classify::is_placeholder(key, value, Strictness::Strict)`.
pub fn is_placeholder_lenient(value: &str) -> bool {
    crate::core::classify::is_placeholder("", value, crate::core::classify::Strictness::Lenient)
}

#[cfg(test)]
mod placeholder_noise_tests {
    use super::*;

    /// ⛔ The values that made `--ignore-placeholders` inert. Each was reported
    /// identically with and without the flag against the 0.9.0 binary.
    #[test]
    fn embedded_placeholders_are_recognised() {
        for v in [
            "sk_live_xxxxxxxxxxxxxxxxxxxxxxxxxx",
            "sk_live_EXAMPLE_KEY_DO_NOT_USE_1234",
            "ghp_0000000000000000000000000000000000",
            "AKIA****************",
            "my-REDACTED-token",
            "token_placeholder_value",
            "api-key-changeme-now",
        ] {
            assert!(
                looks_like_placeholder_secret(v),
                "{v} should read as a placeholder"
            );
        }
    }

    /// ⚠️ The half that matters more. A loose predicate that eats real
    /// credentials turns `--ignore-placeholders` from inert into dangerous.
    #[test]
    fn real_looking_secrets_are_not_suppressed() {
        for v in [
            "sk_live_51HrealkeystuffABC123",
            "production_api_key_2024",
            "My$ecureP@ssw0rd!",
            "postgresql://user:hunter2@db.internal:5432/app",
            "ghp_aB3dEfGhIjKlMnOpQrStUvWxYz0123456789",
            "AKIAZ3MQEXAMPLE1REAL",
        ] {
            assert!(
                !looks_like_placeholder_secret(v),
                "{v} is a credential and must still be reported"
            );
        }
    }

    /// Token-wise, not substring. `latest` contains `test`; it is not a
    /// placeholder, and neither is `contextual`.
    #[test]
    fn a_marker_inside_a_longer_word_does_not_match() {
        for v in [
            "latest_build_key_9f3a2b1c8d",
            "contextual_auth_secret_77213",
            "exampleshire_road_token_4418",
        ] {
            assert!(
                !looks_like_placeholder_secret(v),
                "{v} matched on a substring rather than a token"
            );
        }
    }

    /// ⚠️ The two predicates must stay apart. If this ever fails, A1/K6 has
    /// been re-opened: `validate --fix` would overwrite a working credential.
    #[test]
    fn the_strict_predicate_stays_strict() {
        for v in [
            "sk_live_xxxxxxxxxxxxxxxxxxxxxxxxxx",
            "DB_PASSWORD=Tr0ub4dor<3horse",
            "Tr0ub4dor<3horse",
            "postgres://u:pw@db/todos",
        ] {
            assert!(
                !is_placeholder_lenient(v),
                "is_placeholder must NOT claim {v} is safe to overwrite"
            );
        }
    }
}

#[cfg(test)]
mod name_rule_tests {
    use super::*;

    /// ⛔ The gap: `scan` judged values only. `is_sensitive_key` existed and
    /// had one caller, in `diff.rs`, for redaction — the scanner never asked.
    /// `DB_PASSWD=hunter2hunter2hunter2` scanned clean: no provider prefix,
    /// and entropy far below the 4.8 fallback because it repeats.
    #[test]
    fn a_secret_shaped_name_with_a_real_value_is_reported() {
        for (k, v) in [
            ("DB_PASSWD", "hunter2hunter2hunter2"),
            ("ADMIN_PASSWORD", "correct-horse-battery"),
            ("SESSION_SECRET", "keyboardcat-but-longer"),
            ("LEGACY_APIKEY", "abcd1234abcd1234"),
            // ⚠️ A token behind a prefix that says "published" is the clearest
            // finding there is, not an exemption. `PUBLIC` here qualifies
            // nothing — contrast RSA_PUBLIC_KEY in the clean list below.
            ("NEXT_PUBLIC_TOKEN", "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIB"),
        ] {
            assert!(
                name_suggests_secret(k, v),
                "{k}={v} should be reported on the strength of the name"
            );
        }
    }

    /// ⚠️ The half that decides whether this feature is worth having. A name
    /// heuristic that fires on ordinary configuration makes `scan` noise, and
    /// noise is how a scanner gets ignored.
    #[test]
    fn ordinary_configuration_under_a_matching_name_is_not_reported() {
        for (k, v) in [
            // ⛔ A public key is meant to be public. It reaches this function
            // through the `*_KEY` suffix rule in is_sensitive_key.
            (
                "PUBLIC_KEY",
                "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAx7Qw9fKmN2vLpQ",
            ),
            (
                "RSA_PUBLIC_KEY",
                "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAx7Qw",
            ),
            // ⛔ Live in evnx-server/.env.example: reported as a medium
            // severity secret because the name contains TOKENS.
            ("QUOTA_FREE_TOKENS", "2"),
            // the name matches, the value is a flag
            ("AUTH_ENABLED", "true"),
            ("TOKEN_REFRESH", "false"),
            // a duration, not a credential
            ("API_TOKEN_TTL", "86400"),
            // indirection — the secret is wherever this points
            ("DB_PASSWORD", "${POSTGRES_PASSWORD}"),
            ("API_KEY", "$PROD_API_KEY"),
            ("CLIENT_SECRET", "%VAULT_SECRET%"),
            // a path names a file; the key is in the file
            ("PRIVATE_KEY_PATH", "/etc/ssl/private/server.pem"),
            ("TLS_PRIVATE_KEY", "./certs/key.pem"),
            // placeholders, which .env.example is made of
            ("DB_PASSWORD", "your_password_here"),
            ("API_KEY", "changeme"),
            ("SECRET_TOKEN", "xxxxxxxxxxxx"),
            // short enough that no credential is plausible
            ("AUTH_MODE", "jwt"),
        ] {
            assert!(
                !name_suggests_secret(k, v),
                "{k}={v} must NOT be reported — this is ordinary config"
            );
        }
    }

    /// I-287: the name list is a substring match (`AUTH`, `TOKEN`, `SECRET`),
    /// which is right for masking and wrong for a high finding when the value
    /// is plainly an address — reported on a real Next.js `.env`.
    #[test]
    fn t_i287_a_value_that_is_plainly_an_address_is_not_reported() {
        for (k, v) in [
            ("NEXTAUTH_URL", "http://localhost:3000"),
            ("AUTH0_DOMAIN", "myapp.us.auth0.com"),
            ("TOKEN_URL", "https://oauth2.googleapis.com/token"),
            ("OAUTH_CALLBACK_URL", "https://app.company.io/auth/callback"),
            ("AUTH_HOST", "localhost:8080"),
            ("SECRET_MANAGER_REGION", "us-east-1"),
            ("SECRETS_REGION", "europe-west1"),
            ("AUTH_EMAIL", "ops@company.io"),
        ] {
            assert!(
                !name_suggests_secret(k, v),
                "{k}={v} is an address, not a credential"
            );
        }
    }

    /// The half that keeps I-287 safe: a URL whose path or query carries the
    /// secret, and a secret that merely contains dots, are still reported.
    #[test]
    fn t_i287_a_url_that_carries_a_secret_is_still_reported() {
        for (k, v) in [
            (
                "SLACK_WEBHOOK_TOKEN",
                "https://hooks.slack.com/services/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",
            ),
            (
                "DISCORD_WEBHOOK_SECRET",
                "https://discord.com/api/webhooks/1234567890/Ab3dEf9hIj2lMn5pQr8tUv",
            ),
            (
                "AUTH_URL",
                "https://api.company.io/v1?token=abcd1234efgh5678",
            ),
            ("JWT_SECRET", "6e5a1c9f0b2d4e8a7c3f5d1b9e0a2c4d"),
            ("SESSION_SECRET", "Kx9.mQ2.vB7.zR4.pL1"),
            ("ADMIN_PASSWORD", "correct-horse-battery"),
        ] {
            assert!(name_suggests_secret(k, v), "{k}={v} must still be reported");
        }
    }

    /// I-056: `scan --help` lists every name `[scan] disable` takes, so the
    /// list cannot fall behind the rules.
    #[test]
    fn t_i056_help_names_every_rule_disable_takes() {
        let help = crate::docs::SCAN.after_help.replace("\n  ", " ");
        for rule in super::super::rules::builtin_rules() {
            assert!(
                help.contains(&rule.name),
                "{} missing from scan --help",
                rule.name
            );
        }
        for name in crate::core::secretscan::detector::HEURISTIC_NAMES {
            assert!(help.contains(name), "{name} missing from scan --help");
        }
    }

    /// The free-text token path passes an empty key. It must not start
    /// reporting every long word it meets.
    #[test]
    fn an_empty_key_does_not_trigger_the_name_path() {
        assert!(!name_suggests_secret("", "some-ordinary-sentence-fragment"));
    }
}

/// Does the variable's NAME make this value worth reporting?
///
/// ⛔ The scanner used to judge values only — almost. There was a name check
/// inside `HeuristicDetector::scan_kv` with its own hardcoded list of five
/// words, no relation to [`is_sensitive_key`] next door, and no guards at all.
/// So two things were true at once: `DB_PASSWD=hunter2hunter2hunter2` was
/// missed (its list has no `PASSWD`, and the entropy fallback scores a
/// repeating value far below 4.8), and `QUOTA_FREE_TOKENS=2` was reported as
/// a medium-severity secret because the name contains `TOKENS`.
///
/// This is now the one place that decides, and it uses [`is_sensitive_key`] —
/// the list that was already being maintained, for `diff`'s redaction.
///
/// ⚠️ Every exclusion below is a false positive this produced on a real file,
/// not caution for its own sake. `QUOTA_FREE_TOKENS=2` is the one that was
/// live in evnx-server's own `.env.example`.
/// `PUBLIC` or `PUB` immediately qualifying `KEY` in a variable's name:
/// `PUBLIC_KEY`, `RSA_PUBLIC_KEY`, not `NEXT_PUBLIC_TOKEN`. A public key is the
/// one piece of key material meant to be published, so neither the name rule
/// nor the entropy fallback reports it (`g11_*` tests).
pub fn names_a_public_key(key: &str) -> bool {
    let parts: Vec<&str> = key.split('_').collect();
    parts.windows(2).any(|w| {
        (w[0].eq_ignore_ascii_case("public") || w[0].eq_ignore_ascii_case("pub"))
            && w[1].eq_ignore_ascii_case("key")
    })
}

/// A value that is **public by design** (SCAN-FP d, DOGF-1): it ships in every
/// browser that loads the site, so a `*_KEY` name or a `VITE_` prefix must not
/// make it a finding. `scan` and `validate` both ask this one function.
///
/// | Provider | Public here | Still secret |
/// |---|---|---|
/// | Stripe, Clerk | `pk_live_…`, `pk_test_…` | `sk_…`, `rk_…` |
/// | Supabase | `sb_publishable_…`, a JWT whose `role` is `anon` | `sb_secret_…`, `service_role` |
/// | Mapbox | `pk.…` | `sk.…` |
/// | Sentry | a DSN `https://<32 hex>@….sentry.io/<id>` | `sntrys_…`, a DSN with `key:secret@` |
/// | Firebase | `AIza…` under a name with `FIREBASE` and `API_KEY` | service-account JSON |
///
/// Only the value decides, except Firebase: `AIza…` is any Google API key, and
/// only a Firebase web config is published on purpose.
pub fn is_public_by_design(key: &str, v: &str) -> bool {
    let v = v.trim();
    let tail = |p: &str, min: usize, ok: fn(u8) -> bool| {
        v.strip_prefix(p)
            .is_some_and(|rest| rest.len() >= min && rest.bytes().all(ok))
    };
    let upper = key.to_ascii_uppercase();
    ["pk_live_", "pk_test_"]
        .iter()
        .any(|p| tail(p, 10, |b| b.is_ascii_alphanumeric()))
        || tail("sb_publishable_", 10, |b| {
            b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
        })
        || tail("pk.", 20, |b| {
            b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-')
        })
        || is_sentry_dsn(v)
        || (upper.contains("FIREBASE")
            && upper.contains("API_KEY")
            && v.len() == 39
            && tail("AIza", 35, |b| {
                b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
            }))
        || jwt_role(v).as_deref() == Some("anon")
}

/// `https://<32 hex>@<host>.sentry.io/<digits>`. The hex-only key leaves out
/// the old `key:secret@` form, whose second half is a real secret.
fn is_sentry_dsn(v: &str) -> bool {
    let Some((key, rest)) = v.strip_prefix("https://").and_then(|r| r.split_once('@')) else {
        return false;
    };
    let Some((host, project)) = rest.split_once('/') else {
        return false;
    };
    key.len() == 32
        && key.bytes().all(|b| b.is_ascii_hexdigit())
        && (host == "sentry.io" || host.ends_with(".sentry.io"))
        && !project.is_empty()
        && project.bytes().all(|b| b.is_ascii_digit())
}

/// The `role` claim of a JWT, read without checking the signature. Used only to
/// lower a finding for `anon`, so a forged token gains nothing. ⚠️ The decoded
/// payload is never printed or returned: it can carry personal data.
pub fn jwt_role(v: &str) -> Option<String> {
    use base64::Engine;
    let mut parts = v.split('.');
    let (Some(h), Some(payload), Some(_), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    if !h.starts_with("eyJ") {
        return None;
    }
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .ok()?;
    let claims: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    claims.get("role")?.as_str().map(str::to_string)
}

/// `CACHE_KEY=<32, 40 or 64 hex digits>`: a name that ends in `KEY` only
/// because it is a lookup key, holding a digest (SCAN-FP c).
///
/// ⚠️ Deliberately narrow, so no credential name loses its finding:
///
/// * every word before `KEY` must be one of `CACHE`, `ETAG`, `IDEMPOTENCY`
///   (a cache key, an entity tag, a request-dedup key: identifiers). Any
///   other word keeps the name check: `CACHE_API_KEY`, `CACHE_SECRET_KEY`,
///   `API_KEY` and `SIGNING_KEY` are untouched;
/// * the value must be a plain hex digest of an MD5 (32), SHA-1 (40) or
///   SHA-256 (64) length. Any other value under `CACHE_KEY` still reports.
///
/// `HASH_KEY` and `CHECKSUM_KEY` are left out on purpose: "hash key" is as
/// often an HMAC key, and a hex value there can be the secret itself.
fn names_a_cache_digest(key: &str, v: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    let mut words: Vec<&str> = upper.split('_').collect();
    if words.pop() != Some("KEY") || words.is_empty() {
        return false;
    }
    words
        .iter()
        .all(|w| matches!(*w, "CACHE" | "ETAG" | "IDEMPOTENCY"))
        && matches!(v.len(), 32 | 40 | 64)
        && v.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn name_suggests_secret(key: &str, value: &str) -> bool {
    if key.is_empty() || !is_sensitive_key(key) {
        return false;
    }

    // ⚠️ `PUBLIC` immediately qualifying `KEY` — and only that.
    //
    // `PUBLIC_KEY` reaches this function through the `*_KEY` suffix rule in
    // `is_sensitive_key`, and a public key is the one piece of key material
    // meant to be published. Caught by
    // `g11_a_public_prefix_never_invents_a_finding`.
    //
    // ⛔ But NOT every name containing "public". My first attempt excluded
    // those and broke `g11_a_name_only_match_still_carries_the_prefix`:
    // `NEXT_PUBLIC_TOKEN` is the clearest finding there is — a name that says
    // "token" behind a prefix that says "published" — and the scanner
    // deliberately reports it, annotated with the prefix. Adjacency is the
    // distinction: PUBLIC qualifies KEY in `RSA_PUBLIC_KEY`, and qualifies
    // nothing in `NEXT_PUBLIC_TOKEN`.
    if names_a_public_key(key) {
        return false;
    }
    if looks_like_placeholder_secret(value) {
        return false;
    }
    // SCAN-CRC: a classic GitHub token that fails its checksum was never
    // issued, whatever the name says.
    if super::checksum::verdict(value.trim()) == super::checksum::Verdict::Invalid {
        return false;
    }

    let v = value.trim();

    // SCAN-FP (d): public by design, whatever the name says.
    if is_public_by_design(key, v) {
        return false;
    }
    // SCAN-FP (c): an identifier named like a key, not a credential.
    if names_a_cache_digest(key, v) {
        return false;
    }

    //   len >= 8   `AUTH_ENABLED=true`, `QUOTA_FREE_TOKENS=2` — the name
    //              matches and the value is a flag or a count.
    //   not a ref  `PASSWORD=${DB_PASSWORD}`, `%VAULT_SECRET%` — indirection;
    //              the secret is wherever it points, not on this line.
    //   not a path `PRIVATE_KEY_PATH=/etc/ssl/key.pem` names a file. The key
    //              is in the file; this line is a path.
    //   not digits `API_TOKEN_TTL=86400` is a duration.
    let is_ref = v.starts_with('$') || (v.starts_with('%') && v.ends_with('%'));
    let is_path = v.starts_with('/') || v.starts_with("./") || v.starts_with("~/");
    let is_number = v.bytes().all(|b| b.is_ascii_digit());

    v.len() >= 8 && !is_ref && !is_path && !is_number && !plainly_an_address(v)
}

/// A 4 to 7 character value under a strong secret name (WP-13, D5):
/// `PASSWORD=admin`, `API_KEY=abc123`.
///
/// [`name_suggests_secret`] needs 8 characters, because below that the value is
/// more often a flag, a mode or a count than a credential. A short value under
/// one of the six names that mean "credential" and not "something about a
/// credential" is still worth a look, at `Low` confidence. Not a placeholder,
/// a number, a path, a reference, an address, a boolean or a dummy word.
pub fn short_secret_value(key: &str, value: &str) -> bool {
    const NAMES: [&str; 6] = [
        "PASSWORD",
        "PASSWD",
        "SECRET",
        "TOKEN",
        "API_KEY",
        "PRIVATE_KEY",
    ];
    // A word that is a setting, not a secret: `SECRET_MODE=local`.
    const NOT_SECRETS: [&str; 22] = [
        "true", "false", "none", "null", "nil", "yes", "no", "on", "off", "test", "demo", "dummy",
        "fake", "local", "basic", "bearer", "empty", "unset", "todo", "tbd", "enabled", "disabled",
    ];
    let v = value.trim();
    if !(4..=7).contains(&v.len()) || key.is_empty() {
        return false;
    }
    let upper = key.to_ascii_uppercase();
    if !NAMES.iter().any(|n| upper.contains(n)) || names_a_public_key(key) {
        return false;
    }
    if is_public_by_design(key, v) || names_a_cache_digest(key, v) {
        return false;
    }
    let lower = v.to_ascii_lowercase();
    let is_ref = v.starts_with('$') || (v.starts_with('%') && v.ends_with('%'));
    let is_path = v.starts_with('/') || v.starts_with("./") || v.starts_with("~/");
    let is_number = v.bytes().all(|b| b.is_ascii_digit());
    let is_dummy = NOT_SECRETS.contains(&lower.as_str())
        || lower.contains("change")
        || lower.contains("example")
        || lower.contains("xxx")
        || lower.contains("***")
        || lower.starts_with("<")
        || lower.starts_with('{')
        || lower.starts_with("your");
    !(is_ref
        || is_path
        || is_number
        || is_dummy
        || looks_like_placeholder_secret(v)
        || crate::core::classify::is_stand_in(v)
        || plainly_an_address(v))
}

/// `NEXTAUTH_URL=http://localhost:3000`, `AUTH0_DOMAIN=myapp.us.auth0.com`,
/// `SECRET_MANAGER_REGION=us-east-1`: the name matched (`AUTH`, `SECRET`) and
/// the value is an address (I-287).
///
/// ⚠️ The name list stays a substring match on purpose — for masking a false
/// hit only hides a value. For `scan` a false hit is a **high finding**, so the
/// value gets a look before the name alone can raise one.
///
/// ⛔ Narrow, because a miss prints nothing. A URL counts only with no
/// password, no query or fragment, and no path segment that could be a token:
/// a Slack or Discord webhook URL **is** the secret, and its secret is a long
/// path segment. A host counts only in lower case with an alphabetic top-level
/// label, so a dotted mixed-case secret is not one.
fn plainly_an_address(v: &str) -> bool {
    if let Some((scheme, rest)) = v.split_once("://") {
        let scheme_ok = !scheme.is_empty()
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'));
        if !scheme_ok
            || crate::core::classify::url_password(v).is_some()
            || rest.contains(['?', '#'])
        {
            return false;
        }
        let path = rest.split_once('/').map_or("", |(_, p)| p);
        let could_be_a_token = |seg: &str| {
            seg.len() >= 20
                || (seg.len() >= 12
                    && seg.bytes().any(|b| b.is_ascii_digit())
                    && seg.bytes().any(|b| b.is_ascii_alphabetic()))
        };
        return !path.split('/').any(could_be_a_token);
    }
    is_host(v) || is_cloud_region(v) || is_email(v)
}

/// `localhost`, `db.internal:5432`, `myapp.us.auth0.com`, `10.0.0.1`.
fn is_host(v: &str) -> bool {
    let host = v
        .rsplit_once(':')
        .filter(|(_, port)| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()))
        .map_or(v, |(h, _)| h);
    if host == "localhost" {
        return true;
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() == 4 && labels.iter().all(|l| l.parse::<u8>().is_ok()) {
        return true;
    }
    labels.len() >= 2
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && l.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        && labels
            .last()
            .is_some_and(|tld| tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_lowercase()))
}

/// `us-east-1`, `europe-west1`, `ap-southeast-2` — AWS and Google Cloud region
/// names, by their prefixes, so `pass-word-12` is not one.
fn is_cloud_region(v: &str) -> bool {
    static REGION: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    REGION
        .get_or_init(|| {
            Regex::new(
                r"^(?:us|eu|ap|sa|ca|me|af|il|mx|cn|europe|asia|australia|northamerica|southamerica|africa)(?:-[a-z]+)*-(?:[a-z]+)?[0-9]{1,2}$",
            )
            .expect("the region pattern compiles")
        })
        .is_match(v)
}

/// `ops@company.io`.
fn is_email(v: &str) -> bool {
    let Some((local, domain)) = v.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && local
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_+%".contains(&b))
        && is_host(&domain.to_ascii_lowercase())
        && !domain.contains(':')
}

/// Would a human call this finding obvious noise?
///
/// ⛔ **Deliberately looser than [`is_placeholder_lenient`], and deliberately
/// separate from the strict check.** They answer different questions and must
/// not be merged.
///
/// * The strict check, `classify::is_placeholder(key, v, Strictness::Strict)`
///   (`validate::policy::is_placeholder`), answers *"is this value safe to
///   OVERWRITE?"* for `validate --fix`. A false positive there destroys a working credential,
///   which is finding A1/K6 — the patterns were anchored in #121 precisely to
///   stop `DB_PASSWORD=Tr0ub4dor<3horse` being replaced on the strength of a
///   `<`.
/// * This answers *"did the user ask to hide findings like this?"* for
///   `scan --ignore-placeholders`. A false positive here hides one line of
///   output that was explicitly asked to be hidden.
///
/// Sharing one function made the strict answer win, and `--ignore-placeholders`
/// became inert: a detector fires on `sk_live_xxxxxxxxxxxxxxxxxxxxxxxx`, but
/// `is_placeholder_lenient` only recognises a value that *is* a placeholder, never one
/// that *contains* one, so the flag could never suppress anything a detector
/// had flagged. Measured before the fix: identical findings with and without
/// the flag.
///
/// ⚠️ **Never call this from `validate --fix` or `fixer.rs`.** Doing so
/// re-opens A1 by a third route.
///
/// Matching is on whole tokens, not bare substrings — `latest` must not match
/// on `test`, and `contextual` must not match on `test` either.
pub fn looks_like_placeholder_secret(value: &str) -> bool {
    if is_placeholder_lenient(value) {
        return true;
    }

    let lower = value.trim().to_lowercase();
    if lower.is_empty() {
        return true;
    }

    const MARKERS: &[&str] = &[
        "example",
        "placeholder",
        "changeme",
        "change_me",
        "replace_me",
        "replaceme",
        "dummy",
        "fake",
        "sample",
        "redacted",
        "todo",
        "notreal",
        "not_real",
        "yourkey",
        "your_key",
        "your_api_key",
        "your_secret",
        "your_token",
        "insert",
        "fixme",
        "xxxxx",
    ];

    // Token-wise: split on anything that is not a letter or digit, so
    // `sk_live_EXAMPLE_KEY` yields ["sk","live","example","key"] and `latest`
    // stays one token that no marker equals.
    let tokens: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();

    // A token matches a marker exactly, or is a marker followed only by
    // digits (`example123`). ⚠️ NOT `starts_with` alone — that made
    // `exampleshire_road_token_4418` a placeholder, which is the same
    // substring mistake this function exists to avoid. Caught by its own test.
    let token_is_marker = |t: &str| {
        MARKERS.iter().any(|m| {
            t == *m
                || t.strip_prefix(m).is_some_and(|rest| {
                    !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
                })
        })
    };
    if tokens.iter().any(|t| token_is_marker(t)) {
        return true;
    }

    // A run of four or more identical characters is how a value gets redacted
    // by hand: sk_live_xxxxxxxx, ghp_0000…, AKIA****.
    let bytes = lower.as_bytes();
    let mut run = 1usize;
    for i in 1..bytes.len() {
        if bytes[i] == bytes[i - 1] {
            run += 1;
            if run >= 4 {
                return true;
            }
        } else {
            run = 1;
        }
    }

    false
}

/// The Lenient secret-name rule. Defined in `core::classify` with the Strict
/// one (F6, DEC-G14); kept here because scan's detectors call it by this name.
#[must_use]
pub fn is_sensitive_key(key: &str) -> bool {
    crate::core::classify::is_secret_name(key, crate::core::classify::Strictness::Lenient)
}

/// Detect if a value matches any secret pattern
///
/// Returns (pattern_name, confidence) if a match is found
/// The two checks that are **not** patterns.
///
/// ⚠️ Everything recognisable from the value alone now lives in
/// [`builtin_rules`](super::rules::builtin_rules) and runs through `PatternSet`. What is left cannot:
///
/// * **AWS secret access key** has no distinctive prefix — its shape is just 40
///   base64 characters — so it is gated on the variable's *name* containing AWS
///   and on entropy. As a bare pattern it matched any 40-character token.
///
///   The gate used to read `contains("AWS") || contains("SECRET")`, and a Stripe
///   key is 40-ish base64 characters inside `STRIPE_SECRET_KEY`, so it was
///   reported as an AWS key with a link to the IAM console. The `||` was the bug;
///   the other half of the fix is that this runs *after* every rule that can
///   name the provider, which `ScanRunner::best` now enforces by ranking a
///   remediation URL above one without.
///
/// * **Generic high entropy** is a last resort with no URL and low confidence.
///
/// ⚠️ Neither is offered to `scan_line`. An entropy threshold over whole lines
/// would flag every minified bundle and every base64 blob in a lockfile.
/// The entropy a value must exceed, in bits per character, to be reported by
/// the generic fallback or the AWS secret-key check (C4, RM-53).
///
/// ⚠️ Measured, not guessed: `docs/scan-thresholds.md`, from
/// `scripts/measure-entropy.py` over `tests/fixtures/entropy/`, and pinned by
/// `tests/scan_entropy.rs`. It was 4.8 (4.5 for AWS), which reported 2–4% of
/// random 32-character keys: a random string's entropy is capped by its length
/// (log2 of it), so 4.8 was out of reach for most of them. At 4.3, with
/// [`looks_like_key_material`], 95% or more of 32-character and every 40+
/// character key is reported, and none of the hashes, SHAs, UUIDs or source
/// tokens in the corpus.
pub const ENTROPY_MIN: f64 = 4.3;

/// The shortest value the generic fallback judges, in characters (C4). The
/// token cut-off in `engine::extract_tokens` (more than 20 bytes) is below it,
/// so it changes no result; measured with the same corpus.
pub const ENTROPY_MIN_LEN: usize = 32;

/// What a key the generic fallback is for looks like: base64 or URL-safe
/// base64 characters only, and not an SRI hash (C4).
///
/// ⚠️ Measured: long tokens from real source code (`a.b(&c)`, paths, JSX)
/// scored over the threshold 2–5% of the time, and every one carried `.`,
/// `(`, `&`, `<` or similar; only 2 of 207 passed this filter. A password with
/// punctuation is caught by its variable's name, not by this fallback.
/// `sha256-` / `sha384-` / `sha512-` hashes are npm's integrity strings:
/// random-looking, public by design, and hundreds per lockfile.
pub fn looks_like_key_material(value: &str) -> bool {
    value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "+/=_-".contains(c))
        && !["sha256-", "sha384-", "sha512-", "sha1-"]
            .iter()
            .any(|p| value.starts_with(p))
}

pub fn detect_heuristic(value: &str, key: &str) -> Option<(String, Confidence, Option<String>)> {
    if is_placeholder_lenient(value) {
        return None;
    }
    // SCAN-CRC: a classic GitHub token with a failing checksum is not a token.
    if super::checksum::verdict(value.trim()) == super::checksum::Verdict::Invalid {
        return None;
    }

    if AWS_SECRET_KEY.is_match(value) && key.to_uppercase().contains("AWS") {
        let entropy = calculate_entropy(value);
        if entropy > ENTROPY_MIN {
            return Some((
                "AWS Secret Access Key".to_string(),
                Confidence::Medium,
                Some("https://console.aws.amazon.com/iam".to_string()),
            ));
        }
    }

    // ⚠️ A base64 public key (`PUBLIC_KEY=MIIBIjAN…`) clears the measured
    // threshold, as random data does. The name is what says it is public.
    if value.chars().count() >= ENTROPY_MIN_LEN
        && looks_like_key_material(value)
        && !names_a_public_key(key)
        // Public by design (SCAN-FP d, DOGF-1).
        && !is_public_by_design(key, value)
    {
        let entropy = calculate_entropy(value);
        if entropy > ENTROPY_MIN {
            return Some((
                "High-entropy string (possible secret)".to_string(),
                Confidence::Low,
                None,
            ));
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DOGF-1: the public-by-design table, each shape beside its secret twin.
    #[test]
    fn dogf1_public_by_design_table() {
        use base64::Engine;
        let enc = |s: &str| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(s);
        let jwt = |role: &str| {
            format!(
                "eyJhbGciOiJIUzI1NiJ9.{}.sig",
                enc(&format!(r#"{{"role":"{role}"}}"#))
            )
        };
        let dsn = "https://0123456789abcdef0123456789abcdef@o1.ingest.sentry.io/42";
        let firebase = "AIzaSyA1b2C3d4E5f6G7h8I9j0KlMnOpQrStUvW";
        for (key, value, public) in [
            ("K", "pk_live_51AbCdEfGhIjKl".to_string(), true),
            ("K", ["sk", "_live_51AbCdEfGhIjKl"].concat(), false),
            ("K", "sb_publishable_abcdefghijkl".into(), true),
            ("K", ["sb_", "secret_abcdefghijkl"].concat(), false),
            ("K", "pk.eyJ1IjoiZXhhbXBsZSJ9.abcdef".into(), true),
            ("K", ["sk", ".eyJ1IjoiZXhhbXBsZSJ9.abcdef"].concat(), false),
            ("K", dsn.into(), true),
            (
                "K",
                dsn.replace("0123456789abcdef0123456789abcdef@", "0123:abcd@"),
                false,
            ),
            ("K", dsn.replace("sentry.io", "sentry.io.evil.com"), false),
            ("VITE_FIREBASE_API_KEY", firebase.into(), true),
            ("GOOGLE_API_KEY", firebase.into(), false),
            ("K", jwt("anon"), true),
            ("K", jwt("service_role"), false),
            ("K", "eyJhbGciOiJIUzI1NiJ9.not-base64!.sig".into(), false),
        ] {
            assert_eq!(is_public_by_design(key, &value), public, "{key}={value}");
        }
    }

    /// C4 step 0: entropy is per character. A non-ASCII string and an ASCII
    /// one with the same distribution of characters score the same.
    #[test]
    fn entropy_counts_characters_not_bytes() {
        let ascii = calculate_entropy("abcdabcdab");
        let multibyte = calculate_entropy("éßøλéßøλéß");
        assert!((ascii - multibyte).abs() < 1e-12, "{ascii} vs {multibyte}");
        // Four equally likely symbols: exactly 2 bits.
        assert!((calculate_entropy("éßøλ") - 2.0).abs() < 1e-12);
    }

    #[test]
    fn test_entropy() {
        // Low entropy
        assert!(calculate_entropy("aaaaaaa") < 1.0);

        // High entropy
        assert!(calculate_entropy("aB3$xY9!zQ2#mK7") > 3.5);

        // Random base64-like
        let random = "a1b2c3d4e5f6g7h8i9j0k1l2m3n4o5p6q7r8s9t0";
        assert!(calculate_entropy(random) > 3.0);
    }

    #[test]
    fn test_is_placeholder() {
        assert!(is_placeholder_lenient("YOUR_KEY_HERE"));
        assert!(is_placeholder_lenient("sk_test_CHANGE_ME"));
        assert!(is_placeholder_lenient("AKIAIOSFODNN7EXAMPLE"));
        assert!(!is_placeholder_lenient("sk_live_51HrealkeystuffABC123"));
        assert!(!is_placeholder_lenient("postgresql://localhost:5432/db"));
    }

    /// The heuristics keep their own test, because they are what is left.
    #[test]
    fn heuristics_need_the_variable_name() {
        // 40 base64 characters is only an AWS secret when the name says AWS.
        // ⚠️ Not AWS's documented sample key: it contains "EXAMPLE", which
        // `is_placeholder` rejects before any check runs, so a test using it
        // would pass for the wrong reason.
        let aws = "wJ9lrXUtnFEMI/K7MDzNG/bPxRfiCY4tQm8vHs2K";
        assert!(detect_heuristic(aws, "AWS_SECRET_ACCESS_KEY").is_some());
        let under_other_name = detect_heuristic(aws, "SOME_BLOB");
        assert!(
            under_other_name.is_none()
                || under_other_name
                    .as_ref()
                    .unwrap()
                    .0
                    .starts_with("High-entropy"),
            "without an AWS name it is at most a high-entropy string"
        );

        assert!(detect_heuristic("localhost", "DATABASE_HOST").is_none());
    }

    #[test]
    fn test_sensitive_detection() {
        assert!(is_sensitive_key("DB_PASSWORD"));
        assert!(is_sensitive_key("api_key"));
        assert!(!is_sensitive_key("APP_NAME"));
        assert!(!is_sensitive_key("DEBUG_MODE"));

        // ⛔ S2: every one of these was "not sensitive", so
        // `diff --show-values` printed them in full.
        for key in [
            "STRIPE_KEY",
            "ENCRYPTION_KEY",
            "SIGNING_KEY",
            "stripe_key",
            "KEY",
        ] {
            assert!(is_sensitive_key(key), "{key} is not treated as sensitive");
        }

        // ⚠️ Deliberately broader than the Strict level `validate` uses, which
        // excludes `SECRET_KEY_ROTATION_DAYS` as "a number, not a secret".
        // That exclusion is right for *demanding a strong value* and wrong for
        // *deciding what to print*: masking a rotation interval costs a line of
        // information, printing a signing key costs the key.
        assert!(is_sensitive_key("SECRET_KEY_ROTATION_DAYS"));

        // ⚠️ Every key the published guide lists as redacted. Three of these
        // were raw: the docs promised what the patterns did not deliver.
        for key in ["ADMIN_PWD", "AWS_ACCESS_KEY", "STRIPE_APIKEY"] {
            assert!(
                is_sensitive_key(key),
                "{key} is documented as redacted but is not treated as sensitive"
            );
        }

        // Still not everything. A name with no credential word in it stays out
        // — which is why bare `KEY` is a *suffix* rule and not a substring one.
        assert!(!is_sensitive_key("KEYBOARD_LAYOUT"));
        assert!(!is_sensitive_key("MONKEY"));
        assert!(!is_sensitive_key("DONKEY_COUNT"));
    }

    // Named for what it covers rather than `tests` again — a `mod tests` inside
    // `mod tests` says nothing about its contents and reads as a mistake.
    mod placeholder_patterns {
        use super::*;

        #[test]
        fn test_is_placeholder_patterns() {
            // Base word + digits
            assert!(is_placeholder_lenient("example"));
            assert!(is_placeholder_lenient("example1"));
            assert!(is_placeholder_lenient("example123")); // ✅ This was failing
            assert!(is_placeholder_lenient("example_value"));

            assert!(is_placeholder_lenient("test"));
            assert!(is_placeholder_lenient("test123"));
            assert!(is_placeholder_lenient("test_key"));

            assert!(is_placeholder_lenient("dev"));
            assert!(is_placeholder_lenient("dev123"));
            assert!(is_placeholder_lenient("dev_key"));

            // your_* patterns
            assert!(is_placeholder_lenient("your_key"));
            assert!(is_placeholder_lenient("your_api_key_here"));
            assert!(is_placeholder_lenient("your-secret"));

            // Repeated characters
            assert!(is_placeholder_lenient("xxx"));
            assert!(is_placeholder_lenient("*****"));
            assert!(is_placeholder_lenient("####"));

            // Simple alphanumeric placeholders
            assert!(is_placeholder_lenient("abc123"));
            assert!(is_placeholder_lenient("xyz789"));

            // NOT placeholders (real secrets should not match)
            assert!(!is_placeholder_lenient("AKIA1234567890EXAMPLE"));
            assert!(!is_placeholder_lenient("ghp_xxxxxxxxxxxxxxxxxxxx"));
            assert!(!is_placeholder_lenient("sk_live_abc123def456ghi789"));
            assert!(!is_placeholder_lenient("My$ecureP@ssw0rd!"));
            assert!(!is_placeholder_lenient("production_api_key_2024"));
        }
    }
}
