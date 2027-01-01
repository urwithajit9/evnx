//! `evnx spec set`: change fields of one `[vars.NAME]` in `.evnx.toml` (DOGF-5).
//!
//! `toml_edit`, never deserialize-and-rewrite: every byte that is not the
//! field asked for stays, comments and order included. The new text is read
//! back as a contract before anything is written, so a `format` evnx would
//! refuse to load is never saved.

use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use toml_edit::{DocumentMut, Item, TableLike, Value};

use crate::core::spec::{Format, Spec, VarSpec, toml_key};
use crate::core::{config, safe_write, value};
use crate::utils::ui;

/// Everything `evnx spec set` takes.
#[derive(Debug, Clone, Default)]
pub struct Options {
    pub name: String,
    /// `FIELD=VALUE`, as typed.
    pub fields: Vec<String>,
    pub unset: Vec<String>,
    /// Add `[vars.NAME]` when it is not declared.
    pub create: bool,
    pub dry_run: bool,
}

/// Run `evnx spec set`.
pub fn run(opts: Options) -> Result<()> {
    if opts.fields.is_empty() && opts.unset.is_empty() {
        return Err(crate::core::verdict::usage(format!(
            "give a field to change: evnx spec set {} required=true, or --unset FIELD\n  Fields: {}.",
            opts.name,
            VarSpec::KEYS.join(", ")
        )));
    }
    let fields = opts
        .fields
        .iter()
        .map(|f| parse_field(f))
        .collect::<Result<Vec<_>>>()?;
    for f in &opts.unset {
        known(f)?;
        if fields.iter().any(|(k, _)| k == f) {
            return Err(crate::core::verdict::usage(format!(
                "{f} is both set and unset"
            )));
        }
    }

    let Some(path) = config::find(Path::new(".")) else {
        bail!("this project has no .evnx.toml. Start one with: evnx spec init");
    };
    let label = ui::short_path(&path);
    let original = std::fs::read_to_string(&path).with_context(|| format!("reading {label}"))?;
    let edit = apply(
        &original,
        &opts.name,
        &fields,
        &opts.unset,
        opts.create,
        &label,
    )?;

    if edit.text == original {
        ui::say(format!("  {label} already says that; nothing to change."));
        return Ok(());
    }
    if opts.dry_run {
        print!("{}", changed_lines(&original, &edit.text));
        ui::say("Dry run: nothing was written.");
        return Ok(());
    }
    let backups = safe_write::replace_all(
        &[safe_write::Replacement {
            path: &path,
            label: &label,
            original: original.as_bytes(),
            content: edit.text.as_bytes(),
            private: false,
            backup: true,
        }],
        &mut |_, _| {},
    )?;
    ui::success(format!("{label}  [vars.{}]", toml_key(&opts.name)));
    for l in edit.table.lines() {
        ui::say(format!("  {l}"));
    }
    if let Some(b) = backups.first().and_then(Option::as_ref) {
        ui::say(format!("  undo: {}", b.undo()));
    }
    Ok(())
}

/// The new text, and the table it leaves for the variable.
#[derive(Debug)]
struct Edited {
    text: String,
    table: String,
}

/// `field` when a contract has it; else the error naming the ones it has.
fn known(field: &str) -> Result<()> {
    if VarSpec::KEYS.contains(&field) {
        return Ok(());
    }
    let mean = crate::core::spec::known_key_like(field)
        .map(|k| format!(" Did you mean {k}?"))
        .unwrap_or_default();
    Err(crate::core::verdict::usage(format!(
        "'{field}' is not a contract field.{mean}\n  Fields: {}.",
        VarSpec::KEYS.join(", ")
    )))
}

/// `FIELD=VALUE` as the TOML value the contract takes.
fn parse_field(arg: &str) -> Result<(String, Value)> {
    let Some((field, text)) = arg.split_once('=') else {
        return Err(crate::core::verdict::usage(format!(
            "'{arg}' has no value: write FIELD=VALUE, for example required=true"
        )));
    };
    known(field)?;
    let value: Value = match field {
        "required" | "secret" => match value::parse_bool(text) {
            Some(b) => b.into(),
            None => {
                return Err(crate::core::verdict::usage(format!(
                    "{field} is true or false, not '{text}'"
                )));
            }
        },
        "format" => {
            Format::parse(text).map_err(crate::core::verdict::usage)?;
            text.into()
        }
        "environments" => text
            .split(',')
            .map(str::trim)
            .filter(|e| !e.is_empty())
            .collect::<toml_edit::Array>()
            .into(),
        _ => text.into(),
    };
    Ok((field.to_string(), value))
}

/// `text` with the fields of `[vars.name]` changed.
fn apply(
    text: &str,
    name: &str,
    fields: &[(String, Value)],
    unset: &[String],
    create: bool,
    label: &str,
) -> Result<Edited> {
    // `toml_edit` writes LF; a file that is CRLF throughout stays so.
    let crlf = text.contains("\r\n") && !text.replace("\r\n", "").contains('\n');
    let mut source = if crlf {
        text.replace("\r\n", "\n")
    } else {
        text.to_string()
    };
    let before = vars(&source, label)?;
    if !before.contains_key(name) {
        if !create {
            let near = crate::utils::string::closest(
                name,
                before.keys().map(|k| (k.as_str(), k.as_str())),
            )
            .first()
            .map(|k| format!(" Did you mean {k}?"))
            .unwrap_or_default();
            bail!("{name} is not declared in {label}.{near}\n  To declare it: add --create");
        }
        crate::core::env_set::check_name(name)?;
        if !source.is_empty() {
            source = format!("{}\n\n", source.trim_end_matches('\n'));
        }
        source.push_str(&format!("[vars.{}]\n", toml_key(name)));
    }

    let mut doc: DocumentMut = source.parse().with_context(|| {
        format!("changing {label} would leave a file TOML refuses, so nothing was written")
    })?;
    let entry = doc
        .get_mut("vars")
        .and_then(Item::as_table_like_mut)
        .and_then(|v| v.get_mut(name))
        .and_then(Item::as_table_like_mut)
        .with_context(|| {
            format!("vars.{name} in {label} is not a table, so nothing was changed")
        })?;
    for (field, value) in fields {
        put(entry, field, value.clone());
    }
    let mut homeless = String::new();
    for field in unset {
        homeless.push_str(&unset_field(entry, field));
    }
    let table = entry
        .iter()
        .filter_map(|(k, v)| v.as_value().map(|v| (k, v)))
        .map(|(k, v)| format!("{k} = {}\n", v.clone().decorated("", "")))
        .collect();
    // With no field left, the comments stay under the entry's header.
    if !homeless.is_empty() {
        if let Some(header) = doc
            .get_mut("vars")
            .and_then(Item::as_table_like_mut)
            .and_then(|v| v.get_mut(name))
            .and_then(Item::as_table_mut)
        {
            header
                .decor_mut()
                .set_suffix(format!("\n{}", homeless.trim_end()));
        }
    }

    let mut out = doc.to_string();
    if crlf {
        out = out.replace('\n', "\r\n");
    }
    // It loads as a contract, and nothing but this entry changed.
    let mut after = vars(&out, label)?;
    let mut rest = before;
    rest.remove(name);
    after.remove(name);
    if after != rest || others(&out)? != others(text)? {
        bail!(
            "changing {name} in {label} would change more than its fields, so nothing was written"
        );
    }
    Ok(Edited { text: out, table })
}

/// Set `field`, keeping the comment after it unless it is evnx's own reason
/// for the value being replaced.
fn put(entry: &mut dyn TableLike, field: &str, mut value: Value) {
    if let Some(old) = entry.get(field).and_then(Item::as_value) {
        if same(old, &value) {
            return;
        }
        *value.decor_mut() = old.decor().clone();
        let stale = old
            .decor()
            .suffix()
            .and_then(|s| s.as_str())
            .is_some_and(|s| {
                s.contains("# inferred:") || s.contains("ships to the browser: move it server-side")
            });
        if stale {
            value.decor_mut().set_suffix("");
        }
    }
    // Assigned in place where the field exists: `insert` would also replace the
    // key, and the comment lines above it.
    match entry.get_mut(field) {
        Some(item) => *item = Item::Value(value),
        None => {
            entry.insert(field, Item::Value(value));
        }
    }
}

/// Remove `field`, moving the comment lines above it to the next field, or
/// after the one before it. Returns them when no field is left to hold them.
fn unset_field(entry: &mut dyn TableLike, field: &str) -> String {
    let Some((key, _)) = entry.get_key_value_mut(field) else {
        return String::new();
    };
    let comment = key
        .leaf_decor()
        .prefix()
        .and_then(|p| p.as_str())
        .unwrap_or_default()
        .to_string();
    let next = entry
        .iter()
        .map(|(k, _)| k.to_string())
        .skip_while(|k| k != field)
        .nth(1);
    entry.remove(field);
    if !comment.contains('#') {
        return String::new();
    }
    if let Some(next) = next {
        if let Some((mut key, _)) = entry.get_key_value_mut(&next) {
            let old = key
                .leaf_decor()
                .prefix()
                .and_then(|p| p.as_str())
                .unwrap_or_default()
                .to_string();
            key.leaf_decor_mut().set_prefix(format!("{comment}{old}"));
        }
        return String::new();
    }
    let last = entry.iter().last().map(|(k, _)| k.to_string());
    match last
        .and_then(|k| entry.get_mut(&k))
        .and_then(Item::as_value_mut)
    {
        Some(value) => {
            let old = value
                .decor()
                .suffix()
                .and_then(|s| s.as_str())
                .unwrap_or_default()
                .to_string();
            value
                .decor_mut()
                .set_suffix(format!("{old}\n{}", comment.trim_end()));
            String::new()
        }
        None => comment,
    }
}

/// The same value, however it is quoted or spaced.
fn same(a: &Value, b: &Value) -> bool {
    let plain = |v: &Value| format!("x = {v}").parse::<toml::Table>().ok();
    plain(a).is_some_and(|a| Some(a) == plain(b))
}

/// `[vars]`, read the way every command reads it.
fn vars(text: &str, label: &str) -> Result<Spec> {
    #[derive(Deserialize)]
    struct Contract {
        #[serde(default)]
        vars: Spec,
    }
    toml::from_str::<Contract>(text)
        .map(|c| c.vars)
        .with_context(|| format!("{label} does not load as a contract, so nothing was changed"))
}

/// Everything in the file but `[vars]`.
fn others(text: &str) -> Result<toml::Table> {
    let mut t: toml::Table = text.parse()?;
    t.remove("vars");
    Ok(t)
}

/// The lines that differ, `-` before and `+` after.
fn changed_lines(old: &str, new: &str) -> String {
    let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let mut out = String::new();
    for l in &a[head..a.len() - tail] {
        out.push_str(&format!("- {l}\n"));
    }
    for l in &b[head..b.len() - tail] {
        out.push_str(&format!("+ {l}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(text: &str, name: &str, fields: &[&str], unset: &[&str]) -> Result<String> {
        let fields = fields
            .iter()
            .map(|f| parse_field(f))
            .collect::<Result<Vec<_>>>()?;
        let unset: Vec<String> = unset.iter().map(|s| s.to_string()).collect();
        apply(text, name, &fields, &unset, false, "t").map(|e| e.text)
    }

    /// What `spec init` writes for kenly-web, hint lines included.
    const KENLY: &str = "\
# Variable contract

[vars.VITE_API_URL]
required = false
# description = \"\"
# secret = true

# the login key
[vars.VITE_SUPABASE_PUBLISHABLE_KEY]
required = true  # mine
secret = true
# environments = [\"production\"]

[scan]
exclude = [\"docs\"]
";

    #[test]
    fn dogf5_only_the_fields_asked_for_change() {
        let out = set(KENLY, "VITE_API_URL", &["required=true", "format=url"], &[]).unwrap();
        let out = set(
            &out,
            "VITE_SUPABASE_PUBLISHABLE_KEY",
            &["required=false"],
            &["secret"],
        )
        .unwrap();
        let by_hand = KENLY
            .replacen(
                "required = false\n",
                "required = true\nformat = \"url\"\n",
                1,
            )
            .replacen(
                "required = true  # mine\nsecret = true\n",
                "required = false  # mine\n",
                1,
            );
        assert_eq!(out, by_hand);
    }

    #[test]
    fn dogf5_crlf_inline_and_same_value() {
        let crlf = KENLY.replace('\n', "\r\n");
        let out = set(&crlf, "VITE_API_URL", &["required=true"], &[]).unwrap();
        assert_eq!(out, crlf.replacen("required = false", "required = true", 1));
        let inline = "[vars]\nA = { required = true } # keep\nB = {}\n";
        assert_eq!(
            set(inline, "A", &["required=false"], &[]).unwrap(),
            "[vars]\nA = { required = false } # keep\nB = {}\n"
        );
        assert_eq!(
            set(KENLY, "VITE_API_URL", &["required=false"], &[]).unwrap(),
            KENLY
        );
    }

    /// The reason `spec init` wrote for a guess goes with the guess.
    #[test]
    fn dogf5_an_inferred_note_does_not_outlive_its_value() {
        let text = "[vars.A]\nrequired = false  # inferred: \"Optional\" comment above\n";
        assert_eq!(
            set(text, "A", &["required=true"], &[]).unwrap(),
            "[vars.A]\nrequired = true\n"
        );
    }

    #[test]
    fn dogf5_bad_input_is_refused() {
        for (field, says) in [
            ("format=urll", "did you mean `url`?"),
            ("required=maybe", "true or false"),
            ("requird=true", "Did you mean required?"),
            ("required", "FIELD=VALUE"),
        ] {
            let err = format!(
                "{:#}",
                set(KENLY, "VITE_API_URL", &[field], &[]).unwrap_err()
            );
            assert!(err.contains(says), "{field}: {err}");
        }
        let err = set(KENLY, "VITE_API_URI", &["required=true"], &[]).unwrap_err();
        assert!(
            format!("{err:#}").contains("Did you mean VITE_API_URL?"),
            "{err:#}"
        );
    }
}
