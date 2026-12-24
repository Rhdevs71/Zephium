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
    // The profile and the blocker caches first: the rest of the tree holds
    // the WebView2 data folder, whose locked cache files must neither abort
    // nor delay the parts protection depends on.
    for name in [
        "meta.sqlite",
        "profiles",
        "blocker-compiled-v1",
        "blocker-official-v1",
    ] {
        let source = legacy.join(name);
        if source.is_dir() {
            copy_tree(&source, &data_dir.join(name));
        } else if source.is_file() {
            let _ = std::fs::create_dir_all(data_dir);
            let target = data_dir.join(name);
            if !target.exists() {
                let _ = std::fs::copy(&source, &target);
            }
        }
    }
    copy_tree(&legacy, data_dir);
    // The profile database is the migration: without it this launch would
    // create a fresh profile and the copy would never be retried, losing
    // settings (including protection state) and every warm cache. Locked
    // cache files from a still-running legacy install must not abort the
    // copy before it reaches the database and the blocker caches.
    if !data_dir.join("meta.sqlite").is_file() {
        return Err(std::io::Error::other(
            "legacy profile database could not be copied",
        ));
    }
    std::fs::write(data_dir.join(MARKER), b"copied from app.zephium\n")?;
    Ok(true)
}

/// Best-effort copy: one unreadable or locked file (WebView2 cache and lock
/// files while the legacy install runs) skips only itself, never the rest
/// of the tree. Existing targets are never overwritten.
fn copy_tree(from: &Path, to: &Path) {
    if std::fs::create_dir_all(to).is_err() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(from) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_symlink() {
            continue;
        }
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_tree(&entry.path(), &target);
        } else if kind.is_file() && !target.exists() {
            let _ = std::fs::copy(entry.path(), &target);
        }
    }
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
        std::fs::create_dir_all(legacy.join("blocker-compiled-v1")).unwrap();
        std::fs::write(legacy.join("meta.sqlite"), b"meta").unwrap();
        std::fs::write(legacy.join("profiles/p.sqlite"), b"profile").unwrap();
        std::fs::write(legacy.join("blocker-compiled-v1/policy"), b"policy").unwrap();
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
    fn one_uncopyable_subtree_does_not_abort_the_migration() {
        let (root, data) = tree();
        // A subtree that cannot be created at the target (standing in for a
        // locked legacy cache directory) must not stop the profile
        // database from being copied.
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("profiles"), b"not a directory").unwrap();
        assert!(migrate_legacy_profile(&data, "app.basunanda").unwrap());
        assert_eq!(std::fs::read(data.join("meta.sqlite")).unwrap(), b"meta");
        assert_eq!(
            std::fs::read(data.join("blocker-compiled-v1/policy")).unwrap(),
            b"policy",
            "the warm blocker cache survives an uncopyable subtree"
        );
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
