//! The main window, in the Noctalia settings style: search and filters
//! under the header, an icon sidebar, and pages of collapsible cards.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use umbriel_config::{save, Error, KeyPath, SchemaOption, SkipValidation, Validator};

use crate::card::Page;
use crate::rows::{self, Ctx};
use crate::sections::{self, Section, SECTIONS};
use crate::state::State;
use crate::theme::NoctaliaTheme;

pub struct Ui {
    window: adw::ApplicationWindow,
    state: Rc<RefCell<State>>,
    toasts: adw::ToastOverlay,
    save_button: gtk::Button,
    undo_button: gtk::Button,
    unsaved: gtk::Label,
    banner: adw::Banner,
    nav: gtk::ListBox,
    scroller: gtk::ScrolledWindow,
    search: gtk::SearchEntry,
    advanced: gtk::Switch,
    overridden: gtk::Switch,
    reset_page: gtk::Button,
    current: Cell<usize>,
    /// Selected tab per page.
    tabs: RefCell<HashMap<&'static str, usize>>,
    monitors: RefCell<Vec<gio::FileMonitor>>,
}

fn advanced_index() -> usize {
    SECTIONS
        .iter()
        .position(|s| s.id == "advanced")
        .unwrap_or(usize::MAX)
}

pub fn build(app: &adw::Application, state: State, theme: Rc<NoctaliaTheme>) -> Rc<Ui> {
    let state = Rc::new(RefCell::new(state));

    // Header: app name on the left; unsaved note, Undo, Save and menu on the right.
    let menu = gio::Menu::new();
    menu.append(Some("Follow Noctalia colours"), Some("app.follow-noctalia"));
    menu.append(Some("Reload from disk"), Some("win.reload"));
    menu.append(Some("Open backups folder"), Some("win.backups"));
    menu.append(Some("About UmbrielMod"), Some("win.about"));
    let menu_button = gtk::MenuButton::builder()
        .icon_name("view-more-symbolic")
        .menu_model(&menu)
        .tooltip_text("Main menu")
        .build();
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
    let unsaved = gtk::Label::builder().css_classes(["um-unsaved"]).build();
    let header = adw::HeaderBar::new();
    header.set_show_title(false);
    header.pack_start(
        &gtk::Label::builder()
            .label("UmbrielMod")
            .css_classes(["um-app-title"])
            .build(),
    );
    header.pack_end(&menu_button);
    header.pack_end(&save_button);
    header.pack_end(&undo_button);
    header.pack_end(&unsaved);

    // Toolbar: search on the left; Advanced, Overridden and Reset Page on the right.
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Search settings…")
        .width_request(318)
        .build();
    let advanced = gtk::Switch::builder()
        .active(crate::prefs::show_advanced())
        .valign(gtk::Align::Center)
        .tooltip_text("Show expert settings and the Advanced page")
        .build();
    let overridden = gtk::Switch::builder()
        .valign(gtk::Align::Center)
        .tooltip_text("Show only settings your config changes")
        .build();
    let reset_page = gtk::Button::builder()
        .label("Reset Page")
        .css_classes(["flat"])
        .tooltip_text("Remove this page's settings from your config")
        .build();
    let toolbar = gtk::Box::builder()
        .spacing(12)
        .css_classes(["um-toolbar"])
        .build();
    toolbar.append(&search);
    toolbar.append(&gtk::Box::builder().hexpand(true).build());
    for (text, sw) in [("Advanced", &advanced), ("Overridden", &overridden)] {
        let label = gtk::Label::new(Some(text));
        label.set_mnemonic_widget(Some(sw));
        sw.update_property(&[gtk::accessible::Property::Label(text)]);
        toolbar.append(&label);
        toolbar.append(sw);
    }
    toolbar.append(&reset_page);

    // Sidebar.
    let nav = gtk::ListBox::builder().css_classes(["um-nav"]).build();
    let mut nav_labels = Vec::new();
    for s in SECTIONS {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.append(&gtk::Image::from_icon_name(s.icon));
        let label = gtk::Label::builder().label(s.title).xalign(0.0).build();
        row.append(&label);
        nav_labels.push(label);
        let r = gtk::ListBoxRow::builder()
            .child(&row)
            .tooltip_text(s.title)
            .build();
        r.update_property(&[gtk::accessible::Property::Label(s.title)]);
        nav.append(&r);
    }
    let path_label = gtk::Label::builder()
        .label(home_relative(&state.borrow().set.main().path))
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::Start)
        .css_classes(["dim-label", "um-config-path"])
        .build();
    let sidebar = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .width_request(212)
        .css_classes(["um-sidebar"])
        .build();
    sidebar.append(
        &gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&nav)
            .build(),
    );
    sidebar.append(&path_label);

    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .hexpand(true)
        .vexpand(true)
        .build();
    let body = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    body.append(&sidebar);
    body.append(&scroller);

    let banner = adw::Banner::new("");
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&body));
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.add_top_bar(&toolbar);
    view.add_top_bar(&banner);
    view.set_content(Some(&toasts));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("UmbrielMod")
        .default_width(1080)
        .default_height(760)
        .width_request(360)
        .height_request(400)
        .content(&view)
        .build();
    search.set_key_capture_widget(Some(&window));

    // Narrow windows: an icon-only sidebar and a shorter search box.
    let bp =
        adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 760sp").expect("valid condition"));
    for l in &nav_labels {
        bp.add_setter(l, "visible", Some(&false.to_value()));
    }
    bp.add_setter(&path_label, "visible", Some(&false.to_value()));
    bp.add_setter(&sidebar, "width-request", Some(&(-1).to_value()));
    bp.add_setter(&search, "width-request", Some(&160.to_value()));
    window.add_breakpoint(bp);

    let ui = Rc::new(Ui {
        window,
        state,
        toasts,
        save_button,
        undo_button,
        unsaved,
        banner,
        nav,
        scroller,
        search,
        advanced,
        overridden,
        reset_page,
        current: Cell::new(0),
        tabs: RefCell::default(),
        monitors: RefCell::new(Vec::new()),
    });

    {
        let ui2 = ui.clone();
        ui.nav.connect_row_selected(move |_, row| {
            let Some(row) = row else { return };
            let idx = row.index() as usize;
            let same = ui2.current.replace(idx) == idx;
            if !ui2.search.text().is_empty() {
                ui2.search.set_text(""); // shows the page via search-changed
            } else if !same || ui2.scroller.child().is_none() {
                ui2.show_page(false);
            }
        });
    }
    {
        let ui2 = ui.clone();
        ui.search.connect_search_changed(move |_| ui2.show_page(false));
    }
    {
        let ui2 = ui.clone();
        ui.search.connect_stop_search(move |s| {
            s.set_text("");
            ui2.show_page(false);
        });
    }
    {
        let ui2 = ui.clone();
        ui.advanced.connect_active_notify(move |sw| {
            crate::prefs::set_show_advanced(sw.is_active());
            ui2.apply_advanced();
            ui2.show_page(true);
        });
    }
    {
        let ui2 = ui.clone();
        ui.overridden.connect_active_notify(move |_| ui2.show_page(true));
    }
    {
        let ui2 = ui.clone();
        ui.reset_page.connect_clicked(move |_| ui2.confirm_reset_page());
    }

    ui.add_actions(theme);
    ui.update_banner();
    ui.watch_files();
    // UMBRIELMOD_PAGE=<id> opens another page first (handy for screenshots).
    let start = std::env::var("UMBRIELMOD_PAGE")
        .ok()
        .and_then(|id| SECTIONS.iter().position(|s| s.id == id))
        .unwrap_or(0);
    if start == advanced_index() && !ui.advanced.is_active() {
        ui.advanced.set_active(true);
    }
    ui.apply_advanced();
    ui.current.set(start);
    ui.nav.select_row(ui.nav.row_at_index(start as i32).as_ref());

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

fn home_relative(path: &std::path::Path) -> String {
    match std::env::var_os("HOME").map(std::path::PathBuf::from) {
        Some(home) if path.starts_with(&home) => {
            format!("~/{}", path.strip_prefix(&home).unwrap_or(path).display())
        }
        _ => path.display().to_string(),
    }
}

impl Ui {
    fn ctx(self: &Rc<Self>) -> Ctx {
        let (a, b, c) = (self.clone(), self.clone(), self.clone());
        Ctx {
            state: self.state.clone(),
            changed: Rc::new(move || a.update_header()),
            refresh: Rc::new(move || b.refresh()),
            toast: Rc::new(move |m| c.toast(m)),
            window: self.window.clone(),
        }
    }

    pub fn toast(&self, message: &str) {
        self.toasts.add_toast(adw::Toast::new(message));
    }

    fn refresh(self: &Rc<Self>) {
        self.show_page(true);
    }

    fn options(&self) -> Vec<SchemaOption> {
        self.state
            .borrow()
            .schema
            .as_ref()
            .map(|s| s.options.clone())
            .unwrap_or_default()
    }

    /// Hide the Advanced page unless the Advanced switch is on.
    fn apply_advanced(self: &Rc<Self>) {
        let on = self.advanced.is_active();
        let idx = advanced_index();
        if let Some(row) = self.nav.row_at_index(idx as i32) {
            row.set_visible(on);
        }
        if !on && self.current.get() == idx {
            self.nav.select_row(self.nav.row_at_index(0).as_ref());
        }
    }

    /// Whether an option passes the Advanced and Overridden switches.
    fn shown(&self, ctx: &Ctx, o: &SchemaOption) -> bool {
        (self.advanced.is_active() || !sections::is_advanced(o))
            && (!self.overridden.is_active() || rows::is_overridden(ctx, o))
    }

    /// Keys on the current page that the user's config sets.
    fn page_overrides(self: &Rc<Self>) -> Vec<KeyPath> {
        if !self.search.text().is_empty() {
            return Vec::new();
        }
        let ctx = self.ctx();
        let options = self.options();
        sections::auto_options(&SECTIONS[self.current.get()], &options)
            .into_iter()
            .filter(|o| rows::is_overridden(&ctx, o))
            .filter_map(|o| KeyPath::parse(&o.path).ok())
            .collect()
    }

    fn update_header(self: &Rc<Self>) {
        let (n, can_undo) = {
            let st = self.state.borrow();
            (st.modified_count(), st.can_undo())
        };
        self.unsaved.set_label(&match n {
            0 => String::new(),
            1 => "Unsaved changes".to_owned(),
            n => format!("Unsaved changes in {n} files"),
        });
        self.save_button.set_sensitive(n > 0);
        self.undo_button.set_sensitive(can_undo);
        self.reset_page.set_sensitive(!self.page_overrides().is_empty());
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

    /// Rebuild the visible page. `keep_scroll` keeps the scroll position,
    /// for refreshes of the same page.
    fn show_page(self: &Rc<Self>, keep_scroll: bool) {
        let adj = self.scroller.vadjustment();
        let pos = adj.value();
        let query = self.search.text().trim().to_lowercase();
        let page = if query.is_empty() {
            self.build_page(&SECTIONS[self.current.get()])
        } else {
            self.build_search(&query)
        };
        self.scroller.set_child(Some(&page));
        if keep_scroll {
            glib::idle_add_local_once(move || adj.set_value(pos));
        } else {
            adj.set_value(0.0);
        }
        self.update_header();
    }

    fn title_row(icon: &str, title: &str) -> gtk::Box {
        let b = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let img = gtk::Image::from_icon_name(icon);
        img.add_css_class("um-page-title-icon");
        b.append(&img);
        b.append(
            &gtk::Label::builder()
                .label(title)
                .xalign(0.0)
                .css_classes(["um-page-title"])
                .accessible_role(gtk::AccessibleRole::Heading)
                .build(),
        );
        b
    }

    /// Cards of rows, one per group, in the given order.
    fn add_groups(ctx: &Ctx, page: &Page, groups: BTreeMap<(usize, String), (String, Vec<&SchemaOption>)>) {
        for (_, (title, opts)) in groups {
            let g = adw::PreferencesGroup::new();
            g.set_title(&title);
            for o in opts {
                g.add(&rows::build(ctx, o));
            }
            page.add(&g);
        }
    }

    fn build_page(self: &Rc<Self>, section: &'static Section) -> gtk::Widget {
        let ctx = self.ctx();
        let options = self.options();
        let all = sections::auto_options(section, &options);
        let page = Page::new(section.id);
        page.append(&Self::title_row(section.icon, section.title));

        // Pill tabs, one per config table, when the page shows several.
        let tables: Vec<&str> = section
            .tables
            .iter()
            .copied()
            .filter(|t| all.iter().any(|o| o.section() == *t))
            .collect();
        let tab = if tables.len() > 1 {
            let tab = self
                .tabs
                .borrow()
                .get(section.id)
                .copied()
                .unwrap_or(0)
                .min(tables.len() - 1);
            let bar = gtk::FlowBox::builder()
                .selection_mode(gtk::SelectionMode::None)
                .column_spacing(4)
                .row_spacing(4)
                .max_children_per_line(20)
                .homogeneous(false)
                .build();
            let mut first: Option<gtk::ToggleButton> = None;
            for (i, t) in tables.iter().enumerate() {
                let b = gtk::ToggleButton::builder()
                    .label(sections::humanize(t))
                    .active(i == tab)
                    .css_classes(["um-tab"])
                    .build();
                match &first {
                    Some(f) => b.set_group(Some(f)),
                    None => first = Some(b.clone()),
                }
                let ui = self.clone();
                b.connect_toggled(move |b| {
                    if b.is_active() {
                        ui.tabs.borrow_mut().insert(section.id, i);
                        ui.show_page(false);
                    }
                });
                let child = gtk::FlowBoxChild::builder().child(&b).focusable(false).build();
                bar.append(&child);
            }
            page.append(&bar);
            Some(tables[tab])
        } else {
            None
        };

        // Group rows by their parent table: tables in the page's order,
        // each table before its subtables, schema order within a group.
        let mut groups: BTreeMap<(usize, String), (String, Vec<&SchemaOption>)> = BTreeMap::new();
        let mut shown = 0;
        for o in all.iter().copied() {
            if tab.is_some_and(|t| o.section() != t) || !self.shown(&ctx, o) {
                continue;
            }
            shown += 1;
            let table = section
                .tables
                .iter()
                .position(|t| *t == o.section())
                .unwrap_or(usize::MAX);
            let group = sections::group_of(&o.path);
            groups
                .entry((table, group.to_owned()))
                .or_insert_with(|| (sections::group_title(group), Vec::new()))
                .1
                .push(o);
        }
        Self::add_groups(&ctx, &page, groups);

        if section.custom {
            crate::pages::extend(section.id, &ctx, &page);
        } else if shown == 0 {
            let (title, description) = if all.is_empty() {
                (
                    "No settings to show",
                    "Umbriel's list of settings wasn't available.",
                )
            } else if self.overridden.is_active() {
                (
                    "Nothing changed here",
                    "Your config doesn't change any setting on this page. Turn off Overridden to see them all.",
                )
            } else {
                ("No settings to show", "Turn on Advanced to see expert settings.")
            };
            page.append(
                &adw::StatusPage::builder()
                    .icon_name(section.icon)
                    .title(title)
                    .description(description)
                    .build(),
            );
        }

        let link = gtk::LinkButton::with_label(
            &format!("https://docs.noctalia.dev/umbriel/{}/", section.docs),
            "Umbriel documentation for this page",
        );
        link.set_halign(gtk::Align::Center);
        page.append(&link);
        page.widget()
    }

    /// Matching settings from every page, plus pages whose name matches.
    fn build_search(self: &Rc<Self>, query: &str) -> gtk::Widget {
        let ctx = self.ctx();
        let options = self.options();
        let page = Page::new("search");
        page.append(&Self::title_row("system-search-symbolic", "Search results"));

        let pages = adw::PreferencesGroup::builder().title("Pages").build();
        let mut any = false;
        for (i, s) in SECTIONS.iter().enumerate() {
            if !s.title.to_lowercase().contains(query)
                || (i == advanced_index() && !self.advanced.is_active())
            {
                continue;
            }
            let row = adw::ActionRow::builder().title(s.title).activatable(true).build();
            row.add_prefix(&gtk::Image::from_icon_name(s.icon));
            row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
            let ui = self.clone();
            row.connect_activated(move |_| {
                ui.nav.select_row(ui.nav.row_at_index(i as i32).as_ref());
                if ui.current.get() == i {
                    ui.search.set_text("");
                }
            });
            pages.add(&row);
            any = true;
        }
        if any {
            page.add(&pages);
        }

        let mut groups: BTreeMap<(usize, String), (String, Vec<&SchemaOption>)> = BTreeMap::new();
        for (i, s) in SECTIONS.iter().enumerate() {
            for o in sections::auto_options(s, &options) {
                let group = sections::group_of(&o.path);
                let leaf = o.path.rsplit('.').next().unwrap_or(&o.path);
                let haystack = format!(
                    "{} {} {} {} {}",
                    sections::humanize(leaf),
                    o.path,
                    sections::group_title(group),
                    s.title,
                    crate::descriptions::get(&o.path).unwrap_or("")
                )
                .to_lowercase();
                if !query.split_whitespace().all(|w| haystack.contains(w)) || !self.shown(&ctx, o) {
                    continue;
                }
                let gt = sections::group_title(group);
                let title = if gt == s.title {
                    s.title.to_owned()
                } else {
                    format!("{} › {gt}", s.title)
                };
                groups
                    .entry((i, group.to_owned()))
                    .or_insert_with(|| (title, Vec::new()))
                    .1
                    .push(o);
                any = true;
            }
        }
        Self::add_groups(&ctx, &page, groups);

        if !any {
            page.append(
                &adw::StatusPage::builder()
                    .icon_name("system-search-symbolic")
                    .title("No results")
                    .description("Try another word, or turn on Advanced to search expert settings too.")
                    .build(),
            );
        }
        page.widget()
    }

    fn confirm_reset_page(self: &Rc<Self>) {
        let keys = self.page_overrides();
        if keys.is_empty() {
            return;
        }
        let section = SECTIONS[self.current.get()].title;
        let dlg = adw::AlertDialog::new(
            Some(&format!("Reset {section}?")),
            Some(&format!(
                "This removes {} setting{} on this page from your config, so Umbriel uses its defaults. \
                 You can undo this until you save.",
                keys.len(),
                if keys.len() == 1 { "" } else { "s" }
            )),
        );
        dlg.add_response("cancel", "Cancel");
        dlg.add_response("reset", "Reset");
        dlg.set_response_appearance("reset", adw::ResponseAppearance::Destructive);
        dlg.set_close_response("cancel");
        let ui = self.clone();
        dlg.connect_response(None, move |_, r| {
            if r == "reset" {
                ui.ctx().apply_and_refresh(|s| {
                    for k in &keys {
                        s.unset(k)?;
                    }
                    Ok(())
                });
            }
        });
        dlg.present(Some(&self.window));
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
                    .application_icon(crate::APP_ID)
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
        let ui = self.clone();
        action(
            "search",
            Box::new(move || {
                ui.search.grab_focus();
            }),
        );
        app.set_accels_for_action("win.search", &["<Control>f"]);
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
