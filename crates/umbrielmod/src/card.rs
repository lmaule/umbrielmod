//! The Noctalia-style page body: a title, pill tabs and collapsible cards.
//!
//! Pages still build `adw::PreferencesGroup`s; `Page::add` lifts each
//! group's title, description and header suffix into a card header and
//! puts the rows in a revealer. A group with no title is added as it is.
//!
//! Like Noctalia's settings, only the first card starts open, and there is
//! one tab per card: picking a tab opens that card, closes the others and
//! scrolls to it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use adw::prelude::*;

thread_local! {
    /// Cards the user opened or closed, as "page/title", so a rebuilt page
    /// keeps them.
    static OPEN: RefCell<HashMap<String, bool>> = RefCell::default();
}

fn remembered(key: &str) -> Option<bool> {
    OPEN.with(|o| o.borrow().get(key).copied())
}

fn remember(key: &str, open: bool) {
    OPEN.with(|o| o.borrow_mut().insert(key.to_owned(), open));
}

/// One collapsible card, as `Page::add` returns it.
#[derive(Clone)]
pub struct Card {
    key: String,
    title: String,
    root: gtk::Box,
    revealer: gtk::Revealer,
    chevron: gtk::Image,
    toggle: gtk::Button,
}

impl Card {
    pub fn widget(&self) -> &gtk::Box {
        &self.root
    }

    pub fn set_open(&self, open: bool) {
        self.revealer.set_reveal_child(open);
        self.chevron.set_icon_name(Some(chevron_icon(open)));
        self.toggle
            .set_tooltip_text(Some(if open { "Collapse" } else { "Expand" }));
        self.toggle
            .update_state(&[gtk::accessible::State::Expanded(Some(open))]);
        remember(&self.key, open);
    }
}

pub struct Page {
    id: String,
    root: gtk::Box,
    /// Title row and tabs.
    head: gtk::Box,
    title_row: gtk::Box,
    cards: Rc<RefCell<Vec<Card>>>,
    tabs: Rc<RefCell<Vec<gtk::ToggleButton>>>,
}

impl Page {
    pub fn new(id: &str, icon: &str, title: &str) -> Self {
        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(14)
            .margin_top(12)
            .margin_bottom(24)
            .margin_start(28)
            .margin_end(28)
            .build();
        let head = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(14)
            .build();
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let img = gtk::Image::from_icon_name(icon);
        img.add_css_class("um-page-title-icon");
        row.append(&img);
        row.append(
            &gtk::Label::builder()
                .label(title)
                .xalign(0.0)
                .css_classes(["um-page-title"])
                .accessible_role(gtk::AccessibleRole::Heading)
                .build(),
        );
        head.append(&row);
        root.append(&head);
        Self {
            id: id.to_owned(),
            root,
            head,
            title_row: row,
            cards: Rc::default(),
            tabs: Rc::default(),
        }
    }

    /// A help button at the end of the title row that opens `url`.
    pub fn set_help(&self, url: &str) {
        self.title_row.append(&gtk::Box::builder().hexpand(true).build());
        let b = gtk::Button::builder()
            .icon_name("um-help-circle-symbolic")
            .tooltip_text("Umbriel documentation for this page")
            .valign(gtk::Align::Center)
            .css_classes(["flat", "um-help"])
            .build();
        b.update_property(&[gtk::accessible::Property::Label("Documentation")]);
        let url = url.to_owned();
        b.connect_clicked(move |b| {
            let window = b.root().and_downcast::<gtk::Window>();
            gtk::UriLauncher::new(&url).launch(window.as_ref(), gtk::gio::Cancellable::NONE, |_| {});
        });
        self.title_row.append(&b);
    }

    /// Open the card with this title, scroll to it and flash it briefly,
    /// for a search result's "Show on page".
    pub fn focus(&self, title: &str) {
        let cards = self.cards.borrow().clone();
        let Some(i) = cards.iter().position(|c| c.title == title) else {
            return;
        };
        cards[i].set_open(true);
        select_tab(&cards, &self.tabs.borrow(), title);
        let root = cards[i].root.clone();
        root.add_css_class("um-flash");
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(1600), {
            let r = root.clone();
            move || r.remove_css_class("um-flash")
        });
        scroll_to(root);
    }

    /// Add any widget (status page, link) as it is.
    pub fn append(&self, w: &impl IsA<gtk::Widget>) {
        self.root.append(w);
    }

    /// Add a group as a collapsible card. A group with no title is added as
    /// it is, and gives `None`.
    pub fn add(&self, group: &adw::PreferencesGroup) -> Option<Card> {
        let title = group.title();
        if title.is_empty() {
            self.root.append(group);
            return None;
        }
        let description = group.description().filter(|d| !d.is_empty());
        let suffix = group.header_suffix();
        group.set_title("");
        group.set_description(None);
        group.set_header_suffix(None::<&gtk::Widget>);
        let first = self.cards.borrow().is_empty();
        let (card, content) = self.card(&title, description.as_deref(), suffix.as_ref(), first);
        content.append(group);
        self.root.append(&card.root);
        self.cards.borrow_mut().push(card.clone());
        Some(card)
    }

    fn card(
        &self,
        title: &str,
        description: Option<&str>,
        suffix: Option<&gtk::Widget>,
        first: bool,
    ) -> (Card, gtk::Box) {
        let key = format!("{}/{title}", self.id);
        let open = remembered(&key).unwrap_or(first);

        let chevron = gtk::Image::from_icon_name(chevron_icon(open));
        let label = gtk::Label::builder()
            .label(title)
            .xalign(0.0)
            .hexpand(true)
            .css_classes(["um-card-title"])
            .build();
        let inner = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        inner.append(&label);
        inner.append(&chevron);
        let toggle = gtk::Button::builder()
            .child(&inner)
            .hexpand(true)
            .css_classes(["flat", "um-card-header"])
            .build();
        toggle.update_property(&[gtk::accessible::Property::Label(title)]);
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        header.append(&toggle);
        if let Some(s) = suffix {
            s.set_valign(gtk::Align::Center);
            header.append(s);
        }

        let content = gtk::Box::new(gtk::Orientation::Vertical, 4);
        if let Some(d) = description {
            content.append(
                &gtk::Label::builder()
                    .label(d)
                    .wrap(true)
                    .xalign(0.0)
                    .css_classes(["um-card-description"])
                    .build(),
            );
        }
        let revealer = gtk::Revealer::builder()
            .child(&content)
            .transition_type(gtk::RevealerTransitionType::SlideDown)
            .transition_duration(150)
            .build();

        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .css_classes(["um-card"])
            .build();
        root.append(&header);
        root.append(&revealer);

        let card = Card {
            key,
            title: title.to_owned(),
            root,
            revealer,
            chevron,
            toggle: toggle.clone(),
        };
        card.set_open(open);

        let (c, cards, tabs) = (card.clone(), self.cards.clone(), self.tabs.clone());
        toggle.connect_clicked(move |_| {
            let open = !c.revealer.reveals_child();
            c.set_open(open);
            if open {
                select_tab(&cards.borrow(), &tabs.borrow(), &c.title);
            }
        });
        (card, content)
    }

    pub fn widget(&self) -> gtk::Widget {
        let cards = self.cards.borrow().clone();
        if cards.len() >= 2 {
            let bar = gtk::FlowBox::builder()
                .selection_mode(gtk::SelectionMode::None)
                .column_spacing(4)
                .row_spacing(4)
                .max_children_per_line(30)
                .homogeneous(false)
                .build();
            let active = cards.iter().position(|c| c.revealer.reveals_child()).unwrap_or(0);
            let mut first: Option<gtk::ToggleButton> = None;
            for (i, card) in cards.iter().enumerate() {
                let b = gtk::ToggleButton::builder()
                    .label(&card.title)
                    .active(i == active)
                    .css_classes(["um-tab"])
                    .build();
                match &first {
                    Some(f) => b.set_group(Some(f)),
                    None => first = Some(b.clone()),
                }
                let all = self.cards.clone();
                b.connect_clicked(move |_| show_only(&all.borrow(), i));
                bar.append(&gtk::FlowBoxChild::builder().child(&b).focusable(false).build());
                self.tabs.borrow_mut().push(b);
            }
            self.head.append(&bar);
        }
        self.root.clone().upcast()
    }
}

/// Mark the tab of the card with this title, without opening anything.
fn select_tab(cards: &[Card], tabs: &[gtk::ToggleButton], title: &str) {
    if let Some(i) = cards.iter().position(|c| c.title == title) {
        if let Some(t) = tabs.get(i) {
            t.set_active(true);
        }
    }
}

/// Open card `i`, close the rest, and scroll it to the top.
fn show_only(cards: &[Card], i: usize) {
    for (j, c) in cards.iter().enumerate() {
        c.set_open(j == i);
    }
    let Some(card) = cards.get(i) else { return };
    scroll_to(card.root.clone());
}

/// Scroll a card to the top of the page.
fn scroll_to(root: gtk::Box) {
    // Wait for the other cards to finish closing, so the position is final.
    gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(200), move || {
        let Some(sw) = root
            .ancestor(gtk::ScrolledWindow::static_type())
            .and_downcast::<gtk::ScrolledWindow>()
        else {
            return;
        };
        let Some(child) = sw.child() else { return };
        if let Some(p) = root.compute_point(&child, &gtk::graphene::Point::new(0.0, 0.0)) {
            sw.vadjustment().set_value((p.y() as f64 - 12.0).max(0.0));
        }
    });
}

fn chevron_icon(open: bool) -> &'static str {
    if open {
        "um-chevron-up-symbolic"
    } else {
        "um-chevron-down-symbolic"
    }
}
