//! Copies of config files taken before each save.
//!
//! Layout under the store root (default
//! `~/.local/state/umbrielmod/backups`):
//!
//! ```text
//! original/<absolute path>        first copy ever taken of each file, never pruned
//! 20261204-231502-123/<abs path>  one directory per save, newest kept
//! 20261204-231502-123/manifest.json
//! ```

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::save::write_atomic;
use crate::{Error, Result};

const ORIGINAL: &str = "original";
const MANIFEST: &str = "manifest.json";

#[derive(Debug, Clone)]
pub struct BackupStore {
    pub root: PathBuf,
    /// How many per-save backups to keep. The `original` copies are kept
    /// regardless.
    pub keep: usize,
}

/// One per-save backup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backup {
    /// Directory name, which sorts by time.
    pub id: String,
    /// The files it holds, by their real path.
    pub files: Vec<PathBuf>,
}

impl BackupStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            keep: 20,
        }
    }

    /// `$XDG_STATE_HOME/umbrielmod/backups`.
    pub fn default_location() -> Option<Self> {
        crate::paths::state_home().map(|s| Self::new(s.join("umbrielmod/backups")))
    }

    /// Copy each existing file into a new backup, and into `original/` the
    /// first time a file is seen. Returns `None` if no file existed yet.
    pub fn back_up(&self, files: &[&Path]) -> Result<Option<Backup>> {
        let existing: Vec<&Path> = files.iter().copied().filter(|p| p.is_file()).collect();
        if existing.is_empty() {
            return Ok(None);
        }
        let id = self.fresh_id();
        let dir = self.root.join(&id);
        for &file in &existing {
            let original = self.root.join(ORIGINAL).join(strip_root(file));
            if !original.exists() {
                copy_into(file, &original)?;
            }
            copy_into(file, &dir.join(strip_root(file)))?;
        }
        let backup = Backup {
            id,
            files: existing.iter().map(|p| p.to_path_buf()).collect(),
        };
        let manifest = serde_json::to_vec_pretty(&backup).expect("backup serializes");
        fs::write(dir.join(MANIFEST), manifest).map_err(|e| Error::io(dir.join(MANIFEST), e))?;
        self.prune()?;
        Ok(Some(backup))
    }

    /// Per-save backups, oldest first.
    pub fn list(&self) -> Result<Vec<Backup>> {
        let mut out = Vec::new();
        let entries = match fs::read_dir(&self.root) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
            Err(e) => return Err(Error::io(&self.root, e)),
        };
        for entry in entries.flatten() {
            let manifest = entry.path().join(MANIFEST);
            if let Ok(bytes) = fs::read(&manifest) {
                if let Ok(b) = serde_json::from_slice::<Backup>(&bytes) {
                    out.push(b);
                }
            }
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(out)
    }

    /// Where a backed-up copy of `file` lives inside `backup`.
    pub fn copy_path(&self, backup: &Backup, file: &Path) -> PathBuf {
        self.root.join(&backup.id).join(strip_root(file))
    }

    /// The first copy ever taken of `file`, if any.
    pub fn original_of(&self, file: &Path) -> Option<PathBuf> {
        Some(self.root.join(ORIGINAL).join(strip_root(file))).filter(|p| p.is_file())
    }

    /// Put every file in `backup` back, each replaced atomically. The
    /// current files are backed up first so a restore can be undone.
    pub fn restore(&self, backup: &Backup) -> Result<()> {
        // Read the copies first: backing up the current files can prune
        // the very backup being restored.
        let mut contents = Vec::new();
        for file in &backup.files {
            let copy = self.copy_path(backup, file);
            contents.push(fs::read(&copy).map_err(|e| Error::io(&copy, e))?);
        }
        let paths: Vec<&Path> = backup.files.iter().map(PathBuf::as_path).collect();
        self.back_up(&paths)?;
        for (file, text) in backup.files.iter().zip(contents) {
            write_atomic(file, &text)?;
        }
        Ok(())
    }

    fn prune(&self) -> Result<()> {
        let all = self.list()?;
        if all.len() > self.keep {
            for old in &all[..all.len() - self.keep] {
                let dir = self.root.join(&old.id);
                fs::remove_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
            }
        }
        Ok(())
    }

    /// A new id that sorts after every existing backup. Saves within the
    /// same millisecond get a numbered suffix past the highest one still
    /// present, so an id freed by pruning is never reused out of order.
    fn fresh_id(&self) -> String {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let base = timestamp(now.as_secs(), now.subsec_millis());
        let taken: Vec<String> = fs::read_dir(&self.root)
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|e| e.file_name().into_string().ok())
                    .filter(|name| name.starts_with(&base))
                    .collect()
            })
            .unwrap_or_default();
        if taken.is_empty() {
            return base;
        }
        let next = taken
            .iter()
            .map(|name| {
                name[base.len()..]
                    .strip_prefix('-')
                    .and_then(|n| n.parse::<u32>().ok())
                    .unwrap_or(0)
            })
            .max()
            .unwrap_or(0)
            + 1;
        format!("{base}-{next:03}")
    }
}

fn copy_into(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    fs::copy(from, to).map_err(|e| Error::io(from, e))?;
    Ok(())
}

/// `/home/u/.config/x` -> `home/u/.config/x`, so it can be joined under a
/// backup directory.
fn strip_root(p: &Path) -> PathBuf {
    p.components()
        .filter(|c| matches!(c, std::path::Component::Normal(_)))
        .collect()
}

/// UTC `YYYYMMDD-HHMMSS-mmm`, which sorts by time.
fn timestamp(secs: u64, millis: u32) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}{m:02}{d:02}-{:02}{:02}{:02}-{millis:03}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_timestamps() {
        assert_eq!(timestamp(0, 0), "19700101-000000-000");
        // 2026-12-04 23:15:02 UTC
        assert_eq!(timestamp(1_796_426_102, 7), "20261204-231502-007");
    }

    #[test]
    fn backs_up_keeps_original_and_prunes() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("config.toml");
        let mut store = BackupStore::new(dir.path().join("backups"));
        store.keep = 2;

        for n in 0..4 {
            fs::write(&file, format!("v{n}")).unwrap();
            store.back_up(&[&file]).unwrap().unwrap();
        }
        let list = store.list().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(
            fs::read_to_string(store.copy_path(&list[1], &file)).unwrap(),
            "v3"
        );
        assert_eq!(
            fs::read_to_string(store.original_of(&file).unwrap()).unwrap(),
            "v0"
        );

        fs::write(&file, "broken").unwrap();
        store.restore(&list[0]).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "v2");
    }

    #[test]
    fn nothing_to_back_up() {
        let dir = tempfile::tempdir().unwrap();
        let store = BackupStore::new(dir.path().join("b"));
        assert!(store
            .back_up(&[&dir.path().join("missing.toml")])
            .unwrap()
            .is_none());
    }
}
