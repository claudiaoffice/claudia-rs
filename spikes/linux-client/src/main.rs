//! Trial of the Linux desktop client (E18.12). Throwaway: README.md says what it is to find out.
//!
//! `linux-client --app composes|computes|creates`; a second start hands over to the first.

mod core_thread;
mod identity;
mod menus;
mod page;
mod window;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::core_thread::Core;
use crate::identity::App;

const APPLICATION_ID: &str = "de.claudiaoffice.trial";
/// Not 8765, so that the trial runs beside a claudia started from a terminal.
const PORT: u16 = 8795;

/// What the program holds while it runs.
#[derive(Default)]
struct Running {
    core: RefCell<Option<Core>>,
    /// The core's address, once it serves.
    origin: RefCell<Option<String>>,
    session: RefCell<Option<webkit::NetworkSession>>,
    /// Apps asked for before the core served.
    waiting: RefCell<Vec<App>>,
    started: Cell<bool>,
}

fn main() -> glib::ExitCode {
    tracing_subscriber::fmt().with_writer(std::io::stderr).init();
    let application = adw::Application::builder()
        .application_id(APPLICATION_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let running = Rc::new(Running::default());
    application.connect_command_line({
        let running = Rc::clone(&running);
        move |application, line| {
            let arguments = line.arguments();
            let asked = arguments
                .iter()
                .skip_while(|word| *word != "--app")
                .nth(1)
                .and_then(|word| word.to_str());
            match asked.map_or(Some(App::Composes), App::named) {
                Some(app) => {
                    show(application, &running, app);
                    glib::ExitCode::SUCCESS
                }
                None => {
                    line.printerr_literal("linux-client: --app is composes, computes or creates\n");
                    glib::ExitCode::FAILURE
                }
            }
        }
    });
    application.connect_shutdown({
        let running = Rc::clone(&running);
        move |_| {
            if let Some(core) = running.core.take() {
                core.stop();
                eprintln!("trial: the core has stopped, its documents are closed");
            }
        }
    });
    stop_at_signals(&application);
    application.run()
}

fn show(application: &adw::Application, running: &Rc<Running>, app: App) {
    let served = running.origin.borrow().clone().zip(running.session.borrow().clone());
    if let Some((origin, session)) = served {
        window::open(application, &session, &origin, app);
        return;
    }
    running.waiting.borrow_mut().push(app);
    if running.started.replace(true) {
        return;
    }
    let data = glib::user_data_dir().join("claudia-trial");
    let (core, started) = Core::start(data.join("core"), web_build(), PORT);
    running.core.replace(Some(core));
    let (application, running) = (application.clone(), Rc::clone(running));
    // Without a window yet, only this keeps the program running.
    let hold = application.hold();
    glib::spawn_future_local(async move {
        let _hold = hold;
        match started
            .await
            .unwrap_or_else(|_| Err("the core ended at once".to_owned()))
        {
            Ok(address) => {
                let folder = |part: &str| data.join(part).to_string_lossy().into_owned();
                let session = webkit::NetworkSession::new(Some(&folder("web")), Some(&folder("cache")));
                let origin = format!("http://{address}");
                forget_old_pages(&session).await;
                running.session.replace(Some(session.clone()));
                running.origin.replace(Some(origin.clone()));
                for app in running.waiting.take() {
                    window::open(&application, &session, &origin, app);
                }
            }
            Err(why) => {
                running.started.set(false);
                running.waiting.take();
                window::refuse(&application, &why);
            }
        }
    });
}

/// Empties the web view's cache. The core sends no `Cache-Control`, so WebKit shows the web build of days ago after an
/// update without asking for the new one: seen in this trial, and in the Python client before (D248).
async fn forget_old_pages(session: &webkit::NetworkSession) {
    let Some(manager) = session.website_data_manager() else {
        return;
    };
    let caches = webkit::WebsiteDataTypes::DISK_CACHE | webkit::WebsiteDataTypes::MEMORY_CACHE;
    let (say, emptied) = tokio::sync::oneshot::channel();
    manager.clear(caches, glib::TimeSpan(0), None::<&gio::Cancellable>, move |outcome| {
        let _ = say.send(outcome);
    });
    if let Ok(Err(error)) = emptied.await {
        eprintln!("trial: the cache of old pages could not be emptied: {error}");
    }
}

/// Ctrl-C and the end of the desktop session stop the program as Quit does.
fn stop_at_signals(application: &adw::Application) {
    const INTERRUPT: i32 = 2;
    const TERMINATE: i32 = 15;
    for signal in [INTERRUPT, TERMINATE] {
        let application = application.clone();
        glib_unix::unix_signal_add_local(signal, move || {
            application.quit();
            glib::ControlFlow::Continue
        });
    }
}

/// The web build: `CLAUDIA_WEB`, else the checkout's.
fn web_build() -> PathBuf {
    std::env::var_os("CLAUDIA_WEB").map_or_else(
        || PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/.output/public")),
        PathBuf::from,
    )
}
