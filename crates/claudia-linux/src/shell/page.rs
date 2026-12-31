//! The page in a window: a web view that shows the web UI of the core and goes nowhere else.

use std::net::SocketAddr;
use std::path::Path;

use gtk::prelude::*;
use gtk::{gio, glib};
use webkit::prelude::*;

use crate::app::App;
use crate::destination::{self, Destination, Way};

/// The running core as the pages reach it.
pub(super) struct Core {
    origin: String,
    session: webkit::NetworkSession,
}

impl Core {
    /// The core at `address`. What the pages keep, such as the person's name and the dark mode, is in `web-view` in its
    /// `data_folder`; the session of the core `before` it goes on being used, as only one may have that folder.
    pub(super) fn new(address: SocketAddr, data_folder: &Path, before: Option<Self>) -> Self {
        let session = before.map_or_else(|| session_in(&data_folder.join("web-view")), |core| core.session);
        Self {
            origin: format!("http://{address}"),
            session,
        }
    }

    /// A view that loads the front page of `app`.
    pub(super) fn view(&self, app: App) -> webkit::WebView {
        let view = webkit::WebView::builder()
            .network_session(&self.session)
            .settings(&settings())
            .is_controlled_by_automation(super::automation::is_on())
            .hexpand(true)
            .vexpand(true)
            .build();
        let origin = self.origin.clone();
        view.connect_decide_policy(move |_, decision, kind| decided(decision, kind, &origin));
        // Camera, microphone, location, notifications: claudia needs none of them.
        view.connect_permission_request(|_, request| {
            request.deny();
            true
        });
        // The page has menus of its own. WebKit's is for the words of a field; elsewhere it offers to go back and reload.
        view.connect_context_menu(|_, _, hit| !hit.context_is_editable() && !cfg!(debug_assertions));
        view.load_uri(&app.front_page(&self.origin));
        view
    }
}

fn session_in(folder: &Path) -> webkit::NetworkSession {
    let part = |name: &str| folder.join(name).to_string_lossy().into_owned();
    webkit::NetworkSession::new(Some(&part("kept")), Some(&part("cache")))
}

fn settings() -> webkit::Settings {
    let settings = webkit::Settings::new();
    settings.set_enable_developer_extras(cfg!(debug_assertions));
    settings.set_enable_write_console_messages_to_stdout(cfg!(debug_assertions));
    settings.set_javascript_can_open_windows_automatically(false);
    settings.set_enable_webrtc(false);
    settings.set_enable_media_stream(false);
    settings
}

/// Answers `WebKit`'s question where the page may go; `false` leaves the answer to `WebKit`, which lets it.
fn decided(decision: &webkit::PolicyDecision, kind: webkit::PolicyDecisionType, origin: &str) -> bool {
    let Some(navigation) = decision.downcast_ref::<webkit::NavigationPolicyDecision>() else {
        return false;
    };
    let action = navigation.navigation_action();
    let way = Way {
        by_person: action.as_ref().is_some_and(webkit::NavigationAction::is_user_gesture),
        new_window: kind == webkit::PolicyDecisionType::NewWindowAction,
    };
    let address = action
        .and_then(|action| action.request())
        .and_then(|request| request.uri())
        .unwrap_or_default();
    match destination::of(&address, way, origin) {
        Destination::Page => return false,
        Destination::Elsewhere => open_elsewhere(address),
        // The address is not logged: it can come from a document.
        Destination::Nowhere => tracing::warn!("the page wanted to go where it may not"),
    }
    decision.ignore();
    true
}

fn open_elsewhere(address: glib::GString) {
    glib::spawn_future_local(async move {
        let opened = gio::AppInfo::launch_default_for_uri_future(&address, None::<&gio::AppLaunchContext>).await;
        if let Err(error) = opened {
            tracing::warn!(%error, "no program opens the link");
        }
    });
}
