//! Removing `[vars.NAME]` from `.evnx.toml`, format-preserving (C-R1 … C-R4).
//!
//! `toml_edit`, never deserialize-and-rewrite: the file holds comments and
//! settings evnx does not model. Both shapes go the same way — the table
//! `[vars.NAME]` and the inline `NAME = { … }` under `[vars]` — because both
//! are the `vars` item's table-like view.

use std::collections::BTreeSet;

use anyhow::{Context, Result, bail};
use toml_edit::DocumentMut;

/// The names `[vars]` declares, or none. Malformed TOML is an error (C-R4).
pub fn declared(text: &str, label: &str) -> Result<Vec<String>> {
    let doc = parse(text, label)?;
    Ok(doc
        .get("vars")
        .and_then(|v| v.as_table_like())
        .map(|t| t.iter().map(|(k, _)| k.to_string()).collect())
        .unwrap_or_default())
}

/// `text` without the `[vars]` entries in `names`. Everything else — other
/// entries, `[defaults]`, `[[scan.patterns]]`, comments, order — is kept. The
/// comment directly above a `[vars.NAME]` header goes with it (C-1).
pub fn remove(text: &str, names: &BTreeSet<String>, label: &str) -> Result<String> {
    let mut doc = parse(text, label)?;
    let before = declared(text, label)?;
    for n in names {
        move_decor_before_removing(&mut doc, n);
        if let Some(vars) = doc.get_mut("vars").and_then(|v| v.as_table_like_mut()) {
            vars.remove(n);
        }
    }
    let out = doc.to_string();
    // The same post-condition the env files have (S-3): it still parses, and
    // declares exactly the old names minus the removed ones.
    let expected: Vec<String> = before.into_iter().filter(|n| !names.contains(n)).collect();
    match declared(&out, label) {
        Ok(after) if after == expected && out.parse::<toml::Table>().is_ok() => Ok(out),
        _ => bail!(
            "removing from {label} would change more than the entries asked for, so nothing was written"
        ),
    }
}

/// Before `[vars.NAME]` goes, hand its comments to the right owners.
///
/// `toml_edit` keeps every comment between two headers as the *prefix* of the
/// second one, and removing a table drops its prefix. So, left alone, removing
/// a table takes the hint lines of the table above it (and, for the first
/// table, the file's header block), while its own hint lines stay behind under
/// the table above. The rule here: in a prefix, the comment lines directly
/// above the header (no blank line between) belong to that header; the lines
/// before them belong to whatever comes earlier. And the comment lines that
/// directly follow a table's last key (up to the first blank line) belong to
/// that table. So the removed table's prefix keeps its earlier part, and the
/// next table's prefix (or the file's tail) loses the removed table's lines.
fn move_decor_before_removing(doc: &mut DocumentMut, name: &str) {
    let Some(table) = doc
        .get("vars")
        .and_then(|v| v.as_table())
        .and_then(|v| v.get(name))
        .and_then(|t| t.as_table())
    else {
        return; // the inline form keeps its comments on the key
    };
    let Some(pos) = table.position() else {
        return;
    };
    let prefix = table
        .decor()
        .prefix()
        .and_then(|p| p.as_str())
        .unwrap_or("")
        .to_string();
    let (keep, _attached) = split_attached(&prefix);

    // The next table in the file, by position; else the file's tail.
    let mut next: Option<usize> = None;
    visit_tables(doc.as_table_mut(), &mut |t| {
        if let Some(p) = t.position()
            && p > pos
            && !t.is_implicit()
            && next.is_none_or(|n| p < n)
        {
            next = Some(p);
        }
    });
    let join = |rest: &str| -> String {
        if keep.trim().is_empty() {
            return rest.to_string();
        }
        // One blank line between the kept part and what follows, not two.
        if keep.ends_with("\n\n") || keep.ends_with("\r\n\r\n") {
            format!("{keep}{}", rest.trim_start_matches(['\r', '\n']))
        } else {
            format!("{keep}{rest}")
        }
    };
    match next {
        Some(target) => visit_tables(doc.as_table_mut(), &mut |t| {
            if t.position() == Some(target) {
                let own = t
                    .decor()
                    .prefix()
                    .and_then(|p| p.as_str())
                    .unwrap_or("")
                    .to_string();
                let new = join(drop_leading_comments(&own));
                t.decor_mut().set_prefix(new);
            }
        }),
        None => {
            let tail = doc.trailing().as_str().unwrap_or("").to_string();
            // Nothing follows: the whole first run of comments was its own.
            let run: usize = tail
                .split_inclusive('\n')
                .take_while(|l| l.trim_start().starts_with('#'))
                .map(str::len)
                .sum();
            let rest = &tail[run..];
            let new = if keep.trim().is_empty() {
                rest.trim_start_matches(['\r', '\n']).to_string()
            } else {
                // The kept lines now end the file.
                format!("{}\n{rest}", keep.trim_end_matches(['\r', '\n']))
            };
            doc.set_trailing(new);
        }
    }
}

/// A prefix split into what comes earlier and the comment lines directly
/// above the header (the trailing run with no blank line after it).
fn split_attached(prefix: &str) -> (&str, &str) {
    let lines: Vec<&str> = prefix.split_inclusive('\n').collect();
    let mut start = lines.len();
    while start > 0 && lines[start - 1].trim_start().starts_with('#') {
        start -= 1;
    }
    let at: usize = lines[..start].iter().map(|l| l.len()).sum();
    prefix.split_at(at)
}

/// A prefix without the comment lines it starts with, when a blank line
/// follows them (they belong to the table above). A prefix that is one run of
/// comments straight onto the header belongs to that header and is kept.
fn drop_leading_comments(prefix: &str) -> &str {
    let lines: Vec<&str> = prefix.split_inclusive('\n').collect();
    let run = lines
        .iter()
        .take_while(|l| l.trim_start().starts_with('#'))
        .count();
    if run == 0 || run == lines.len() {
        return prefix;
    }
    let at: usize = lines[..run].iter().map(|l| l.len()).sum();
    &prefix[at..]
}

/// Every table in the document, nested and array-of-tables ones included.
fn visit_tables(table: &mut toml_edit::Table, f: &mut dyn FnMut(&mut toml_edit::Table)) {
    for (_, item) in table.iter_mut() {
        match item {
            toml_edit::Item::Table(t) => {
                f(t);
                visit_tables(t, f);
            }
            toml_edit::Item::ArrayOfTables(a) => {
                for t in a.iter_mut() {
                    f(t);
                    visit_tables(t, f);
                }
            }
            _ => {}
        }
    }
}

fn parse(text: &str, label: &str) -> Result<DocumentMut> {
    text.parse::<DocumentMut>()
        .with_context(|| format!("{label} is not valid TOML, so nothing was changed"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn c1_c3_c8_table_form_and_everything_else_kept() {
        let text = "\
# project contract
[defaults]
env_name = \"staging\"

[vars.KEEP]
environments = [\"production\"]

# the weak one
[vars.X]
description = \"drop me\"
required = true

[vars.ALSO]
format = \"port\"

[[scan.patterns]]
name = \"mine\"
regex = \"abc\"
";
        let out = remove(text, &n(&["X"]), "t").unwrap();
        assert_eq!(
            out,
            "\
# project contract
[defaults]
env_name = \"staging\"

[vars.KEEP]
environments = [\"production\"]

[vars.ALSO]
format = \"port\"

[[scan.patterns]]
name = \"mine\"
regex = \"abc\"
"
        );
    }

    #[test]
    fn c2_inline_form() {
        let text = "[vars]\nX = { format = \"port\" }\nY = { required = false } # keep\n";
        let out = remove(text, &n(&["X"]), "t").unwrap();
        assert_eq!(out, "[vars]\nY = { required = false } # keep\n");
        let text = "vars = { X = { format = \"port\" }, Y = {} }\n";
        let out = remove(text, &n(&["X"]), "t").unwrap();
        assert_eq!(declared(&out, "t").unwrap(), vec!["Y"]);
    }

    /// What `spec init` writes: a header block, then each table followed by
    /// its own commented hint lines.
    const HINTED: &str = "\
# Variable contract
# Fields: required, description.

[vars.A]
required = false
# description = \"\"
# secret = true

[vars.B]
required = false
# description = \"b\"
# secret = true

[vars.C]
required = false
# description = \"c\"
";

    #[test]
    fn a_table_takes_its_own_hint_lines_and_leaves_the_neighbours() {
        let out = remove(HINTED, &n(&["B"]), "t").unwrap();
        assert_eq!(
            out,
            "\
# Variable contract
# Fields: required, description.

[vars.A]
required = false
# description = \"\"
# secret = true

[vars.C]
required = false
# description = \"c\"
"
        );
    }

    #[test]
    fn removing_the_first_table_keeps_the_file_header() {
        let out = remove(HINTED, &n(&["A"]), "t").unwrap();
        assert_eq!(
            out,
            "\
# Variable contract
# Fields: required, description.

[vars.B]
required = false
# description = \"b\"
# secret = true

[vars.C]
required = false
# description = \"c\"
"
        );
    }

    #[test]
    fn removing_the_last_table_takes_its_trailing_hints() {
        let out = remove(HINTED, &n(&["C"]), "t").unwrap();
        assert_eq!(
            out,
            "\
# Variable contract
# Fields: required, description.

[vars.A]
required = false
# description = \"\"
# secret = true

[vars.B]
required = false
# description = \"b\"
# secret = true
"
        );
        let out = remove(HINTED, &n(&["A", "B", "C"]), "t").unwrap();
        assert_eq!(
            out,
            "# Variable contract\n# Fields: required, description.\n"
        );
    }

    #[test]
    fn c7_malformed_is_refused() {
        assert!(remove("[vars.X\nrequired = true\n", &n(&["X"]), "t").is_err());
    }

    #[test]
    fn a_name_not_declared_changes_nothing() {
        let text = "[vars.A]\n";
        assert_eq!(remove(text, &n(&["B"]), "t").unwrap(), text);
    }
}
