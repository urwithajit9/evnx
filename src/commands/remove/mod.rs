//! `evnx remove` (alias `rm`): take a variable out of the env file, and with
//! `--template`, `--contract` or `--all`, out of the template, the contract and
//! every environment file too (R1, v0.13.0).
//!
//! Design and every rule id below: `specs/evnx-remove-command-plan.md`, as
//! amended by its §13.
//!
//! # How a run goes
//!
//! 1. **Resolve** the files, the same way `add` and `validate` do: `--env`, else
//!    `--env-name`, else `[defaults] env_name`, else `.env`. The file and where its name came
//!    from are printed every time (S-7).
//! 2. **Plan** every file's new content in memory, each through
//!    [`edit::cut_entries`] or [`contract::remove`], both of which re-read
//!    their result and refuse one that lost anything else (S-3, S-4).
//! 3. **Ask**, unless `--yes`; with no terminal, refuse (S-8). "No" is exit 4.
//! 4. **Apply**: back up each env file, stage every write, and commit them in
//!    order, each only if the file still holds what was read (S-6). A failure
//!    part-way puts back the files already changed and says which (S-5).
//!
//! ⛔ No value is ever printed, in any mode or error (S-1): only names, files
//! and line numbers. `--json` carries none either.

pub mod check;
pub mod contract;
pub mod edit;
pub mod prune;
pub mod rename;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use colored::*;

use crate::core::config::Template;
use crate::core::gitignore::{self, Exposure};
use crate::core::{env_name, glob::glob_match, safe_write};
use crate::utils::path::label;
use crate::utils::prompt::Declined;
use crate::utils::string::count;
use crate::utils::ui;

/// Everything `evnx remove` takes.
#[derive(Debug, Clone, Default)]
pub struct Options {
    pub names: Vec<String>,
    pub path: String,
    /// `--env FILE`, relative to the project folder.
    pub env: Option<String>,
    pub env_name: Option<String>,
    pub template: bool,
    pub contract: bool,
    pub all: bool,
    pub dry_run: bool,
    pub yes: bool,
    pub ignore_missing: bool,
    pub no_backup: bool,
    /// `--allow-dangling`: remove even when a kept line refers to the name
    /// (REM-1).
    pub allow_dangling: bool,
    /// `--all-names`: a pattern may take every variable in a file (REM-2).
    pub all_names: bool,
    pub json: bool,
    pub verbose: bool,
    /// `--check`: read-only; see [`check`].
    pub check: bool,
}

/// What a file is to this command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Env,
    Template,
    Contract,
}

impl Kind {
    /// The flag that brings a file of this kind into scope.
    fn flag(self) -> &'static str {
        match self {
            Kind::Env => "--all",
            Kind::Template => "--template",
            Kind::Contract => "--contract",
        }
    }
}

/// One file `remove` reads: its kind, path, label, the bytes read, and the
/// names it holds.
#[derive(Debug)]
struct Place {
    kind: Kind,
    path: PathBuf,
    label: String,
    original: String,
    names: Vec<String>,
    /// Why `names` may be incomplete: a line of the file cannot be read.
    unread: Option<String>,
}

/// A planned change to one file.
#[derive(Debug)]
struct Change {
    place_index: usize,
    text: String,
    /// Env files and the template: each entry cut. The contract: empty.
    removed: Vec<edit::Removed>,
    /// The contract: each `[vars.NAME]` removed.
    tables: Vec<String>,
}

/// Main entry point for `evnx remove`.
pub fn run(opts: Options) -> Result<()> {
    run_with(opts, &mut |_, _| {})
}

/// [`run`], with a call just before each file is committed: the place tests
/// change a file under a run (E-5) or break the third write (E-3).
pub fn run_with(opts: Options, before_commit: &mut dyn FnMut(usize, &Path)) -> Result<()> {
    if opts.json && !opts.yes && !opts.dry_run {
        return Err(crate::core::verdict::usage(
            "--json needs --yes or --dry-run: it never asks.",
        ));
    }
    if opts.no_backup && !opts.yes && !opts.dry_run {
        return Err(crate::core::verdict::usage(
            "--no-backup needs --yes: the backup is the only copy of what is removed.",
        ));
    }
    if opts.json {
        ui::set_quiet(true);
    }
    let project = Path::new(&opts.path);
    if !project.is_dir() {
        bail!("{} is not a folder (--path)", label(&opts.path));
    }
    check_arguments(project, &opts.names)?;

    let loaded = crate::core::config::load(project)?;
    let cfg = loaded.config;

    // ── Resolve ──────────────────────────────────────────────────────────────
    let mut places: Vec<Place> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let (env_path, env_source) = resolve_env(project, &opts, cfg.defaults.env_name.as_deref())?;
    let mut env_files: Vec<PathBuf> = env_path.iter().cloned().collect();
    // Every environment file, the ones in scope and the ones only checked for
    // the "still present in" hint.
    let mut all_env: Vec<PathBuf> = Vec::new();
    if project.join(env_name::DEFAULT_FILE).is_file() {
        all_env.push(in_dir(project, env_name::DEFAULT_FILE));
    }
    for n in env_name::available(project) {
        all_env.push(in_dir(project, &format!(".env.{n}")));
    }
    one_per_file(&mut all_env);
    if opts.all {
        env_files = all_env.clone();
    }
    // `--env ./.env` is the `.env` listed above: one place, not two.
    if let ([named], Some(known)) = (
        env_files.as_mut_slice(),
        env_path
            .as_ref()
            .and_then(|p| all_env.iter().find(|k| safe_write::same_file(k, p))),
    ) {
        named.clone_from(known);
    }
    // G-2: two files that differ only in case are two files here and one on a
    // case-insensitive filesystem. Said, never merged.
    case_collisions(&all_env);
    for p in &env_files {
        places.push(read_place(Kind::Env, p)?);
    }

    // The environment's own template when there is one (WP-5, FLD-4):
    // `remove X --env-name prod` previews `.env.prod.example`, not the shared
    // `.env.example`.
    let template = {
        use crate::core::resolve::{Flags, Need, TemplateFrom, resolve};
        let flags = Flags {
            env: opts.env.as_deref(),
            env_name: opts.env_name.as_deref(),
            example: None,
        };
        match resolve(project, flags, &cfg, Need::MayCreate) {
            Ok(r) => Template {
                configured: r.template_from != TemplateFrom::Project,
                name: r.template,
            },
            Err(_) => Template::of(project, &cfg),
        }
    };
    let template_path = in_dir(project, &template.name);
    let template_scope = opts.template || opts.all;
    let env_is_template = env_path
        .as_ref()
        .is_some_and(|p| safe_write::same_file(p, &template_path));
    if env_is_template {
        // `--env .env.example`: already read above, as the file in scope.
    } else if template_path.is_file() {
        // Out of scope it is read only for the hint, and never stops a run.
        match read_place(Kind::Template, &template_path) {
            Ok(p) => places.push(p),
            Err(e) if template_scope => return Err(e),
            Err(_) => {}
        }
    } else if opts.template {
        bail!(
            "there is no template to remove from: {} does not exist{}",
            label(&template_path.to_string_lossy()),
            if template.configured {
                " (named by [defaults] example)"
            } else {
                ""
            }
        );
    } else if opts.all {
        notes.push(format!(
            "no template ({}), skipped",
            label(&template_path.to_string_lossy())
        ));
    }

    let contract_scope = opts.contract || opts.all;
    match &loaded.source {
        Some(src) => match read_place(Kind::Contract, src) {
            Ok(p) => places.push(p),
            Err(e) if contract_scope => return Err(e),
            Err(_) => {}
        },
        None if opts.contract => bail!(
            "there is no .evnx.toml to remove from (--contract): this project has no contract"
        ),
        None if opts.all => notes.push("no .evnx.toml, skipped".to_string()),
        None => {}
    }
    // Env files outside the scope are read only for the hint.
    for p in all_env.iter().filter(|p| !env_files.contains(p)) {
        if let Ok(place) = read_place(Kind::Env, p) {
            places.push(place);
        }
    }
    let in_scope = |p: &Place| match p.kind {
        Kind::Env => env_files.contains(&p.path),
        Kind::Template => template_scope,
        Kind::Contract => contract_scope,
    };

    // ── Match ────────────────────────────────────────────────────────────────
    let matches = |p: &Place| -> BTreeSet<String> {
        p.names
            .iter()
            .filter(|k| opts.names.iter().any(|pat| glob_match(pat, k)))
            .cloned()
            .collect()
    };
    // Checked before matching: an unread name is not an absent one.
    if let Some(why) = places
        .iter()
        .filter(|p| in_scope(p))
        .find_map(|p| p.unread.as_deref())
    {
        return Err(anyhow::anyhow!("{why}"));
    }
    let mut missing: Vec<&String> = Vec::new();
    for pat in &opts.names {
        let found = places
            .iter()
            .filter(|p| in_scope(p))
            .any(|p| p.names.iter().any(|k| glob_match(pat, k)));
        if !found {
            missing.push(pat);
        }
    }
    if !missing.is_empty() && !opts.ignore_missing {
        bail!("{}", not_found(&missing, &places, &in_scope));
    }
    // S-10, REM-2: a pattern that takes every variable in a file is said
    // out loud. `--yes` alone is what a script with an empty `"${PREFIX}*"`
    // passes, so it needs `--all-names`, or the count typed in a terminal.
    if !opts.all_names && !opts.dry_run {
        for p in places
            .iter()
            .filter(|p| in_scope(p) && p.kind != Kind::Contract)
        {
            let wide = opts
                .names
                .iter()
                .filter(|pat| pat.contains(['*', '?']))
                .any(|pat| !p.names.is_empty() && p.names.iter().all(|k| glob_match(pat, k)));
            if !wide {
                continue;
            }
            let n = p.names.len();
            if !opts.yes && !opts.json && crate::utils::term::can_prompt() {
                let typed: String = dialoguer::Input::new()
                    .with_prompt(format!(
                        "{} matches every variable in {} ({}). Type {n} to remove them all",
                        opts.names.join(" "),
                        p.label,
                        count(n, "variable")
                    ))
                    .allow_empty(true)
                    .interact_text()?;
                if typed.trim() == n.to_string() {
                    continue;
                }
                bail!("nothing was removed: {} was not typed", n);
            }
            bail!(
                "{} matches every variable in {} ({}), so nothing was removed. Pass --all-names \
                 if that is what you mean; --dry-run lists them.",
                opts.names.join(" "),
                p.label,
                count(n, "variable")
            );
        }
    }

    // ── Plan ─────────────────────────────────────────────────────────────────
    let mut changes: Vec<Change> = Vec::new();
    let mut removed_names: BTreeSet<String> = BTreeSet::new();
    for (i, p) in places.iter().enumerate().filter(|(_, p)| in_scope(p)) {
        let m = matches(p);
        if m.is_empty() {
            continue;
        }
        removed_names.extend(m.iter().cloned());
        changes.push(match p.kind {
            Kind::Contract => Change {
                place_index: i,
                text: contract::remove(&p.original, &m, &p.label)?,
                removed: Vec::new(),
                tables: m.into_iter().collect(),
            },
            _ => {
                let cut = edit::cut_entries(&p.original, &m, &p.label)?;
                // REM-1: a kept line that still uses a removed name would read
                // as `http://h/` or a literal `${PORT}`, and evnx itself could
                // no longer parse the file.
                let left = edit::dangling(&p.original, &m);
                if !left.is_empty() && !opts.allow_dangling {
                    let lines: Vec<String> = left
                        .iter()
                        .map(|(line, key, name)| {
                            format!("  {} line {line}: {key} uses ${{{name}}}", p.label)
                        })
                        .collect();
                    bail!(
                        "{} still uses {}, so nothing was changed:\n{}\n\
                         Rewrite those lines first, or pass --allow-dangling.",
                        if left.len() == 1 {
                            "a line that stays".to_string()
                        } else {
                            format!("{} lines that stay", left.len())
                        },
                        m.iter().cloned().collect::<Vec<_>>().join(", "),
                        lines.join("\n")
                    );
                }
                Change {
                    place_index: i,
                    text: cut.text,
                    removed: cut.removed,
                    tables: Vec::new(),
                }
            }
        });
    }
    let still: Vec<(String, String, &'static str)> = places
        .iter()
        .filter(|p| !in_scope(p))
        .flat_map(|p| {
            removed_names
                .iter()
                .filter(|n| p.names.contains(n))
                .map(|n| {
                    let place = if p.kind == Kind::Contract {
                        format!("{} [vars]", p.label)
                    } else {
                        p.label.clone()
                    };
                    (n.clone(), place, p.kind.flag())
                })
                .collect::<Vec<_>>()
        })
        .collect();
    // C-4: the contract still requires a name that leaves the env file.
    let still_required: Vec<&String> = if contract_scope {
        Vec::new()
    } else {
        removed_names
            .iter()
            .filter(|n| cfg.vars.get(*n).is_some_and(|v| v.is_required()))
            .collect()
    };

    // S-15, S-16: git and the env files that change.
    let mut tracked: Vec<String> = Vec::new();
    let mut unignored: Vec<String> = Vec::new();
    if gitignore::in_work_tree(project) {
        for c in &changes {
            let p = &places[c.place_index];
            if p.kind != Kind::Env {
                continue;
            }
            let name = p.path.file_name().unwrap_or_default().to_string_lossy();
            match gitignore::exposure(project, &name) {
                Exposure::Tracked => tracked.push(p.label.clone()),
                // The copy is named only when git would take it too (T17-5).
                Exposure::Unignored => {
                    let copy = format!("{name}.bak");
                    let both = !opts.no_backup
                        && gitignore::exposure(project, &copy) == Exposure::Unignored;
                    unignored.push(if both {
                        format!("{} is not covered by .gitignore: it and its .bak copy could be committed", p.label)
                    } else {
                        format!("{} is not covered by .gitignore: it could be committed", p.label)
                    });
                }
                Exposure::Protected => {}
            }
        }
    }
    if opts.no_backup && !tracked.is_empty() && !opts.dry_run {
        bail!(
            "--no-backup is refused for a file git tracks ({}): keep the backup.",
            tracked.join(", ")
        );
    }

    let resolved = env_path.as_ref().map(|p| (p, env_source));

    // ── Dry run ──────────────────────────────────────────────────────────────
    if opts.dry_run {
        if opts.json {
            print_json(true, resolved, &places, &changes, &still, &missing, &[])?;
        } else {
            print_resolved(resolved);
            println!("Dry run: nothing was written.");
            print_changes(&places, &changes, &in_scope);
            print_still(&still, &opts);
            for n in &notes {
                println!("  {}", n.dimmed());
            }
        }
        warn_after(&still_required, &tracked, &unignored);
        return Ok(());
    }

    if changes.is_empty() {
        // Only reachable with --ignore-missing.
        if opts.json {
            print_json(false, resolved, &places, &changes, &still, &missing, &[])?;
        } else {
            print_resolved(resolved);
            ui::say("  Nothing to remove.");
        }
        return Ok(());
    }

    // ── Ask ──────────────────────────────────────────────────────────────────
    if !opts.yes {
        print_resolved(resolved);
        print_changes(&places, &changes, &in_scope);
        print_still(&still, &opts);
        warn_after(&still_required, &tracked, &unignored);
        let required_in_contract: Vec<&String> = changes
            .iter()
            .flat_map(|c| &c.tables)
            .filter(|n| cfg.vars.get(*n).is_some_and(|v| v.is_required()))
            .collect();
        let question = format!(
            "Remove {} from {}{}{}?",
            crate::utils::string::name_list(&removed_names.iter().collect::<Vec<_>>()),
            count(changes.len(), "place"),
            if required_in_contract.is_empty() {
                String::new()
            } else {
                format!(
                    " (the contract marks {} required)",
                    required_in_contract
                        .iter()
                        .map(|s| s.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            },
            match resolved {
                Some((p, Source::Configured))
                    if env_name::name_of(&p.to_string_lossy()) == Some("production") =>
                    " — .env.production, from [defaults] env_name",
                _ => "",
            }
        );
        let example = crate::core::shell::rerun("--yes");
        if !crate::utils::prompt::confirm(&question, false, &example)? {
            println!("  Cancelled; nothing was changed.");
            return Err(Declined.into());
        }
    } else {
        print_resolved(resolved);
        warn_after(&still_required, &tracked, &unignored);
    }

    // ── Apply ────────────────────────────────────────────────────────────────
    let backups = apply(&places, &changes, opts.no_backup, before_commit)?;

    if opts.json {
        print_json(
            false, resolved, &places, &changes, &still, &missing, &backups,
        )?;
        return Ok(());
    }
    for (c, b) in changes.iter().zip(&backups) {
        let p = &places[c.place_index];
        let what = describe(c);
        let backup = b
            .as_ref()
            .map(|b| {
                let shown = label(&b.to_string_lossy());
                if b.replaced {
                    format!("   backup {shown} (replaced the previous backup)")
                } else {
                    format!("   backup {shown}")
                }
            })
            .unwrap_or_default();
        ui::success(format!("{:<18} removed {what}{}", p.label, backup.dimmed()));
    }
    print_still(&still, &opts);
    for n in &notes {
        ui::say(format!("  {}", n.dimmed()));
    }
    // S-20: removal is not rotation. FLD-9: name the copies this run kept.
    let kept: Vec<&safe_write::Backup> = backups.iter().flatten().collect();
    // Only the places that apply (T17-6): it named git history and vault
    // versions for a file no commit held, in a project with no vault.
    let mut left: Vec<String> = kept.iter().map(|b| label(&b.to_string_lossy())).collect();
    let touched: Vec<PathBuf> = changes
        .iter()
        .map(|c| &places[c.place_index])
        .filter(|p| p.kind != Kind::Contract)
        .map(|p| p.path.clone())
        .collect();
    if crate::core::gitignore::exposures(&touched)
        .into_iter()
        .flatten()
        .any(|v| v.committed)
    {
        left.push("git history".to_string());
    }
    if cfg.cloud.vault.is_some() {
        left.push("any vault version already pushed".to_string());
    }
    if left.is_empty() {
        ui::info("Rotate the value at the provider if it was ever real.");
    } else {
        ui::info(format!(
            "The value still exists in {}. Rotate it at the provider if it was ever real.",
            left.join(", ")
        ));
    }
    for b in &kept {
        ui::say(format!(
            "  {}",
            format!(
                "undo: {}   delete the copy: evnx undo --clear {}",
                b.undo(),
                b.file_shown()
            )
            .dimmed()
        ));
    }
    Ok(())
}

/// Where the env file's name came from (S-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    File,
    Flag,
    Configured,
    Default,
}

impl Source {
    fn text(self) -> &'static str {
        match self {
            Source::File => "--env",
            Source::Flag => "--env-name",
            Source::Configured => "from [defaults] env_name",
            Source::Default => "default",
        }
    }
    fn json(self) -> &'static str {
        match self {
            Source::File => "env",
            Source::Flag => "env_name",
            Source::Configured => "defaults.env_name",
            Source::Default => "default",
        }
    }
}

/// The env file in scope without `--all`, and where its name came from. With
/// `--all` and no `.env`, `None`: every other place is still in scope.
fn resolve_env(
    project: &Path,
    opts: &Options,
    configured: Option<&str>,
) -> Result<(Option<PathBuf>, Source)> {
    // The names stay in the suggested command: `evnx remove --env-name prod`
    // alone removes nothing.
    let command = std::iter::once("remove".to_string())
        .chain(opts.names.iter().map(|n| crate::core::shell::word(n)))
        .collect::<Vec<_>>()
        .join(" ");
    if let Some(file) = &opts.env {
        let path = crate::commands::set::locate(project, Some(file), None, &command)?;
        return Ok((Some(path), Source::File));
    }
    let (name, source) = match (&opts.env_name, configured) {
        (Some(n), _) => (Some(n.as_str()), Source::Flag),
        (None, Some(n)) => (Some(n), Source::Configured),
        (None, None) => (None, Source::Default),
    };
    if opts.all && opts.env_name.is_none() {
        let p = in_dir(project, env_name::DEFAULT_FILE);
        return Ok((p.is_file().then_some(p), Source::Default));
    }
    let path = env_name::resolve(project, name)?;
    if !path.is_file() {
        if path.exists() {
            bail!("{} is not a file", label(&path.to_string_lossy()));
        }
        bail!(
            "{}\n  Nothing was removed.",
            crate::core::resolve::not_found(project, &label(&path.to_string_lossy()), &command)
        );
    }
    Ok((Some(path), source))
}

/// G-2: warn about env files whose names differ only in case. Each is read and
/// edited as the separate file it is; a filesystem that folds case cannot hold
/// both, so on one of those this never fires.
pub(crate) fn case_collisions(files: &[PathBuf]) {
    let mut seen: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for f in files {
        let name = f.file_name().unwrap_or_default().to_string_lossy();
        seen.entry(name.to_lowercase())
            .or_default()
            .push(name.into_owned());
    }
    for names in seen.values().filter(|n| n.len() > 1) {
        ui::warning(format!(
            "{} differ only in case: treated as separate files here, but they are one file \
             on a case-insensitive filesystem (macOS, Windows)",
            names.join(" and ")
        ));
    }
}

/// Keep the first of several paths that are one file (links).
fn one_per_file(paths: &mut Vec<PathBuf>) {
    let mut kept: Vec<PathBuf> = Vec::new();
    paths.retain(|p| {
        let new = !kept.iter().any(|k| safe_write::same_file(k, p));
        if new {
            kept.push(p.clone());
        }
        new
    });
}

/// `file` in `project`, as a person types it from there.
fn in_dir(project: &Path, file: &str) -> PathBuf {
    if project == Path::new(".") {
        PathBuf::from(file)
    } else {
        project.join(file)
    }
}

/// Read one file, refusing what cannot be edited in place (R-13, A-20).
fn read_place(kind: Kind, path: &Path) -> Result<Place> {
    let shown = if kind == Kind::Contract {
        ui::short_path(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()))
    } else {
        label(&path.to_string_lossy())
    };
    let meta = std::fs::metadata(path).with_context(|| format!("reading {shown}"))?;
    if !meta.is_file() {
        bail!("{shown} is not a regular file");
    }
    if meta.permissions().readonly() {
        bail!("{shown} is read-only, so nothing was changed");
    }
    let bytes = std::fs::read(path).with_context(|| format!("reading {shown}"))?;
    let original = String::from_utf8(bytes)
        .map_err(|_| anyhow::anyhow!("{shown} is not UTF-8 text, so nothing was changed"))?;
    let (names, unread) = match kind {
        Kind::Contract => (contract::declared(&original, &shown)?, None),
        _ => {
            let doc = edit::document(&original);
            let unread = doc.problems.first().map(|p| {
                format!(
                    "{shown} has a line evnx cannot read, so a name could be hidden behind it \
                     and nothing was changed:\n  {}\n  Fix it first; `evnx validate` lists \
                     every problem.",
                    p.describe()
                )
            });
            (edit::keys(&doc), unread)
        }
    };
    Ok(Place {
        kind,
        path: path.to_path_buf(),
        label: shown,
        original,
        names,
        unread,
    })
}

/// S-11: an argument a shell made out of an unquoted glob is a file name.
/// Since D12, `.` and `-` can be in a key, so only an argument that names an
/// existing path and no variable is refused for that.
fn check_arguments(project: &Path, names: &[String]) -> Result<()> {
    for n in names {
        if n.is_empty() {
            bail!("a variable name cannot be empty");
        }
        if let Some((k, _)) = n.split_once('=') {
            bail!("give only the name to remove, not a value: `evnx remove {k}`");
        }
        let ok = n
            .chars()
            .all(|c| c.is_alphanumeric() || "_*?.-".contains(c));
        if !ok {
            bail!(
                "'{n}' is not a variable name or a glob. If your shell expanded a glob into \
                 file names, quote it: evnx remove 'NAME_*'"
            );
        }
        if (n.contains('.') || n.contains('-'))
            && (Path::new(n).exists() || project.join(n).exists())
        {
            bail!(
                "'{n}' is a file here, not a variable name: did your shell expand an unquoted \
                 glob? Quote it: evnx remove 'NAME_*'"
            );
        }
    }
    Ok(())
}

/// "X is not in .env", with a near miss and wherever it is instead.
fn not_found(missing: &[&String], places: &[Place], in_scope: &dyn Fn(&Place) -> bool) -> String {
    let scope: Vec<&str> = places
        .iter()
        .filter(|p| in_scope(p))
        .map(|p| p.label.as_str())
        .collect();
    let mut out = Vec::new();
    for m in missing {
        let where_ = if scope.is_empty() {
            "any file in scope".to_string()
        } else {
            scope.join(", ")
        };
        let mut s = format!("{m} is not in {where_}.");
        let elsewhere: Vec<String> = places
            .iter()
            .filter(|p| !in_scope(p) && p.names.iter().any(|k| glob_match(m, k)))
            .map(|p| format!("\n  It is in {}: add {}", p.label, p.kind.flag()))
            .collect();
        s.extend(elsewhere);
        // Not the name itself: when it is only in a file out of scope, the
        // line above already says where, and "Did you mean X?" for X is noise.
        let all: BTreeSet<&str> = places
            .iter()
            .flat_map(|p| p.names.iter().map(String::as_str))
            .filter(|k| *k != m.as_str())
            .collect();
        let near = all
            .iter()
            .find(|k| k.eq_ignore_ascii_case(m))
            .copied()
            .or_else(|| {
                crate::utils::string::closest(m, all.iter().map(|k| (*k, *k)))
                    .first()
                    .copied()
            });
        if let Some(k) = near {
            s.push_str(&format!(
                "\n  Did you mean {k}?  (names are case-sensitive)"
            ));
        }
        out.push(s);
    }
    out.push("Pass --ignore-missing to treat a missing name as already removed.".to_string());
    out.join("\n")
}

fn describe(c: &Change) -> String {
    if !c.tables.is_empty() {
        return c
            .tables
            .iter()
            .map(|t| format!("[vars.{}]", crate::core::spec::toml_key(t)))
            .collect::<Vec<_>>()
            .join(", ");
    }
    let mut by_name: BTreeMap<&str, Vec<&edit::Removed>> = BTreeMap::new();
    for r in &c.removed {
        by_name.entry(&r.name).or_default().push(r);
    }
    by_name
        .iter()
        .map(|(n, rs)| {
            let lines: Vec<String> = rs.iter().map(|r| r.line.to_string()).collect();
            let comments = rs.iter().filter(|r| r.lines[0] < r.line).count();
            format!(
                "{n} ({} {}{})",
                if lines.len() == 1 { "line" } else { "lines" },
                lines.join(", "),
                if comments > 0 {
                    format!(", with {}", count(comments, "attached comment line"))
                } else {
                    String::new()
                }
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn print_resolved(resolved: Option<(&PathBuf, Source)>) {
    if let Some((p, s)) = resolved {
        let abs = std::path::absolute(p).unwrap_or_else(|_| p.clone());
        ui::say(format!("  {:<9} {} ({})", "file", abs.display(), s.text()));
    }
}

/// What a run would do, file by file: the dry run, and before the question.
fn print_changes(places: &[Place], changes: &[Change], in_scope: &dyn Fn(&Place) -> bool) {
    for c in changes {
        let p = &places[c.place_index];
        println!("  {:<18} would remove {}", p.label, describe(c));
    }
    // E-4: in scope, nothing to remove there.
    for (i, p) in places.iter().enumerate() {
        if in_scope(p) && !changes.iter().any(|c| c.place_index == i) {
            println!("  {:<18} {}", p.label, "not present".dimmed());
        }
    }
}

fn print_still(still: &[(String, String, &'static str)], opts: &Options) {
    if still.is_empty() {
        return;
    }
    ui::say("  still present in:");
    for (n, place, _) in still {
        ui::say(format!("    {place:<18} {n}"));
    }
    // Commands to copy, one per place the name is still in (WP-10): "add
    // --template" read as a hint about a flag, not as something to run.
    ui::say("  to remove it there too, run:");
    let mut flags: Vec<&'static str> = Vec::new();
    for (_, _, flag) in still {
        if !flags.contains(flag) {
            flags.push(flag);
        }
    }
    for flag in flags {
        let mut names: Vec<&str> = Vec::new();
        for (n, _, f) in still {
            if *f == flag && !names.contains(&n.as_str()) {
                names.push(n);
            }
        }
        let ctx =
            crate::core::shell::context(&opts.path, opts.env.as_deref(), opts.env_name.as_deref());
        ui::say(format!("    evnx remove {} {flag}{ctx}", names.join(" ")));
    }
}

fn warn_after(required: &[&String], tracked: &[String], unignored: &[String]) {
    for n in required {
        ui::warning(format!(
            "{n} is required in .evnx.toml [vars]: `evnx validate` will now report it missing. \
             Add --contract to remove the declaration too."
        ));
    }
    for f in tracked {
        ui::warning(format!(
            "{f} is tracked by git: the removed value stays in its history"
        ));
    }
    for warning in unignored {
        ui::warning(warning);
    }
}

/// Lock, back up, stage, then commit each change; on a failure, put back the
/// files already committed (E-7, S-5, S-6, in [`safe_write::replace_all`]).
/// Returns each change's backup.
fn apply(
    places: &[Place],
    changes: &[Change],
    no_backup: bool,
    before_commit: &mut dyn FnMut(usize, &Path),
) -> Result<Vec<Option<safe_write::Backup>>> {
    let files: Vec<safe_write::Replacement<'_>> = changes
        .iter()
        .map(|c| {
            let p = &places[c.place_index];
            let env = p.kind == Kind::Env;
            safe_write::Replacement {
                path: &p.path,
                label: &p.label,
                original: p.original.as_bytes(),
                content: c.text.as_bytes(),
                private: env,
                // Env files hold the only copy of a secret; the template and
                // the contract are committed, so git keeps theirs (S-14).
                backup: env && !no_backup,
            }
        })
        .collect();
    safe_write::replace_all(&files, before_commit)
}

/// `--json` (§7.2): names, files and lines only, never a value.
fn print_json(
    dry_run: bool,
    resolved: Option<(&PathBuf, Source)>,
    places: &[Place],
    changes: &[Change],
    still: &[(String, String, &'static str)],
    missing: &[&String],
    backups: &[Option<safe_write::Backup>],
) -> Result<()> {
    let mut removed = Vec::new();
    for c in changes {
        let file = &places[c.place_index].label;
        for r in &c.removed {
            removed.push(serde_json::json!({ "name": r.name, "file": file, "lines": r.lines }));
        }
        for t in &c.tables {
            removed
                .push(serde_json::json!({ "name": t, "file": file, "table": format!("vars.{}", crate::core::spec::toml_key(t)) }));
        }
    }
    let doc = serde_json::json!({
        "schema_version": 1,
        "dry_run": dry_run,
        "resolved": resolved.map(|(p, s)| serde_json::json!({
            "env_file": std::path::absolute(p).unwrap_or_else(|_| p.clone()),
            "source": s.json(),
        })),
        "removed": removed,
        "still_present": still.iter().map(|(n, w, f)| serde_json::json!({
            "name": n, "where": w, "flag": f,
        })).collect::<Vec<_>>(),
        "missing": missing,
        "backups": backups.iter().flatten().map(|b| label(&b.to_string_lossy())).collect::<Vec<_>>(),
    });
    crate::core::json::emit(&doc, 1, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let d = tempfile::TempDir::new().unwrap();
        for (n, c) in files {
            std::fs::write(d.path().join(n), c).unwrap();
        }
        d
    }

    fn all_yes(d: &tempfile::TempDir, name: &str) -> Options {
        Options {
            names: vec![name.to_string()],
            path: d.path().to_string_lossy().into_owned(),
            all: true,
            yes: true,
            ..Options::default()
        }
    }

    fn read(d: &tempfile::TempDir, n: &str) -> String {
        std::fs::read_to_string(d.path().join(n)).unwrap()
    }

    const FILES: &[(&str, &str)] = &[
        (".env", "X=1\nY=1\n"),
        (".env.production", "X=2\nY=2\n"),
        (".env.staging", "X=3\nY=3\n"),
        (".env.example", "X=\nY=\n"),
    ];

    /// E-5, S-6: a file changed between the read and the write is not
    /// overwritten, and the files already written are put back.
    #[test]
    fn e5_a_file_changed_under_the_run_is_left_alone_and_the_rest_put_back() {
        let d = project(FILES);
        let err = run_with(all_yes(&d, "X"), &mut |i, path| {
            if i == 1 {
                std::fs::write(path, "X=2\nY=2\nZ=someone else\n").unwrap();
            }
        })
        .unwrap_err()
        .to_string();
        assert!(err.contains("changed while evnx was running"), "{err}");
        assert!(err.contains("Put back as they were: "), "{err}");
        assert_eq!(read(&d, ".env"), "X=1\nY=1\n");
        assert_eq!(read(&d, ".env.production"), "X=2\nY=2\nZ=someone else\n");
        assert_eq!(read(&d, ".env.staging"), "X=3\nY=3\n");
        assert_eq!(read(&d, ".env.example"), "X=\nY=\n");
    }

    /// E-3, S-5: the third write fails; the first two are restored and the
    /// error says exactly which.
    #[test]
    fn e3_a_failed_third_write_restores_the_first_two() {
        let d = project(FILES);
        let err = run_with(all_yes(&d, "X"), &mut |i, path| {
            if i == 2 {
                std::fs::remove_file(path).unwrap();
                std::fs::create_dir(path).unwrap();
            }
        })
        .unwrap_err()
        .to_string();
        let staging = d.path().join(".env.staging").to_string_lossy().into_owned();
        assert!(err.contains(&format!("{staging} was not changed")), "{err}");
        let env = d.path().join(".env").to_string_lossy().into_owned();
        let prod = d
            .path()
            .join(".env.production")
            .to_string_lossy()
            .into_owned();
        assert!(
            err.contains(&format!("Put back as they were: {env}, {prod}.")),
            "{err}"
        );
        assert!(err.contains("Not reached: "), "{err}");
        assert_eq!(read(&d, ".env"), "X=1\nY=1\n");
        assert_eq!(read(&d, ".env.production"), "X=2\nY=2\n");
        assert_eq!(read(&d, ".env.example"), "X=\nY=\n");
        // The backups were taken first and stay.
        assert_eq!(read(&d, ".env.bak"), "X=1\nY=1\n");
    }

    #[test]
    fn the_hook_does_nothing_on_a_good_run() {
        let d = project(FILES);
        run_with(all_yes(&d, "X"), &mut |_, _| {}).unwrap();
        for (n, _) in FILES {
            assert!(!read(&d, n).contains('X'), "{n}");
        }
    }
}

#[cfg(test)]
mod interruption_tests {
    use super::*;

    /// E-6: the new text is staged in a temp file beside the target before any
    /// target changes, so an interruption at that point (the hook runs exactly
    /// there) leaves every original whole. The write path is temp file, then
    /// rename: `Staged::commit` is `persist`, and the file is a new inode.
    #[test]
    fn e6_nothing_visible_changes_until_the_rename() {
        let d = tempfile::TempDir::new().unwrap();
        let files = [(".env", "X=1\nY=1\n"), (".env.staging", "X=2\nY=2\n")];
        for (n, c) in files {
            std::fs::write(d.path().join(n), c).unwrap();
        }
        let before: Vec<(String, String)> = files
            .iter()
            .map(|(n, c)| (n.to_string(), c.to_string()))
            .collect();
        let dir = d.path().to_path_buf();
        let mut staged_seen = 0;
        run_with(
            Options {
                names: vec!["X".into()],
                path: dir.to_string_lossy().into_owned(),
                all: true,
                yes: true,
                ..Options::default()
            },
            &mut |i, _| {
                if i == 0 {
                    // Before the first rename: both new texts are staged, no
                    // original has changed.
                    staged_seen = std::fs::read_dir(&dir)
                        .unwrap()
                        .filter_map(|e| e.ok())
                        .filter(|e| {
                            let n = e.file_name().to_string_lossy().into_owned();
                            n.starts_with(".evnx-") && n.ends_with(".tmp")
                        })
                        .count();
                    for (n, c) in &before {
                        assert_eq!(&std::fs::read_to_string(dir.join(n)).unwrap(), c);
                    }
                }
            },
        )
        .unwrap();
        assert_eq!(staged_seen, 2);
        // And after: no temp file is left, the lock is gone.
        let left: Vec<String> = std::fs::read_dir(d.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".tmp") || n.ends_with(".lock"))
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }

    /// E-6, the failure half: a staged write that never reaches the rename
    /// (dropped, as when the process dies or `commit` is not reached) leaves
    /// the target byte for byte as it was, and no temp file behind.
    #[test]
    fn e6_a_staged_write_dropped_before_the_rename_leaves_the_original() {
        let d = tempfile::TempDir::new().unwrap();
        let p = d.path().join(".env");
        std::fs::write(&p, "ORIGINAL=1\n").unwrap();
        let staged = safe_write::stage_private(&p, b"NEW=2\n").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "ORIGINAL=1\n");
        drop(staged);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "ORIGINAL=1\n");
        let tmp = std::fs::read_dir(d.path())
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".tmp")
            })
            .count();
        assert_eq!(tmp, 0);
    }

    /// E-6: the commit is a rename, not a rewrite in place: a handle opened
    /// before it still reads the old bytes, which no truncate-and-write could
    /// leave.
    #[cfg(unix)]
    #[test]
    fn e6_commit_replaces_the_file_rather_than_rewriting_it() {
        let d = tempfile::TempDir::new().unwrap();
        let p = d.path().join(".env");
        std::fs::write(&p, "ORIGINAL=1\n").unwrap();
        let mut old = std::fs::File::open(&p).unwrap();
        safe_write::stage_private(&p, b"NEW=2\n")
            .unwrap()
            .commit()
            .unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "NEW=2\n");
        let mut text = String::new();
        std::io::Read::read_to_string(&mut old, &mut text).unwrap();
        assert_eq!(text, "ORIGINAL=1\n");
    }
}
