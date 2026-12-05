//! Everything the window shares: the loaded config, the schema, undo.

use std::cell::RefCell;
use std::path::PathBuf;
use std::time::SystemTime;

use umbriel_config::toml_edit::{DocumentMut, Item};
use umbriel_config::{paths, BackupStore, ConfigSet, Error, KeyPath, Schema, UmbrielCli};

pub struct State {
    pub set: ConfigSet,
    pub schema: Option<Schema>,
    /// Why the schema could not be read, shown in a banner.
    pub schema_error: Option<String>,
    pub cli: UmbrielCli,
    pub backups: BackupStore,
    /// The config Umbriel is using when the user has none of their own.
    pub fallback_config: Option<PathBuf>,
    undo: Vec<Vec<String>>,
    /// When this session last saved, for the sidebar footer.
    pub last_saved: Option<SystemTime>,
    /// Each file's text on disk, parsed, keyed by that text.
    saved_docs: RefCell<Vec<(String, Option<DocumentMut>)>>,
}

/// A value as comparable text, without its surrounding whitespace.
fn value_text(item: Option<&Item>) -> Option<String> {
    item.map(|i| match i.as_value() {
        Some(v) => v.clone().decorated("", "").to_string(),
        None => i.to_string(),
    })
}

impl State {
    pub fn load() -> Result<Self, Error> {
        let cli = UmbrielCli {
            program: std::env::var_os("UMBRIELMOD_UMBRIEL")
                .map(PathBuf::from)
                .unwrap_or_else(|| "umbriel".into()),
            prefix_args: Vec::new(),
        };
        let main = std::env::var_os("UMBRIELMOD_CONFIG")
            .map(PathBuf::from)
            .or_else(paths::user_config_path)
            .unwrap_or_else(|| "config.toml".into());
        let set = ConfigSet::load(&main)?;
        let fallback_config = if set.main().exists {
            None
        } else {
            paths::find_active_config().filter(|p| p != &main)
        };
        let (schema, schema_error) = match cli.schema() {
            Ok(s) => (Some(s), None),
            Err(e) => (None, Some(e.to_string())),
        };
        let backups = BackupStore::default_location()
            .unwrap_or_else(|| BackupStore::new(std::env::temp_dir().join("umbrielmod-backups")));
        Ok(Self {
            set,
            schema,
            schema_error,
            cli,
            backups,
            fallback_config,
            undo: Vec::new(),
            last_saved: None,
            saved_docs: RefCell::default(),
        })
    }

    /// Apply one edit, recording an undo step if anything changed.
    pub fn edit<T>(&mut self, f: impl FnOnce(&mut ConfigSet) -> Result<T, Error>) -> Result<T, Error> {
        let before = self.set.snapshot();
        let out = f(&mut self.set);
        match &out {
            Ok(_) if self.set.snapshot() != before => self.undo.push(before),
            Ok(_) => {}
            // A failed edit may have half-applied; put everything back.
            Err(_) => self.set.restore(&before)?,
        }
        out
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn undo(&mut self) -> Result<bool, Error> {
        match self.undo.pop() {
            Some(snap) => self.set.restore(&snap).map(|_| true),
            None => Ok(false),
        }
    }

    pub fn reload(&mut self) -> Result<(), Error> {
        self.set.reload()?;
        self.undo.clear();
        Ok(())
    }

    /// Whether this key has an edit that isn't saved yet, in any file.
    pub fn is_unsaved(&self, key: &KeyPath) -> bool {
        let mut cache = self.saved_docs.borrow_mut();
        let files = self.set.files();
        cache.resize_with(files.len(), || (String::from("\u{0}"), None));
        files.iter().enumerate().any(|(i, f)| {
            if !f.is_modified() {
                return false;
            }
            if cache[i].0 != f.disk_text() {
                cache[i] = (
                    f.disk_text().to_owned(),
                    f.disk_text().parse::<DocumentMut>().ok(),
                );
            }
            let saved = cache[i].1.as_ref().and_then(|doc| {
                let mut item = doc.as_item();
                for seg in key.segments() {
                    item = item.as_table_like()?.get(seg)?;
                }
                Some(item)
            });
            value_text(f.get(key)) != value_text(saved)
        })
    }

    pub fn modified_count(&self) -> usize {
        self.set.modified().len()
    }
}
