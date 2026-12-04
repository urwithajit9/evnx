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
        .filter(|i| i["type"] == "public_secret")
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
            "SvelteKit and Astro",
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
