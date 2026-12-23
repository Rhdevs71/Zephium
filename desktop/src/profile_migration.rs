//! One-way profile migration from the upstream identity (`app.zephium`) to
//! Basunanda (`app.basunanda`). The old directory is copied, never moved or
//! deleted, so the previous installation keeps working side by side.

use std::path::{Path, PathBuf};

const MARKER: &str = ".basunanda-migrated-from-zephium";

/// Copy the legacy profile into `data_dir` when this identity has no profile
/// yet. Returns true when a copy happened. Refuses to overwrite an existing
/// profile and skips symlinks so a planted link cannot redirect the copy.
pub fn migrate_legacy_profile(data_dir: &Path, identifier: &str) -> std::io::Result<bool> {
    if identifier != "app.basunanda" {
        return Ok(false);
    }
    if data_dir.join(MARKER).exists() || data_dir.join("meta.sqlite").exists() {
        return Ok(false);
    }
    let Some(parent) = data_dir.parent() else {
        return Ok(false);
    };
    let legacy: PathBuf = parent.join("app.zephium");
    if !legacy.join("meta.sqlite").is_file() {
        return Ok(false);
    }
    copy_tree(&legacy, data_dir)?;
    std::fs::write(data_dir.join(MARKER), b"copied from app.zephium\n")?;
    Ok(true)
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            continue;
        }
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() && !target.exists() {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "basunanda-migration-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let legacy = root.join("app.zephium");
        std::fs::create_dir_all(legacy.join("profiles")).unwrap();
        std::fs::write(legacy.join("meta.sqlite"), b"meta").unwrap();
        std::fs::write(legacy.join("profiles/p.sqlite"), b"profile").unwrap();
        (root.clone(), root.join("app.basunanda"))
    }

    #[test]
    fn copies_legacy_profile_once_and_keeps_the_original() {
        let (root, data) = tree();
        assert!(migrate_legacy_profile(&data, "app.basunanda").unwrap());
        assert_eq!(std::fs::read(data.join("meta.sqlite")).unwrap(), b"meta");
        assert_eq!(
            std::fs::read(data.join("profiles/p.sqlite")).unwrap(),
            b"profile"
        );
        assert!(root.join("app.zephium/meta.sqlite").is_file());
        assert!(!migrate_legacy_profile(&data, "app.basunanda").unwrap());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn never_overwrites_an_existing_profile_or_other_identity() {
        let (root, data) = tree();
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("meta.sqlite"), b"mine").unwrap();
        assert!(!migrate_legacy_profile(&data, "app.basunanda").unwrap());
        assert_eq!(std::fs::read(data.join("meta.sqlite")).unwrap(), b"mine");
        assert!(!migrate_legacy_profile(&data, "app.basunanda.dev").unwrap());
        std::fs::remove_dir_all(root).unwrap();
    }
}
