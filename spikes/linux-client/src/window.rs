//! One window: header bar with the native menus, and the page below it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use serde_json::{Value, json};

use webkit::prelude::*;

use crate::identity::App;
use crate::menus::{self, States};
use crate::page;

/// Opens a window of `app` on the front page of the core at `origin`.
pub fn open(application: &adw::Application, session: &webkit::NetworkSession, origin: &str, app: App) {
    let window = adw::ApplicationWindow::builder()
        .application(application)
        .title(app.title())
        .default_width(1200)
        .default_height(800)
        .build();
    window.connect_map(move |window| take_window_id(window, app));

    let header = adw::HeaderBar::new();
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    header.pack_start(&bar);

    let states = Rc::new(RefCell::new(States::new()));
    let in_document = Cell::new(false);
    let slot: Rc<RefCell<Option<webkit::WebView>>> = Rc::default();
    let view = page::view(session, origin, {
        let (slot, states, bar, window) = (Rc::clone(&slot), Rc::clone(&states), bar.clone(), window.downgrade());
        move |message| {
            let (Some(view), Some(window)) = (slot.borrow().clone(), window.upgrade()) else {
                return;
            };
            received(&message, app, &view, &window, &bar, &states, &in_document);
        }
    });
    slot.replace(Some(view.clone()));
    add_actions(&window, &view, app);

    let content = adw::ToolbarView::new();
    content.add_top_bar(&header);
    content.set_content(Some(&view));
    window.set_content(Some(&content));
    view.connect_web_process_terminated(|view, reason| {
        eprintln!("trial: the page's process ended ({reason:?}); loading it again");
        view.reload();
    });
    // The view's own message handler holds it: let go when the window closes.
    window.connect_close_request(move |_| {
        slot.replace(None);
        glib::Propagation::Proceed
    });
    view.load_uri(&format!("{origin}/?app={}", app.name()));
    window.present();
}

/// The window that says why claudia could not start.
pub fn refuse(application: &adw::Application, why: &str) {
    let window = adw::ApplicationWindow::builder()
        .application(application)
        .title("Claudia")
        .default_width(560)
        .default_height(400)
        .build();
    let content = adw::ToolbarView::new();
    content.add_top_bar(&adw::HeaderBar::new());
    let page = adw::StatusPage::builder()
        .icon_name("dialog-warning-symbolic")
        .title("Claudia could not start")
        .description(glib::markup_escape_text(why))
        .build();
    content.set_content(Some(&page));
    window.set_content(Some(&content));
    window.present();
}

/// On Wayland each window says which app it is, so that GNOME gives it that app's icon; GTK says the program's own.
fn take_window_id(window: &adw::ApplicationWindow, app: App) {
    let surface = window.surface();
    match surface.and_downcast_ref::<gdk4_wayland::WaylandToplevel>() {
        Some(toplevel) => toplevel.set_application_id(&app.window_id()),
        None => eprintln!("trial: not on Wayland, so all windows share one icon"),
    }
}

fn received(
    message: &Value,
    app: App,
    view: &webkit::WebView,
    window: &adw::ApplicationWindow,
    bar: &gtk::Box,
    states: &RefCell<States>,
    in_document: &Cell<bool>,
) {
    match message["type"].as_str() {
        Some("hello") => {
            states.borrow_mut().clear();
            in_document.set(message["view"] == "document");
            draw(bar, app, in_document.get(), &states.borrow());
            page::send(
                view,
                &json!({ "type": "welcome", "contract": 1, "app": app.name(), "capabilities": ["native-menu"] }),
            );
        }
        Some("action_state") => {
            for (id, state) in message["states"].as_object().into_iter().flatten() {
                states.borrow_mut().insert(id.clone(), state.clone());
                let Some(action) = window.lookup_action(id).and_downcast::<gio::SimpleAction>() else {
                    continue;
                };
                action.set_enabled(state["enabled"] != false);
                if action.state().is_some() {
                    action.set_state(&(state["checked"] == true).to_variant());
                }
            }
            draw(bar, app, in_document.get(), &states.borrow());
        }
        other => eprintln!("trial: the page said {other:?}, which the trial does not know"),
    }
}

/// Draws the menu buttons anew; the front page has the File menu and Help only.
fn draw(bar: &gtk::Box, app: App, in_document: bool, states: &States) {
    let shown = menus::of(app).filter(|(id, ..)| in_document || matches!(*id, "file" | "help"));
    let mut button = bar.first_child();
    for (_, label, definition) in shown {
        let menu = menus::model(definition, states);
        if let Some(old) = button.clone().and_downcast::<gtk::MenuButton>()
            && old.label().as_deref() == Some(label)
        {
            // An open menu keeps what it shows until it is closed.
            if !old.is_active() {
                old.set_menu_model(Some(&menu));
            }
            button = old.next_sibling();
            continue;
        }
        while let Some(old) = button.take() {
            button = old.next_sibling();
            bar.remove(&old);
        }
        bar.append(
            &gtk::MenuButton::builder()
                .label(label)
                .menu_model(&menu)
                .css_classes(["flat"])
                .build(),
        );
    }
    while let Some(old) = button.take() {
        button = old.next_sibling();
        bar.remove(&old);
    }
}

fn add_actions(window: &adw::ApplicationWindow, view: &webkit::WebView, app: App) {
    for (id, checkable) in menus::entries(app) {
        if window.lookup_action(id).is_some() {
            continue;
        }
        let action = if checkable {
            gio::SimpleAction::new_stateful(id, None, &false.to_variant())
        } else {
            gio::SimpleAction::new(id, None)
        };
        let (view, window_ref) = (view.downgrade(), window.downgrade());
        action.connect_activate(move |action, _| {
            let (Some(view), Some(window)) = (view.upgrade(), window_ref.upgrade()) else {
                return;
            };
            chosen(id, action, &view, &window);
        });
        window.add_action(&action);
    }
}

fn chosen(id: &str, action: &gio::SimpleAction, view: &webkit::WebView, window: &adw::ApplicationWindow) {
    // The keys go to the page again, not to the menu.
    view.grab_focus();
    match id {
        "file.quit" => {
            if let Some(application) = window.application() {
                application.quit();
            }
        }
        "edit.copy" => view.execute_editing_command("Copy"),
        "edit.cut" => view.execute_editing_command("Cut"),
        "edit.paste" => view.execute_editing_command("Paste"),
        "edit.paste-as-plain" => view.execute_editing_command("PasteAsPlainText"),
        _ => {
            let mut message = json!({ "type": "action", "action": id });
            if let Some(on) = action.state().and_then(|state| state.get::<bool>()) {
                message["target"] = json!(if on { "off" } else { "on" });
            }
            page::send(view, &message);
        }
    }
}
