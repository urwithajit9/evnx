//! `[targets.*]` in `.evnx.toml`: which variables a deploy target holds
//! (MODAL-F3). Modal is the only target so far.
//!
//! ```toml
//! [targets.modal]
//! secret = "my-app"                     # the Modal Secret
//! include = ["LLM_KEY", "API_TOKEN"]    # names or globs; every variable without it
//! app_file = "modal_app.py"
//!
//! [[targets.modal.extra]]               # more than one Secret per project
//! secret = "my-app-hf"
//! include = ["HF_TOKEN"]
//! ```
//!
//! One list for `migrate --to modal`, `spec check`, `spec export`,
//! `platform status --modal` and `doctor --modal`, so they cannot disagree
//! about what a Secret holds. No default for `secret` (owner, D-K3): a name
//! taken from the folder would create a second Secret nobody deploys with.

use serde::Deserialize;
use std::collections::BTreeMap;

use super::glob::admits;

type Extra = BTreeMap<String, toml::Value>;

/// `[targets]`.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Targets {
    pub modal: Option<Modal>,
    #[serde(flatten)]
    unknown: Extra,
}

/// `[targets.modal]`.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Modal {
    pub secret: Option<String>,
    /// Modal's active environment when unset.
    pub environment: Option<String>,
    /// The `~/.modal.toml` profile; the active one when unset.
    pub profile: Option<String>,
    pub include: Option<Vec<String>>,
    pub exclude: Option<Vec<String>>,
    /// The Modal app, relative to the folder this `.evnx.toml` is in.
    pub app_file: Option<String>,
    #[serde(default)]
    pub extra: Vec<ModalExtra>,
    #[serde(flatten)]
    unknown: Extra,
}

/// `[[targets.modal.extra]]`: another Secret, in the same environment.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct ModalExtra {
    pub secret: String,
    pub include: Option<Vec<String>>,
    pub exclude: Option<Vec<String>>,
    #[serde(flatten)]
    unknown: Extra,
}

/// One Modal Secret and the names it holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModalSecret {
    pub secret: String,
    pub environment: Option<String>,
    pub profile: Option<String>,
    pub include: Option<Vec<String>>,
    pub exclude: Option<Vec<String>>,
}

pub const TARGETS_KEYS: [&str; 1] = ["modal"];
pub const MODAL_KEYS: [&str; 7] = [
    "secret",
    "environment",
    "profile",
    "include",
    "exclude",
    "app_file",
    "extra",
];

impl Targets {
    /// Dotted names of the keys evnx does not know.
    pub fn unknown_keys(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .unknown
            .keys()
            .map(|k| format!("targets.{k}"))
            .collect();
        if let Some(m) = &self.modal {
            out.extend(m.unknown.keys().map(|k| format!("targets.modal.{k}")));
            for (i, e) in m.extra.iter().enumerate() {
                let at = format!("targets.modal.extra[{i}]");
                out.extend(e.unknown.keys().map(|k| format!("{at}.{k}")));
            }
        }
        out
    }

    /// One line for each Secret that holds one of `names`, which just changed
    /// in the env file.
    /// `dir`, `env` and `env_name` are the run's own: the command printed
    /// sends the file that changed. `migrate` has no `--dir`, hence the `cd`.
    pub fn push_hints<'a>(
        &self,
        names: impl Iterator<Item = &'a str> + Clone,
        dir: &str,
        env: Option<&str>,
        env_name: Option<&str>,
    ) -> Vec<String> {
        let cd = match dir {
            "" | "." => String::new(),
            d => format!("cd {} && ", crate::core::shell::word(d)),
        };
        let file = crate::core::shell::context(".", env, env_name);
        let mut out = Vec::new();
        for s in self.modal_secrets() {
            let held: Vec<&str> = names.clone().filter(|n| s.holds(n)).collect();
            if !held.is_empty() {
                out.push(format!(
                    "{} {} sent to Modal ({}): {cd}evnx migrate --to modal{file} --overwrite",
                    held.join(", "),
                    if held.len() == 1 { "is" } else { "are" },
                    s.secret
                ));
            }
        }
        out
    }

    /// Every Modal Secret this project declares, `[targets.modal]` first.
    pub fn modal_secrets(&self) -> Vec<ModalSecret> {
        let Some(m) = &self.modal else {
            return Vec::new();
        };
        let of = |secret: &str, include: &Option<Vec<String>>, exclude: &Option<Vec<String>>| {
            ModalSecret {
                secret: secret.to_string(),
                environment: m.environment.clone(),
                profile: m.profile.clone(),
                include: include.clone(),
                exclude: exclude.clone(),
            }
        };
        let main = m.secret.iter().map(|s| of(s, &m.include, &m.exclude));
        let more = m
            .extra
            .iter()
            .map(|e| of(&e.secret, &e.include, &e.exclude));
        main.chain(more).collect()
    }
}

/// Whether an `include` entry is a pattern rather than one name.
pub fn is_pattern(entry: &str) -> bool {
    entry.contains(['*', '?'])
}

impl ModalSecret {
    /// The key of this Secret's record in `.evnx/targets.json`.
    pub fn record_id(&self) -> String {
        let profile = self.profile.as_ref().map(|p| format!("{p}/"));
        format!("modal:{}{}", profile.unwrap_or_default(), self.label())
    }

    pub fn holds(&self, name: &str) -> bool {
        admits(name, self.include.as_deref(), self.exclude.as_deref())
    }

    /// The names written out in `include`: these must exist.
    pub fn exact(&self) -> impl Iterator<Item = &str> {
        let all = self.include.iter().flatten().map(String::as_str);
        all.filter(|n| !is_pattern(n) && self.holds(n))
    }

    /// The names this Secret holds: the exact ones, and those of `known` a
    /// pattern matches. Sorted.
    pub fn names<'a>(&'a self, known: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
        let mut out: Vec<&str> = known
            .filter(|n| self.holds(n))
            .chain(self.exact())
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// `my-app` or `my-app@staging`, as messages and the push record name it.
    pub fn label(&self) -> String {
        match &self.environment {
            Some(e) => format!("{}@{e}", self.secret),
            None => self.secret.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets(text: &str) -> Targets {
        toml::from_str(text).unwrap()
    }

    #[test]
    fn modal_f3_extra_secrets_share_the_environment() {
        let t = targets(
            "[modal]\nsecret = \"app\"\nenvironment = \"main\"\ninclude = [\"A\", \"DB_*\"]\n\
             exclude = [\"DB_URL\"]\n[[modal.extra]]\nsecret = \"app-hf\"\ninclude = [\"HF_TOKEN\"]\n",
        );
        assert!(t.unknown_keys().is_empty());
        let s = t.modal_secrets();
        assert_eq!(s.len(), 2);
        assert_eq!(s[1].label(), "app-hf@main");
        let known = ["DB_URL", "DB_PASS", "OTHER"];
        assert_eq!(s[0].names(known.into_iter()), ["A", "DB_PASS"]);
        assert_eq!(s[0].exact().collect::<Vec<_>>(), ["A"]);
    }

    #[test]
    fn modal_f3_unknown_keys_are_named() {
        let t = targets(
            "[modal]\nsecrt = \"app\"\n[[modal.extra]]\nsecret = \"x\"\nincl = []\n[vercel]\n",
        );
        assert_eq!(
            t.unknown_keys(),
            [
                "targets.vercel",
                "targets.modal.secrt",
                "targets.modal.extra[0].incl"
            ]
        );
        // No `secret`: only the extra one can be pushed.
        assert_eq!(t.modal_secrets().len(), 1);
    }
}
