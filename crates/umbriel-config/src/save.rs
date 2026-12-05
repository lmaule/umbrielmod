//! Saving: check for outside changes, validate staged copies, back up, then
//! replace each file atomically.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::backup::{Backup, BackupStore};
use crate::config_set::ConfigSet;
use crate::validate::{Diagnostic, Validator};
use crate::{Error, Result};

#[derive(Debug, Default)]
pub struct SaveReport {
    /// Real paths of the files written.
    pub written: Vec<PathBuf>,
    /// The backup taken first, if any file already existed.
    pub backup: Option<Backup>,
    /// Warnings from Umbriel. Errors stop the save instead.
    pub warnings: Vec<Diagnostic>,
}

/// Save every modified file in `set`.
///
/// 1. Refuse if a modified file changed on disk since it was loaded.
/// 2. Write staged copies beside the originals (so relative includes still
///    resolve), with include entries pointed at staged children, and run
///    the validator on the staged main file. Errors stop the save and
///    nothing is touched.
/// 3. Back up the files about to change.
/// 4. Replace each file atomically, included files before the files that
///    include them, writing through symlinks to the real file.
pub fn save(set: &mut ConfigSet, validator: &dyn Validator, backups: &BackupStore) -> Result<SaveReport> {
    let modified = set.modified();
    if modified.is_empty() {
        return Ok(SaveReport::default());
    }

    for &i in &modified {
        let f = set.file(i);
        if f.is_managed() {
            return Err(Error::ManagedFile { path: f.path.clone() });
        }
        let on_disk = fs::read_to_string(&f.path).ok();
        let changed = match on_disk {
            Some(t) => t != f.disk_text(),
            None => f.exists,
        };
        if changed {
            return Err(Error::ChangedOnDisk { path: f.path.clone() });
        }
    }

    // Stage modified files and every file above them up to the main file.
    let mut staged_set: HashSet<usize> = HashSet::new();
    for &i in &modified {
        let mut cur = Some(i);
        while let Some(c) = cur {
            if !staged_set.insert(c) {
                break;
            }
            cur = set.parent_of(c);
        }
    }
    let staged: HashMap<usize, PathBuf> = staged_set
        .iter()
        .map(|&i| (i, stage_path(&set.file(i).path)))
        .collect();
    let _cleanup = Cleanup(staged.values().cloned().collect());

    for &i in set.precedence() {
        let Some(tmp) = staged.get(&i) else { continue };
        let text = set.render_with_redirects(i, &|child| staged.get(&child).cloned());
        if let Some(dir) = tmp.parent() {
            fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        }
        fs::write(tmp, text).map_err(|e| Error::io(tmp, e))?;
    }

    let validation = validator.validate(&staged[&0])?;
    let back: HashMap<&Path, &Path> = staged
        .iter()
        .map(|(&i, tmp)| (tmp.as_path(), set.file(i).path.as_path()))
        .collect();
    let diagnostics: Vec<Diagnostic> = validation
        .diagnostics
        .iter()
        .cloned()
        .map(|mut d| {
            if let Some(orig) = d.file.as_deref().and_then(|f| back.get(f)) {
                d.file = Some(orig.to_path_buf());
            }
            d
        })
        .collect();
    if validation.has_errors() {
        return Err(Error::Invalid { diagnostics });
    }

    let real_paths: Vec<&Path> = modified
        .iter()
        .map(|&i| set.file(i).real_path.as_path())
        .collect();
    let backup = backups.back_up(&real_paths)?;

    let mut written = Vec::new();
    for &i in &modified {
        let text = set.file(i).doc.to_string();
        let real = set.file(i).real_path.clone();
        write_atomic(&real, text.as_bytes())?;
        set.files_mut()[i].mark_saved(text);
        written.push(real);
    }

    Ok(SaveReport {
        written,
        backup,
        warnings: diagnostics,
    })
}

/// Replace `path` with `contents` so a reader sees the old file or the new
/// one, never half of each. Keeps the old file's permissions.
pub(crate) fn write_atomic(path: &Path, contents: &[u8]) -> Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    let tmp = stage_path(path);
    let result = (|| -> std::io::Result<()> {
        let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        if let Ok(meta) = fs::metadata(path) {
            f.set_permissions(meta.permissions())?;
        }
        f.write_all(contents)?;
        f.sync_all()?;
        fs::rename(&tmp, path)?;
        if let Ok(d) = File::open(dir) {
            let _ = d.sync_all();
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result.map_err(|e| Error::io(path, e))
}

/// A hidden sibling: `.config.toml.umbrielmod-<pid>-<n>`. Umbriel watches
/// only the files it loaded, so this does not trigger a reload.
fn stage_path(path: &Path) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
    path.with_file_name(format!(".{name}.umbrielmod-{}-{n}", std::process::id()))
}

struct Cleanup(Vec<PathBuf>);

impl Drop for Cleanup {
    fn drop(&mut self) {
        for p in &self.0 {
            let _ = fs::remove_file(p);
        }
    }
}
