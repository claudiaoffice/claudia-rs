//! The driver that comes with `WebKit` (`WebKitWebDriver`) steers the program in its tests. Debug builds only: whoever steers a window reads
//! what is in it.

use webkit::prelude::*;

/// Set for a program that a driver started.
const ASKED: &str = "CLAUDIA_AUTOMATION";

/// Whether a driver may steer this program.
pub(super) fn is_on() -> bool {
    cfg!(debug_assertions) && std::env::var_os(ASKED).is_some()
}

/// Makes a view with `make` and offers it to the driver, if there is one and it has none yet.
pub(super) fn offered(make: impl FnOnce() -> webkit::WebView) -> webkit::WebView {
    let context = webkit::WebContext::default().filter(|context| is_on() && !context.is_automation_allowed());
    // Before there is a view: WebKit gives no view to a driver that may not steer.
    if let Some(context) = &context {
        context.set_automation_allowed(true);
    }
    let view = make();
    if let Some(context) = context {
        let offered = view.downgrade();
        context.connect_automation_started(move |_, session| {
            let offered = offered.clone();
            session.connect_create_web_view(None, move |_| offered.upgrade().unwrap_or_default());
        });
    }
    view
}
