//! What evnx last sent to a target whose values cannot be read back
//! (MODAL-F5): `.evnx/targets.json`, one record per Secret.
//!
//! ⛔ No values. Each variable has a BLAKE3 digest keyed with a random key that
//! stays in evnx's config folder on this machine (owner, D-K8), so the file
//! alone cannot be used to test guesses. The cost: another machine, or a
//! teammate, has its own record and does not see this one's pushes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use super::secret::Vars;
use super::{backups, gitignore, safe_write};

/// From the repository's root, beside `backups.json`.
pub const REGISTRY: &str = ".evnx/targets.json";

/// The last push to one Secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Push {
    pub pushed_at: String,
    /// The env file, relative to the root; `None`: the process environment.
    pub source: Option<String>,
    pub evnx: String,
    /// Name to keyed digest.
    keys: BTreeMap<String, String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Registry {
    version: u32,
    targets: BTreeMap<String, Push>,
}

/// How the variables of now differ from a push, by name.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Drift {
    pub changed: Vec<String>,
    pub not_sent: Vec<String>,
    pub gone: Vec<String>,
}

impl Drift {
    pub fn is_empty(&self) -> bool {
        self.changed.is_empty() && self.not_sent.is_empty() && self.gone.is_empty()
    }
}

fn key_path() -> Result<PathBuf> {
    // The folder personal scan rules are in, by the same rule.
    super::secretscan::rules::personal_dir()
        .and_then(|d| d.parent().map(Path::to_path_buf))
        .map(|d| d.join("targets.key"))
        .context("could not determine evnx's config folder; set EVNX_CONFIG_DIR")
}

/// This machine's key; made on the first push.
fn machine_key(create: bool) -> Result<[u8; 32]> {
    let path = key_path()?;
    match std::fs::read(&path) {
        Ok(bytes) => {
            let Ok(key) = bytes.try_into() else {
                bail!(
                    "{} is not a key evnx wrote. Remove it: the next push makes a new one",
                    path.display()
                );
            };
            return Ok(key);
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && create => {}
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    }
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(|e| anyhow::anyhow!("no random numbers: {e}"))?;
    if let Some(dir) = path.parent() {
        safe_write::create_dirs_private(dir)?;
    }
    safe_write::write_private(&path, &key)?;
    Ok(key)
}

/// The target and the name go in, so equal values do not look equal.
fn digest(key: &[u8; 32], target: &str, name: &str, value: &str) -> String {
    let mut h = blake3::Hasher::new_keyed(key);
    for part in [target, name, value] {
        h.update(&(part.len() as u64).to_le_bytes());
        h.update(part.as_bytes());
    }
    h.finalize().to_hex().to_string()
}

fn load(root: &Path) -> Result<Registry> {
    let path = root.join(REGISTRY);
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            serde_json::from_str(&text).with_context(|| format!("reading {}", path.display()))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Registry::default()),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

fn save(root: &Path, mut reg: Registry) -> Result<()> {
    let path = root.join(REGISTRY);
    reg.version = 1;
    safe_write::create_dirs_private(path.parent().expect("a parent"))?;
    let text = serde_json::to_string_pretty(&reg)? + "\n";
    safe_write::write_private(&path, text.as_bytes())?;
    if gitignore::in_work_tree(root) && !gitignore::is_protected(root, REGISTRY) {
        let added = gitignore::append_entries(&root.join(".gitignore"), &[REGISTRY])?;
        if !added.is_empty() && !crate::utils::ui::is_quiet() {
            eprintln!("  .gitignore: added {REGISTRY} (it is about this machine)");
        }
    }
    Ok(())
}

/// Record that `vars` were sent to `target`, from the file `source`.
pub fn record(dir: &Path, target: &str, source: Option<&Path>, vars: &Vars) -> Result<()> {
    let root = backups::root_of_dir(dir);
    let key = machine_key(true)?;
    let push = Push {
        pushed_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        source: source.map(|f| backups::name_in(&root, f)),
        evnx: env!("CARGO_PKG_VERSION").to_string(),
        keys: vars
            .iter()
            .map(|(k, v)| (k.clone(), digest(&key, target, k, v.expose())))
            .collect(),
    };
    let mut reg = load(&root)?;
    reg.targets.insert(target.to_string(), push);
    save(&root, reg)
}

/// Drop `target`'s record: what is there now is not what it says.
pub fn forget(dir: &Path, target: &str) -> Result<()> {
    let root = backups::root_of_dir(dir);
    let mut reg = load(&root)?;
    match reg.targets.remove(target) {
        Some(_) => save(&root, reg),
        None => Ok(()),
    }
}

/// `target`'s last push from this machine, and the root its `source` is in.
pub fn last(dir: &Path, target: &str) -> Result<(PathBuf, Option<Push>)> {
    let root = backups::root_of_dir(dir);
    let push = load(&root)?.targets.remove(target);
    Ok((root, push))
}

/// `vars` (what a push would send now) against `push`.
pub fn drift(target: &str, push: &Push, vars: &Vars) -> Result<Drift> {
    let key = machine_key(false)?;
    let mut out = Drift::default();
    for (name, value) in vars.iter() {
        match push.keys.get(name) {
            None => out.not_sent.push(name.clone()),
            Some(d) if *d != digest(&key, target, name, value.expose()) => {
                out.changed.push(name.clone());
            }
            Some(_) => {}
        }
    }
    let gone = push.keys.keys().filter(|k| !vars.contains_key(*k));
    out.gone = gone.cloned().collect();
    for list in [&mut out.changed, &mut out.not_sent] {
        list.sort();
    }
    Ok(out)
}
