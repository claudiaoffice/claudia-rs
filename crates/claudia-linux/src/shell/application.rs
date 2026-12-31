//! The application: one for each person, which holds the core and every window. A second start hands over to it.

use std::cell::{Cell, OnceCell, RefCell};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use clap::Parser;
use claudia_server::program::{ProgramStop, RunningProgram};
use gtk::{gio, glib};

use super::page::Core;
use super::window::Window;
use crate::app::App;
use crate::command_line::CommandLine;
use crate::phase::{Deed, Event, Phase};
use crate::words::{Failure, Words};

/// The application's name on the session bus, by which a second start finds the first.
const APPLICATION_ID: &str = "de.claudiaoffice.claudia";

/// How long the core may take to close its documents. What it leaves then, the next start recovers, as after a crash.
const LONGEST_STOP: Duration = Duration::from_secs(10);

/// Everything the running program holds.
pub(super) struct Shell {
    application: adw::Application,
    pub(super) words: &'static Words,
    /// The command line the core is started with: the first one.
    line: OnceCell<CommandLine>,
    phase: Cell<Phase>,
    windows: RefCell<Vec<Rc<Window>>>,
    core: RefCell<Option<Core>>,
    stopper: RefCell<Option<ProgramStop>>,
    /// What went wrong last.
    failure: RefCell<Failure>,
    /// Keeps the application running while the core does, also without a window.
    hold: RefCell<Option<gio::ApplicationHoldGuard>>,
}

/// Runs the program until its last window is closed and the core has ended, or hands over to the one that runs.
pub fn run() -> ExitCode {
    log_to_standard_error();
    let application = adw::Application::builder()
        .application_id(APPLICATION_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let shell = Rc::new(Shell {
        application: application.clone(),
        words: Words::for_languages(glib::language_names()),
        line: OnceCell::new(),
        phase: Cell::default(),
        windows: RefCell::default(),
        core: RefCell::default(),
        stopper: RefCell::default(),
        failure: RefCell::new(Failure::Other),
        hold: RefCell::default(),
    });
    application.connect_command_line({
        let shell = Rc::clone(&shell);
        move |_, line| shell.started_with(line)
    });
    shell.quit_when_asked();
    let ended = application.run();
    ExitCode::from(ended.get())
}

impl Shell {
    /// The program was started, for the first time or once more.
    fn started_with(self: &Rc<Self>, given: &gio::ApplicationCommandLine) -> glib::ExitCode {
        match CommandLine::try_parse_from(given.arguments()) {
            Ok(line) => {
                let app = line.app;
                self.line.get_or_init(|| line);
                self.open(app);
                glib::ExitCode::SUCCESS
            }
            Err(told) => {
                // `--help` comes this way too, and is no error.
                if told.use_stderr() {
                    given.printerr_literal(&told.to_string());
                } else {
                    given.print_literal(&told.to_string());
                }
                glib::ExitCode::from(u8::try_from(told.exit_code()).unwrap_or(1))
            }
        }
    }

    fn open(self: &Rc<Self>, app: App) {
        let window = Window::open(self, app);
        self.windows.borrow_mut().push(window);
        self.happened(Event::Asked);
    }

    /// `window` is being closed.
    pub(super) fn closed(self: &Rc<Self>, window: &Rc<Window>) {
        self.windows.borrow_mut().retain(|open| !Rc::ptr_eq(open, window));
        if self.windows.borrow().is_empty() {
            self.happened(Event::NoWindows);
        }
    }

    /// The application the windows are of.
    pub(super) fn application(&self) -> &adw::Application {
        &self.application
    }

    /// Takes in what has happened, and does what follows from it.
    pub(super) fn happened(self: &Rc<Self>, event: Event) {
        // The windows open now: whatever is done below may close one.
        let windows = self.windows.borrow().clone();
        let (phase, deed) = self.phase.get().after(event, !windows.is_empty());
        self.phase.set(phase);
        match deed {
            Deed::Wait => {}
            Deed::Start => {
                for window in windows {
                    window.show_starting();
                }
                self.start();
            }
            Deed::ShowPages => {
                if let Some(core) = &*self.core.borrow() {
                    for window in windows {
                        window.show_page(core);
                    }
                }
            }
            Deed::Stop => self.stop(),
            Deed::SayRefused | Deed::SayEnded => {
                let failure = self.failure.borrow().clone();
                for window in windows {
                    window.show_failure(&failure);
                }
            }
            Deed::Leave => {
                self.hold.take();
            }
        }
    }

    fn start(self: &Rc<Self>) {
        let Some(line) = self.line.get().map(CommandLine::core) else {
            return;
        };
        self.hold.borrow_mut().get_or_insert_with(|| self.application.hold());
        let shell = Rc::clone(self);
        glib::spawn_future_local(async move {
            let running = match RunningProgram::start(line).await {
                Ok(running) => running,
                Err(error) => {
                    tracing::error!(%error, "the core could not start");
                    shell.failure.replace(Failure::of(&error));
                    shell.happened(Event::Refused);
                    return;
                }
            };
            shell.stopper.replace(Some(running.stopper()));
            let core = Core::new(running.address(), running.data_folder(), shell.core.take());
            shell.core.replace(Some(core));
            shell.happened(Event::Started);
            if let Err(error) = running.ended().await {
                tracing::error!(%error, "the core ended");
            }
            shell.failure.replace(Failure::Ended);
            shell.happened(Event::Ended);
        });
    }

    fn stop(self: &Rc<Self>) {
        if let Some(stopper) = self.stopper.take() {
            stopper.stop();
        }
        let shell = Rc::clone(self);
        glib::timeout_add_local_once(LONGEST_STOP, move || {
            if shell.phase.get() == Phase::Stopping && shell.windows.borrow().is_empty() {
                tracing::warn!("the core did not end in time");
                shell.application.quit();
            }
        });
    }

    /// Ctrl+Q, Ctrl-C and the end of the desktop session close every window; the rest follows from that.
    fn quit_when_asked(self: &Rc<Self>) {
        const INTERRUPT: i32 = 2;
        const TERMINATE: i32 = 15;
        let quit = gio::SimpleAction::new("quit", None);
        let shell = Rc::downgrade(self);
        let close_all = move || {
            let windows = shell.upgrade().map(|shell| shell.windows.borrow().clone());
            for window in windows.into_iter().flatten() {
                window.close();
            }
        };
        quit.connect_activate({
            let close_all = close_all.clone();
            move |_, _| close_all()
        });
        self.application.add_action(&quit);
        self.application.set_accels_for_action("app.quit", &["<Control>q"]);
        for signal in [INTERRUPT, TERMINATE] {
            let close_all = close_all.clone();
            glib_unix::unix_signal_add_local(signal, move || {
                close_all();
                glib::ControlFlow::Continue
            });
        }
    }
}

/// Sends the logs to the standard error, which GNOME keeps in the journal.
fn log_to_standard_error() {
    use std::io::IsTerminal;
    // Fails only when logs go somewhere already; they then stay there.
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .with_max_level(tracing::Level::INFO)
        .try_init();
}
