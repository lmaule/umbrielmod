//! The page body: underline tabs, one section at a time.
//!
//! Pages still build `adw::PreferencesGroup`s; `Page::add` lifts each
//! group's title, description and header suffix into a section and puts
//! its rows in one list. A group with no title is added as it is, above
//! the sections, and always shows.
//!
//! With two or more sections the page shows a tab per section and only the
//! selected one. A tab gets a dot while its section has unsaved changes.
//! "Show all" mode (search results, or a page filtering its own rows)
//! stacks every section under its title instead.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use adw::prelude::*;

thread_local! {
    /// The selected tab of each page, by section title, so a rebuilt page
    /// keeps it.
    static SELECTED: RefCell<HashMap<String, String>> = RefCell::default();
}

fn remembered(page: &str) -> Option<String> {
    SELECTED.with(|s| s.borrow().get(page).cloned())
}

fn remember(page: &str, title: &str) {
    SELECTED.with(|s| s.borrow_mut().insert(page.to_owned(), title.to_owned()));
}

struct Inner {
    id: String,
    root: gtk::Box,
    tabbar: gtk::Box,
    sections: RefCell<Vec<Card>>,
    tabs: RefCell<Vec<Tab>>,
    active: Cell<usize>,
    show_all: Cell<bool>,
    /// Search results: always stacked, and never remembered.
    stacked: bool,
}

#[derive(Clone)]
struct Tab {
    button: gtk::ToggleButton,
    dot: gtk::Box,
}

/// One section of a page, as `Page::add` returns it.
#[derive(Clone)]
pub struct Card {
    title: String,
    root: gtk::Box,
    header: gtk::Box,
    title_label: gtk::Label,
    has_suffix: bool,
    content: gtk::Box,
    /// False while a page filter hides this section.
    matches: Rc<Cell<bool>>,
    page: Weak<Inner>,
}

impl Card {
    /// Hide or show this section while the page filters its rows.
    pub fn set_matches(&self, matches: bool) {
        self.matches.set(matches);
        if let Some(p) = self.page.upgrade() {
            p.apply();
        }
    }
}

impl Inner {
    fn select(&self, i: usize) {
        self.active.set(i);
        if !self.stacked {
            if let Some(c) = self.sections.borrow().get(i) {
                remember(&self.id, &c.title);
            }
        }
        if let Some(t) = self.tabs.borrow().get(i) {
            if !t.button.is_active() {
                t.button.set_active(true);
            }
        }
        self.apply();
        scroll_top(&self.root);
    }

    /// Show the sections that the mode, the selected tab and any filter allow.
    fn apply(&self) {
        let sections = self.sections.borrow();
        let all = self.show_all.get() || self.stacked || sections.len() < 2;
        self.tabbar.set_visible(!all && !sections.is_empty());
        let active = self.active.get();
        for (i, c) in sections.iter().enumerate() {
            c.root.set_visible(c.matches.get() && (all || i == active));
            // In tab mode the tab names the section, so the header only
            // shows for buttons such as "Add".
            c.title_label.set_visible(all);
            c.header.set_visible(all || c.has_suffix);
        }
    }
}

#[derive(Clone)]
pub struct Page {
    inner: Rc<Inner>,
}

impl Page {
    /// A settings page, with tabs once it has two or more sections.
    pub fn new(id: &str) -> Self {
        Self::build(id, false)
    }

    /// Search results: every section stacked under its title.
    pub fn stacked(id: &str) -> Self {
        Self::build(id, true)
    }

    fn build(id: &str, stacked: bool) -> Self {
        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(16)
            .margin_top(16)
            .margin_bottom(24)
            .margin_start(32)
            .margin_end(32)
            .build();
        let tabbar = gtk::Box::builder()
            .spacing(4)
            .css_classes(["um-tabbar"])
            .accessible_role(gtk::AccessibleRole::TabList)
            .visible(false)
            .build();
        Self {
            inner: Rc::new(Inner {
                id: id.to_owned(),
                root,
                tabbar,
                sections: RefCell::default(),
                tabs: RefCell::default(),
                active: Cell::new(0),
                show_all: Cell::new(false),
                stacked,
            }),
        }
    }

    /// The tab bar, which the window shows under the page title.
    pub fn tabbar(&self) -> gtk::Box {
        self.inner.tabbar.clone()
    }

    /// Stack every section under its title (true), or go back to tabs.
    pub fn set_show_all(&self, all: bool) {
        self.inner.show_all.set(all);
        self.inner.apply();
    }

    /// Show the section with this title and flash it briefly, for a search
    /// result's "Show on page".
    pub fn focus(&self, title: &str) {
        let Some(i) = self.inner.sections.borrow().iter().position(|c| c.title == title) else {
            return;
        };
        self.inner.select(i);
        let root = self.inner.sections.borrow()[i].root.clone();
        root.add_css_class("um-flash");
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(1600), move || {
            root.remove_css_class("um-flash")
        });
    }

    /// Add any widget (status page, link) as it is.
    pub fn append(&self, w: &impl IsA<gtk::Widget>) {
        self.inner.root.append(w);
    }

    /// Add a group as a section. A group with no title is added as it is,
    /// and gives `None`.
    pub fn add(&self, group: &adw::PreferencesGroup) -> Option<Card> {
        let title = group.title();
        if title.is_empty() {
            self.inner.root.append(group);
            return None;
        }
        let description = group.description().filter(|d| !d.is_empty());
        let suffix = group.header_suffix();
        group.set_title("");
        group.set_description(None);
        group.set_header_suffix(None::<&gtk::Widget>);

        let title_label = gtk::Label::builder()
            .label(title.as_str())
            .xalign(0.0)
            .hexpand(true)
            .css_classes(["um-section-title"])
            .accessible_role(gtk::AccessibleRole::Heading)
            .build();
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        header.add_css_class("um-section-header");
        header.append(&title_label);
        if let Some(s) = &suffix {
            s.set_valign(gtk::Align::Center);
            s.set_halign(gtk::Align::End);
            s.set_hexpand(true);
            header.append(s);
        }

        let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
        if let Some(d) = description {
            content.append(
                &gtk::Label::builder()
                    .label(d.as_str())
                    .wrap(true)
                    .xalign(0.0)
                    .css_classes(["um-section-description"])
                    .build(),
            );
        }
        content.append(group);

        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            .css_classes(["um-section"])
            .build();
        root.append(&header);
        root.append(&content);
        self.inner.root.append(&root);

        let card = Card {
            title: title.to_string(),
            root,
            header,
            title_label,
            has_suffix: suffix.is_some(),
            content,
            matches: Rc::new(Cell::new(true)),
            page: Rc::downgrade(&self.inner),
        };
        self.inner.sections.borrow_mut().push(card.clone());
        Some(card)
    }

    /// Mark the tabs whose section has unsaved changes.
    pub fn update_marks(&self) {
        let sections = self.inner.sections.borrow();
        for (c, t) in sections.iter().zip(self.inner.tabs.borrow().iter()) {
            let changed = has_changed_row(c.content.upcast_ref());
            t.dot.set_visible(changed);
            let desc = if changed { "Has unsaved changes" } else { "" };
            t.button
                .update_property(&[gtk::accessible::Property::Description(desc)]);
            t.button
                .set_tooltip_text(changed.then_some("Has unsaved changes"));
        }
    }

    /// Finish the page: make the tabs and pick the remembered one.
    pub fn widget(&self) -> gtk::Widget {
        let inner = &self.inner;
        let sections = inner.sections.borrow().clone();
        if sections.len() >= 2 && !inner.stacked {
            let active = remembered(&inner.id)
                .and_then(|t| sections.iter().position(|c| c.title == t))
                .unwrap_or(0);
            inner.active.set(active);
            let mut first: Option<gtk::ToggleButton> = None;
            for (i, c) in sections.iter().enumerate() {
                let dot = gtk::Box::builder()
                    .css_classes(["um-tab-dot"])
                    .valign(gtk::Align::Center)
                    .visible(false)
                    .build();
                let inside = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                inside.append(&gtk::Label::new(Some(&c.title)));
                inside.append(&dot);
                let b = gtk::ToggleButton::builder()
                    .child(&inside)
                    .active(i == active)
                    .css_classes(["um-tab"])
                    .accessible_role(gtk::AccessibleRole::Tab)
                    .build();
                b.update_property(&[gtk::accessible::Property::Label(&c.title)]);
                match &first {
                    Some(f) => b.set_group(Some(f)),
                    None => first = Some(b.clone()),
                }
                let weak = Rc::downgrade(inner);
                b.connect_toggled(move |b| {
                    if b.is_active() {
                        if let Some(p) = weak.upgrade() {
                            if p.active.get() != i {
                                p.select(i);
                            }
                        }
                    }
                });
                inner.tabbar.append(&b);
                inner.tabs.borrow_mut().push(Tab { button: b, dot });
            }
        }
        inner.apply();
        self.update_marks();
        inner.root.clone().upcast()
    }
}

fn has_changed_row(w: &gtk::Widget) -> bool {
    if w.has_css_class("um-changed") {
        return true;
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        if has_changed_row(&c) {
            return true;
        }
        child = c.next_sibling();
    }
    false
}

/// Scroll the page back to the top after a tab change.
fn scroll_top(root: &gtk::Box) {
    if let Some(sw) = root
        .ancestor(gtk::ScrolledWindow::static_type())
        .and_downcast::<gtk::ScrolledWindow>()
    {
        sw.vadjustment().set_value(0.0);
    }
}
