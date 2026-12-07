//! Dropdowns for settings with a fixed set of values, and the friendly
//! names shown for those values. The TOML value written is always the
//! exact one Umbriel expects.

use std::rc::Rc;

use adw::prelude::*;

use crate::sections::humanize;

/// One entry of a dropdown.
pub struct Choice {
    pub label: String,
    /// Shown with a "default" tag in the open list.
    pub is_default: bool,
}

/// The friendly name for `value` of the option at `path`. Values are from
/// the Umbriel docs (outputs.md, display-features.md, workspaces.md).
pub fn label(path: &str, value: &str) -> String {
    let leaf = path.rsplit('.').next().unwrap_or(path);
    let known = match (leaf, value) {
        ("vrr", "fullscreen_any") => "Fullscreen (any workspace)",
        ("sdr_transfer", "gamma22") => "Gamma 2.2",
        ("transform", "normal") => "Normal",
        ("transform", "90") => "Rotate 90°",
        ("transform", "180") => "Rotate 180°",
        ("transform", "270") => "Rotate 270°",
        ("transform", "flipped") => "Flipped",
        ("transform", "flipped-90") => "Flipped, rotate 90°",
        ("transform", "flipped-180") => "Flipped, rotate 180°",
        ("transform", "flipped-270") => "Flipped, rotate 270°",
        ("color_profile", "none") => "None",
        ("color_profile", "edid") => "From monitor (EDID)",
        (_, "srgb") => "sRGB",
        (_, "native") => "Native",
        _ => "",
    };
    if known.is_empty() {
        humanize(value)
    } else {
        known.to_owned()
    }
}

/// A dropdown of `items` with `selected` picked. The open list tags the
/// default entry.
pub fn dropdown(items: &[Choice], selected: usize, a11y: &str) -> gtk::DropDown {
    let labels: Vec<&str> = items.iter().map(|c| c.label.as_str()).collect();
    let model = gtk::StringList::new(&labels);
    let dd = gtk::DropDown::new(Some(model), gtk::Expression::NONE);
    let defaults: Rc<Vec<bool>> = Rc::new(items.iter().map(|c| c.is_default).collect());
    dd.set_factory(Some(&factory(None)));
    dd.set_list_factory(Some(&factory(Some(defaults))));
    dd.set_valign(gtk::Align::Center);
    dd.set_selected(selected as u32);
    if !a11y.is_empty() {
        dd.update_property(&[gtk::accessible::Property::Label(a11y)]);
    }
    dd
}

/// Draws an entry's label, and in the open list its "default" tag.
fn factory(defaults: Option<Rc<Vec<bool>>>) -> gtk::SignalListItemFactory {
    let f = gtk::SignalListItemFactory::new();
    f.connect_setup(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let b = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        b.append(&gtk::Label::builder().xalign(0.0).hexpand(true).build());
        b.append(
            &gtk::Label::builder()
                .label("default")
                .css_classes(["dim-label", "caption"])
                .visible(false)
                .build(),
        );
        // The open list marks the picked entry, as GTK's own dropdowns do.
        let check = gtk::Image::from_icon_name("object-select-symbolic");
        check.set_opacity(0.0);
        b.append(&check);
        let c = check.clone();
        item.connect_selected_notify(move |i| c.set_opacity(if i.is_selected() { 1.0 } else { 0.0 }));
        item.set_child(Some(&b));
    });
    f.connect_bind(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let text = item
            .item()
            .and_downcast::<gtk::StringObject>()
            .map(|s| s.string().to_string())
            .unwrap_or_default();
        let Some(b) = item.child().and_downcast::<gtk::Box>() else {
            return;
        };
        if let Some(l) = b.first_child().and_downcast::<gtk::Label>() {
            l.set_label(&text);
        }
        let tag = b.first_child().and_then(|l| l.next_sibling());
        let check = b.last_child();
        if let Some(tag) = tag {
            tag.set_visible(
                defaults
                    .as_ref()
                    .is_some_and(|d| d.get(item.position() as usize).copied().unwrap_or(false)),
            );
        }
        if let Some(check) = check {
            // Only the open list shows the mark; the button keeps its label alone.
            check.set_visible(defaults.is_some());
            check.set_opacity(if item.is_selected() { 1.0 } else { 0.0 });
        }
    });
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friendly_names_from_the_docs() {
        assert_eq!(
            label("output.DP-1.transform", "flipped-90"),
            "Flipped, rotate 90°"
        );
        assert_eq!(
            label("output.DP-1.vrr", "fullscreen_any"),
            "Fullscreen (any workspace)"
        );
        assert_eq!(label("output.DP-1.sdr_transfer", "gamma22"), "Gamma 2.2");
        assert_eq!(label("output.DP-1.sdr_gamut", "srgb"), "sRGB");
        assert_eq!(label("output.DP-1.hdr", "auto"), "Auto");
        assert_eq!(label("output.DP-1.layout.mode", "dwindle"), "Dwindle");
    }
}
