//! The main window, in the Noctalia settings style: a sidebar with search,
//! the page list and the view switches; the page with its title and tabs;
//! and a save bar that slides up while there are unsaved changes.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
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
    save_bar: gtk::Revealer,
    save_count: gtk::Label,
    save_summary: gtk::Label,
    banner: adw::Banner,
    split: adw::OverlaySplitView,
    nav: gtk::ListBox,
    scroller: gtk::ScrolledWindow,
    page_title: gtk::Label,
    help: gtk::Button,
    tabs_slot: adw::Bin,
    search: gtk::SearchEntry,
    advanced: gtk::Switch,
    overridden: gtk::Switch,
    reset_page: gtk::Button,
    path_status: gtk::Label,
    current: Cell<usize>,
    /// The page on screen, to mark its tabs after an edit.
    page: RefCell<Option<Page>>,
    /// A section to show and flash once the next page is built.
    pending_focus: RefCell<Option<String>>,
    monitors: RefCell<Vec<gio::FileMonitor>>,
}

fn advanced_index() -> usize {
    SECTIONS
        .iter()
        .position(|s| s.id == "advanced")
        .unwrap_or(usize::MAX)
}

/// The label above each group of pages in the sidebar.
fn group_label(id: &str) -> Option<&'static str> {
    match id {
        "appearance" => Some("Look"),
        "layout" => Some("Windows"),
        "displays" => Some("Devices"),
        "keybinds" => Some("Behaviour"),
        "advanced" => Some("Expert"),
        _ => None,
    }
}

/// A switch with its label on the left, for the sidebar footer.
fn switch_row(text: &str, sw: &gtk::Switch) -> gtk::Box {
    let label = gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .hexpand(true)
        .build();
    label.set_mnemonic_widget(Some(sw));
    sw.update_property(&[gtk::accessible::Property::Label(text)]);
    let row = gtk::Box::builder()
        .spacing(12)
        .css_classes(["um-switch-row"])
        .build();
    row.append(&label);
    row.append(sw);
    row
}

pub fn build(app: &adw::Application, state: State, theme: Rc<NoctaliaTheme>) -> Rc<Ui> {
    let state = Rc::new(RefCell::new(state));

    // Sidebar header: the app name and the main menu.
    let menu = gio::Menu::new();
    menu.append(Some("Follow Noctalia colours"), Some("app.follow-noctalia"));
    menu.append(Some("Reload from disk"), Some("win.reload"));
    menu.append(Some("Open backups folder"), Some("win.backups"));
    menu.append(Some("About Umbriel Settings"), Some("win.about"));
    let menu_button = gtk::MenuButton::builder()
        .icon_name("um-dots-vertical-symbolic")
        .menu_model(&menu)
        .tooltip_text("Main menu")
        .css_classes(["flat", "um-hbtn"])
        .valign(gtk::Align::Center)
        .build();
    menu_button.update_property(&[gtk::accessible::Property::Label("Main menu")]);
    let side_header = adw::HeaderBar::builder()
        .show_title(false)
        .show_start_title_buttons(false)
        .show_end_title_buttons(false)
        .css_classes(["um-header"])
        .build();
    side_header.pack_start(
        &gtk::Label::builder()
            .label("Umbriel Settings")
            .css_classes(["um-app-title"])
            .build(),
    );
    side_header.pack_end(&menu_button);

    let search = gtk::SearchEntry::builder()
        .placeholder_text("Search settings")
        .css_classes(["um-search"])
        .build();
    search.update_property(&[gtk::accessible::Property::Label("Search settings")]);

    // The page list, with a label above each group.
    let nav = gtk::ListBox::builder().css_classes(["um-nav"]).build();
    nav.update_property(&[gtk::accessible::Property::Label("Pages")]);
    for s in SECTIONS {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.append(&gtk::Image::from_icon_name(s.icon));
        row.append(&gtk::Label::builder().label(s.title).xalign(0.0).build());
        let r = gtk::ListBoxRow::builder().child(&row).build();
        r.update_property(&[gtk::accessible::Property::Label(s.title)]);
        nav.append(&r);
    }
    nav.set_header_func(|row, _| {
        let id = SECTIONS.get(row.index() as usize).map(|s| s.id).unwrap_or("");
        row.set_header(
            group_label(id)
                .map(|t| {
                    gtk::Label::builder()
                        .label(t)
                        .xalign(0.0)
                        .css_classes(["um-nav-group"])
                        .build()
                })
                .as_ref(),
        );
    });

    // Footer: the view switches, then the config file, which opens its
    // folder, and when it was saved.
    let advanced = gtk::Switch::builder()
        .active(crate::prefs::show_advanced())
        .valign(gtk::Align::Center)
        .tooltip_text("Show expert settings and the Advanced page")
        .build();
    let overridden = gtk::Switch::builder()
        .valign(gtk::Align::Center)
        .tooltip_text("Show only settings your config changes")
        .build();
    let path_name = gtk::Label::builder()
        .label(home_relative(&state.borrow().set.main().path))
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::Start)
        .build();
    let path_status = gtk::Label::builder()
        .label("No changes saved yet")
        .xalign(0.0)
        .wrap(true)
        .css_classes(["um-path-status"])
        .build();
    let path_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
    path_box.append(&path_name);
    path_box.append(&path_status);
    let path_label = gtk::Button::builder()
        .child(&path_box)
        .css_classes(["flat", "um-config-path"])
        .tooltip_text("Show the config file in its folder")
        .action_name("win.show-config")
        .build();
    let footer = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .css_classes(["um-side-footer"])
        .build();
    footer.append(&switch_row("Show advanced", &advanced));
    footer.append(&switch_row("Only overridden", &overridden));
    footer.append(&path_label);

    let side_body = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .css_classes(["um-sidebar"])
        .build();
    let search_box = gtk::Box::builder().css_classes(["um-search-box"]).build();
    search.set_hexpand(true);
    search_box.append(&search);
    side_body.append(&search_box);
    side_body.append(
        &gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&nav)
            .build(),
    );
    side_body.append(&footer);
    let side_view = adw::ToolbarView::new();
    side_view.add_top_bar(&side_header);
    side_view.set_content(Some(&side_body));
    side_view.add_css_class("um-sidebar-pane");

    // Page header: the page title, then Reset page, Undo and Help.
    let page_title = gtk::Label::builder()
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .css_classes(["um-page-title"])
        .accessible_role(gtk::AccessibleRole::Heading)
        .build();
    let show_sidebar = gtk::ToggleButton::builder()
        .icon_name("um-layout-columns-symbolic")
        .tooltip_text("Show pages")
        .css_classes(["flat", "um-hbtn"])
        .valign(gtk::Align::Center)
        .visible(false)
        .build();
    show_sidebar.update_property(&[gtk::accessible::Property::Label("Show pages")]);
    let reset_page = gtk::Button::builder()
        .label("Reset page")
        .css_classes(["flat", "um-reset-page"])
        .tooltip_text("Remove this page's settings from your config")
        .valign(gtk::Align::Center)
        .build();
    let undo_button = gtk::Button::builder()
        .icon_name("um-arrow-back-up-symbolic")
        .action_name("win.undo")
        .tooltip_text("Undo (Ctrl+Z)")
        .css_classes(["flat", "um-hbtn"])
        .valign(gtk::Align::Center)
        .build();
    undo_button.update_property(&[gtk::accessible::Property::Label("Undo")]);
    let help = gtk::Button::builder()
        .icon_name("um-help-circle-symbolic")
        .tooltip_text("Umbriel documentation for this page")
        .valign(gtk::Align::Center)
        .css_classes(["flat", "um-hbtn"])
        .build();
    help.update_property(&[gtk::accessible::Property::Label("Documentation")]);
    let content_header = adw::HeaderBar::builder()
        .show_title(false)
        .show_start_title_buttons(false)
        .css_classes(["um-header", "um-page-header"])
        .build();
    // Noctalia's settings window shows only a close button.
    content_header.set_decoration_layout(Some(":close"));
    content_header.pack_start(&show_sidebar);
    content_header.pack_start(&page_title);
    content_header.pack_end(&help);
    content_header.pack_end(&undo_button);
    content_header.pack_end(&reset_page);

    // Tabs sit under the title, outside the scrolled page.
    let tabs_slot = adw::Bin::builder().css_classes(["um-tabs-slot"]).build();

    // The save bar: only there while something is waiting to be saved.
    let save_count = gtk::Label::builder()
        .xalign(0.0)
        .css_classes(["um-save-count"])
        .build();
    let save_summary = gtk::Label::builder()
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .css_classes(["um-save-summary"])
        .build();
    let discard = gtk::Button::builder()
        .label("Discard")
        .css_classes(["flat"])
        .action_name("win.discard")
        .tooltip_text("Throw away the unsaved changes")
        .valign(gtk::Align::Center)
        .build();
    let save_button = gtk::Button::builder()
        .label("Save")
        .css_classes(["suggested-action"])
        .action_name("win.save")
        .tooltip_text("Check with Umbriel, back up, then save (Ctrl+S)")
        .valign(gtk::Align::Center)
        .build();
    let dot = gtk::Box::builder()
        .css_classes(["um-tab-dot"])
        .valign(gtk::Align::Center)
        .build();
    let bar = gtk::Box::builder()
        .spacing(12)
        .css_classes(["um-save-bar"])
        .build();
    bar.append(&dot);
    bar.append(&save_count);
    bar.append(&save_summary);
    bar.append(&discard);
    bar.append(&save_button);
    let save_bar = gtk::Revealer::builder()
        .child(&bar)
        .transition_type(gtk::RevealerTransitionType::SlideUp)
        .transition_duration(150)
        .build();
    save_bar.update_property(&[gtk::accessible::Property::Label("Unsaved changes")]);

    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .hexpand(true)
        .vexpand(true)
        .build();
    let banner = adw::Banner::new("");
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&scroller));
    let content_view = adw::ToolbarView::new();
    content_view.add_top_bar(&content_header);
    content_view.add_top_bar(&tabs_slot);
    content_view.add_top_bar(&banner);
    content_view.add_bottom_bar(&save_bar);
    content_view.set_content(Some(&toasts));

    let split = adw::OverlaySplitView::builder()
        .sidebar(&side_view)
        .content(&content_view)
        .min_sidebar_width(248.0)
        .max_sidebar_width(248.0)
        .build();
    split
        .bind_property("show-sidebar", &show_sidebar, "active")
        .bidirectional()
        .sync_create()
        .build();

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Umbriel Settings")
        .default_width(1080)
        .default_height(920)
        .width_request(360)
        .height_request(400)
        .content(&split)
        .build();
    window.add_css_class("um-window");
    search.set_key_capture_widget(Some(&window));

    // Narrow windows: the sidebar slides over the page from a header button.
    let bp =
        adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 760sp").expect("valid condition"));
    bp.add_setter(&split, "collapsed", Some(&true.to_value()));
    bp.add_setter(&show_sidebar, "visible", Some(&true.to_value()));
    window.add_breakpoint(bp);

    let ui = Rc::new(Ui {
        window,
        state,
        toasts,
        save_button,
        undo_button,
        save_bar,
        save_count,
        save_summary,
        banner,
        split,
        nav,
        scroller,
        page_title,
        help,
        tabs_slot,
        search,
        advanced,
        overridden,
        reset_page,
        path_status,
        current: Cell::new(0),
        page: RefCell::new(None),
        pending_focus: RefCell::new(None),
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
            if ui2.split.is_collapsed() {
                ui2.split.set_show_sidebar(false);
            }
        });
    }
    {
        let ui2 = ui.clone();
        ui.help.connect_clicked(move |_| {
            let s = &SECTIONS[ui2.current.get()];
            let url = format!("https://docs.noctalia.dev/umbriel/{}/", s.docs);
            gtk::UriLauncher::new(&url).launch(Some(&ui2.window), gio::Cancellable::NONE, |_| {});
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
        ui.reset_page.connect_clicked(move |_| ui2.reset_page());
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

    /// Names of the settings with unsaved edits, in page order.
    fn unsaved_settings(&self) -> Vec<String> {
        let options = self.options();
        let st = self.state.borrow();
        let mut names = Vec::new();
        for s in SECTIONS {
            for o in sections::auto_options(s, &options) {
                let Ok(key) = KeyPath::parse(&o.path) else {
                    continue;
                };
                if st.is_unsaved(&key) {
                    let leaf = o.path.rsplit('.').next().unwrap_or(&o.path);
                    names.push(sections::humanize(leaf));
                }
            }
        }
        names
    }

    fn update_header(self: &Rc<Self>) {
        let (n, can_undo) = {
            let st = self.state.borrow();
            (st.modified_count(), st.can_undo())
        };
        // The save bar says how many settings changed and names them.
        // Lists such as shortcuts and rules aren't counted one by one.
        if n > 0 {
            let names = self.unsaved_settings();
            self.save_count.set_label(&match names.len() {
                0 => "Unsaved changes".to_owned(),
                1 => "1 unsaved change".to_owned(),
                k => format!("{k} unsaved changes"),
            });
            self.save_summary.set_label(&names.join(", "));
            self.save_summary.set_tooltip_text(Some(&names.join(", ")));
        }
        self.save_bar.set_reveal_child(n > 0);
        self.save_button.set_sensitive(n > 0);
        self.undo_button.set_sensitive(can_undo);
        self.reset_page.set_sensitive(!self.page_overrides().is_empty());
        // Rows update their own marks; mark the tabs once they have.
        let page = self.page.borrow().clone();
        if let Some(page) = page {
            glib::idle_add_local_once(move || page.update_marks());
        }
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
        let section = &SECTIONS[self.current.get()];
        let (page, widget) = if query.is_empty() {
            self.page_title.set_label(section.title);
            self.help.set_visible(true);
            self.reset_page.set_visible(true);
            self.build_page(section)
        } else {
            self.page_title.set_label("Search results");
            self.help.set_visible(false);
            self.reset_page.set_visible(false);
            self.build_search(&query)
        };
        // Tabs scroll sideways rather than widen a narrow window.
        let tabs = gtk::ScrolledWindow::builder()
            .vscrollbar_policy(gtk::PolicyType::Never)
            .hscrollbar_policy(gtk::PolicyType::External)
            .propagate_natural_height(true)
            .child(&page.tabbar())
            .build();
        page.tabbar()
            .bind_property("visible", &tabs, "visible")
            .sync_create()
            .build();
        self.tabs_slot.set_child(Some(&tabs));
        self.page.replace(Some(page));
        let page = widget;
        // A readable column: labels and their controls stay close together
        // on wide windows.
        let clamp = adw::Clamp::builder()
            .maximum_size(860)
            .tightening_threshold(860)
            .child(&page)
            .build();
        self.scroller.set_child(Some(&clamp));
        if keep_scroll {
            glib::idle_add_local_once(move || adj.set_value(pos));
        } else {
            adj.set_value(0.0);
        }
        self.update_header();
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

    fn build_page(self: &Rc<Self>, section: &'static Section) -> (Page, gtk::Widget) {
        let ctx = self.ctx();
        let options = self.options();
        let all = sections::auto_options(section, &options);
        let page = Page::new(section.id);

        // Group rows by their parent table: tables in the page's order,
        // each table before its subtables, schema order within a group.
        let mut groups: BTreeMap<(usize, String), (String, Vec<&SchemaOption>)> = BTreeMap::new();
        let mut shown = 0;
        for o in all.iter().copied() {
            if !self.shown(&ctx, o) {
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
                .or_insert_with(|| (sections::card_title(group), Vec::new()))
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
                    "Your config doesn't change any setting on this page. Turn off Only overridden to see them all.",
                )
            } else {
                (
                    "No settings to show",
                    "Turn on Show advanced to see expert settings.",
                )
            };
            page.append(
                &adw::StatusPage::builder()
                    .icon_name(section.icon)
                    .title(title)
                    .description(description)
                    .build(),
            );
        }

        let widget = page.widget();
        if let Some(title) = self.pending_focus.take() {
            let p = page.clone();
            glib::idle_add_local_once(move || p.focus(&title));
        }
        (page, widget)
    }

    /// Matching settings from every page, plus pages whose name matches.
    fn build_search(self: &Rc<Self>, query: &str) -> (Page, gtk::Widget) {
        let ctx = self.ctx();
        let options = self.options();
        let page = Page::stacked("search");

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
            row.add_suffix(&gtk::Image::from_icon_name("um-chevron-right-symbolic"));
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
                let gt = sections::card_title(group);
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
        for ((i, group), (title, opts)) in groups {
            let g = adw::PreferencesGroup::new();
            g.set_title(&title);
            for o in opts {
                g.add(&rows::build(&ctx, o));
            }
            let show = gtk::Button::builder()
                .label("Show on page")
                .css_classes(["flat", "um-show-on-page"])
                .tooltip_text(format!(
                    "Open {} and show where this setting lives",
                    SECTIONS[i].title
                ))
                .build();
            let (ui, card) = (self.clone(), sections::card_title(&group));
            show.connect_clicked(move |_| {
                ui.pending_focus.replace(Some(card.clone()));
                if ui.current.get() == i {
                    ui.search.set_text("");
                } else {
                    ui.nav.select_row(ui.nav.row_at_index(i as i32).as_ref());
                }
            });
            g.set_header_suffix(Some(&show));
            page.add(&g);
        }

        if !any {
            page.append(
                &adw::StatusPage::builder()
                    .icon_name("um-search-symbolic")
                    .title("No results")
                    .description("Try another word, or turn on Show advanced to search expert settings too.")
                    .build(),
            );
        }
        let widget = page.widget();
        (page, widget)
    }

    /// Remove this page's settings from the config, with Undo in a toast.
    fn reset_page(self: &Rc<Self>) {
        let keys = self.page_overrides();
        if keys.is_empty() {
            return;
        }
        self.ctx().apply_and_refresh(|s| {
            for k in &keys {
                s.unset(k)?;
            }
            Ok(())
        });
        let t = adw::Toast::new(&format!(
            "Page reset: {} setting{} back to the default",
            keys.len(),
            if keys.len() == 1 { "" } else { "s" }
        ));
        t.set_button_label(Some("Undo"));
        t.set_action_name(Some("win.undo"));
        self.toasts.add_toast(t);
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
        action("discard", Box::new(move || ui.confirm_discard()));
        let ui = self.clone();
        action(
            "show-config",
            Box::new(move || {
                let path = ui.state.borrow().set.main().path.clone();
                let file = gio::File::for_path(&path);
                let launcher = if path.exists() {
                    gtk::FileLauncher::new(Some(&file))
                } else {
                    gtk::FileLauncher::new(file.parent().as_ref())
                };
                let w = ui.window.clone();
                if path.exists() {
                    launcher.open_containing_folder(Some(&w), gio::Cancellable::NONE, |_| {});
                } else {
                    launcher.launch(Some(&w), gio::Cancellable::NONE, |_| {});
                }
            }),
        );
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
                    .application_name("Umbriel Settings")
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
                let now = std::time::SystemTime::now();
                self.state.borrow_mut().last_saved = Some(now);
                let time = glib::DateTime::now_local()
                    .and_then(|d| d.format("%H:%M"))
                    .map(|t| t.to_string())
                    .unwrap_or_default();
                self.path_status
                    .set_label(&format!("Saved at {time}. Backup kept."));
                if report.backup.is_none() {
                    self.path_status.set_label(&format!("Saved at {time}"));
                }
                self.update_banner();
                // Clears the unsaved-change marks on rows.
                self.refresh();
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

    /// Throw away every unsaved edit, after asking.
    fn confirm_discard(self: &Rc<Self>) {
        let dlg = adw::AlertDialog::new(
            Some("Discard unsaved changes?"),
            Some("Your config goes back to the version on disk. This can't be undone."),
        );
        dlg.add_response("cancel", "Cancel");
        dlg.add_response("discard", "Discard");
        dlg.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
        dlg.set_default_response(Some("cancel"));
        dlg.set_close_response("cancel");
        let ui = self.clone();
        dlg.connect_response(None, move |_, r| {
            if r == "discard" {
                let res = ui.state.borrow_mut().reload();
                match res {
                    Ok(()) => {
                        ui.refresh();
                        ui.toast("Unsaved changes discarded");
                    }
                    Err(e) => ui.toast(&e.to_string()),
                }
            }
        });
        dlg.present(Some(&self.window));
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
