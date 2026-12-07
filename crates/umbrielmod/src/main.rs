mod actions;
mod card;
mod choices;
mod descriptions;
mod keybinds;
mod modes;
mod pages;
mod prefs;
mod rows;
mod sections;
mod state;
mod tables;
mod theme;
mod window;

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

pub const APP_ID: &str = "io.github.lmaule.UmbrielMod";

fn main() -> gtk::glib::ExitCode {
    let app = adw::Application::builder().application_id(APP_ID).build();
    gtk::gio::resources_register_include!("icons.gresource").expect("bundled icons");
    app.connect_startup(|_| {
        gtk::Window::set_default_icon_name(APP_ID);
        let css = gtk::CssProvider::new();
        css.load_from_string(include_str!("style.css"));
        if let Some(display) = gtk::gdk::Display::default() {
            gtk::IconTheme::for_display(&display).add_resource_path("/io/github/lmaule/UmbrielMod/icons");
            // Below the Noctalia palette, which only redefines colours.
            gtk::style_context_add_provider_for_display(
                &display,
                &css,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION - 1,
            );
        }
    });
    // Keep the window alive for the life of the app.
    let ui: Rc<RefCell<Option<Rc<window::Ui>>>> = Rc::default();
    app.connect_activate(move |app| {
        if let Some(w) = app.active_window() {
            w.present();
            return;
        }
        let theme = Rc::new(theme::NoctaliaTheme::new());
        theme.set_enabled(prefs::follow_noctalia());
        match state::State::load() {
            Ok(state) => {
                ui.replace(Some(window::build(app, state, theme)));
            }
            Err(e) => {
                let dlg =
                    adw::AlertDialog::new(Some("Couldn't open your Umbriel config"), Some(&e.to_string()));
                dlg.add_response("quit", "Quit");
                let window = adw::ApplicationWindow::builder().application(app).build();
                let w = window.clone();
                dlg.connect_response(None, move |_, _| w.close());
                window.present();
                dlg.present(Some(&window));
            }
        }
    });
    app.run()
}
