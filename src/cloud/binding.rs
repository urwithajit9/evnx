//! The per-directory vault binding — `[cloud] vault` in `.evnx.toml`.
//!
//! Without this, every push and pull needs `--vault app/production`, which makes
//! the headline command read `evnx cloud push --vault app/production` instead of
//! `evnx cloud push`. A binding records which vault *this directory* syncs with.
//!
//! # Why `.evnx.toml` is the right home, when credentials are not
//!
//! `.evnx.toml` is project-level and routinely committed — which is exactly wrong
//! for a token and exactly right for a binding. A vault name is not a secret, and
//! committing it is the point: a teammate who clones the repo gets the same
//! binding and their `evnx cloud pull` goes to the same place.
//!
//! # The search is `crate::core::config`'s
//!
//! It walks upward from the current directory and **stops at a `.git`
//! boundary**, so a parent repository's binding cannot leak into a nested one,
//! and it never reaches `$HOME`: a vault named in the home directory would
//! silently apply to *every* project on the machine. (This module had its own
//! search until core adopted the rule.)
//!
//! A new binding goes where `spec init` writes its contract — the config in
//! force, else a new one at the git root (`config::project_file`, DEC-SP16) —
//! so the two never end up in two files, one shadowing the other.
//!
//! # Writes preserve the file
//!
//! Editing goes through `toml_edit`, not deserialize-mutate-reserialize. A user's
//! `.evnx.toml` holds their comments, their key order, and settings this module
//! knows nothing about; rewriting it from a typed struct would quietly discard
//! all three. The bytes are written by `config::save`, atomically.

use anyhow::{Context, Result, anyhow};
use std::path::{Path, PathBuf};

/// File that carries the binding.
///
/// Re-exported from `core::config` rather than redeclared: one filename, one
/// definition.
pub use crate::core::config::PROJECT_FILE as CONFIG_FILE;

/// Locate the `.evnx.toml` that governs `start`, if any.
///
/// Delegates to `core::config::find`, which adopted this module's rule wholesale:
/// walk upward, stop once a directory containing `.git` has been examined, never
/// reach `$HOME`. Kept as a named function here because the cloud commands read
/// better for it.
pub fn find_config(start: &Path) -> Option<PathBuf> {
    crate::core::config::find(start)
}

/// The bound vault for `start`, if one is recorded.
///
/// A `.evnx.toml` that cannot be parsed is an error rather than a silent `None`:
/// pushing to the default vault because a binding had a typo is precisely the
/// surprise this feature exists to avoid.
pub fn read(start: &Path) -> Result<Option<Bound>> {
    let Some(path) = find_config(start) else {
        return Ok(None);
    };

    // ⚠️ Reads go through the shared loader; **writes** stay on `toml_edit`
    // below. A user's `.evnx.toml` holds their comments, their key order, and
    // settings this version knows nothing about — a deserialise-mutate-
    // reserialise round trip would quietly discard all three.
    let cloud = crate::core::config::load_file(&path)?.config.cloud;
    let Some(vault) = cloud.vault else {
        return Ok(None);
    };

    if vault.trim().is_empty() {
        return Err(anyhow!(
            "{} has an empty `[cloud] vault`. Set it with `evnx cloud link <vault>`, \
             or remove the line.",
            path.display()
        ));
    }

    // RM-86: from the toml's folder, never the working directory, so every
    // folder below it means the same file.
    let file = match cloud.file.as_deref().map(str::trim) {
        None => None,
        Some("") => {
            return Err(anyhow!(
                "{} has an empty `[cloud] file`. Set it with \
                 `evnx cloud link <vault> --env <path>`, or remove the line.",
                path.display()
            ));
        }
        Some(f) => Some(path.parent().unwrap_or(Path::new(".")).join(f)),
    };

    Ok(Some(Bound {
        vault: vault.trim().to_string(),
        path,
        file,
    }))
}

/// A binding that was found.
///
/// `Debug` is safe: a vault name is not a secret, which is the whole reason this
/// lives in a committed file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bound {
    /// Vault spelling as written — `name` or `name/environment`.
    pub vault: String,
    /// File the binding was read from, for messages.
    pub path: PathBuf,
    /// `[cloud] file`, resolved from the folder `path` is in (RM-86).
    pub file: Option<PathBuf>,
}

/// Record a binding in the project's `.evnx.toml`, creating it at the git root
/// (or in `dir`, outside a repository) if there is none to edit.
///
/// Everything already in the file survives: comments, ordering, and any keys this
/// module does not understand.
pub fn write(dir: &Path, vault: &str) -> Result<PathBuf> {
    write_with_file(dir, vault, None)
}

/// [`write`], plus `[cloud] file` when `file` is given: a path relative to
/// the folder the `.evnx.toml` is in, with `/` separators (RM-86).
///
/// Without `file`, a recorded one is kept only when `vault` is unchanged.
pub fn write_with_file(dir: &Path, vault: &str, file: Option<&str>) -> Result<PathBuf> {
    let path = crate::core::config::project_file(dir);

    let mut doc: toml_edit::DocumentMut = match std::fs::read_to_string(&path) {
        Ok(text) => text
            .parse()
            .with_context(|| format!("parsing {}", path.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => toml_edit::DocumentMut::new(),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };

    if !doc.contains_key("cloud") {
        let mut table = toml_edit::Table::new();
        table.decor_mut().set_prefix(
            "\n# Which evnx cloud vault this directory syncs with.\n\
             # Safe to commit: a vault name is not a secret, and sharing it means\n\
             # a teammate's `evnx cloud pull` lands in the same place.\n",
        );
        doc["cloud"] = toml_edit::Item::Table(table);
    }
    // `file` belongs to the vault it was bound with. Kept for another vault, a
    // bare `push` sent the old vault's file to the new one (CG-1).
    let same_vault = doc["cloud"].get("vault").and_then(|v| v.as_str()) == Some(vault);
    doc["cloud"]["vault"] = toml_edit::value(vault);
    match file {
        Some(file) => doc["cloud"]["file"] = toml_edit::value(file),
        None if !same_vault => {
            if let Some(table) = doc["cloud"].as_table_like_mut() {
                table.remove("file");
            }
        }
        None => {}
    }

    crate::core::config::save(&path, &doc.to_string())?;
    Ok(path)
}

/// Remove a binding. Returns the file it was removed from, if there was one.
///
/// The binding is the `vault` key and the `file` bound with it; the `[cloud]`
/// table goes only if it is then empty — the file may hold settings that have nothing to do with this.
pub fn clear(dir: &Path) -> Result<Option<PathBuf>> {
    let Some(path) = find_config(dir) else {
        return Ok(None);
    };
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let mut doc: toml_edit::DocumentMut = text
        .parse()
        .with_context(|| format!("parsing {}", path.display()))?;

    let had = doc
        .get_mut("cloud")
        .and_then(|c| c.as_table_mut())
        .map(|t| {
            let had = t.remove("vault").is_some();
            if had {
                t.remove("file");
            }
            had
        })
        .unwrap_or(false);

    if !had {
        return Ok(None);
    }

    if doc
        .get("cloud")
        .and_then(|c| c.as_table())
        .is_some_and(|t| t.is_empty())
    {
        doc.remove("cloud");
    }

    // ⚠️ Nothing left: remove the file rather than leave a 0-byte
    // `.evnx.toml` behind (I-224). Anything else in it is the user's and stays.
    let rest = doc.to_string();
    if rest.trim().is_empty() {
        std::fs::remove_file(&path).with_context(|| format!("removing {}", path.display()))?;
        return Ok(Some(path));
    }
    crate::core::config::save(&path, &rest)?;
    Ok(Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    /// DEC-SP16: from a subdirectory with no config, the binding goes to the
    /// git root — where `spec init` writes — not a file beside the caller.
    #[test]
    fn t_sp16_a_new_binding_is_created_at_the_git_root() {
        let d = tmp();
        std::fs::create_dir(d.path().join(".git")).unwrap();
        let sub = d.path().join("apps/web");
        std::fs::create_dir_all(&sub).unwrap();
        let p = write(&sub, "app/production").unwrap();
        assert_eq!(p, d.path().join(CONFIG_FILE));
        assert!(!sub.join(CONFIG_FILE).exists());
        assert_eq!(read(&sub).unwrap().unwrap().vault, "app/production");
    }

    #[test]
    fn a_binding_round_trips() {
        let d = tmp();
        let p = write(d.path(), "app/production").unwrap();
        assert_eq!(p, d.path().join(CONFIG_FILE));
        let bound = read(d.path()).unwrap().unwrap();
        assert_eq!(bound.vault, "app/production");
    }

    #[test]
    fn writing_preserves_comments_and_unrelated_settings() {
        // The user's file is theirs. Deserialize-mutate-reserialize would drop
        // every comment and any key this module does not model.
        let d = tmp();
        let path = d.path().join(CONFIG_FILE);
        std::fs::write(
            &path,
            "# my project settings\n\
             [defaults]\n\
             env_file = \".env.local\"  # not the default\n\n\
             [scan]\n\
             ignore_placeholders = true\n",
        )
        .unwrap();

        write(d.path(), "app/staging").unwrap();
        let after = std::fs::read_to_string(&path).unwrap();

        assert!(after.contains("# my project settings"), "{after}");
        assert!(after.contains("# not the default"), "{after}");
        assert!(after.contains("env_file = \".env.local\""), "{after}");
        assert!(after.contains("ignore_placeholders = true"), "{after}");
        assert!(after.contains("vault = \"app/staging\""), "{after}");
    }

    #[test]
    fn rebinding_replaces_rather_than_duplicates() {
        let d = tmp();
        write(d.path(), "app/production").unwrap();
        write(d.path(), "app/staging").unwrap();
        let text = std::fs::read_to_string(d.path().join(CONFIG_FILE)).unwrap();
        assert_eq!(text.matches("vault =").count(), 1, "{text}");
        assert_eq!(read(d.path()).unwrap().unwrap().vault, "app/staging");
    }

    #[test]
    fn clearing_leaves_other_settings_alone() {
        let d = tmp();
        let path = d.path().join(CONFIG_FILE);
        std::fs::write(&path, "[defaults]\nenv_file = \".env\"\n").unwrap();
        write(d.path(), "app/production").unwrap();

        assert!(clear(d.path()).unwrap().is_some());
        let after = std::fs::read_to_string(&path).unwrap();
        assert!(after.contains("env_file"), "{after}");
        assert!(!after.contains("vault"), "{after}");
        assert!(!after.contains("[cloud]"), "empty table should go: {after}");
        assert!(read(d.path()).unwrap().is_none());
    }

    #[test]
    fn clearing_keeps_a_cloud_table_that_still_has_content() {
        let d = tmp();
        let path = d.path().join(CONFIG_FILE);
        std::fs::write(&path, "[cloud]\nvault = \"a/b\"\nsomething_else = 1\n").unwrap();
        clear(d.path()).unwrap();
        let after = std::fs::read_to_string(&path).unwrap();
        assert!(after.contains("something_else"), "{after}");
        assert!(!after.contains("vault"), "{after}");
    }

    #[test]
    fn cg1_clearing_removes_the_bound_file_too() {
        let d = tmp();
        write_with_file(d.path(), "app/production", Some("deploy/.env")).unwrap();
        clear(d.path()).unwrap();
        write(d.path(), "other/production").unwrap();
        assert_eq!(read(d.path()).unwrap().unwrap().file, None);
    }

    #[test]
    fn cg1_a_file_is_kept_for_the_same_vault_and_dropped_for_another() {
        let d = tmp();
        write_with_file(d.path(), "app/production", Some("deploy/.env")).unwrap();
        write(d.path(), "app/production").unwrap();
        assert!(read(d.path()).unwrap().unwrap().file.is_some());
        write(d.path(), "other/production").unwrap();
        assert_eq!(read(d.path()).unwrap().unwrap().file, None);
    }

    #[test]
    fn clearing_when_there_is_nothing_to_clear_reports_none() {
        let d = tmp();
        assert!(clear(d.path()).unwrap().is_none());
        std::fs::write(d.path().join(CONFIG_FILE), "[defaults]\n").unwrap();
        assert!(clear(d.path()).unwrap().is_none());
    }

    #[test]
    fn the_search_walks_up_to_the_project_root() {
        let d = tmp();
        let nested = d.path().join("a/b/c");
        std::fs::create_dir_all(&nested).unwrap();
        // A repository: outside one only the working folder counts (D2).
        std::fs::create_dir_all(d.path().join(".git")).unwrap();
        write(d.path(), "app/production").unwrap();
        assert_eq!(read(&nested).unwrap().unwrap().vault, "app/production");
    }

    #[test]
    fn the_search_stops_at_a_git_boundary() {
        // A parent repository's binding must not govern a nested project, or a
        // push from inside it would go somewhere the directory never declared.
        let d = tmp();
        write(d.path(), "outer/production").unwrap();

        let inner = d.path().join("vendor/inner");
        std::fs::create_dir_all(inner.join(".git")).unwrap();
        assert!(
            read(&inner).unwrap().is_none(),
            "the outer binding leaked past a .git boundary"
        );
    }

    #[test]
    fn a_config_at_the_repo_root_is_still_found() {
        // The boundary is checked after looking in the directory, so the repo
        // root's own .evnx.toml counts.
        let d = tmp();
        std::fs::create_dir_all(d.path().join(".git")).unwrap();
        write(d.path(), "app/production").unwrap();
        let nested = d.path().join("src");
        std::fs::create_dir_all(&nested).unwrap();
        assert_eq!(read(&nested).unwrap().unwrap().vault, "app/production");
    }

    #[test]
    fn an_empty_binding_is_an_error_not_a_silent_fallback() {
        let d = tmp();
        std::fs::write(d.path().join(CONFIG_FILE), "[cloud]\nvault = \"  \"\n").unwrap();
        let err = read(d.path()).unwrap_err().to_string();
        assert!(err.contains("evnx cloud link"), "{err}");
    }

    #[test]
    fn a_file_with_no_cloud_section_simply_has_no_binding() {
        let d = tmp();
        std::fs::write(
            d.path().join(CONFIG_FILE),
            "[defaults]\nenv_file = \".env\"\n",
        )
        .unwrap();
        assert!(read(d.path()).unwrap().is_none());
    }

    #[test]
    fn a_malformed_file_is_reported_rather_than_ignored() {
        let d = tmp();
        std::fs::write(d.path().join(CONFIG_FILE), "[cloud\nvault =").unwrap();
        assert!(read(d.path()).is_err());
    }
}
