//! MODAL-F1, F2, F3: the Modal component, `migrate --to modal` against a fake
//! `modal`, and `[targets.modal]` in `spec check` and `spec export`.
#![cfg(all(unix, feature = "migrate"))]

mod support;

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};
use support::project::Project;
use support::stub::write_stub;

const ENV: &str = "LLM_KEY='s3cr3t \"quoted\" value-9'\nHF_TOKEN=tok-x7Qm2vLr9Kp4\nMODEL=llama\n";
const TOML: &str = "[targets.modal]\nsecret = \"app\"\nenvironment = \"main\"\nprofile = \"me\"\n\
                    include = [\"LLM_KEY\"]\napp_file = \"modal_app.py\"\n";

/// Records argv, the JSON file's path, mode and content; `MODAL_LIST` is what
/// `secret list` prints, `MODAL_FAIL` what `secret create` fails with.
const STUB: &str = r#"#!/bin/sh
echo "$@" >> "$MODAL_LOG/argv"
case "$2" in
list)
  [ -n "$MODAL_SIGNED_OUT" ] && { echo "Token missing. Could not authenticate client." >&2; exit 1; }
  echo "${MODAL_LIST:-[]}" ;;
create)
  while [ "$1" != "--from-json" ]; do shift; done
  echo "$2" > "$MODAL_LOG/path"
  ls -l "$2" | cut -c1-10 > "$MODAL_LOG/mode"
  cat "$2" > "$MODAL_LOG/json"
  [ -n "$MODAL_HANG" ] && exec sleep 5
  [ -n "$MODAL_FAIL" ] && { echo "$MODAL_FAIL" >&2; exit 1; }
  echo "Created" ;;
esac
exit 0
"#;

struct Fake {
    p: Project,
    vars: Vec<(&'static str, String)>,
}

impl Fake {
    fn new(p: Project) -> Fake {
        let p = p.dir("bin").dir("log").dir("run");
        write_stub(&p.join("bin/modal"), STUB);
        Fake { p, vars: vec![] }
    }

    fn with(mut self, key: &'static str, value: &str) -> Fake {
        self.vars.push((key, value.to_string()));
        self
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_evnx"));
        let path = std::env::var("PATH").unwrap_or_default();
        c.args(args)
            .current_dir(self.p.path())
            .env("PATH", format!("{}:{path}", self.p.join("bin").display()))
            .env("MODAL_LOG", self.p.join("log"))
            .env("XDG_RUNTIME_DIR", self.p.join("run"))
            .envs(self.vars.iter().map(|(k, v)| (*k, v)))
            .stdin(Stdio::null());
        c
    }

    fn run(&self, args: &[&str]) -> (i32, String) {
        let Output {
            status,
            stdout,
            stderr,
        } = self.command(args).output().unwrap();
        let all = String::from_utf8_lossy(&stdout) + String::from_utf8_lossy(&stderr);
        (status.code().unwrap(), all.into_owned())
    }

    /// Standard output alone, of a run that must succeed.
    fn stdout(&self, args: &[&str]) -> String {
        let out = self.command(args).output().unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    fn log(&self, name: &str) -> String {
        std::fs::read_to_string(self.p.join("log").join(name)).unwrap_or_default()
    }

    fn sent(&self) -> serde_json::Value {
        serde_json::from_str(&self.log("json")).unwrap()
    }

    fn no_file_left(&self) {
        let left: Vec<PathBuf> = std::fs::read_dir(self.p.join("run"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert!(left.is_empty(), "{left:?}");
        assert!(!self.log("path").is_empty(), "modal was never given a file");
    }
}

fn project() -> Fake {
    Fake::new(Project::new().env(ENV).toml(TOML))
}

#[test]
fn modal_f2_the_target_is_sent_in_a_private_file() {
    let f = project();
    let (code, out) = f.run(&["migrate", "--to", "modal"]);
    assert_eq!(code, 0, "{out}");
    let argv = f.log("argv");
    let path = f.log("path");
    assert_eq!(
        argv,
        format!(
            "secret list --json --env main --profile me\n\
             secret create app --from-json {} --env main --profile me\n",
            path.trim()
        )
    );
    assert!(
        path.starts_with(f.p.join("run").to_str().unwrap()),
        "{path}"
    );
    assert_eq!(f.log("mode").trim(), "-rw-------");
    assert_eq!(
        f.sent(),
        serde_json::json!({ "LLM_KEY": "s3cr3t \"quoted\" value-9" })
    );
    assert!(
        out.contains("LLM_KEY") && out.contains("modal deploy modal_app.py"),
        "{out}"
    );
    assert!(!out.contains("s3cr3t") && !argv.contains("s3cr3t"), "{out}");
    f.no_file_left();
}

#[test]
fn modal_f2_a_secret_that_exists_is_replaced_only_when_told() {
    let list = r#"[{"name": "app"}]"#;
    let f = project().with("MODAL_LIST", list);
    for args in [
        &["migrate", "--to", "modal"][..],
        &["migrate", "--to", "modal", "--yes"],
    ] {
        let (code, out) = f.run(args);
        assert_eq!(code, 4, "{out}");
        assert!(
            out.contains("--overwrite") && out.contains("whole Secret"),
            "{out}"
        );
    }
    let (code, out) = f.run(&["migrate", "--to", "modal", "--skip-existing"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("1 skipped"), "{out}");
    assert!(!f.log("argv").contains("create"));

    let (code, out) = f.run(&["migrate", "--to", "modal", "--overwrite"]);
    assert_eq!(code, 0, "{out}");
    assert!(f.log("argv").contains("--force"));
    f.no_file_left();
}

#[test]
fn modal_f2_what_goes_wrong_has_its_own_code() {
    // Modal refuses: 1, its words shown without the value.
    let f = project().with("MODAL_FAIL", "bad value tok-x7Qm2vLr9Kp4 for app");
    let (code, out) = f.run(&["migrate", "--to", "modal", "--include", "HF_TOKEN"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("bad value <hidden> for app"), "{out}");
    f.no_file_left();

    let f = project().with("MODAL_SIGNED_OUT", "1");
    let (code, out) = f.run(&["migrate", "--to", "modal"]);
    assert_eq!(code, 10, "{out}");
    assert!(out.contains("modal setup"), "{out}");

    let f = project();
    std::fs::remove_file(f.p.join("bin/modal")).unwrap();
    let out = f
        .command(&["migrate", "--to", "modal"])
        .env("PATH", f.p.join("bin"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("pipx install modal"));

    // D-K3: no name, no default.
    let f = Fake::new(Project::new().env(ENV));
    let (code, out) = f.run(&["migrate", "--to", "modal"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("--modal-secret"), "{out}");
    assert_eq!(f.log("argv"), "");
}

#[test]
fn modal_f2_bad_variables_are_not_sent() {
    let toml = TOML.replace("[\"LLM_KEY\"]", "[\"LLM_KEY\", \"GONE\"]");
    let f = Fake::new(
        Project::new()
            .env("LLM_KEY=your_key_here\nOTHER=changeme\n")
            .toml(&format!(
                "{toml}\n[vars.LLM_KEY]\nsecret = true\n[vars.OTHER]\n"
            )),
    );
    let (code, out) = f.run(&["migrate", "--to", "modal"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("GONE") && out.contains("LLM_KEY"), "{out}");
    // Only what would be sent is checked.
    assert!(!out.contains("OTHER"), "{out}");
    assert_eq!(f.log("argv"), "");
    // A dry run shows the same and is still a preview.
    let (code, out) = f.run(&["migrate", "--to", "modal", "-n"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("GONE") && out.contains("Secret      : app"),
        "{out}"
    );
    let (code, out) = f.run(&["migrate", "--to", "modal", "--no-validate"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn modal_f2_every_extra_secret_gets_its_own_variables() {
    let f = Fake::new(Project::new().env(ENV).toml(&format!(
        "{TOML}[[targets.modal.extra]]\nsecret = \"app-hf\"\ninclude = [\"HF_*\"]\n"
    )));
    let (code, out) = f.run(&["migrate", "--to", "modal"]);
    assert_eq!(code, 0, "{out}");
    assert!(f.log("argv").contains("create app --") && f.log("argv").contains("create app-hf --"));
    assert_eq!(
        f.sent(),
        serde_json::json!({ "HF_TOKEN": "tok-x7Qm2vLr9Kp4" })
    );
    assert!(out.contains("2 uploaded"), "{out}");
}

/// The printed script does what evnx does: same argv, same JSON, no file left.
#[test]
fn modal_f2_the_printed_script_round_trips() {
    let f = project();
    let out = f
        .command(&["migrate", "--to", "modal", "--print-only", "--overwrite"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(f.log("argv"), "", "--print-only must contact nothing");
    let script = f.p.join("run.sh");
    std::fs::write(&script, &out.stdout).unwrap();
    let path = std::env::var("PATH").unwrap();
    let ran = Command::new("sh")
        .arg(&script)
        .env("PATH", format!("{}:{path}", f.p.join("bin").display()))
        .env("MODAL_LOG", f.p.join("log"))
        .env("TMPDIR", f.p.join("run"))
        .status()
        .unwrap();
    assert!(ran.success());
    assert!(f.log("argv").contains("--force --env main --profile me"));
    assert_eq!(f.log("mode").trim(), "-rw-------");
    assert_eq!(
        f.sent(),
        serde_json::json!({ "LLM_KEY": "s3cr3t \"quoted\" value-9" })
    );
    f.no_file_left();
}

#[test]
fn modal_f2_ctrl_c_removes_the_file() {
    let f = project().with("MODAL_HANG", "1");
    let mut child = f
        .command(&["migrate", "--to", "modal"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while f.log("json").is_empty() {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "modal never ran"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let killed = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .unwrap();
    assert!(killed.success());
    assert_eq!(child.wait().unwrap().code(), Some(130));
    f.no_file_left();
}

#[test]
fn modal_f3_spec_check_and_export_read_the_target() {
    let f = Fake::new(
        Project::new()
            .example("LLM_KEY=\nDB_PASSWORD=\nMODEL=llama\n")
            .toml(
                "[vars.LLM_KEY]\n[vars.DB_PASSWORD]\nsecret = true\n[vars.MODEL]\n\
         [targets.modal]\nsecret = \"app\"\ninclude = [\"LLM_*\", \"MODEL\", \"NEW\"]\n",
            ),
    );
    let (code, out) = f.run(&["spec", "check"]);
    assert_eq!(code, 0, "warnings do not change the verdict: {out}");
    assert!(
        out.contains("NEW goes to the Modal Secret app and is not declared"),
        "{out}"
    );
    assert!(
        out.contains("MODEL goes to") && out.contains("spec set MODEL secret=true"),
        "{out}"
    );
    assert!(
        out.contains("DB_PASSWORD is a secret that no target"),
        "{out}"
    );

    assert_eq!(
        f.stdout(&["spec", "export", "--modal-required-keys"]),
        r#"["LLM_KEY", "MODEL", "NEW"]"#
    );
    let (code, out) = f.run(&["spec", "export", "--modal-required-keys", "--target", "x"]);
    assert_eq!(code, 2, "{out}");
}

#[test]
fn modal_f1_init_with_modal() {
    let f = Fake::new(Project::new());
    let (code, out) = f.run(&["init", "--blueprint", "ai_inference_modal", "--yes"]);
    assert_eq!(code, 0, "{out}");
    let toml = f.p.read(".evnx.toml");
    let include = r#"["DATABASE_URL", "HF_TOKEN", "SECRET_KEY"]"#;
    assert!(toml.contains(&format!("# include = {include}")), "{toml}");
    let example = f.p.read(".env.example");
    assert!(
        example.contains("HF_TOKEN=") && !example.contains("HF_API_TOKEN"),
        "{example}"
    );
    assert!(example.contains("# MODAL_TOKEN_ID"), "{example}");
    assert!(!f.p.read(".env").contains("MODAL_TOKEN"));
    // Uncommented, the block is a target evnx reads.
    let live = toml
        .replace("# [targets.modal]", "[targets.modal]")
        .replace("# secret = \"my-app\"", "secret = \"my-app\"")
        .replace("# include = ", "include = ");
    std::fs::write(f.p.join(".evnx.toml"), live).unwrap();
    assert_eq!(
        f.stdout(&["spec", "export", "--modal-required-keys"]),
        include
    );
}

#[test]
fn modal_f1_the_old_hugging_face_name_gets_a_rename_hint() {
    let f = Fake::new(
        Project::new()
            .env("HF_API_TOKEN=hf_x\n")
            .example("HF_TOKEN=\n"),
    );
    let (code, out) = f.run(&["validate"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("evnx rename HF_API_TOKEN HF_TOKEN --all"),
        "{out}"
    );
}
