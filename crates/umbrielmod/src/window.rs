//! The main window: a sidebar of sections and the selected page, with Save
//! and Undo in the header.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use umbriel_config::{save, Error, SkipValidation, Validator};

use crate::rows::{self, Ctx};
use crate::sections::{self, Section, SECTIONS};
use crate::state::State;
use crate::theme::NoctaliaTheme;

pub struct Ui {
    window: adw::ApplicationWindow,
    state: Rc<RefCell<State>>,
    title: adw::WindowTitle,
    stack: gtk::Stack,
    toasts: adw::ToastOverlay,
    save_button: gtk::Button,
    undo_button: gtk::Button,
    banner: adw::Banner,
    current: RefCell<usize>,
    monitors: RefCell<Vec<gio::FileMonitor>>,
}

pub fn build(app: &adw::Application, state: State, theme: Rc<NoctaliaTheme>) -> Rc<Ui> {
    let state = Rc::new(RefCell::new(state));

    // Sidebar.
    let list = gtk::ListBox::new();
    list.add_css_class("navigation-sidebar");
    for s in SECTIONS {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.append(&gtk::Image::from_icon_name(s.icon));
        row.append(&gtk::Label::builder().label(s.title).xalign(0.0).build());
        list.append(&gtk::ListBoxRow::builder().child(&row).build());
    }
    let menu = gio::Menu::new();
    menu.append(Some("Follow Noctalia colours"), Some("app.follow-noctalia"));
    menu.append(Some("Reload from disk"), Some("win.reload"));
    menu.append(Some("Open backups folder"), Some("win.backups"));
    menu.append(Some("About UmbrielMod"), Some("win.about"));
    let menu_button = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .menu_model(&menu)
        .tooltip_text("Main menu")
        .build();
    let side_header = adw::HeaderBar::new();
    side_header.pack_end(&menu_button);
    let side_view = adw::ToolbarView::new();
    side_view.add_top_bar(&side_header);
    side_view.set_content(Some(
        &gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&list)
            .build(),
    ));
    let sidebar = adw::NavigationPage::new(&side_view, "UmbrielMod");

    // Content.
    let title = adw::WindowTitle::new("", "");
    let save_button = gtk::Button::builder()
        .label("Save")
        .css_classes(["suggested-action"])
        .action_name("win.save")
        .tooltip_text("Check with Umbriel, back up, then save (Ctrl+S)")
        .build();
    let undo_button = gtk::Button::builder()
        .icon_name("edit-undo-symbolic")
        .action_name("win.undo")
        .tooltip_text("Undo (Ctrl+Z)")
        .build();
    let content_header = adw::HeaderBar::new();
    content_header.set_title_widget(Some(&title));
    content_header.pack_end(&save_button);
    content_header.pack_end(&undo_button);
    let banner = adw::Banner::new("");
    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&stack));
    let content_view = adw::ToolbarView::new();
    content_view.add_top_bar(&content_header);
    content_view.add_top_bar(&banner);
    content_view.set_content(Some(&toasts));
    let content = adw::NavigationPage::new(&content_view, "");

    let split = adw::NavigationSplitView::new();
    split.set_sidebar(Some(&sidebar));
    split.set_content(Some(&content));
    split.set_min_sidebar_width(220.0);

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("UmbrielMod")
        .default_width(1000)
        .default_height(700)
        .width_request(360)
        .height_request(400)
        .content(&split)
        .build();
    let bp =
        adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 600sp").expect("valid condition"));
    bp.add_setter(&split, "collapsed", Some(&true.to_value()));
    window.add_breakpoint(bp);

    let ui = Rc::new(Ui {
        window,
        state,
        title,
        stack,
        toasts,
        save_button,
        undo_button,
        banner,
        current: RefCell::new(0),
        monitors: RefCell::new(Vec::new()),
    });

    {
        let ui2 = ui.clone();
        let content = content.clone();
        let split = split.clone();
        list.connect_row_selected(move |_, row| {
            let Some(row) = row else { return };
            let idx = row.index() as usize;
            *ui2.current.borrow_mut() = idx;
            content.set_title(SECTIONS[idx].title);
            ui2.show_page(idx);
            split.set_show_content(true);
        });
    }

    ui.add_actions(theme);
    ui.update_banner();
    ui.watch_files();
    ui.update_header();
    // UMBRIELMOD_PAGE=<id> opens another page first (handy for screenshots).
    let start = std::env::var("UMBRIELMOD_PAGE")
        .ok()
        .and_then(|id| SECTIONS.iter().position(|s| s.id == id))
        .unwrap_or(0);
    list.select_row(list.row_at_index(start as i32).as_ref());

    {
        let ui2 = ui.clone();
        ui.window.connect_close_request(move |_| {
            if ui2.state.borrow().set.is_modified() {
                ui2.confirm_close();
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
    }

    ui.window.present();
    ui
}

impl Ui {
    fn ctx(self: &Rc<Self>) -> Ctx {
        let (a, b, c) = (self.clone(), self.clone(), self.clone());
        Ctx {
            state: self.state.clone(),
            changed: Rc::new(move || a.update_header()),
            refresh: Rc::new(move || b.refresh()),
            toast: Rc::new(move |m| c.toast(m)),
        }
    }

    pub fn toast(&self, message: &str) {
        self.toasts.add_toast(adw::Toast::new(message));
    }

    fn refresh(self: &Rc<Self>) {
        let idx = *self.current.borrow();
        self.show_page(idx);
        self.update_header();
    }

    fn update_header(&self) {
        let st = self.state.borrow();
        let n = st.modified_count();
        let section = SECTIONS[*self.current.borrow()].title;
        self.title.set_title(section);
        self.title.set_subtitle(&match n {
            0 => String::new(),
            1 => "Unsaved changes in 1 file".to_owned(),
            n => format!("Unsaved changes in {n} files"),
        });
        self.save_button.set_sensitive(n > 0);
        self.undo_button.set_sensitive(st.can_undo());
    }

    fn update_banner(&self) {
        let st = self.state.borrow();
        let text = if let Some(err) = &st.schema_error {
            Some(format!(
                "Couldn't read Umbriel's list of settings, so most pages are empty. Is umbriel installed? ({err})"
            ))
        } else if let Some(fallback) = &st.fallback_config {
            Some(format!(
                "You don't have your own config yet. Umbriel is using {}. Saving creates {}.",
                fallback.display(),
                st.set.main().path.display()
            ))
        } else {
            st.set.warnings.first().cloned()
        };
        self.banner.set_title(text.as_deref().unwrap_or(""));
        self.banner.set_revealed(text.is_some());
    }

    fn show_page(self: &Rc<Self>, idx: usize) {
        let section = &SECTIONS[idx];
        let page = self.build_page(section);
        if let Some(old) = self.stack.child_by_name(section.id) {
            self.stack.remove(&old);
        }
        self.stack.add_named(&page, Some(section.id));
        self.stack.set_visible_child(&page);
        self.update_header();
    }

    fn build_page(self: &Rc<Self>, section: &Section) -> gtk::Widget {
        let page = adw::PreferencesPage::new();
        let ctx = self.ctx();
        let options = self
            .state
            .borrow()
            .schema
            .as_ref()
            .map(|s| s.options.clone())
            .unwrap_or_default();
        let opts = sections::auto_options(section, &options);

        // Group rows by their parent table: tables in the page's order,
        // each table before its subtables, schema order within a group.
        let mut groups: BTreeMap<(usize, &str), Vec<_>> = BTreeMap::new();
        for o in &opts {
            let table = section
                .tables
                .iter()
                .position(|t| *t == o.section())
                .unwrap_or(usize::MAX);
            groups
                .entry((table, sections::group_of(&o.path)))
                .or_default()
                .push(*o);
        }
        for ((_, group), opts) in groups {
            let g = adw::PreferencesGroup::new();
            g.set_title(&sections::group_title(group));
            for o in opts {
                g.add(&rows::build(&ctx, o));
            }
            page.add(&g);
        }

        if let Some(what) = section.custom {
            let g = adw::PreferencesGroup::new();
            g.set_title("Coming next");
            let row = adw::ActionRow::builder()
                .title(what)
                .subtitle("This page is being built. For now, edit these in your config file.")
                .build();
            g.add(&row);
            page.add(&g);
        } else if opts.is_empty() {
            let status = adw::StatusPage::builder()
                .icon_name(section.icon)
                .title(section.title)
                .description("No settings to show. Umbriel's list of settings wasn't available.")
                .build();
            return status.upcast();
        }

        let docs = adw::PreferencesGroup::new();
        let link = gtk::LinkButton::with_label(
            &format!("https://docs.noctalia.dev/umbriel/{}/", section.docs),
            "Umbriel documentation for this page",
        );
        link.set_halign(gtk::Align::Center);
        docs.add(&link);
        page.add(&docs);
        page.upcast()
    }

    fn add_actions(self: &Rc<Self>, theme: Rc<NoctaliaTheme>) {
        let w = &self.window;
        let app = w.application().expect("window has an app");

        let action = |name: &str, f: Box<dyn Fn()>| {
            let a = gio::SimpleAction::new(name, None);
            a.connect_activate(move |_, _| f());
            w.add_action(&a);
        };
        let ui = self.clone();
        action("save", Box::new(move || ui.save(false)));
        let ui = self.clone();
        action(
            "undo",
            Box::new(move || {
                let r = ui.state.borrow_mut().undo();
                match r {
                    Ok(true) => ui.refresh(),
                    Ok(false) => {}
                    Err(e) => ui.toast(&e.to_string()),
                }
            }),
        );
        let ui = self.clone();
        action("reload", Box::new(move || ui.reload()));
        let ui = self.clone();
        action(
            "backups",
            Box::new(move || {
                let root = ui.state.borrow().backups.root.clone();
                let _ = std::fs::create_dir_all(&root);
                gtk::FileLauncher::new(Some(&gio::File::for_path(root))).launch(
                    Some(&ui.window),
                    gio::Cancellable::NONE,
                    |_| {},
                );
            }),
        );
        let ui = self.clone();
        action(
            "about",
            Box::new(move || {
                adw::AboutDialog::builder()
                    .application_name("UmbrielMod")
                    .application_icon("preferences-system-symbolic")
                    .version(env!("CARGO_PKG_VERSION"))
                    .comments("Settings for the Umbriel Wayland compositor")
                    .website("https://github.com/lmaule/umbrielmod")
                    .license_type(gtk::License::Gpl30)
                    .build()
                    .present(Some(&ui.window));
            }),
        );

        let follow = gio::SimpleAction::new_stateful(
            "follow-noctalia",
            None,
            &crate::prefs::follow_noctalia().to_variant(),
        );
        follow.connect_change_state(move |a, v| {
            if let Some(v) = v.and_then(|v| v.get::<bool>()) {
                a.set_state(&v.to_variant());
                theme.set_enabled(v);
                crate::prefs::set_follow_noctalia(v);
            }
        });
        app.add_action(&follow);

        app.set_accels_for_action("win.save", &["<Control>s"]);
        app.set_accels_for_action("win.undo", &["<Control>z"]);
        app.set_accels_for_action("win.reload", &["<Control>r"]);
    }

    fn reload(self: &Rc<Self>) {
        let r = self.state.borrow_mut().reload();
        match r {
            Ok(()) => {
                self.watch_files();
                self.update_banner();
                self.refresh();
                self.toast("Reloaded from disk");
            }
            Err(e) => self.toast(&e.to_string()),
        }
    }

    /// Reload when a config file changes on disk, for example when Noctalia
    /// rewrites `noctalia.toml` or adds its include line.
    fn watch_files(self: &Rc<Self>) {
        let mut monitors = Vec::new();
        let paths: Vec<_> = self
            .state
            .borrow()
            .set
            .files()
            .iter()
            .map(|f| f.path.clone())
            .collect();
        for path in paths {
            let Ok(m) = gio::File::for_path(&path)
                .monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE)
            else {
                continue;
            };
            let ui = Rc::downgrade(self);
            m.connect_changed(move |_, _, _, event| {
                use gio::FileMonitorEvent as E;
                if !matches!(
                    event,
                    E::ChangesDoneHint | E::Created | E::MovedIn | E::Renamed | E::Deleted
                ) {
                    return;
                }
                let Some(ui) = ui.upgrade() else { return };
                let (changed, modified) = {
                    let st = ui.state.borrow();
                    (!st.set.changed_on_disk().is_empty(), st.set.is_modified())
                };
                if !changed {
                    return; // our own save
                }
                if modified {
                    let t = adw::Toast::new("Your config changed on disk. Reload before saving.");
                    t.set_button_label(Some("Reload"));
                    t.set_action_name(Some("win.reload"));
                    ui.toasts.add_toast(t);
                } else {
                    ui.reload();
                }
            });
            monitors.push(m);
        }
        self.monitors.replace(monitors);
    }

    fn save(self: &Rc<Self>, skip_validation: bool) {
        let result = {
            let mut st = self.state.borrow_mut();
            let st = &mut *st;
            let validator: &dyn Validator = if skip_validation { &SkipValidation } else { &st.cli };
            save(&mut st.set, validator, &st.backups)
        };
        match result {
            Ok(report) => {
                let mut msg = match report.backup {
                    Some(_) => "Saved. The previous version was backed up.".to_owned(),
                    None => "Saved".to_owned(),
                };
                if !report.warnings.is_empty() {
                    msg.push_str(&format!(" Umbriel had {} warning(s).", report.warnings.len()));
                }
                self.toast(&msg);
                self.update_banner();
                self.update_header();
            }
            Err(Error::Invalid { diagnostics }) => {
                let body = diagnostics
                    .iter()
                    .map(|d| {
                        let place = match (&d.file, d.line) {
                            (Some(f), Some(l)) => {
                                format!("{}:{l}: ", f.file_name().unwrap_or_default().to_string_lossy())
                            }
                            _ => String::new(),
                        };
                        format!("• {place}{}", d.message)
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                let dlg = adw::AlertDialog::new(Some("Umbriel found problems"), Some(&body));
                dlg.set_body_use_markup(false);
                dlg.add_response("ok", "Keep editing");
                dlg.present(Some(&self.window));
            }
            Err(Error::ChangedOnDisk { path }) => {
                let dlg = adw::AlertDialog::new(
                    Some("Config changed on disk"),
                    Some(&format!(
                        "{} was changed by another program after it was opened. Reload it to see the change; your unsaved edits will be lost.",
                        path.display()
                    )),
                );
                dlg.add_response("cancel", "Cancel");
                dlg.add_response("reload", "Reload");
                dlg.set_response_appearance("reload", adw::ResponseAppearance::Destructive);
                let ui = self.clone();
                dlg.connect_response(None, move |_, r| {
                    if r == "reload" {
                        ui.reload();
                    }
                });
                dlg.present(Some(&self.window));
            }
            Err(Error::Umbriel(why)) => {
                let dlg = adw::AlertDialog::new(
                    Some("Couldn't check the config"),
                    Some(&format!(
                        "UmbrielMod runs `umbriel config validate` before saving, but it couldn't run umbriel ({why}). Save without checking? A backup is still kept."
                    )),
                );
                dlg.add_response("cancel", "Cancel");
                dlg.add_response("save", "Save anyway");
                dlg.set_response_appearance("save", adw::ResponseAppearance::Destructive);
                let ui = self.clone();
                dlg.connect_response(None, move |_, r| {
                    if r == "save" {
                        ui.save(true);
                    }
                });
                dlg.present(Some(&self.window));
            }
            Err(e) => self.toast(&e.to_string()),
        }
    }

    fn confirm_close(self: &Rc<Self>) {
        let dlg = adw::AlertDialog::new(
            Some("Save changes?"),
            Some("Your changes haven't been saved yet."),
        );
        dlg.add_response("discard", "Discard");
        dlg.add_response("cancel", "Cancel");
        dlg.add_response("save", "Save");
        dlg.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
        dlg.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        dlg.set_default_response(Some("save"));
        dlg.set_close_response("cancel");
        let ui = self.clone();
        dlg.connect_response(None, move |_, r| match r {
            "discard" => {
                ui.state.borrow_mut().reload().ok();
                ui.window.close();
            }
            "save" => {
                ui.save(false);
                if !ui.state.borrow().set.is_modified() {
                    ui.window.close();
                }
            }
            _ => {}
        });
        dlg.present(Some(&self.window));
    }
}
