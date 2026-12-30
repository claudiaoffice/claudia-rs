//! The web view: one page of the core's web UI, which may go nowhere else, and the messages it exchanges with the window.

use gtk::prelude::*;
use gtk::{gio, glib};
use serde_json::Value;
use webkit::prelude::*;

const HANDLER: &str = "claudia";

/// The web view of one window. It shows pages of `origin` only.
pub fn view(session: &webkit::NetworkSession, origin: &str, on_message: impl Fn(Value) + 'static) -> webkit::WebView {
    let manager = webkit::UserContentManager::new();
    manager.register_script_message_handler(HANDLER, None);
    manager.connect_script_message_received(Some(HANDLER), move |_, value| {
        match serde_json::from_str(&value.to_str()) {
            Ok(message) => on_message(message),
            Err(error) => eprintln!("trial: a message that is no JSON: {error}"),
        }
    });
    let settings = webkit::Settings::new();
    settings.set_enable_developer_extras(true);
    settings.set_enable_write_console_messages_to_stdout(true);
    settings.set_javascript_can_open_windows_automatically(false);
    settings.set_enable_webrtc(false);
    settings.set_enable_media_stream(false);
    let view = webkit::WebView::builder()
        .user_content_manager(&manager)
        .settings(&settings)
        .network_session(session)
        .hexpand(true)
        .vexpand(true)
        .build();
    let origin = format!("{origin}/");
    view.connect_decide_policy(move |_, decision, kind| stays_here(decision, kind, &origin));
    view.connect_permission_request(|_, request| {
        request.deny();
        true
    });
    view
}

/// Hands the page a message of the shell contract.
pub fn send(view: &webkit::WebView, message: &Value) {
    let raw = Value::String(message.to_string());
    let script = format!("window.__claudiaShell && window.__claudiaShell.receive({raw})");
    view.evaluate_javascript(&script, None, None, None::<&gio::Cancellable>, |_| {});
}

/// Links that lead elsewhere open in the person's browser.
fn stays_here(decision: &webkit::PolicyDecision, kind: webkit::PolicyDecisionType, origin: &str) -> bool {
    if kind == webkit::PolicyDecisionType::Response {
        return false;
    }
    let Some(decision) = decision.downcast_ref::<webkit::NavigationPolicyDecision>() else {
        return false;
    };
    let uri = decision
        .navigation_action()
        .and_then(|action| action.request())
        .and_then(|request| request.uri())
        .unwrap_or_default();
    if uri.starts_with(origin) || uri.starts_with("about:") || uri.starts_with("blob:") {
        return false;
    }
    if ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| uri.starts_with(scheme))
    {
        glib::spawn_future_local(async move {
            if let Err(error) = gio::AppInfo::launch_default_for_uri_future(&uri, None::<&gio::AppLaunchContext>).await
            {
                eprintln!("trial: no program for the link: {error}");
            }
        });
    }
    decision.ignore();
    true
}
