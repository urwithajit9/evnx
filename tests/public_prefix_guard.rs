//! F14-5: a secret under a browser-exposed prefix (`VITE_`, `NEXT_PUBLIC_`,
//! `REACT_APP_`, `EXPO_PUBLIC_`) is worse than the same secret on a server:
//! `scan` raises its severity and `validate` fails it, and both say the value
//! ships in the browser bundle.

mod support;

use support::{Project, run};

/// A Stripe-shaped live key, built at run time so no literal sits in the source.
fn stripe_key() -> String {
    ["sk", "_live_", "51Habcdefghijklmnop", "qrstuvwxyz123456"].concat()
}

fn json(p: &Project, args: &[&str]) -> serde_json::Value {
    let out = run(p.path(), args);
    serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", out.stdout))
}

fn rank(s: &str) -> u8 {
    match s {
        "low" => 0,
        "medium" => 1,
        "high" => 2,
        "critical" => 3,
        other => panic!("severity {other}"),
    }
}

/// A GitHub-token-shaped value (severity `high` on a server), with a valid
/// checksum: one that fails it is not a finding.
fn github_token() -> String {
    ["gh", "p_", "aB3dE5gH7jK9mN1pQ3sT5vX7zA9cD12smxdQ"].concat()
}

fn scan_severity(prefix: &str) -> u8 {
    let p = Project::new().env(&format!("{prefix}GITHUB_TOKEN={}\n", github_token()));
    let doc = json(&p, &["scan", ".env", "--format", "json"]);
    let found = doc["findings"].as_array().expect("findings");
    assert_eq!(found.len(), 1, "{doc:#}");
    rank(found[0]["severity"].as_str().unwrap())
}

#[test]
fn scan_raises_severity_under_every_public_prefix() {
    let base = scan_severity("");
    for prefix in ["VITE_", "NEXT_PUBLIC_", "REACT_APP_", "EXPO_PUBLIC_"] {
        let got = scan_severity(prefix);
        assert!(got > base, "{prefix}: {got} vs {base}");
    }
}

#[test]
fn scan_says_the_value_is_in_the_browser_bundle() {
    let p = Project::new().env(&format!("VITE_STRIPE_SECRET_KEY={}\n", stripe_key()));
    run(p.path(), &["scan", ".env", "--no-color"])
        .assert_contains("inlined into the client bundle");
}

#[test]
fn validate_fails_a_secret_under_a_public_prefix() {
    for prefix in ["VITE_", "NEXT_PUBLIC_", "REACT_APP_", "EXPO_PUBLIC_"] {
        let name = format!("{prefix}STRIPE_KEY");
        let p = Project::new()
            .env(&format!("{name}={}\n", stripe_key()))
            .example(&format!("{name}=\n"));
        let doc = json(&p, &["validate", "--format", "json"]);
        let hits: Vec<_> = doc["issues"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["type"] == "public_secret")
            .collect();
        assert_eq!(hits.len(), 1, "{prefix}: {doc:#}");
        assert_eq!(hits[0]["severity"], "error");
        let msg = hits[0]["message"].as_str().unwrap();
        assert!(
            msg.contains("browser bundle") && msg.contains(prefix),
            "{msg}"
        );
        let fix = hits[0]["suggestion"].as_str().unwrap();
        assert!(!msg.contains("  ") && !fix.contains("  "), "{msg}\n{fix}");
        assert!(
            !msg.contains(&stripe_key()),
            "the value must not be printed"
        );
    }
}

#[test]
fn validate_leaves_a_public_value_and_an_unprefixed_secret_alone() {
    let p = Project::new()
        .env(&format!(
            "VITE_API_URL=https://api.example.com\nSTRIPE_KEY={}\n",
            stripe_key()
        ))
        .example("VITE_API_URL=\nSTRIPE_KEY=\n");
    run(p.path(), &["validate", "--format", "json"]).assert_not_contains("public_secret");
}

#[test]
fn public_secret_can_be_ignored() {
    let p = Project::new()
        .env(&format!("VITE_STRIPE_KEY={}\n", stripe_key()))
        .example("VITE_STRIPE_KEY=\n");
    run(
        p.path(),
        &["validate", "--ignore", "public_secret", "--format", "json"],
    )
    .assert_not_contains("public_secret");
}

fn public_secret_issues(env: &str) -> Vec<serde_json::Value> {
    let example: String = env
        .lines()
        .map(|l| format!("{}=\n", l.split('=').next().unwrap()))
        .collect();
    let p = Project::new().env(env).example(&example);
    let doc = json(&p, &["validate", "--format", "json"]);
    doc["issues"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["type"] == "public_secret" || i["type"] == "public_secret_name")
        .cloned()
        .collect()
}

#[test]
fn validate_warns_on_a_secret_name_under_a_public_prefix_whatever_the_value() {
    for (line, prefix, tool) in [
        (
            "NEXT_PUBLIC_API_SECRET=changeme123",
            "NEXT_PUBLIC_",
            "Next.js",
        ),
        ("VITE_STRIPE_SECRET_KEY=test", "VITE_", "Vite"),
        (
            "PUBLIC_DB_PASSWORD=hunter2",
            "PUBLIC_",
            "SvelteKit or Astro",
        ),
        ("REACT_APP_AUTH_TOKEN=", "REACT_APP_", "Create React App"),
        ("EXPO_PUBLIC_PRIVATE_THING=qq9value", "EXPO_PUBLIC_", "Expo"),
    ] {
        let hits = public_secret_issues(&format!("{line}\n"));
        assert_eq!(hits.len(), 1, "{line}: {hits:#?}");
        assert_eq!(hits[0]["severity"], "warning", "{line}");
        let msg = hits[0]["message"].as_str().unwrap();
        assert!(
            msg.contains(prefix) && msg.contains(tool) && msg.contains("browser bundle"),
            "{msg}"
        );
        let value = line.split_once('=').unwrap().1;
        assert!(value.is_empty() || !msg.contains(value), "{msg}");
    }
}

#[test]
fn a_public_name_that_is_not_secret_like_gets_no_warning() {
    for line in [
        "NEXT_PUBLIC_API_URL=https://x",
        "VITE_STRIPE_PUBLISHABLE_KEY=pk_test_abc",
        "PUBLIC_KEY=abc",
        "NEXT_PUBLIC_SUPABASE_ANON_KEY=abc",
    ] {
        assert!(
            public_secret_issues(&format!("{line}\n")).is_empty(),
            "{line}"
        );
    }
}

#[test]
fn a_real_looking_secret_under_a_public_prefix_is_one_error_not_also_a_warning() {
    let hits = public_secret_issues(&format!("VITE_STRIPE_KEY={}\n", stripe_key()));
    assert_eq!(hits.len(), 1, "{hits:#?}");
    assert_eq!(hits[0]["severity"], "error");
    let hits = public_secret_issues(&format!("VITE_STRIPE_SECRET_KEY={}\n", stripe_key()));
    assert_eq!(hits.len(), 1, "{hits:#?}");
    assert_eq!(hits[0]["severity"], "error");
}

/// The name warning has its own type, so turning it off leaves the error for a
/// real-looking secret value in place.
#[test]
fn ignoring_the_name_warning_keeps_the_value_error() {
    let p = Project::new()
        .env(&format!(
            "NEXT_PUBLIC_STRIPE_SECRET_KEY={}\nVITE_API_SECRET=changeme123\n",
            stripe_key()
        ))
        .example("NEXT_PUBLIC_STRIPE_SECRET_KEY=\nVITE_API_SECRET=\n");
    let doc = json(&p, &["validate", "--format", "json"]);
    let types: Vec<(String, String)> = doc["issues"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["type"].as_str().unwrap().starts_with("public_secret"))
        .map(|i| {
            (
                i["type"].as_str().unwrap().to_string(),
                i["severity"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert!(
        types.contains(&("public_secret".into(), "error".into()))
            && types.contains(&("public_secret_name".into(), "warning".into())),
        "{types:?}"
    );
    let doc = json(
        &p,
        &[
            "validate",
            "--ignore",
            "public_secret_name",
            "--format",
            "json",
        ],
    );
    let issues = doc["issues"].as_array().unwrap();
    assert!(
        issues.iter().any(|i| i["type"] == "public_secret"),
        "{issues:#?}"
    );
    assert!(
        !issues.iter().any(|i| i["type"] == "public_secret_name"),
        "{issues:#?}"
    );
    let doc = json(
        &p,
        &["validate", "--ignore", "public_secret", "--format", "json"],
    );
    let issues = doc["issues"].as_array().unwrap();
    assert!(
        issues.iter().any(|i| i["type"] == "public_secret_name")
            && !issues.iter().any(|i| i["type"] == "public_secret"),
        "{issues:#?}"
    );
}

/// A URL, an endpoint or a switch named after a token is not a secret.
#[test]
fn a_url_or_a_switch_named_after_a_secret_word_gets_no_warning() {
    for line in [
        "REACT_APP_TOKEN_URL=https://auth.example.com/token",
        "VITE_OIDC_TOKEN_ENDPOINT=https://auth.example.com/token",
        "NEXT_PUBLIC_SECRET_MANAGER_URI=https://x",
        "EXPO_PUBLIC_PRIVATE_MODE=false",
        "VITE_TOKEN_REFRESH_ENABLED=true",
    ] {
        assert!(
            public_secret_issues(&format!("{line}\n")).is_empty(),
            "{line}"
        );
    }
}

// ── DOGF-1/2: public-by-design values, and the contract's `secret` ──────────

/// A Supabase-style JWT with this `role`, built at run time.
fn jwt(role: &str) -> String {
    use base64::Engine;
    let enc = |s: &str| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(s);
    format!(
        "{}.{}.c2lnbmF0dXJlX3NpZ25hdHVyZV9zaWduYXR1cmVfeHg",
        enc(r#"{"alg":"HS256","typ":"JWT"}"#),
        enc(&format!(
            r#"{{"iss":"supabase","role":"{role}","exp":2000000000}}"#
        ))
    )
}

fn sb(kind: &str) -> String {
    ["sb_", kind, "_Q2xpZW50S2V5X2Zvcl90ZXN0aW5nX29ubHk"].concat()
}

/// The issues of one type for a one-line `.env` and an optional contract.
fn issues_of(env: &str, toml: Option<&str>, kind: &str) -> Vec<serde_json::Value> {
    let name = env.split('=').next().unwrap();
    let mut p = Project::new()
        .env(&format!("{env}\n"))
        .example(&format!("{name}=\n"));
    if let Some(t) = toml {
        p = p.toml(t);
    }
    json(&p, &["validate", "--format", "json"])["issues"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["type"] == kind)
        .cloned()
        .collect()
}

#[test]
fn dogf1_public_by_design_values_pass_under_a_public_prefix() {
    for env in [
        format!("VITE_SUPABASE_PUBLISHABLE_KEY={}", sb("publishable")),
        format!("VITE_SUPABASE_ANON_KEY={}", jwt("anon")),
        format!("VITE_SUPABASE_KEY={}", jwt("anon")),
        "VITE_STRIPE_KEY=pk_test_51AbCdEfGhIjKlMnOpQrStUv".into(),
        "VITE_CLERK_PUBLISHABLE_KEY=pk_test_Y2xlcmsuZXhhbXBsZS5jb20kAAAAAAAAAAAA".into(),
        // Split: GitHub push protection blocks a whole Mapbox token, even a fake one.
        [
            "VITE_MAPBOX_TOKEN=pk",
            ".eyJ1IjoiZXhhbXBsZSIsImEiOiJja2V4YW1wbGUxMjM0NTY3ODkwIn0",
            ".abcdefghijklmnopqrstuv",
        ]
        .concat(),
        "VITE_SENTRY_DSN=https://0123456789abcdef0123456789abcdef@o123456.ingest.sentry.io/4504"
            .into(),
        "VITE_FIREBASE_API_KEY=AIzaSyA1b2C3d4E5f6G7h8I9j0KlMnOpQrStUvW".into(),
    ] {
        assert!(
            public_secret_issues(&format!("{env}\n")).is_empty(),
            "{env}"
        );
        let p = Project::new().env(&format!("{env}\n"));
        let doc = json(&p, &["scan", ".env", "--format", "json"]);
        assert!(
            doc["findings"].as_array().unwrap().is_empty(),
            "{env}: {doc:#}"
        );
    }
}

#[test]
fn dogf1_their_secret_twins_still_fail() {
    for env in [
        format!("VITE_SUPABASE_KEY={}", sb("secret")),
        format!("VITE_SUPABASE_ANON_KEY={}", jwt("service_role")),
        ["VITE_STRIPE_KEY=sk", "_test_51AbCdEfGhIjKlMnOpQrStUv"].concat(),
    ] {
        let hits = issues_of(&env, None, "public_secret");
        assert_eq!(hits.len(), 1, "{env}: {hits:#?}");
        assert_eq!(hits[0]["severity"], "error");
    }
}

#[test]
fn dogf1_a_secret_under_a_publishable_name_says_so() {
    let env = format!("VITE_SUPABASE_PUBLISHABLE_KEY={}", sb("secret"));
    let hits = issues_of(&env, None, "public_secret");
    let msg = hits[0]["message"].as_str().unwrap();
    assert!(msg.contains("publishable name"), "{msg}");
    assert!(
        !msg.contains(&sb("secret")),
        "the value must not be printed"
    );
}

#[test]
fn dogf2_the_contract_secret_wins() {
    let decl = |v: bool| format!("[vars.VITE_SUPABASE_PUBLISHABLE_KEY]\nsecret = {v}\n");
    let publishable = format!("VITE_SUPABASE_PUBLISHABLE_KEY={}", sb("publishable"));
    let secret = format!("VITE_SUPABASE_PUBLISHABLE_KEY={}", sb("secret"));

    // secret = false, public value: nothing at all.
    for kind in [
        "public_secret",
        "public_secret_name",
        "contract_secret_mismatch",
    ] {
        assert!(
            issues_of(&publishable, Some(&decl(false)), kind).is_empty(),
            "{kind}"
        );
    }
    // secret = false, secret value: one warning, not silence and not an error.
    assert!(issues_of(&secret, Some(&decl(false)), "public_secret").is_empty());
    let hits = issues_of(&secret, Some(&decl(false)), "contract_secret_mismatch");
    assert_eq!(hits.len(), 1, "{hits:#?}");
    assert_eq!(hits[0]["severity"], "warning");
    // secret = true, public value: the user said secret, so shipping it fails.
    let hits = issues_of(&publishable, Some(&decl(true)), "public_secret");
    assert_eq!(hits.len(), 1, "{hits:#?}");
    assert_eq!(hits[0]["severity"], "error");
}
