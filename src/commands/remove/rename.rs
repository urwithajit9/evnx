//! `evnx rename OLD NEW`: rename a variable where it stands (DOGF-6).
//!
//! It lives under `remove` because it plans and writes files the same way, and
//! with `--force` it deletes a line, which only this folder may do
//! (`tests/architecture.rs::r1_only_remove_deletes_env_entries`).
//!
//! Only the name's own bytes change: the line keeps its place, value, quotes,
//! comments and `export`. `${OLD}` in another value becomes `${NEW}`, and the
//! result is read back: every value must be what it was.
//!
//! ⛔ No value is ever printed.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use toml_edit::ImDocument;

use super::{Kind, Place, contract, edit, in_dir, read_place};
use crate::core::parser::{Document, Parser};
use crate::core::{config, env_name, env_set, safe_write, spec::toml_key};
use crate::utils::path::label;
use crate::utils::prompt::Declined;
use crate::utils::ui;

/// Everything `evnx rename` takes.
#[derive(Debug, Clone, Default)]
pub struct Options {
    pub old: String,
    pub new: String,
    pub dir: String,
    pub env: Option<String>,
    pub env_name: Option<String>,
    /// Every environment file, the template and the contract.
    pub all: bool,
    /// `NEW` may exist already: its line stays and `OLD`'s goes.
    pub force: bool,
    /// List the source lines that still say `OLD`.
    pub code: bool,
    pub dry_run: bool,
    pub yes: bool,
}

/// Run `evnx rename`.
pub fn run(opts: Options) -> Result<()> {
    let (old, new) = (opts.old.as_str(), opts.new.as_str());
    for n in [old, new] {
        if env_set::check_name(n).is_err() {
            bail!("'{n}' is not a variable name (for example PORT or DATABASE_URL)");
        }
    }
    // Only the new name: `1BAD` may be there already, and this is the way out.
    if new.starts_with(|c: char| c.is_ascii_digit()) {
        bail!("'{new}' starts with a digit, so a shell cannot use it. Start it with a letter or _");
    }
    if old == new {
        bail!("both names are {old}: nothing to rename");
    }

    let project = Path::new(&opts.dir);
    let everywhere = every_place(project)?;
    let places: Vec<Place> = if opts.all {
        everywhere
    } else {
        let path = crate::commands::set::locate(
            project,
            opts.env.as_deref(),
            opts.env_name.as_deref(),
            "rename",
        )?;
        let one = read_place(Kind::Env, &path)?;
        // Said once the rename is done: where OLD still is.
        let mut v = vec![one];
        v.extend(
            everywhere
                .into_iter()
                .filter(|p| !same_file(&p.path, &path)),
        );
        v
    };
    let scope = if opts.all { places.len() } else { 1 };
    let (within, outside) = places.split_at(scope);
    if let Some(why) = within.iter().find_map(|p| p.unread.as_deref()) {
        bail!("{why}");
    }

    if !within.iter().any(|p| p.names.iter().any(|n| n == old)) {
        bail!("{}", missing(old, new, within, outside));
    }

    // ── Plan.
    let mut changes: Vec<(&Place, String)> = Vec::new();
    let mut differ: Vec<&str> = Vec::new();
    for p in within {
        let has = |n: &str| p.names.iter().any(|k| k == n);
        if has(old) && has(new) {
            if !opts.force {
                bail!(
                    "{new} is already in {}, so nothing was renamed.\n  \
                     --force keeps {new}'s own line there and removes {old}'s.",
                    p.label
                );
            }
            if p.kind != Kind::Contract && !same_value(&p.original, old, new, &p.label)? {
                differ.push(&p.label);
            }
        }
        let text = match p.kind {
            Kind::Contract => {
                let table = match has(old) {
                    true => rename_table(&p.original, old, new, &p.label)?,
                    false => p.original.clone(),
                };
                rename_in_targets(&table, old, new)?
            }
            _ => rename_entry(&p.original, old, new, &p.label)?,
        };
        if text != p.original {
            changes.push((p, text));
        }
    }

    // ── Say, then ask.
    let show = opts.dry_run || !opts.yes;
    for (p, _) in &changes {
        if show {
            ui::say(format!("  {:<18} {old} → {new}", p.label));
        }
    }
    if !differ.is_empty() {
        ui::warning(format!(
            "{old} and {new} hold different values in {}: {new}'s is kept, {old}'s goes",
            differ.join(", ")
        ));
    }
    if opts.dry_run {
        ui::say("Dry run: nothing was written.");
    } else {
        if !opts.yes {
            let files = crate::utils::string::count(changes.len(), "file");
            let example = crate::core::shell::rerun("--yes");
            if !crate::utils::prompt::confirm(
                &format!("Rename {old} to {new} in {files}?"),
                false,
                &example,
            )? {
                ui::say("  Cancelled; nothing was changed.");
                return Err(Declined.into());
            }
        }
        let files: Vec<safe_write::Replacement<'_>> = changes
            .iter()
            .map(|(p, text)| safe_write::Replacement {
                path: &p.path,
                label: &p.label,
                original: p.original.as_bytes(),
                content: text.as_bytes(),
                private: p.kind == Kind::Env,
                backup: true,
            })
            .collect();
        let backups = safe_write::replace_all(&files, &mut |_, _| {})?;
        for ((p, _), b) in changes.iter().zip(&backups) {
            let undo = b
                .as_ref()
                .map(|b| format!("   undo: {}", b.undo()))
                .unwrap_or_default();
            ui::success(format!("{:<18} {old} → {new}{undo}", p.label));
        }
    }

    // ── What still says OLD.
    let left: Vec<&str> = outside
        .iter()
        .filter(|p| p.names.iter().any(|n| n == old))
        .map(|p| p.label.as_str())
        .collect();
    if !left.is_empty() {
        ui::say(format!(
            "  {old} is still in {}. To rename it everywhere: evnx rename {old} {new} --all{}",
            left.join(", "),
            crate::core::shell::context(&opts.dir, None, None)
        ));
    }
    if opts.code {
        let hits = in_code(project, old)?;
        if hits.is_empty() {
            ui::say(format!("  No source file says {old}."));
        } else {
            // The answer to `--code`, so `-q` keeps it. ⛔ Places only: a line
            // of source can hold a value.
            println!("  Source that still says {old} (evnx does not edit code):");
            for h in &hits {
                println!("    {h}");
            }
        }
    }
    Ok(())
}

/// Every env file, the template and the contract that exist and can be read.
fn every_place(project: &Path) -> Result<Vec<Place>> {
    if !project.is_dir() {
        bail!("{} is not a folder (-C)", label(&project.to_string_lossy()));
    }
    let loaded = config::load(project)?;
    let mut files: Vec<(Kind, PathBuf)> = Vec::new();
    let base = in_dir(project, env_name::DEFAULT_FILE);
    if base.is_file() {
        files.push((Kind::Env, base));
    }
    for n in env_name::available(project) {
        files.push((Kind::Env, in_dir(project, &format!(".env.{n}"))));
    }
    let mut seen: Vec<PathBuf> = Vec::new();
    files.retain(|(_, p)| {
        let new = !seen.iter().any(|k| same_file(k, p));
        if new {
            seen.push(p.clone());
        }
        new
    });
    let mut templates = config::templates_in(project);
    let configured = config::Template::of(project, &loaded.config).name;
    if !templates.contains(&configured) {
        templates.push(configured);
    }
    for t in templates {
        let path = in_dir(project, &t);
        if path.is_file() && !files.iter().any(|(_, f)| *f == path) {
            files.push((Kind::Template, path));
        }
    }
    if let Some(source) = loaded.source {
        files.push((Kind::Contract, source));
    }
    files
        .into_iter()
        .map(|(kind, path)| read_place(kind, &path))
        .collect()
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// "OLD is not in .env", with where it is instead or a near miss.
fn missing(old: &str, new: &str, within: &[Place], outside: &[Place]) -> String {
    let files: Vec<&str> = within.iter().map(|p| p.label.as_str()).collect();
    let mut s = format!("{old} is not in {}.", files.join(", "));
    let elsewhere: Vec<&str> = outside
        .iter()
        .filter(|p| p.names.iter().any(|n| n == old))
        .map(|p| p.label.as_str())
        .collect();
    if !elsewhere.is_empty() {
        s.push_str(&format!("\n  It is in {}: add --all", elsewhere.join(", ")));
        return s;
    }
    if within.iter().any(|p| p.names.iter().any(|n| n == new)) {
        s.push_str(&format!("\n  {new} is there already."));
        return s;
    }
    let names: BTreeSet<&str> = within
        .iter()
        .chain(outside)
        .flat_map(|p| p.names.iter().map(String::as_str))
        .collect();
    if let Some(k) = crate::utils::string::closest(old, names.iter().map(|k| (*k, *k))).first() {
        s.push_str(&format!("\n  Did you mean {k}?"));
    }
    s
}

/// Whether the two names hold the same value in `text`.
fn same_value(text: &str, a: &str, b: &str, label: &str) -> Result<bool> {
    let read = |n: &str| env_set::current(text, n, label).map(|c| c.map(|c| c.value));
    Ok(read(a)? == read(b)?)
}

/// `content` with every assignment of `old` renamed and every reference to it
/// following. When `new` is there too, `old`'s lines go instead.
fn rename_entry(content: &str, old: &str, new: &str, label: &str) -> Result<String> {
    let doc = edit::document(content);
    if let Some(p) = doc.problems.first() {
        bail!(
            "{label} has a line evnx cannot read, so nothing was changed:\n  {}\n  \
             Fix it first; `evnx validate` lists every problem.",
            p.describe()
        );
    }
    let has_new = doc.entries.iter().any(|e| e.key == new);
    let (bom, body) = match content.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", content),
    };
    let mut lines: Vec<String> = body.split_inclusive('\n').map(str::to_string).collect();
    let name = regex::escape(old);
    // `${OLD}`, `${OLD:-x}`, `$OLD`; not `$OLDER`. A backslash escapes the `$`
    // only in double quotes.
    let reference = |before: &str| {
        regex::Regex::new(&format!(
            r"(?P<before>{before})(?:\$\{{{name}(?P<end>[}}:?+-])|\${name}(?P<stop>[^A-Za-z0-9_]|$))"
        ))
    };
    let (quoted, bare) = (reference(r"^|[^\\]")?, reference("")?);
    for e in &doc.entries {
        let first = e.span.line - 1;
        if e.quote != Some('\'') {
            for (i, line) in lines[first..e.span.end_line].iter_mut().enumerate() {
                // The value only: a key is renamed below.
                let from = if i == 0 {
                    line.find('=').map_or(0, |n| n + 1)
                } else {
                    0
                };
                let mut value = line[from..].to_string();
                // Twice: `$OLD$OLD` shares the character between two matches.
                for _ in 0..2 {
                    value = if e.quote == Some('"') { &quoted } else { &bare }
                        .replace_all(&value, |c: &regex::Captures<'_>| {
                            match (c.name("end"), c.name("stop")) {
                                (Some(end), _) => {
                                    format!("{}${{{new}{}", &c["before"], end.as_str())
                                }
                                (_, stop) => format!(
                                    "{}${new}{}",
                                    &c["before"],
                                    stop.map_or("", |s| s.as_str())
                                ),
                            }
                        })
                        .into_owned();
                }
                line.truncate(from);
                line.push_str(&value);
            }
        }
        if e.key == old && !has_new {
            let line = &mut lines[first];
            let eq = line.find('=').unwrap_or(line.len());
            let Some(at) = line[..eq].rfind(old) else {
                bail!(
                    "could not find {old} on line {} of {label}, so nothing was changed",
                    e.span.line
                );
            };
            line.replace_range(at..at + old.len(), new);
        }
    }
    let mut text = format!("{bom}{}", lines.concat());
    if has_new && doc.entries.iter().any(|e| e.key == old) {
        text = edit::cut_entries(&text, &BTreeSet::from([old.to_string()]), label)?.text;
    }

    // Read back, references followed: the same entries with the same values.
    // With NEW's own value kept, a reference may change what it reads, so only
    // the names are compared.
    let read = |t: &str| -> Document { Parser::default().parse_document(t) };
    let (before, after) = (read(content), read(&text));
    let expected = before
        .entries
        .iter()
        .filter(|e| !(has_new && e.key == old))
        .map(|e| (if e.key == old { new } else { &e.key }, &e.value));
    let same = expected.clone().count() == after.entries.len()
        && expected
            .zip(&after.entries)
            .all(|((k, v), a)| k == a.key && (has_new || *v == a.value));
    if !same || after.problems.len() > before.problems.len() {
        bail!("renaming {old} in {label} would change more than the name, so nothing was changed");
    }
    Ok(text)
}

/// `text` with `[vars.old]` renamed, by the key's own bytes. When `new` is
/// declared too, `old`'s table goes instead.
fn rename_table(text: &str, old: &str, new: &str, label: &str) -> Result<String> {
    let before = contract::declared(text, label)?;
    if before.iter().any(|n| n == new) {
        return contract::remove(text, &BTreeSet::from([old.to_string()]), label);
    }
    let span = ImDocument::parse(text)
        .with_context(|| format!("{label} is not valid TOML, so nothing was changed"))?
        .get("vars")
        .and_then(|v| v.as_table_like())
        .and_then(|v| v.get_key_value(old))
        .and_then(|(k, _)| k.span())
        .with_context(|| format!("could not find vars.{old} in {label}, so nothing was changed"))?;
    let mut out = text.to_string();
    out.replace_range(span, &toml_key(new));
    let expected: Vec<&str> = before
        .iter()
        .map(|n| if n == old { new } else { n })
        .collect();
    match contract::declared(&out, label) {
        Ok(after) if after == expected => Ok(out),
        _ => bail!(
            "renaming {old} in {label} would change more than the name, so nothing was changed"
        ),
    }
}

/// `text` with `old` renamed where `[targets.modal]` spells it out: a target
/// left with the old name would stop the next push.
fn rename_in_targets(text: &str, old: &str, new: &str) -> Result<String> {
    let doc = ImDocument::parse(text)?;
    let modal = doc.get("targets").and_then(|t| t.get("modal"));
    let extra = modal
        .and_then(|m| m.get("extra"))
        .and_then(|e| e.as_array_of_tables());
    let lists = modal
        .and_then(|m| m.as_table_like())
        .into_iter()
        .chain(extra.into_iter().flatten().map(|t| t as _))
        .flat_map(|t: &dyn toml_edit::TableLike| [t.get("include"), t.get("exclude")]);
    let mut spans: Vec<_> = lists
        .flatten()
        .filter_map(|l| l.as_array())
        .flatten()
        .filter(|v| v.as_str() == Some(old))
        .filter_map(|v| v.span())
        .collect();
    spans.sort_by_key(|s| std::cmp::Reverse(s.start));
    let mut out = text.to_string();
    for span in spans {
        out.replace_range(span, &format!("\"{new}\""));
    }
    Ok(out)
}

/// `path:line` of every source line that says `name` as a whole word.
fn in_code(project: &Path, name: &str) -> Result<Vec<String>> {
    /// Larger than any source file worth editing by hand.
    const MAX_BYTES: u64 = 1024 * 1024;
    let word = regex::Regex::new(&format!(
        r"(^|[^A-Za-z0-9_]){}($|[^A-Za-z0-9_])",
        regex::escape(name)
    ))?;
    let mut out = Vec::new();
    for rel in source_files(project) {
        let file = rel.file_name().unwrap_or_default().to_string_lossy();
        if file.starts_with(".env") || file == config::PROJECT_FILE {
            continue;
        }
        let path = project.join(&rel);
        if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue; // binary
        };
        for (i, _) in text.lines().enumerate().filter(|(_, l)| word.is_match(l)) {
            out.push(format!("{}:{}", rel.display(), i + 1));
        }
    }
    Ok(out)
}

/// The files git sees (tracked, or new and not ignored); outside a repository,
/// every file but the folders `init` skips.
fn source_files(project: &Path) -> Vec<PathBuf> {
    let listed = std::process::Command::new("git")
        .arg("-C")
        .arg(project)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .output();
    if let Ok(o) = listed {
        if o.status.success() {
            let mut files: Vec<PathBuf> = String::from_utf8_lossy(&o.stdout)
                .split('\0')
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .collect();
            files.sort();
            files.dedup();
            return files;
        }
    }
    walkdir::WalkDir::new(project)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|e| {
            !crate::commands::init::SKIP_DIRS.contains(&&*e.file_name().to_string_lossy())
        })
        .flatten()
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.path().strip_prefix(project).ok().map(Path::to_path_buf))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(text: &str) -> String {
        rename_entry(text, "OLD", "NEW", "t").unwrap()
    }

    #[test]
    fn dogf6_only_the_name_changes() {
        for (before, after) in [
            ("A=1\nOLD=x # note\nB=2\n", "A=1\nNEW=x # note\nB=2\n"),
            (
                "# why\n  export OLD = 'x'\r\nB=2",
                "# why\n  export NEW = 'x'\r\nB=2",
            ),
            (
                "\u{feff}OLD=\"a\nOLD=b\"\nOLDER=1\n",
                "\u{feff}NEW=\"a\nOLD=b\"\nOLDER=1\n",
            ),
            ("OLD=1\nOLD=2\n", "NEW=1\nNEW=2\n"),
            // The value holds the name as text.
            ("OLD=OLD\nX=OLD\n", "NEW=OLD\nX=OLD\n"),
        ] {
            assert_eq!(entry(before), after);
        }
    }

    #[test]
    fn dogf6_references_follow_the_name() {
        assert_eq!(
            entry(
                "OLD=1\nOLDER=2\nA=${OLD}/$OLD$OLD\nB=\"${OLD:-x} $OLDER\"\nC='${OLD}'\nD=\"\\$OLD\"\n"
            ),
            "NEW=1\nOLDER=2\nA=${NEW}/$NEW$NEW\nB=\"${NEW:-x} $OLDER\"\nC='${OLD}'\nD=\"\\$OLD\"\n"
        );
    }

    #[test]
    fn modal_f3_a_target_follows_the_name() {
        let text = "[targets.modal] # t\ninclude = [\"A\", 'OLD', \"OLD_*\"]\n\
                    [[targets.modal.extra]]\nsecret = \"OLD\"\nexclude = [\"OLD\"]\n";
        assert_eq!(
            rename_in_targets(text, "OLD", "NEW").unwrap(),
            "[targets.modal] # t\ninclude = [\"A\", \"NEW\", \"OLD_*\"]\n\
             [[targets.modal.extra]]\nsecret = \"OLD\"\nexclude = [\"NEW\"]\n"
        );
        assert_eq!(
            rename_in_targets("[vars]\n", "OLD", "NEW").unwrap(),
            "[vars]\n"
        );
    }

    #[test]
    fn dogf6_with_both_names_the_new_line_stays() {
        assert_eq!(entry("OLD=1\nNEW=2\nU=${OLD}\n"), "NEW=2\nU=${NEW}\n");
    }

    #[test]
    fn dogf6_the_contract_keeps_everything_but_the_key() {
        let text = "# c\r\n[vars.A]\r\n\r\n# mine\r\n[vars.OLD] # t\r\nrequired = false\r\n# secret = true\r\n\r\n[vars.Z]\r\n";
        assert_eq!(
            rename_table(text, "OLD", "NEW", "t").unwrap(),
            text.replace("OLD", "NEW")
        );
        assert_eq!(
            rename_table("[vars]\nOLD = {}\nB = {}\n", "OLD", "a.b", "t").unwrap(),
            "[vars]\n\"a.b\" = {}\nB = {}\n"
        );
    }
}
