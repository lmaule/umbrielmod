//! The Noctalia-style page body: a column of collapsible cards.
//!
//! Pages still build `adw::PreferencesGroup`s; `Page::add` lifts each
//! group's title, description and header suffix into a card header and
//! puts the rows in a revealer. A group with no title is added as it is.

use std::cell::RefCell;
use std::collections::HashSet;

use adw::prelude::*;

thread_local! {
    /// Cards the user collapsed, as "page/title", so a rebuilt page keeps them.
    static COLLAPSED: RefCell<HashSet<String>> = RefCell::default();
}

pub struct Page {
    id: String,
    root: gtk::Box,
}

impl Page {
    pub fn new(id: &str) -> Self {
        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(16)
            .margin_top(12)
            .margin_bottom(24)
            .margin_start(28)
            .margin_end(40)
            .build();
        Self {
            id: id.to_owned(),
            root,
        }
    }

    /// Add any widget (title row, tabs, status page) as it is.
    pub fn append(&self, w: &impl IsA<gtk::Widget>) {
        self.root.append(w);
    }

    /// Add a group as a collapsible card.
    pub fn add(&self, group: &adw::PreferencesGroup) {
        let title = group.title();
        if title.is_empty() {
            self.root.append(group);
            return;
        }
        let description = group.description().filter(|d| !d.is_empty());
        let suffix = group.header_suffix();
        group.set_title("");
        group.set_description(None);
        group.set_header_suffix(None::<&gtk::Widget>);
        let card = card(&self.id, &title, description.as_deref(), suffix.as_ref());
        card.content.append(group);
        self.root.append(&card.root);
    }

    pub fn widget(&self) -> gtk::Widget {
        adw::Clamp::builder()
            .maximum_size(1100)
            .tightening_threshold(900)
            .child(&self.root)
            .build()
            .upcast()
    }
}

struct Card {
    root: gtk::Box,
    content: gtk::Box,
}

fn card(page: &str, title: &str, description: Option<&str>, suffix: Option<&gtk::Widget>) -> Card {
    let key = format!("{page}/{title}");
    let collapsed = COLLAPSED.with(|c| c.borrow().contains(&key));

    let chevron = gtk::Image::from_icon_name(chevron_icon(!collapsed));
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
        .tooltip_text(if collapsed { "Expand" } else { "Collapse" })
        .build();
    toggle.update_property(&[gtk::accessible::Property::Label(title)]);
    toggle.update_state(&[gtk::accessible::State::Expanded(Some(!collapsed))]);

    let header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    header.append(&toggle);
    if let Some(s) = suffix {
        s.set_valign(gtk::Align::Center);
        header.append(s);
    }

    let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
    if let Some(d) = description {
        content.append(
            &gtk::Label::builder()
                .label(d)
                .wrap(true)
                .xalign(0.0)
                .css_classes(["dim-label", "um-card-description"])
                .build(),
        );
    }
    let revealer = gtk::Revealer::builder()
        .child(&content)
        .reveal_child(!collapsed)
        .transition_type(gtk::RevealerTransitionType::SlideDown)
        .build();

    let root = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .css_classes(["um-card"])
        .build();
    root.append(&header);
    root.append(&revealer);

    toggle.connect_clicked(move |b| {
        let open = !revealer.reveals_child();
        revealer.set_reveal_child(open);
        chevron.set_icon_name(Some(chevron_icon(open)));
        b.set_tooltip_text(Some(if open { "Collapse" } else { "Expand" }));
        b.update_state(&[gtk::accessible::State::Expanded(Some(open))]);
        COLLAPSED.with(|c| {
            let mut c = c.borrow_mut();
            if open {
                c.remove(&key);
            } else {
                c.insert(key.clone());
            }
        });
    });
    Card { root, content }
}

fn chevron_icon(open: bool) -> &'static str {
    if open {
        "go-up-symbolic"
    } else {
        "go-down-symbolic"
    }
}
