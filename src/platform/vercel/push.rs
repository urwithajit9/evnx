//! `evnx platform push --to vercel`: the local file's values onto a Vercel
//! environment.
//!
//! # What it does
//!
//! * A key Vercel lacks is **created** (one bulk `POST …/env?upsert=false`). Its
//!   type is the classifier's (`plan::suggested_kind`): a public prefix is always
//!   Config, `--type` overrides the rest, and only for new variables.
//! * A **Config** whose value differs is **updated** by id (`PATCH`).
//! * A **Secret** on both sides is an update too, because its value cannot be
//!   compared (`--only-new` skips them).
//! * An existing variable keeps its type: a Secret cannot become Config in place,
//!   so a type difference is shown and not changed.
//! * Variables only Vercel has are kept. With `--prune` they are deleted (by id)
//!   after the confirmation; one shared with other environments only has this
//!   environment taken out of its targets.
//! * A local key with an **empty value** is never pushed: `pull` writes `KEY=` for
//!   a Secret it cannot fetch, and pushing that back would blank the real one.
//!
//! # Never an upsert
//!
//! Upsert matches by key and **replaces the whole target list** (design §2a, P0
//! #3), so one environment's push could rewrite another's. A variable is a key
//! plus a set of targets: when the entry being changed also covers other
//! environments, this environment is first removed from its targets (`PATCH`),
//! then created as its own entry of the same type.
//!
//! # Safety
//!
//! * Before any write each entry about to change is compared with the state file
//!   (`.evnx/platform/vercel.json`): if Vercel's `updatedAt` differs from what the
//!   last pull or push saw, evnx asks what to do, or takes `--on-conflict`;
//!   with neither, nothing is written and the exit code is 14 (D4).
//! * `failed[]` is read on every create: a 201 can carry failures. Any failure is
//!   exit 1 naming the keys and Vercel's error code; the rest stays applied.
//! * Values are held as [`SecretString`], reach the wire only in a request body,
//!   and appear in no output, error or file. `--dry-run` sends no request that
//!   has a value in it. A response body is never printed: create and delete
//!   answers echo ciphertext.

use crate::core::secret::{Secret, Vars};
use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result, bail};
use colored::Colorize;
use serde_json::json;

use super::api::{Created, Failure, Kind, NewEnv, RemoteVar};
use super::plan::{self, Action, Environment, Remote, Why};
use super::{Session, shown, state};
use crate::cli::{OnConflict, PlatformPushArgs};
use crate::core::verdict::Verdict;
use crate::platform::error::PlatformError;
use crate::platform::local;
use crate::platform::secret::SecretString;
use crate::utils::protect::GitignoreMode;

// ── The plan ─────────────────────────────────────────────────────────────────

/// What push does with one key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushOp {
    /// Not on Vercel: create it.
    Create,
    /// On both sides, and different or not comparable: change it.
    Update,
    /// On both sides, and the same.
    Unchanged,
    /// A Secret on both sides, skipped by `--only-new`.
    SkipSecret,
    /// An empty local value: never pushed.
    SkipEmpty,
    /// The type differs: shown, not changed.
    TypeKept,
    /// On Vercel only: kept.
    Kept,
    /// On Vercel only, `--prune`: deleted.
    Delete,
    /// On Vercel only, `--prune`, and shared with other environments: this
    /// environment is taken out of its targets, the entry stays for the others.
    Detach,
    /// Changed on Vercel since the last pull or push, and left as it is there.
    Conflict,
}

impl PushOp {
    /// The word in the table and in JSON.
    pub fn word(self) -> &'static str {
        match self {
            PushOp::Create => "create",
            PushOp::Update => "update",
            PushOp::Unchanged => "unchanged",
            PushOp::SkipSecret | PushOp::SkipEmpty => "skipped",
            PushOp::TypeKept => "type differs",
            PushOp::Kept => "remote only",
            PushOp::Delete => "delete",
            PushOp::Detach => "detach",
            PushOp::Conflict => "conflict",
        }
    }

    fn symbol(self) -> &'static str {
        match self {
            PushOp::Create => "+",
            PushOp::Update => "~",
            PushOp::Unchanged | PushOp::SkipSecret => "=",
            PushOp::SkipEmpty => "-",
            PushOp::TypeKept | PushOp::Kept | PushOp::Conflict => "!",
            PushOp::Delete => "x",
            PushOp::Detach => "~",
        }
    }

    fn writes(self) -> bool {
        matches!(
            self,
            PushOp::Create | PushOp::Update | PushOp::Delete | PushOp::Detach
        )
    }
}

/// One line of the push plan. No value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushRow {
    /// The variable's name.
    pub key: String,
    /// Its type: Vercel's, or for a create the one evnx will give it.
    pub kind: Kind,
    /// What happens.
    pub op: PushOp,
    /// The parenthesised remark.
    pub note: Option<String>,
    /// The targets that keep the old shared entry when this row splits it
    /// (empty when it does not).
    pub split: Vec<String>,
}

/// A value change of an entry that only this environment uses.
pub struct Patch {
    /// The variable.
    pub key: String,
    /// The entry's id.
    pub id: String,
    /// The new value.
    pub value: SecretString,
}

/// An entry shared with other environments that this environment leaves
/// (`PATCH`): for a split, because its value must change here and this
/// environment gets its own entry (a create); for a prune, because the variable
/// is not wanted here and the others still use it.
pub struct Split {
    /// The variable.
    pub key: String,
    /// The shared entry's id.
    pub id: String,
    /// The built-in targets it keeps: everything but this environment.
    pub remaining: Vec<String>,
    /// The custom environments it keeps (their ids).
    pub remaining_custom: Vec<String>,
    /// This environment is a custom one: the PATCH sets `customEnvironmentIds`,
    /// not `target`.
    pub custom: bool,
}

/// An entry that only this environment uses and `--prune` deletes.
pub struct Delete {
    /// The variable.
    pub key: String,
    /// The entry's id: a delete is by id, never by key.
    pub id: String,
}

/// What push will send, and the table that shows it.
#[derive(Default)]
pub struct PushPlan {
    /// One row per key, in file order, then keys only Vercel has.
    pub rows: Vec<PushRow>,
    /// Entries to create: new keys, and the own entry of each [`Split`].
    pub creates: Vec<NewEnv>,
    /// Shared entries to leave this environment.
    pub splits: Vec<Split>,
    /// Entries to change in place.
    pub patches: Vec<Patch>,
    /// `--prune`: shared entries this environment leaves, and keeps nothing of.
    pub detaches: Vec<Split>,
    /// `--prune`: entries only this environment used.
    pub deletes: Vec<Delete>,
}

/// What the flags change about the plan.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// `--only-new`: leave existing Secrets alone.
    pub only_new: bool,
    /// `--type`: the type of a new variable, whatever the classifier says.
    pub type_override: Option<Kind>,
    /// `--prune`: delete what only Vercel has.
    pub prune: bool,
    /// `--git-branch` (preview only).
    pub git_branch: Option<String>,
    /// Custom environments by id, to name the ones an entry is shared with.
    pub custom_names: HashMap<String, String>,
}

impl PushPlan {
    /// Variables push will write.
    pub fn writes(&self) -> usize {
        self.rows.iter().filter(|r| r.op.writes()).count()
    }

    /// Leave `keys` as they are on Vercel: nothing about them is sent.
    fn leave(&mut self, keys: &[String]) {
        let stays = |k: &String| !keys.contains(k);
        self.creates.retain(|c| stays(&c.key));
        self.patches.retain(|p| stays(&p.key));
        self.splits.retain(|s| stays(&s.key));
        self.detaches.retain(|s| stays(&s.key));
        self.deletes.retain(|d| stays(&d.key));
        for r in self.rows.iter_mut().filter(|r| keys.contains(&r.key)) {
            r.op = PushOp::Conflict;
            r.note = Some("changed on Vercel, not sent".into());
            r.split.clear();
        }
    }

    fn count(&self, op: PushOp) -> usize {
        self.rows.iter().filter(|r| r.op == op).count()
    }

    /// Whether any request carries a value.
    pub fn is_empty(&self) -> bool {
        self.creates.is_empty() && self.patches.is_empty()
    }

    /// Entries `--prune` will delete.
    pub fn deleting(&self) -> usize {
        self.deletes.len()
    }

    /// The entries (by id) a write will touch, with the key.
    pub fn touched(&self) -> impl Iterator<Item = (&str, &str)> {
        self.patches
            .iter()
            .map(|p| (p.key.as_str(), p.id.as_str()))
            .chain(self.splits.iter().map(|s| (s.key.as_str(), s.id.as_str())))
            .chain(
                self.detaches
                    .iter()
                    .map(|s| (s.key.as_str(), s.id.as_str())),
            )
            .chain(self.deletes.iter().map(|d| (d.key.as_str(), d.id.as_str())))
    }
}

/// A new entry for `env` (and the branch, for preview): a built-in environment
/// by `target`, a custom one by `customEnvironmentIds` with no `target`.
fn new_entry(
    env: &Environment,
    opts: &Options,
    key: &str,
    value: &Secret,
    type_: String,
) -> NewEnv {
    let (target, custom_environment_ids) = match env {
        Environment::Custom(c) => (vec![], c.id.iter().cloned().collect()),
        built_in => (vec![built_in.name().to_string()], vec![]),
    };
    NewEnv {
        key: key.to_string(),
        value: value.clone(),
        type_,
        target,
        custom_environment_ids,
        git_branch: if *env == Environment::Preview {
            opts.git_branch.clone()
        } else {
            None
        },
    }
}

/// What an entry keeps when `env` leaves it, and who those are.
fn leaving(env: &Environment, var: &RemoteVar, opts: &Options) -> (Split, Vec<String>) {
    let (remaining, remaining_custom) = match env {
        Environment::Custom(c) => (
            var.target.clone(),
            var.custom_environment_ids
                .iter()
                .filter(|i| Some(i.as_str()) != c.id.as_deref())
                .cloned()
                .collect::<Vec<_>>(),
        ),
        built_in => (
            var.target
                .iter()
                .filter(|t| t.as_str() != built_in.name())
                .cloned()
                .collect::<Vec<_>>(),
            var.custom_environment_ids.clone(),
        ),
    };
    let mut names = title_list(&remaining);
    for id in &remaining_custom {
        names.push(
            opts.custom_names
                .get(id)
                .cloned()
                .unwrap_or_else(|| id.clone()),
        );
    }
    (
        Split {
            key: var.key.clone(),
            id: var.id.clone(),
            remaining,
            remaining_custom,
            custom: env.is_custom(),
        },
        names,
    )
}

/// `preview`, `production` as `Preview`, `Production`.
fn title_list(names: &[String]) -> Vec<String> {
    names
        .iter()
        .map(|n| {
            let mut c = n.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}

/// The type an entry that is being recreated keeps.
fn existing_type(r: &Remote) -> String {
    match (r.kind, r.var.raw_type.as_str()) {
        (Kind::Secret, _) => Kind::Secret.vercel_type().into(),
        (Kind::Config, t @ ("encrypted" | "plain")) => t.into(),
        (Kind::Config, _) => Kind::Config.vercel_type().into(),
    }
}

/// Work out what push does. `remote` holds the chosen environment's entries,
/// with the Config values the local file has keys for already read.
pub fn build(local: &Vars, remote: &[Remote], env: &Environment, opts: &Options) -> PushPlan {
    // A key with an empty value is out of the comparison altogether, so that it
    // is neither "remote only" nor an update that would blank a Secret.
    let sendable: Vars = local
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let compared = plan::diff(&sendable, remote);
    let rows_by_key: HashMap<&str, &plan::Row> =
        compared.rows.iter().map(|r| (r.key.as_str(), r)).collect();
    let remote_by_key: HashMap<&str, &Remote> =
        remote.iter().map(|r| (r.var.key.as_str(), r)).collect();

    let mut out = PushPlan::default();
    for (key, value) in local {
        if value.is_empty() {
            let (kind, note) = match remote_by_key.get(key.as_str()) {
                Some(r) => (r.kind, "empty value locally; Vercel's is left as it is"),
                None => (
                    plan::suggested_kind(key, value.expose()),
                    "empty value; nothing to create",
                ),
            };
            out.rows.push(PushRow {
                key: key.clone(),
                kind,
                op: PushOp::SkipEmpty,
                note: Some(note.into()),
                split: vec![],
            });
            continue;
        }
        let row = rows_by_key[key.as_str()];
        let mut push_row = PushRow {
            key: key.clone(),
            kind: row.kind,
            op: PushOp::Unchanged,
            note: None,
            split: vec![],
        };
        match row.action {
            Action::Add => {
                // A public prefix is Config whatever was asked: Vercel refuses
                // a Secret there.
                let public = plan::has_public_prefix(key);
                let kind = if public {
                    Kind::Config
                } else {
                    opts.type_override.unwrap_or(row.kind)
                };
                if public && opts.type_override == Some(Kind::Secret) {
                    push_row.note =
                        Some("public prefix: stays config despite --type secret".into());
                }
                push_row.kind = kind;
                push_row.op = PushOp::Create;
                out.creates
                    .push(new_entry(env, opts, key, value, kind.vercel_type().into()));
            }
            Action::Update(why) => {
                let r = remote_by_key[key.as_str()];
                if why == Why::WriteOnly && opts.only_new {
                    push_row.op = PushOp::SkipSecret;
                    push_row.note = Some("secret: --only-new leaves existing secrets alone".into());
                } else {
                    push_row.op = PushOp::Update;
                    let base = match why {
                        Why::ValueDiffers => "value differs",
                        Why::WriteOnly => {
                            "write-only: cannot tell whether it changed; --only-new skips"
                        }
                    };
                    if r.inherited {
                        // `--git-branch`: the key has no entry for the branch, and
                        // the all-branches one is not this run's to change. The
                        // branch gets an entry of its own beside it.
                        push_row.note = Some(format!(
                            "{base}; branch {} gets its own entry, the all-branches one stays",
                            opts.git_branch.as_deref().unwrap_or("?")
                        ));
                        out.creates
                            .push(new_entry(env, opts, key, value, existing_type(r)));
                    } else {
                        let (leave, others) = leaving(env, &r.var, opts);
                        if others.is_empty() {
                            push_row.note = Some(base.into());
                            out.patches.push(Patch {
                                key: key.clone(),
                                id: r.var.id.clone(),
                                value: value.clone(),
                            });
                        } else {
                            push_row.note = Some(format!(
                                "split: {} {} own entry; {base}",
                                others.join(", "),
                                if others.len() == 1 {
                                    "keeps its"
                                } else {
                                    "keep their"
                                },
                            ));
                            push_row.split = others;
                            out.creates
                                .push(new_entry(env, opts, key, value, existing_type(r)));
                            out.splits.push(leave);
                        }
                    }
                }
            }
            Action::Unchanged => {
                if remote_by_key[key.as_str()].inherited {
                    push_row.note = Some("same as the all-branches preview entry".into());
                }
            }
            Action::Present => unreachable!("plan::diff never returns Present"),
            Action::TypeDiffers => {
                push_row.op = PushOp::TypeKept;
                push_row.note = row.note();
            }
            Action::RemoteOnly => unreachable!("a local key is never remote only"),
        }
        out.rows.push(push_row);
    }
    for r in remote {
        if local.contains_key(&r.var.key) {
            continue;
        }
        let mut row = PushRow {
            key: r.var.key.clone(),
            kind: r.kind,
            op: PushOp::Kept,
            note: Some("kept; --prune to delete".into()),
            split: vec![],
        };
        if r.inherited {
            // Never this run's to delete: it belongs to every preview branch.
            row.note = Some("all-branches preview entry; kept even with --prune".into());
        } else if opts.prune {
            let (leave, others) = leaving(env, &r.var, opts);
            if others.is_empty() {
                row.op = PushOp::Delete;
                row.note = Some("not in the local file; deleted by id".into());
                out.deletes.push(Delete {
                    key: r.var.key.clone(),
                    id: r.var.id.clone(),
                });
            } else {
                row.op = PushOp::Detach;
                row.note = Some(format!(
                    "shared with {}: only {} is taken out of its targets; the entry stays there",
                    others.join(", "),
                    env.name()
                ));
                row.split = others;
                out.detaches.push(leave);
            }
        }
        out.rows.push(row);
    }
    out
}

/// The table. Keys, types and actions only.
pub fn render(plan: &PushPlan) -> String {
    use std::fmt::Write;
    let width = plan
        .rows
        .iter()
        .map(|r| r.key.len())
        .max()
        .unwrap_or(0)
        .max(8);
    let mut out = String::new();
    for r in &plan.rows {
        let note = r
            .note
            .as_ref()
            .map(|n| format!("  ({n})"))
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "  {} {:width$}  {:6}  {}{}",
            r.op.symbol(),
            r.key,
            r.kind.word(),
            r.op.word(),
            note
        );
    }
    out
}

/// `2 create · 3 update · 1 unchanged · 1 remote only · values never shown`
pub fn summary(plan: &PushPlan) -> String {
    let skipped = plan.count(PushOp::SkipSecret) + plan.count(PushOp::SkipEmpty);
    let mut parts = Vec::new();
    for (n, w) in [
        (plan.count(PushOp::Create), "create"),
        (plan.count(PushOp::Update), "update"),
        (plan.splits.len(), "split (shared entry left)"),
        (plan.count(PushOp::Unchanged), "unchanged"),
        (skipped, "skipped"),
        (plan.count(PushOp::TypeKept), "type differs (not changed)"),
        (plan.count(PushOp::Kept), "remote only (kept)"),
        (plan.count(PushOp::Delete), "delete"),
        (plan.count(PushOp::Detach), "detach (shared entry stays)"),
        (plan.count(PushOp::Conflict), "changed on Vercel (not sent)"),
    ] {
        if n > 0 {
            parts.push(format!("{n} {w}"));
        }
    }
    if parts.is_empty() {
        parts.push("nothing to compare".into());
    }
    parts.push("values never shown".into());
    parts.join(" · ")
}

// ── Doing it ─────────────────────────────────────────────────────────────────

/// A variable push could not write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failed {
    /// The variable, when known.
    pub key: Option<String>,
    /// Vercel's error code, or the HTTP status.
    pub code: String,
}

/// What a push did.
#[derive(Debug, Default)]
pub struct Outcome {
    /// Variables created.
    pub created: usize,
    /// Variables changed in place or recreated for this environment.
    pub updated: usize,
    /// Variables deleted (`--prune`).
    pub deleted: usize,
    /// Shared variables this environment was taken out of (`--prune`).
    pub detached: usize,
    /// What Vercel refused.
    pub failed: Vec<Failed>,
    /// Whether any request was accepted (the state file is stale then).
    pub touched: bool,
}

/// The code of a refusal that is about one entry, not about the whole run:
/// `None` for the failures that end it (token, rate limit, server, network).
fn entry_failure(e: &PlatformError) -> Option<String> {
    match e {
        PlatformError::Refused { status, detail } => Some(
            detail
                .as_deref()
                .and_then(|d| d.strip_prefix("error code "))
                .map_or_else(|| format!("HTTP {status}"), str::to_string),
        ),
        PlatformError::NotFound { .. } => Some("not found (HTTP 404)".into()),
        _ => None,
    }
}

/// `PATCH` an entry so this environment is no longer one of its targets.
fn leave(api: &super::api::Api, project: &str, s: &Split) -> Result<(), PlatformError> {
    if s.custom {
        api.patch_custom_environments(project, &s.id, &s.remaining_custom)
    } else {
        api.patch_target(project, &s.id, &s.remaining)
    }
}

/// Send the plan: leave shared entries, one bulk create, then in-place changes.
///
/// A refusal of one entry is recorded and the rest goes on; anything that ends
/// the run (token, rate limit, server, network) is an error saying how far it
/// got.
pub fn apply(session: &Session, plan: &PushPlan) -> Result<Outcome> {
    let project = session.project.project.as_str();
    let api = &session.api;
    let mut out = Outcome::default();
    let progress = |o: &Outcome| {
        format!(
            "{} created, {} updated, {} deleted before it stopped",
            o.created, o.updated, o.deleted
        )
    };

    // 1. Shared entries leave this environment. A key whose entry could not be
    //    split is left alone: creating its own entry would collide with it.
    let mut skip_create: Vec<&str> = Vec::new();
    for s in &plan.splits {
        match leave(api, project, s) {
            Ok(()) => out.touched = true,
            Err(e) => match entry_failure(&e) {
                Some(code) => {
                    skip_create.push(&s.key);
                    out.failed.push(Failed {
                        key: Some(s.key.clone()),
                        code,
                    });
                }
                None => {
                    return Err(anyhow::Error::new(e).context(format!(
                        "leaving a shared entry of {}: {}",
                        s.key,
                        progress(&out)
                    )));
                }
            },
        }
    }

    // 2. One bulk create.
    let creates: Vec<NewEnv> = plan
        .creates
        .iter()
        .filter(|c| !skip_create.contains(&c.key.as_str()))
        .map(|c| NewEnv {
            key: c.key.clone(),
            value: SecretString::new(c.value.expose()),
            type_: c.type_.clone(),
            target: c.target.clone(),
            custom_environment_ids: c.custom_environment_ids.clone(),
            git_branch: c.git_branch.clone(),
        })
        .collect();
    if !creates.is_empty() {
        let Created { created, failed } = api.create_envs(project, &creates).map_err(|e| {
            let left: Vec<&str> = plan
                .splits
                .iter()
                .map(|s| s.key.as_str())
                .filter(|k| !skip_create.contains(k))
                .collect();
            let changed = if left.is_empty() {
                String::new()
            } else {
                format!(
                    ". Already changed: {} no longer apply to {} (taken out of the shared \
                     entry, and not created again). Run the same push again to create them",
                    left.join(", "),
                    session.environment.name()
                )
            };
            anyhow::Error::new(e).context(format!(
                "creating {} variable(s): {}{changed}",
                creates.len(),
                progress(&out)
            ))
        })?;
        out.touched |= created > 0;
        let split_keys: Vec<&str> = plan.splits.iter().map(|s| s.key.as_str()).collect();
        let n_split_ok = creates
            .iter()
            .filter(|c| split_keys.contains(&c.key.as_str()))
            .count()
            .saturating_sub(
                failed
                    .iter()
                    .filter(|f| f.key.as_deref().is_some_and(|k| split_keys.contains(&k)))
                    .count(),
            );
        // Recreated entries count as updates, new keys as creates.
        out.updated += n_split_ok.min(created);
        out.created += created.saturating_sub(n_split_ok.min(created));
        out.failed.extend(
            failed
                .into_iter()
                .map(|Failure { key, code }| Failed { key, code }),
        );
    }

    // 3. In-place changes.
    for p in &plan.patches {
        match api.patch_value(project, &p.id, &p.value) {
            Ok(()) => {
                out.touched = true;
                out.updated += 1;
            }
            Err(e) => match entry_failure(&e) {
                Some(code) => out.failed.push(Failed {
                    key: Some(p.key.clone()),
                    code,
                }),
                None => {
                    return Err(anyhow::Error::new(e).context(format!(
                        "updating {}: {}",
                        p.key,
                        progress(&out)
                    )));
                }
            },
        }
    }

    // 4. `--prune`: shared entries lose this environment, the rest are deleted by
    //    id. The delete answer echoes the entry, ciphertext included, and is
    //    never read or printed (design §2a #9).
    for d in &plan.detaches {
        match leave(api, project, d) {
            Ok(()) => {
                out.touched = true;
                out.detached += 1;
            }
            Err(e) => match entry_failure(&e) {
                Some(code) => out.failed.push(Failed {
                    key: Some(d.key.clone()),
                    code,
                }),
                None => {
                    return Err(anyhow::Error::new(e).context(format!(
                        "removing {} from a shared entry: {}",
                        d.key,
                        progress(&out)
                    )));
                }
            },
        }
    }
    for d in &plan.deletes {
        match api.delete_env(project, &d.id) {
            Ok(()) => {
                out.touched = true;
                out.deleted += 1;
            }
            Err(e) => match entry_failure(&e) {
                Some(code) => out.failed.push(Failed {
                    key: Some(d.key.clone()),
                    code,
                }),
                None => {
                    return Err(anyhow::Error::new(e).context(format!(
                        "deleting {}: {}",
                        d.key,
                        progress(&out)
                    )));
                }
            },
        }
    }
    Ok(out)
}

// ── The command ──────────────────────────────────────────────────────────────

/// Where the lines about the run go: stdout, except with `--format json`, where
/// stdout holds the one JSON document.
struct Say {
    json: bool,
}

impl Say {
    /// A status line: hidden by `-q`, like pull's.
    fn status(&self, s: impl AsRef<str>) {
        if !crate::utils::ui::is_quiet() {
            self.line(s);
        }
    }

    fn line(&self, s: impl AsRef<str>) {
        if self.json {
            eprintln!("{}", s.as_ref());
        } else {
            println!("{}", s.as_ref());
        }
    }
}

/// `--prune` removes more than half of the remote variables, when there are
/// at least this many.
const PRUNE_GUARD_MIN: usize = 4;

/// Whether removing `removed` of `total` remote variables needs `--prune-all`.
fn prune_needs_all(removed: usize, total: usize) -> bool {
    total >= PRUNE_GUARD_MIN && removed * 2 > total
}

/// Push. `Findings` when Vercel refused some of it; `Err(Declined)` on a no.
pub fn run(args: &PlatformPushArgs) -> Result<Verdict> {
    // `--prune` deletes: with nothing to ask on, it needs `--yes` — said before
    // anything is read or sent. A dry run sends nothing, so it needs no answer.
    if args.prune && !args.confirm.yes && !args.dry.dry_run {
        crate::utils::prompt::require_terminal_or(&format!(
            "--prune deletes variables on Vercel. Add --yes (-y) to go ahead without being asked:\n  evnx platform push --to vercel{} --prune --yes",
            retry_flags(&args.common, args.common.environment().name())
        ))?;
    }
    let session = Session::open(&args.common)?;
    let (path, choice) = local::resolve(
        Path::new("."),
        args.common.env.as_deref(),
        session.environment.name(),
    );
    let file = local::read(&path)?;
    if file.text.is_none() {
        bail!(
            "{} not found. Pass --env <path>, or create .env.{} or .env.",
            shown(&path),
            session.environment.name()
        );
    }
    let say = Say { json: args.json() };
    let env = &session.environment;
    if choice == local::Choice::Default && *env == Environment::Production {
        eprintln!(
            "warning: pushing {} to production — pass --env .env.production if that is not what you meant",
            shown(&path)
        );
    }

    let (sel, listing) = session.list()?;
    let remote = session.read(&sel, |k| file.vars.get(k).is_some_and(|v| !v.is_empty()))?;
    session.warn(&sel, &listing);

    let opts = Options {
        only_new: args.only_new,
        type_override: args.type_.map(Kind::from),
        prune: args.prune,
        git_branch: session.git_branch.clone(),
        custom_names: session.custom_names.clone(),
    };
    let mut plan = build(&file.vars, &remote, env, &opts);
    let file_name = shown(&path);

    // D4: before anything is written, has Vercel moved since the last pull/push?
    let flags = retry_flags(&args.common, env.name());
    let conflicts = conflicts(&session, &plan, &remote);
    let left = settle(args, &plan, conflicts, &file_name, &flags)?;
    plan.leave(&left);

    let nothing_to_say =
        crate::utils::ui::is_quiet() && args.confirm.yes && !args.dry.dry_run && !args.json();
    if !args.json() && !nothing_to_say {
        println!(
            "Vercel  {}  {}        local  {file_name}",
            session.project.label(),
            session.env_label()
        );
        print!("{}", render(&plan));
        println!("{}", summary(&plan));
    }

    let finish_json = |outcome: Option<&Outcome>, applied: bool| -> Result<()> {
        if args.json() {
            let j = to_json(&plan, &session, &file_name, args, outcome, applied);
            crate::core::json::emit(&j, 1, None)?;
        }
        Ok(())
    };

    if !left.is_empty() {
        eprintln!(
            "warning: not sent, because Vercel changed since the last pull or push: {}.\n  \
             The next push asks again. `evnx platform pull --to vercel{flags}` takes Vercel's \
             value of a Config; a Secret's is never returned, so ask whoever changed it.",
            left.join(", ")
        );
    }

    if plan.writes() == 0 {
        say.status(if left.is_empty() {
            format!("  Vercel already has everything in {file_name} that push would send.")
        } else {
            "  Nothing else to send.".to_string()
        });
        finish_json(None, false)?;
        return Ok(Verdict::Clean);
    }

    if args.dry.dry_run {
        say.line("  Dry run: nothing was sent.");
        finish_json(None, false)?;
        return Ok(Verdict::Clean);
    }

    // A prune that empties most of the environment is the shape of a wrong
    // project or target. Stopped after the plan is shown, before any question.
    if args.prune && !args.prune_all {
        let removed = plan.deletes.len() + plan.detaches.len();
        let distinct: std::collections::HashSet<&str> =
            remote.iter().map(|r| r.var.key.as_str()).collect();
        if prune_needs_all(removed, distinct.len()) {
            return Err(crate::core::verdict::usage(format!(
                "--prune would remove {removed} of the {} variables in {}, more than half.\n\n\
                 \x20 Check the project and --target. If that is what you mean, add --prune-all:\n\
                 \x20   evnx platform push --to vercel{} --prune --prune-all",
                distinct.len(),
                session.env_label(),
                retry_flags(&args.common, env.name())
            )));
        }
    }

    let sends = plan.writes() - plan.deletes.len() - plan.detaches.len();
    let mut what = Vec::new();
    if sends > 0 {
        what.push(format!("Push {sends} variable(s) to"));
    }
    if !plan.deletes.is_empty() {
        what.push(format!("DELETE {} variable(s) on", plan.deletes.len()));
    }
    if !plan.detaches.is_empty() {
        what.push(format!(
            "take {} out of {} shared variable(s) on",
            env.name(),
            plan.detaches.len()
        ));
    }
    let mut question = what.join(", ");
    if sends > 0 && what.len() > 1 {
        // "Push 2 variable(s) to, DELETE 1 …" reads badly: one "on Vercel" at the end.
        question = question.replacen(" variable(s) to,", " variable(s),", 1);
    }
    let question = format!(
        "{question} Vercel ({}, {})?",
        session.project.label(),
        session.env_label()
    );
    let example = format!(
        "evnx platform push --to vercel{}{} --yes",
        retry_flags(&args.common, env.name()),
        push_flags(args)
    );
    if !crate::utils::prompt::confirm(&question, args.confirm.yes, &example)? {
        say.line("  Cancelled; nothing was sent to Vercel.");
        return Err(crate::utils::prompt::Declined.into());
    }

    let outcome = apply(&session, &plan)?;
    if outcome.created > 0 {
        say.status(format!(
            "  {} created {} variable{}",
            "✓".green(),
            outcome.created,
            plural(outcome.created)
        ));
    }
    if outcome.updated > 0 {
        say.status(format!(
            "  {} updated {} variable{}",
            "✓".green(),
            outcome.updated,
            plural(outcome.updated)
        ));
    }
    if outcome.deleted > 0 {
        say.status(format!(
            "  {} deleted {} variable{}",
            "✓".green(),
            outcome.deleted,
            plural(outcome.deleted)
        ));
    }
    if outcome.detached > 0 {
        say.status(format!(
            "  {} took {} out of {} shared variable{}",
            "✓".green(),
            env.name(),
            outcome.detached,
            plural(outcome.detached)
        ));
    }

    if outcome.touched {
        // What Vercel holds now becomes the new "last seen". If this listing
        // fails the writes are done, but the next push would see a change that
        // is its own: say so.
        let gitignore = GitignoreMode::from_flags(args.gitignore, args.no_gitignore);
        let after = session.list().context(
            "the changes were applied, but listing Vercel again to refresh \
             .evnx/platform/vercel.json failed",
        )?;
        // A Secret this push did not write was not seen by this machine, and a
        // variable left alone is still a conflict.
        let (seen, _) = super::keep_unseen(&session, &after.0.entries, |e| {
            if left.contains(&e.key) {
                return true;
            }
            e.kind == Kind::Secret
                && !plan.creates.iter().any(|c| c.key == e.key)
                && !plan.patches.iter().any(|p| p.key == e.key)
        });
        record(&session, &seen, &gitignore, args.confirm.yes, args.json())?;
    }

    if !outcome.failed.is_empty() {
        report_failures(&outcome.failed, &plan);
    }
    finish_json(Some(&outcome), true)?;
    Ok(if outcome.failed.is_empty() {
        Verdict::Clean
    } else {
        Verdict::Findings
    })
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// `super::record`, with its "recorded" line off stdout under `--format json`.
fn record(
    session: &Session,
    entries: &[RemoteVar],
    gitignore: &GitignoreMode,
    yes: bool,
    json: bool,
) -> Result<()> {
    if json {
        // stdout carries only the JSON document: the usual lines are not wanted.
        let root = Path::new(".");
        let written = state::write(root, &session.project, &session.state_key(), entries)?;
        eprintln!("recorded {} (ids only, no values)", shown(&written));
        return Ok(());
    }
    super::record(session, entries, gitignore, yes)
}

/// Name every failed key with Vercel's code, on stderr.
fn report_failures(failed: &[Failed], plan: &PushPlan) {
    eprintln!(
        "error: Vercel did not accept {} variable{}; everything else was applied:",
        failed.len(),
        plural(failed.len())
    );
    for f in failed {
        match &f.key {
            Some(k) => eprintln!("  {k}  ({})", f.code),
            None => eprintln!("  (a variable Vercel did not name)  ({})", f.code),
        }
        if let Some(k) = &f.key {
            if plan.splits.iter().any(|s| &s.key == k) {
                eprintln!(
                    "    {k} may no longer exist for this environment: its shared entry was split first. \
                     Run `evnx platform diff` and push again."
                );
            }
        }
        let lower = f.code.to_ascii_lowercase();
        if lower.contains("separate") || lower.contains("policy") {
            eprintln!(
                "    A team policy (\"Separate Production Secret Values\") may refuse the same \
                 Secret value in Production and another environment."
            );
        }
    }
}

// ── The D4 check ─────────────────────────────────────────────────────────────

/// The flags of this push that change what it sends, for repeating it.
fn push_flags(args: &PlatformPushArgs) -> String {
    let mut out = String::new();
    if args.only_new {
        out.push_str(" --only-new");
    }
    if let Some(t) = args.type_ {
        let kind = match Kind::from(t) {
            Kind::Config => "config",
            Kind::Secret => "secret",
        };
        out.push_str(&format!(" --type {kind}"));
    }
    if args.prune {
        out.push_str(" --prune");
    }
    if args.prune_all {
        out.push_str(" --prune-all");
    }
    if let Some(c) = args.on_conflict {
        let what = match c {
            OnConflict::Stop => "stop",
            OnConflict::Skip => "skip",
            OnConflict::Overwrite => "overwrite",
        };
        out.push_str(&format!(" --on-conflict {what}"));
    }
    out
}

/// The flags of this push that pick what `diff` and `pull` look at, each with
/// a leading space and quoted for a shell: the project, team and token file
/// when given, the target always, the branch and the file when given.
pub(super) fn retry_flags(common: &crate::cli::PlatformCommon, target: &str) -> String {
    use crate::core::shell::word;
    let mut out = String::new();
    if let Some(p) = &common.project {
        out.push_str(&format!(" --project {}", word(p)));
    }
    if let Some(t) = &common.team {
        out.push_str(&format!(" --team {}", word(t)));
    }
    if let Some(f) = &common.token_file {
        out.push_str(&format!(" --token-file {}", word(&f.to_string_lossy())));
    }
    out.push_str(&format!(" --target {}", word(target)));
    if let Some(b) = &common.git_branch {
        out.push_str(&format!(" --git-branch {}", word(b)));
    }
    if let Some(e) = &common.env {
        out.push_str(&format!(" --env {}", word(&e.to_string_lossy())));
    }
    out
}

/// A variable this push would change, and Vercel changed first.
struct Conflict {
    key: String,
    /// Vercel's `updatedAt`, for the question.
    at: serde_json::Value,
}

/// The variables about to change that are not as the state file says.
///
/// ⚠️ Compared for equality, never for which side is newer: a `.env` has one
/// modification time for the whole file, and a checkout or an editor moves it.
/// No state file, or one for another project or environment, is a warning.
fn conflicts(session: &Session, plan: &PushPlan, remote: &[Remote]) -> Vec<Conflict> {
    let touched: Vec<(&str, &str)> = plan.touched().collect();
    let mut found: Vec<Conflict> = Vec::new();
    if touched.is_empty() {
        return found;
    }
    let loaded = match state::load(Path::new("."), &session.project, &session.state_key()) {
        state::Loaded::Usable(s) => s,
        state::Loaded::Missing => {
            eprintln!(
                "warning: no {} yet, so a change made on Vercel since your last pull cannot be detected. \
                 `evnx platform pull --to vercel` records it.",
                state::PATH
            );
            return found;
        }
        state::Loaded::Unusable(why) => {
            eprintln!(
                "warning: {} {why}, so changes made on Vercel since your last pull cannot be detected.",
                state::PATH
            );
            return found;
        }
    };
    let current: HashMap<&str, &RemoteVar> =
        remote.iter().map(|r| (r.var.id.as_str(), &r.var)).collect();
    for (key, id) in touched {
        if let Some(now) = current.get(id) {
            // An entry the record does not know was added since it was written.
            if loaded.updated_at(id) != Some(&now.updated_at) && !found.iter().any(|c| c.key == key)
            {
                found.push(Conflict {
                    key: key.to_string(),
                    at: now.updated_at.clone(),
                });
            }
        }
    }
    found
}

/// What to do about `conflicts`: the names to leave as Vercel has them. The
/// others go ahead. An error (exit 14) stops the push before anything is sent.
///
/// ⚠️ `--yes` answers "send the plan?", not this: it was typed before anyone
/// knew Vercel had changed. So with `--yes`, or nobody to ask, it stops unless
/// `--on-conflict` says otherwise.
fn settle(
    args: &PlatformPushArgs,
    plan: &PushPlan,
    conflicts: Vec<Conflict>,
    file: &str,
    flags: &str,
) -> Result<Vec<String>> {
    let names = || conflicts.iter().map(|c| c.key.clone()).collect::<Vec<_>>();
    let stop = || {
        Err(PlatformError::Changed {
            keys: names(),
            flags: flags.to_string(),
        }
        .into())
    };
    if conflicts.is_empty() {
        return Ok(Vec::new());
    }
    match args.on_conflict {
        Some(OnConflict::Skip) => return Ok(names()),
        Some(OnConflict::Overwrite) => {
            eprintln!(
                "warning: replacing what changed on Vercel since the last pull or push: {}.",
                names().join(", ")
            );
            return Ok(Vec::new());
        }
        Some(OnConflict::Stop) => return stop(),
        None => {}
    }
    let can_ask = !args.confirm.yes && !args.dry.dry_run && !args.json();
    if !can_ask || !crate::utils::term::interactive() {
        return stop();
    }

    let mut left = Vec::new();
    for c in &conflicts {
        let row = plan.rows.iter().find(|r| r.key == c.key);
        let kind = row.map_or("", |r| r.kind.word());
        let when =
            c.at.as_i64()
                .and_then(chrono::DateTime::from_timestamp_millis)
                .map(|t| t.format(" on %Y-%m-%d at %H:%M UTC").to_string())
                .unwrap_or_default();
        let ours = match row.map(|r| r.op) {
            Some(PushOp::Delete | PushOp::Detach) => "Remove it anyway".to_string(),
            _ => format!("Replace it with the value in {file}"),
        };
        let items = [
            "Stop, and send nothing".to_string(),
            "Leave it as it is on Vercel, and go on with the rest".to_string(),
            ours,
        ];
        let answer = dialoguer::Select::with_theme(&crate::utils::prompt::MENU)
            .with_prompt(format!(
                "{} ({kind}) was changed on Vercel{when}, after your last pull or push",
                c.key
            ))
            .items(&items)
            .default(0)
            .interact_opt()?;
        match answer {
            Some(1) => left.push(c.key.clone()),
            Some(2) => {}
            _ => return stop(),
        }
    }
    Ok(left)
}

// ── JSON ─────────────────────────────────────────────────────────────────────

fn to_json(
    plan: &PushPlan,
    session: &Session,
    file: &str,
    args: &PlatformPushArgs,
    outcome: Option<&Outcome>,
    applied: bool,
) -> serde_json::Value {
    json!({
        "platform": "vercel",
        "project": session.project.project,
        "team": session.project.team,
        "environment": session.environment.name(),
        "file": file,
        "dry_run": args.dry.dry_run,
        "applied": applied,
        "summary": {
            "create": plan.count(PushOp::Create),
            "update": plan.count(PushOp::Update),
            "split": plan.splits.len(),
            "delete": plan.count(PushOp::Delete),
            "detach": plan.count(PushOp::Detach),
            "unchanged": plan.count(PushOp::Unchanged),
            "skipped": plan.count(PushOp::SkipSecret) + plan.count(PushOp::SkipEmpty),
            "type_differs": plan.count(PushOp::TypeKept),
            "remote_only": plan.count(PushOp::Kept),
            "conflict": plan.count(PushOp::Conflict),
        },
        "entries": plan.rows.iter().map(|r| json!({
            "key": r.key,
            "type": r.kind.word(),
            "action": r.op.word().replace(' ', "_"),
            "split": r.op == PushOp::Update && !r.split.is_empty(),
            "keeps_shared_entry": r.split,
        })).collect::<Vec<_>>(),
        "result": outcome.map(|o| json!({
            "created": o.created,
            "updated": o.updated,
            "deleted": o.deleted,
            "detached": o.detached,
            "failed": o.failed.iter().map(|f| json!({ "key": f.key, "code": f.code })).collect::<Vec<_>>(),
        })),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn prune_needs_all_over_half_with_at_least_four() {
        // more than half of 5
        assert!(prune_needs_all(3, 5));
        // exactly half is allowed
        assert!(!prune_needs_all(2, 4));
        assert!(prune_needs_all(3, 4));
        // under four variables: never
        assert!(!prune_needs_all(3, 3));
        assert!(!prune_needs_all(2, 2));
        assert!(!prune_needs_all(0, 10));
    }

    use super::*;
    use crate::core::secret::Vars;
    use serde_json::Value;

    fn remote(id: &str, key: &str, kind: Kind, target: &[&str], value: Option<&str>) -> Remote {
        Remote {
            var: RemoteVar {
                id: id.into(),
                key: key.into(),
                kind,
                raw_type: match kind {
                    Kind::Config => "encrypted".into(),
                    Kind::Secret => "sensitive".into(),
                },
                target: target.iter().map(|s| (*s).to_string()).collect(),
                git_branch: None,
                updated_at: Value::from(1),
                custom_environment_ids: vec![],
            },
            kind,
            value: value.map(SecretString::new),
            read: true,
            inherited: false,
        }
    }

    fn local(pairs: &[(&str, &str)]) -> Vars {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).into()))
            .collect()
    }

    fn op(p: &PushPlan, k: &str) -> PushOp {
        p.rows.iter().find(|r| r.key == k).unwrap().op
    }

    #[test]
    fn every_op_is_produced_and_only_writes_are_sent() {
        let l = local(&[
            ("NEW_ONE", "1"),
            ("API_URL", "http://b"),
            ("SAME", "x"),
            ("DB_URL", "postgres://x"),
            ("AUTH_SECRET", "hunter2"),
            ("EMPTY", ""),
        ]);
        let r = vec![
            remote(
                "a",
                "API_URL",
                Kind::Config,
                &["development"],
                Some("http://a"),
            ),
            remote("s", "SAME", Kind::Config, &["development"], Some("x")),
            remote("d", "DB_URL", Kind::Secret, &["development"], None),
            remote(
                "h",
                "AUTH_SECRET",
                Kind::Config,
                &["development"],
                Some("hunter2"),
            ),
            remote("r", "REDIS_URL", Kind::Secret, &["development"], None),
            remote("e", "EMPTY", Kind::Secret, &["development"], None),
        ];
        let p = build(&l, &r, &Environment::Development, &Options::default());
        assert_eq!(op(&p, "NEW_ONE"), PushOp::Create);
        assert_eq!(op(&p, "API_URL"), PushOp::Update);
        assert_eq!(op(&p, "SAME"), PushOp::Unchanged);
        assert_eq!(op(&p, "DB_URL"), PushOp::Update);
        assert_eq!(op(&p, "AUTH_SECRET"), PushOp::TypeKept);
        assert_eq!(op(&p, "EMPTY"), PushOp::SkipEmpty);
        assert_eq!(op(&p, "REDIS_URL"), PushOp::Kept);
        assert_eq!(p.creates.len(), 1);
        assert_eq!(p.patches.len(), 2);
        assert!(p.splits.is_empty());
        // The empty local value is never sent and "EMPTY" is not remote only.
        assert!(p.patches.iter().all(|x| x.key != "EMPTY"));
        assert_eq!(p.rows.iter().filter(|r| r.key == "EMPTY").count(), 1);
    }

    #[test]
    fn only_new_skips_existing_secrets_and_type_override_is_for_new_keys() {
        let l = local(&[("DB_URL", "x"), ("PLAIN", "v"), ("ALSO", "w")]);
        let r = vec![remote("d", "DB_URL", Kind::Secret, &["development"], None)];
        let p = build(
            &l,
            &r,
            &Environment::Development,
            &Options {
                only_new: true,
                type_override: Some(Kind::Secret),
                ..Options::default()
            },
        );
        assert_eq!(op(&p, "DB_URL"), PushOp::SkipSecret);
        assert!(p.patches.is_empty());
        assert_eq!(p.creates.len(), 2);
        assert!(p.creates.iter().all(|c| c.type_ == "sensitive"));
        let p = build(
            &local(&[("STRIPE_SECRET_KEY", "x")]),
            &[],
            &Environment::Development,
            &Options {
                only_new: false,
                type_override: Some(Kind::Config),
                ..Options::default()
            },
        );
        assert_eq!(p.creates[0].type_, "encrypted");
    }

    #[test]
    fn a_public_prefix_is_config_even_when_secret_is_asked() {
        let p = build(
            &local(&[("NEXT_PUBLIC_API_KEY", "sk_live_abcdefghijklmnop")]),
            &[],
            &Environment::Production,
            &Options {
                only_new: false,
                type_override: Some(Kind::Secret),
                ..Options::default()
            },
        );
        assert_eq!(p.creates[0].type_, "encrypted");
        assert_eq!(p.creates[0].target, ["production"]);
        assert!(p.rows[0].note.as_deref().unwrap().contains("public prefix"));
    }

    #[test]
    fn a_shared_entry_is_split_and_recreated_with_its_own_type() {
        let l = local(&[("API_URL", "http://b"), ("TOKEN", "t")]);
        let r = vec![
            remote(
                "a",
                "API_URL",
                Kind::Config,
                &["development", "preview"],
                Some("http://a"),
            ),
            remote(
                "t",
                "TOKEN",
                Kind::Secret,
                &["production", "development"],
                None,
            ),
        ];
        let p = build(&l, &r, &Environment::Development, &Options::default());
        assert!(p.patches.is_empty());
        assert_eq!(p.splits.len(), 2);
        assert_eq!(p.splits[0].remaining, ["preview"]);
        assert_eq!(p.splits[1].remaining, ["production"]);
        assert_eq!(p.creates.len(), 2);
        assert_eq!(p.creates[0].type_, "encrypted");
        assert_eq!(p.creates[1].type_, "sensitive");
        assert!(p.creates.iter().all(|c| c.target == ["development"]));
        assert!(
            p.rows[0]
                .note
                .as_deref()
                .unwrap()
                .starts_with("split: Preview keeps its own entry")
        );
        assert_eq!(p.rows[0].split, ["Preview"]);
        assert_eq!(p.rows[1].split, ["Production"]);
        assert_eq!(
            summary(&p)
                .split(" · ")
                .filter(|x| x.contains("split"))
                .count(),
            1
        );
        assert!(summary(&p).contains("2 split"), "{}", summary(&p));
    }

    fn custom(id: &str, slug: &str) -> Environment {
        Environment::Custom(plan::CustomEnv {
            slug: slug.into(),
            id: Some(id.into()),
        })
    }

    fn remote_custom(
        id: &str,
        key: &str,
        kind: Kind,
        target: &[&str],
        custom_ids: &[&str],
    ) -> Remote {
        let mut r = remote(id, key, kind, target, None);
        r.var.custom_environment_ids = custom_ids.iter().map(|s| (*s).to_string()).collect();
        r
    }

    fn prune() -> Options {
        Options {
            prune: true,
            ..Options::default()
        }
    }

    #[test]
    fn prune_deletes_by_id_what_only_this_environment_has_and_never_an_empty_local_key() {
        let l = local(&[("KEEP", "v"), ("EMPTY", "")]);
        let r = vec![
            remote("k", "KEEP", Kind::Config, &["development"], Some("v")),
            remote("g", "GONE", Kind::Secret, &["development"], None),
            remote("e", "EMPTY", Kind::Secret, &["development"], None),
        ];
        let p = build(&l, &r, &Environment::Development, &prune());
        assert_eq!(op(&p, "GONE"), PushOp::Delete);
        assert_eq!(p.deletes.len(), 1);
        assert_eq!(
            (p.deletes[0].key.as_str(), p.deletes[0].id.as_str()),
            ("GONE", "g")
        );
        // KEY= is a local key: skipped as before, never remote-only, never pruned.
        assert_eq!(op(&p, "EMPTY"), PushOp::SkipEmpty);
        assert_eq!(op(&p, "KEEP"), PushOp::Unchanged);
        assert!(p.detaches.is_empty());
        // Without --prune the same entry is only reported.
        let p = build(&l, &r, &Environment::Development, &Options::default());
        assert_eq!(op(&p, "GONE"), PushOp::Kept);
        assert!(p.deletes.is_empty());
    }

    #[test]
    fn prune_takes_a_shared_remote_only_entry_out_of_this_environment_instead_of_deleting_it() {
        let r = vec![remote(
            "s",
            "SHARED",
            Kind::Config,
            &["development", "preview"],
            None,
        )];
        let p = build(&local(&[]), &r, &Environment::Development, &prune());
        assert_eq!(op(&p, "SHARED"), PushOp::Detach);
        assert!(p.deletes.is_empty());
        assert_eq!(p.detaches[0].remaining, ["preview"]);
        assert!(!p.detaches[0].custom);
        let note = p.rows[0].note.as_deref().unwrap();
        assert!(note.contains("shared with Preview"), "{note}");
    }

    #[test]
    fn a_custom_environment_is_created_by_id_with_no_target_and_split_by_ids() {
        let env = custom("env_stg", "staging");
        let r = vec![remote_custom(
            "x",
            "API_URL",
            Kind::Config,
            &["preview"],
            &["env_stg", "env_qa"],
        )];
        let mut opts = prune();
        opts.custom_names.insert("env_qa".into(), "qa".into());
        let p = build(
            &local(&[("API_URL", "new"), ("FRESH", "v")]),
            &r,
            &env,
            &opts,
        );
        let fresh = p.creates.iter().find(|c| c.key == "FRESH").unwrap();
        assert!(fresh.target.is_empty());
        assert_eq!(fresh.custom_environment_ids, ["env_stg"]);
        // API_URL is shared with Preview and qa: staging leaves via customEnvironmentIds.
        assert_eq!(p.splits[0].remaining_custom, ["env_qa"]);
        assert_eq!(p.splits[0].remaining, ["preview"]);
        assert!(p.splits[0].custom);
        assert_eq!(p.rows[0].split, ["Preview", "qa"]);
    }

    #[test]
    fn a_git_branch_run_creates_with_the_branch_and_never_changes_the_all_branches_entry() {
        let mut inherited = remote("a", "API_URL", Kind::Config, &["preview"], Some("old"));
        inherited.inherited = true;
        let mut same = remote("b", "SAME", Kind::Config, &["preview"], Some("v"));
        same.inherited = true;
        let mut only = remote("c", "ONLY_ALL", Kind::Config, &["preview"], Some("v"));
        only.inherited = true;
        let opts = Options {
            prune: true,
            git_branch: Some("feature".into()),
            ..Options::default()
        };
        let p = build(
            &local(&[("API_URL", "new"), ("SAME", "v"), ("FRESH", "v")]),
            &[inherited, same, only],
            &Environment::Preview,
            &opts,
        );
        assert!(p.patches.is_empty() && p.splits.is_empty());
        assert!(p.deletes.is_empty() && p.detaches.is_empty());
        assert_eq!(p.creates.len(), 2);
        assert!(
            p.creates
                .iter()
                .all(|c| c.git_branch.as_deref() == Some("feature") && c.target == ["preview"])
        );
        assert_eq!(op(&p, "SAME"), PushOp::Unchanged);
        let note = |k: &str| {
            p.rows
                .iter()
                .find(|r| r.key == k)
                .unwrap()
                .note
                .clone()
                .unwrap()
        };
        assert!(note("SAME").contains("all-branches"), "{}", note("SAME"));
        assert!(note("API_URL").contains("branch feature gets its own entry"));
        assert!(note("ONLY_ALL").contains("kept even with --prune"));
    }

    #[test]
    fn the_table_holds_no_value() {
        let l = local(&[("A", "very-secret-local"), ("B", "very-secret-two")]);
        let r = vec![remote(
            "b",
            "B",
            Kind::Config,
            &["development"],
            Some("very-secret-remote"),
        )];
        let p = build(&l, &r, &Environment::Development, &Options::default());
        let text = format!("{}{}", render(&p), summary(&p));
        assert!(!text.contains("very-secret"), "{text}");
        assert!(text.contains("1 create · 1 update"), "{text}");
    }

    #[test]
    fn entry_failures_are_told_from_run_ending_ones() {
        let refused = PlatformError::Refused {
            status: 400,
            detail: Some("error code bad_request".into()),
        };
        assert_eq!(entry_failure(&refused).as_deref(), Some("bad_request"));
        assert!(entry_failure(&PlatformError::Unauthorized).is_none());
        assert!(entry_failure(&PlatformError::RateLimited { tries: 3 }).is_none());
    }
}
