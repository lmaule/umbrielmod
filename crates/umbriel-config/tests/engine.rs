use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use umbriel_config::toml_edit::{value, Item};
use umbriel_config::{
    save, BackupStore, ConfigSet, Diagnostic, Error, KeyPath, Result, Severity, SkipValidation, UmbrielCli,
    Validation, Validator,
};

fn key(k: &str) -> KeyPath {
    KeyPath::parse(k).unwrap()
}

struct Env {
    dir: tempfile::TempDir,
}

impl Env {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }
    fn path(&self, rel: &str) -> PathBuf {
        self.dir.path().join(rel)
    }
    fn write(&self, rel: &str, text: &str) -> PathBuf {
        let p = self.path(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, text).unwrap();
        p
    }
    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.path(rel)).unwrap()
    }
    fn backups(&self) -> BackupStore {
        BackupStore::new(self.path("state/backups"))
    }
}

/// Records what it was asked to validate, reading the staged files the way
/// Umbriel would, and rejects any staged text containing `INVALID`.
#[derive(Default)]
struct FakeValidator {
    seen: RefCell<Vec<(PathBuf, String)>>,
}

impl Validator for FakeValidator {
    fn validate(&self, main: &Path) -> Result<Validation> {
        let text = fs::read_to_string(main).unwrap();
        self.seen.borrow_mut().push((main.to_path_buf(), text.clone()));
        let mut all = text.clone();
        // Follow include lines naively: every quoted absolute path.
        for part in text.split('"').skip(1).step_by(2) {
            if part.starts_with('/') {
                all.push_str(&fs::read_to_string(part).unwrap_or_default());
            }
        }
        let bad = all.contains("INVALID");
        Ok(Validation {
            valid: !bad,
            path: Some(main.to_path_buf()),
            diagnostics: if bad {
                vec![Diagnostic {
                    severity: Severity::Error,
                    message: "bad value".into(),
                    file: Some(main.to_path_buf()),
                    line: Some(1),
                    column: Some(1),
                }]
            } else {
                vec![]
            },
        })
    }
}

#[test]
fn edits_keep_comments_and_formatting() {
    let env = Env::new();
    let main = env.write(
        "umbriel/config.toml",
        "# My config\n[general]\n# keep me\nshow_cheatsheet = true   # trailing\nmod_key = \"Super\"\n",
    );
    let mut set = ConfigSet::load(&main).unwrap();
    set.set(&key("general.show_cheatsheet"), false).unwrap();
    set.set(&key("appearance.blur.enabled"), true).unwrap();
    let report = save(&mut set, &SkipValidation, &env.backups()).unwrap();

    assert_eq!(report.written, vec![fs::canonicalize(&main).unwrap()]);
    let text = env.read("umbriel/config.toml");
    assert!(text.starts_with("# My config\n[general]\n# keep me\nshow_cheatsheet = false   # trailing\n"));
    assert!(text.contains("mod_key = \"Super\""));
    assert!(text.contains("[appearance.blur]\nenabled = true"));
    assert!(!set.is_modified());
}

#[test]
fn backs_up_before_writing() {
    let env = Env::new();
    let main = env.write("umbriel/config.toml", "[general]\nxwayland = true\n");
    let store = env.backups();
    let mut set = ConfigSet::load(&main).unwrap();
    set.set(&key("general.xwayland"), false).unwrap();
    let report = save(&mut set, &SkipValidation, &store).unwrap();

    let backup = report.backup.unwrap();
    let real = fs::canonicalize(&main).unwrap();
    assert_eq!(
        fs::read_to_string(store.copy_path(&backup, &real)).unwrap(),
        "[general]\nxwayland = true\n"
    );
    assert_eq!(
        fs::read_to_string(store.original_of(&real).unwrap()).unwrap(),
        "[general]\nxwayland = true\n"
    );
    assert!(env.read("umbriel/config.toml").contains("xwayland = false"));
}

#[test]
fn invalid_config_is_not_saved_or_backed_up() {
    let env = Env::new();
    let main = env.write("umbriel/config.toml", "[general]\nmod_key = \"Super\"\n");
    let store = env.backups();
    let mut set = ConfigSet::load(&main).unwrap();
    set.set(&key("general.mod_key"), "INVALID").unwrap();

    let err = save(&mut set, &FakeValidator::default(), &store).unwrap_err();
    let Error::Invalid { diagnostics } = err else {
        panic!("expected Invalid, got {err:?}")
    };
    // Diagnostics point at the real file, not the staged copy.
    assert_eq!(diagnostics[0].file.as_deref(), Some(main.as_path()));
    assert_eq!(
        env.read("umbriel/config.toml"),
        "[general]\nmod_key = \"Super\"\n"
    );
    assert!(store.list().unwrap().is_empty());
    assert!(set.is_modified(), "edits stay pending so the user can fix them");
    // No staged files left behind.
    let leftovers: Vec<_> = fs::read_dir(env.path("umbriel")).unwrap().flatten().collect();
    assert_eq!(leftovers.len(), 1);
}

#[test]
fn includes_follow_umbriel_precedence() {
    let env = Env::new();
    let main = env.write(
        "umbriel/config.toml",
        "[include]\nfiles = [\"a.toml\"]\n[include.optional]\nfiles = [\"b.toml\", \"missing.toml\"]\n\n[layout]\ngap = 10\n",
    );
    env.write(
        "umbriel/a.toml",
        "[layout]\ngap = 1\nmode = \"dwindle\"\n[general]\nxwayland = false\n",
    );
    env.write("umbriel/b.toml", "[layout]\nmode = \"master\"\n");
    let set = ConfigSet::load(&main).unwrap();

    assert_eq!(set.files().len(), 3);
    assert!(set.warnings.is_empty(), "missing optional include is fine");
    // Main wins over includes; later includes win over earlier ones.
    let (gap, from) = set.get(&key("layout.gap")).unwrap();
    assert_eq!(gap.as_integer(), Some(10));
    assert_eq!(from, 0);
    let (mode, from) = set.get(&key("layout.mode")).unwrap();
    assert_eq!(mode.as_str(), Some("master"));
    assert!(set.file(from).path.ends_with("b.toml"));
    assert_eq!(set.definers(&key("layout.gap")).len(), 2);
}

#[test]
fn edits_go_to_the_file_in_effect_and_validate_staged_includes() {
    let env = Env::new();
    let main = env.write(
        "umbriel/config.toml",
        "[include]\nfiles = [\"parts/input.toml\"]\n",
    );
    env.write(
        "umbriel/parts/input.toml",
        "[input.keyboard]\nrepeat_rate = 25 # fast\n",
    );
    let mut set = ConfigSet::load(&main).unwrap();
    let edited = set.set(&key("input.keyboard.repeat_rate"), 40).unwrap();
    assert!(set.file(edited).path.ends_with("parts/input.toml"));

    let validator = FakeValidator::default();
    save(&mut set, &validator, &env.backups()).unwrap();

    // The validator saw a staged main whose include points at the staged child.
    let seen = validator.seen.borrow();
    let (staged_main, staged_text) = &seen[0];
    assert_ne!(staged_main, &main);
    assert_eq!(staged_main.parent(), main.parent());
    assert!(!staged_text.contains("\"parts/input.toml\""));
    assert!(staged_text.contains(".input.toml.umbrielmod-"));

    assert_eq!(
        env.read("umbriel/parts/input.toml"),
        "[input.keyboard]\nrepeat_rate = 40 # fast\n"
    );
    assert_eq!(
        env.read("umbriel/config.toml"),
        "[include]\nfiles = [\"parts/input.toml\"]\n"
    );
}

#[test]
fn noctalia_file_is_never_edited() {
    let env = Env::new();
    let main = env.write(
        "umbriel/config.toml",
        "[include.optional]\nfiles = [\"noctalia.toml\"]\n",
    );
    env.write(
        "umbriel/noctalia.toml",
        "[colors]\naccent_primary = \"#7AA3FFFF\"\n",
    );
    let mut set = ConfigSet::load(&main).unwrap();
    let k = key("colors.accent_primary");
    assert!(set.file(set.source_of(&k).unwrap()).is_managed());

    // An edit overrides it in the main file instead.
    let edited = set.set(&k, "#FF0000FF").unwrap();
    assert_eq!(edited, 0);
    save(&mut set, &SkipValidation, &env.backups()).unwrap();
    assert_eq!(
        env.read("umbriel/noctalia.toml"),
        "[colors]\naccent_primary = \"#7AA3FFFF\"\n"
    );
    assert!(env
        .read("umbriel/config.toml")
        .contains("accent_primary = \"#FF0000FF\""));

    // Removing the override works; removing Noctalia's own value is refused.
    let mut set = ConfigSet::load(&main).unwrap();
    assert_eq!(set.unset(&k).unwrap(), Some(0));
    assert!(matches!(set.unset(&k), Err(Error::ManagedFile { .. })));
}

#[test]
fn outside_changes_block_the_save() {
    let env = Env::new();
    let main = env.write("umbriel/config.toml", "[general]\nxwayland = true\n");
    let mut set = ConfigSet::load(&main).unwrap();
    set.set(&key("general.xwayland"), false).unwrap();
    env.write(
        "umbriel/config.toml",
        "[general]\nxwayland = true\n# Noctalia was here\n",
    );
    assert_eq!(set.changed_on_disk(), vec![0]);
    assert!(matches!(
        save(&mut set, &SkipValidation, &env.backups()),
        Err(Error::ChangedOnDisk { .. })
    ));
}

#[cfg(unix)]
#[test]
fn writes_through_symlinks() {
    let env = Env::new();
    let real = env.write("dotfiles/umbriel.toml", "[general]\nxwayland = true\n");
    fs::create_dir_all(env.path("umbriel")).unwrap();
    let link = env.path("umbriel/config.toml");
    std::os::unix::fs::symlink(&real, &link).unwrap();

    let mut set = ConfigSet::load(&link).unwrap();
    set.set(&key("general.xwayland"), false).unwrap();
    save(&mut set, &SkipValidation, &env.backups()).unwrap();

    assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    assert!(env.read("dotfiles/umbriel.toml").contains("xwayland = false"));
}

#[test]
fn missing_config_is_created() {
    let env = Env::new();
    let main = env.path("umbriel/config.toml");
    let mut set = ConfigSet::load(&main).unwrap();
    set.set(&key("general.mod_key"), "Alt").unwrap();
    let report = save(&mut set, &SkipValidation, &env.backups()).unwrap();
    assert!(report.backup.is_none());
    assert_eq!(env.read("umbriel/config.toml"), "[general]\nmod_key = \"Alt\"\n");
}

#[test]
fn keybinds_and_inline_tables() {
    let env = Env::new();
    let main = env.write(
        "umbriel/config.toml",
        "[keybinds]\n\"Mod+Q\" = { action = \"window-close\", repeat = false }\n\"Mod+1\" = \"workspace-switch 1\"\n",
    );
    let mut set = ConfigSet::load(&main).unwrap();
    set.set(&key("keybinds.\"Mod+Q\".repeat"), true).unwrap();
    set.set(&key("keybinds.\"Mod+Return\""), "spawn kitty").unwrap();
    // A string bind has no fields to set.
    let err = set.set(&key("keybinds.\"Mod+1\".repeat"), false).unwrap_err();
    assert!(matches!(err, Error::NotATable { .. }));
    set.unset(&key("keybinds.\"Mod+1\"")).unwrap();
    save(&mut set, &SkipValidation, &env.backups()).unwrap();
    assert_eq!(
        env.read("umbriel/config.toml"),
        "[keybinds]\n\"Mod+Q\" = { action = \"window-close\", repeat = true }\n\"Mod+Return\" = \"spawn kitty\"\n"
    );
}

#[test]
fn whole_rule_lists_can_be_replaced() {
    let env = Env::new();
    let main = env.write(
        "umbriel/config.toml",
        "[[window_rule]]\nmatch.app_id = \"firefox\"\nopacity = 0.9\n",
    );
    let mut set = ConfigSet::load(&main).unwrap();
    let rules = set.get(&key("window_rule")).unwrap().0.clone();
    let mut rules = rules.into_array_of_tables().unwrap();
    rules.get_mut(0).unwrap()["opacity"] = value(0.8);
    set.set_item(&key("window_rule"), Item::ArrayOfTables(rules))
        .unwrap();
    save(&mut set, &SkipValidation, &env.backups()).unwrap();
    assert_eq!(
        env.read("umbriel/config.toml"),
        "[[window_rule]]\nmatch.app_id = \"firefox\"\nopacity = 0.8\n"
    );
}

#[cfg(unix)]
#[test]
fn umbriel_cli_runs_validate_and_schema() {
    use std::os::unix::fs::PermissionsExt;
    let env = Env::new();
    let script = env.write(
        "bin/umbriel",
        r#"#!/bin/sh
echo "$@" > "$(dirname "$0")/args"
case "$2" in
  validate) echo '{"valid":true,"path":"x","diagnostics":[{"severity":"warning","message":"w","file":null,"line":null,"column":null}]}'; exit 0 ;;
  schema) echo '{"version":"0.1.0","revision":null,"options":[{"path":"general.xwayland","type":"bool","default":true}]}' ;;
esac
"#,
    );
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let cli = UmbrielCli {
        program: script,
        prefix_args: vec![],
    };

    let v = cli.validate(Path::new("/tmp/c.toml")).unwrap();
    assert!(!v.has_errors());
    assert_eq!(
        env.read("bin/args").trim(),
        "config validate -c /tmp/c.toml --json"
    );

    let s = cli.schema().unwrap();
    assert_eq!(
        s.find("general.xwayland").unwrap().default,
        Some(serde_json::json!(true))
    );

    let missing = UmbrielCli {
        program: env.path("bin/nope"),
        prefix_args: vec![],
    };
    assert!(matches!(missing.schema(), Err(Error::Umbriel(_))));
}

#[test]
fn snapshot_and_restore_for_undo() {
    let env = Env::new();
    let main = env.write("umbriel/config.toml", "# hi\n[general]\nxwayland = true\n");
    let mut set = ConfigSet::load(&main).unwrap();
    let before = set.snapshot();
    set.set(&key("general.xwayland"), false).unwrap();
    assert!(set.is_modified());
    set.restore(&before).unwrap();
    assert!(!set.is_modified());
    assert_eq!(set.get(&key("general.xwayland")).unwrap().0.as_bool(), Some(true));
}

#[test]
fn new_parent_table_keeps_comments_together() {
    let env = Env::new();
    let main = env.write(
        "umbriel/config.toml",
        "[general]\nxwayland = true\n\n# Appearance\n# Blur settings\n[appearance.blur]\nenabled = true\n",
    );
    let mut set = ConfigSet::load(&main).unwrap();
    set.set(&key("appearance.border_width"), 3).unwrap();
    save(&mut set, &SkipValidation, &env.backups()).unwrap();
    assert_eq!(
        env.read("umbriel/config.toml"),
        "[general]\nxwayland = true\n\n# Appearance\n# Blur settings\n[appearance]\nborder_width = 3\n\n[appearance.blur]\nenabled = true\n"
    );
}

#[test]
fn raw_text_replacement() {
    let env = Env::new();
    let main = env.write("umbriel/config.toml", "[general]\nxwayland = true\n");
    let mut set = ConfigSet::load(&main).unwrap();
    assert!(matches!(
        set.replace_text(0, "[general"),
        Err(Error::Parse { .. })
    ));
    assert!(!set.is_modified());
    set.replace_text(0, "# edited by hand\n[general]\nxwayland = false\n")
        .unwrap();
    save(&mut set, &SkipValidation, &env.backups()).unwrap();
    assert_eq!(
        env.read("umbriel/config.toml"),
        "# edited by hand\n[general]\nxwayland = false\n"
    );
}
