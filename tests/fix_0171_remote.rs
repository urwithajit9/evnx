//! 0.17.1: fixes to `cloud`, `vault`, `auth`, `platform` and `migrate`.
#![cfg(all(unix, feature = "cloud", feature = "net", feature = "migrate"))]

mod support;

use evnx_crypto::{
    VaultKey, b64_encode, derive_master_key, encrypt_private_key, generate_keypair, generate_salt,
    salt_to_base64, wrap_vault_key_with_master_key,
};
use mockito::{Matcher, Server, ServerGuard};
use serde_json::{Value, json};
use support::cloud::signed_in;
use support::stub::write_stub;
use support::{Output, Project, run_with};

const PASSWORD: &str = "correct horse battery staple";
const VAULT_ID: &str = "22222222-2222-2222-2222-222222222222";

/// A server with one vault, `app/development`, at version 2 with keys A and B.
fn cloud_server() -> ServerGuard {
    let salt = generate_salt();
    let master = derive_master_key(PASSWORD.as_bytes(), &salt).unwrap();
    let sealed = encrypt_private_key(&generate_keypair(), &master)
        .unwrap()
        .to_base64();
    let wrapped = wrap_vault_key_with_master_key(&VaultKey::generate(), &master).unwrap();
    let mut s = Server::new();
    let version = format!("/api/v1/vaults/{VAULT_ID}/versions");
    for (path, body) in [
        (
            "/api/v1/auth/me".to_string(),
            json!({"user_id":"u-me","email":"me@example.com","email_verified":true,"argon2_salt":salt_to_base64(&salt),
                "encrypted_private_key":sealed,"totp_enabled":false,"has_mlkem_key":true}),
        ),
        (
            "/api/v1/vaults".to_string(),
            json!({"vaults":[{"id":VAULT_ID,"name":"app","environment":"development",
                "role":"owner","version_count":2,"updated_at":"2026-10-20T09:00:00Z"}]}),
        ),
        (format!("{version}/latest"), json!({"version_num":2})),
        (
            version.clone(),
            json!({"versions":[{"version_num":2,"key_count":2,"key_names":["A","B"],
                "blob_hash":"h","blob_size_bytes":40,"pushed_by":"u-me",
                "pushed_at":"2026-10-21T09:00:00Z"}]}),
        ),
        (
            format!("/api/v1/vaults/{VAULT_ID}/my-key"),
            json!({"encrypted_vault_key": b64_encode(&wrapped)}),
        ),
    ] {
        s.mock("GET", path.as_str())
            .with_status(200)
            .with_body(body.to_string())
            .create();
    }
    s
}

fn push(p: &Project, s: &ServerGuard, extra: &[&str]) -> Output {
    let mut args = vec!["cloud", "push", "--password-stdin"];
    args.extend_from_slice(extra);
    signed_in(p, &s.url(), &args, Some(format!("{PASSWORD}\n").as_bytes()))
}

#[test]
fn bound_file_outside_the_project_is_refused() {
    let s = cloud_server();
    let outer = Project::new().dir("app").file("outside", "A=1\n");
    let root = outer.path().join("app");
    std::fs::write(
        root.join(".evnx.toml"),
        "[cloud]\nvault = \"app/development\"\nfile = \"../outside\"\n",
    )
    .unwrap();
    let cfg = outer.path().join("cfg");
    support::cloud::login(&cfg, &s.url());
    let out = run_with(
        &root,
        &["cloud", "push", "--password-stdin"],
        &[
            ("EVNX_SERVER", &s.url()),
            ("EVNX_CONFIG_DIR", cfg.to_str().unwrap()),
        ],
        Some(format!("{PASSWORD}\n").as_bytes()),
    );
    out.assert_code(2);
    assert!(out.all().contains("is outside"), "{}", out.all());
}

#[test]
fn a_file_that_does_not_parse_is_asked_about() {
    let s = cloud_server();
    let pem = format!(
        "-----BEGIN {} KEY-----\nMIIBfake\n-----END KEY-----\n",
        "PRIVATE"
    );
    let p = Project::new().file("key.pem", &pem);
    push(&p, &s, &["--vault", "app/development", "--env", "key.pem"]).assert_code(4);
}

#[test]
fn suggested_commands_keep_vault_and_server() {
    let s = cloud_server();
    let url = s.url();
    let out = signed_in(
        &Project::new(),
        &url,
        &[
            "cloud",
            "history",
            "--vault",
            "app/development",
            "--server",
            &url,
        ],
        None,
    );
    out.assert_code(0);
    let want = "evnx cloud pull --vault app/development --version 2 --server ";
    assert!(out.all().contains(want), "{}", out.all());

    let out = signed_in(
        &Project::new(),
        &url,
        &["vault", "delete", "app/development", "--server", &url],
        None,
    );
    assert!(
        out.all()
            .contains("evnx vault delete app/development --yes --server "),
        "{}",
        out.all()
    );
}

#[test]
fn a_url_password_is_not_printed() {
    let password = ["S3CR", "ETPW"].concat();
    let url = format!("https://user:{password}@example.com");
    let out = run_with(
        Project::new().path(),
        &["org", "list"],
        &[("EVNX_SERVER", &url)],
        None,
    );
    out.assert_code(2);
    out.assert_not_contains(&password);
    assert!(out.all().contains("user:***"), "{}", out.all());
}

#[test]
fn a_wrong_account_confirmation_exits_4() {
    let s = cloud_server();
    let out = signed_in(
        &Project::new(),
        &s.url(),
        &["auth", "delete-account", "--confirm-stdin"],
        Some(b"y\n"),
    );
    out.assert_code(4);
}

#[test]
fn skip_existing_with_overwrite_is_a_usage_error() {
    let p = Project::new().env("A=1\n");
    for to in ["modal", "github"] {
        let out = run_with(
            p.path(),
            &[
                "migrate",
                "--to",
                to,
                "--skip-existing",
                "--overwrite",
                "--modal-secret",
                "s",
                "--repo",
                "o/r",
            ],
            &[],
            None,
        );
        out.assert_code(2);
        assert!(out.all().contains("contradict"), "{}", out.all());
    }
}

#[test]
fn a_rejected_github_token_exits_10() {
    let mut s = Server::new();
    s.mock("GET", Matcher::Any).with_status(401).create();
    let p = Project::new().env("A=1\n");
    let out = run_with(
        p.path(),
        &["migrate", "--to", "github", "--repo", "o/r", "--yes"],
        &[("GITHUB_API_URL", &s.url()), ("GITHUB_TOKEN", "bad")],
        None,
    );
    out.assert_code(10);
}

// ─── platform, Vercel ────────────────────────────────────────────────────────

const LIST: &str = "/v10/projects/prj_1/env";

fn entry(id: &str, key: &str, target: &[&str], at: u64) -> Value {
    json!({ "id": id, "key": key, "type": "sensitive", "target": target,
        "value": "", "decrypted": false, "createdAt": 1, "updatedAt": at })
}

fn list(s: &mut ServerGuard, entries: &[Value]) -> mockito::Mock {
    s.mock("GET", LIST)
        .match_query(Matcher::Any)
        .with_status(200)
        .with_body(json!({ "envs": entries }).to_string())
        .create()
}

fn platform(p: &Project, url: &str, verb: &str, extra: &[&str]) -> Output {
    let mut args = vec!["platform", verb, "--to", "vercel", "--project", "prj_1"];
    args.extend_from_slice(extra);
    run_with(
        p.path(),
        &args,
        &[
            ("VERCEL_TOKEN", "tok"),
            ("EVNX_VERCEL_API_URL", url),
            ("VERCEL_PROJECT_ID", ""),
            ("VERCEL_ORG_ID", ""),
        ],
        None,
    )
}

fn local() -> Project {
    Project::new().env("DB_PASSWORD=stale-local\n")
}

#[test]
fn pull_does_not_hide_a_secret_changed_on_vercel() {
    let mut s = Server::new();
    let p = local();
    let first = list(&mut s, &[entry("s", "DB_PASSWORD", &["development"], 100)]);
    platform(&p, &s.url(), "pull", &["--yes", "--no-gitignore"]).assert_code(0);
    first.remove();
    let _now = list(&mut s, &[entry("s", "DB_PASSWORD", &["development"], 200)]);
    platform(&p, &s.url(), "pull", &["--yes", "--no-gitignore"]).assert_code(0);
    platform(&p, &s.url(), "push", &["--yes", "--no-gitignore"]).assert_code(14);
}

#[test]
fn an_entry_added_again_on_vercel_is_a_conflict() {
    let mut s = Server::new();
    let p = local();
    let first = list(&mut s, &[entry("s", "DB_PASSWORD", &["development"], 100)]);
    platform(&p, &s.url(), "pull", &["--yes", "--no-gitignore"]).assert_code(0);
    first.remove();
    let _now = list(
        &mut s,
        &[entry("new9", "DB_PASSWORD", &["development"], 300)],
    );
    platform(&p, &s.url(), "push", &["--yes", "--no-gitignore"]).assert_code(14);
}

#[test]
fn a_failed_create_after_a_split_says_what_changed() {
    let mut s = Server::new();
    let _l = list(
        &mut s,
        &[entry(
            "s",
            "DB_PASSWORD",
            &["development", "production"],
            100,
        )],
    );
    s.mock("PATCH", Matcher::Any)
        .with_status(200)
        .with_body("{}")
        .create();
    s.mock("POST", Matcher::Any).with_status(500).create();
    let out = platform(&local(), &s.url(), "push", &["--yes", "--no-gitignore"]);
    out.assert_code(15);
    out.assert_not_contains("Nothing was changed");
    assert!(
        out.all()
            .contains("DB_PASSWORD no longer apply to development"),
        "{}",
        out.all()
    );
}

#[test]
fn a_suggested_push_keeps_the_project_and_file() {
    let mut s = Server::new();
    let _l = list(&mut s, &[entry("s", "OTHER", &["development"], 100)]);
    let p = Project::new().file("partial.env", "A=1\n");
    let out = platform(&p, &s.url(), "push", &["--env", "partial.env", "--prune"]);
    out.assert_code(4);
    let want = "--project prj_1 --target development --env partial.env --prune --yes";
    assert!(out.all().contains(want), "{}", out.all());
}

// ─── platform status --modal ─────────────────────────────────────────────────

#[test]
fn modal_status_suggests_the_file_and_environment_it_compared() {
    let toml = "[targets.modal]\nsecret = \"my-app\"\nenvironment = \"prod\"\n\
                include = [\"API_KEY\"]\n";
    let p = Project::new()
        .dir("bin")
        .toml(toml)
        .file(".env.production", "API_KEY=one\n");
    write_stub(
        &p.join("bin/modal"),
        "#!/bin/sh\n[ \"$2\" = list ] && echo '[{\"name\":\"my-app\"}]'\nexit 0\n",
    );
    let path = format!(
        "{}:{}",
        p.join("bin").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let conf = p.join("conf");
    let env = [
        ("PATH", path.as_str()),
        ("EVNX_CONFIG_DIR", conf.to_str().unwrap()),
    ];
    let run = |args: &[&str]| run_with(p.path(), args, &env, None);
    run(&[
        "migrate",
        "--to",
        "modal",
        "--env",
        ".env.production",
        "--overwrite",
        "--yes",
        "--no-validate",
    ])
    .assert_code(0);
    std::fs::write(p.join(".env.production"), "API_KEY=two\n").unwrap();
    let out = run(&["platform", "status", "--modal"]);
    out.assert_code(1);
    let want = "--modal-secret my-app --env .env.production --modal-env prod --overwrite";
    assert!(out.all().contains(want), "{}", out.all());

    let out = run(&["platform", "status", "--modal", "--env", "gone"]);
    out.assert_code(2);
    out.assert_not_contains("--env-name");
    assert!(out.all().contains("--env .env.production"), "{}", out.all());
}
