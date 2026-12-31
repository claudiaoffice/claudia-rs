//! A window: of one app, with the page in it, or with what the client says itself instead.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::glib;
use webkit::prelude::*;

use super::application::Shell;
use super::automation;
use super::page::Core;
use crate::app::App;
use crate::phase::Event;
use crate::words::Failure;

/// The names of what a window shows, one at a time.
const STARTING: &str = "starting";
const FAILURE: &str = "failure";
const PAGE: &str = "page";

/// An open window.
pub(super) struct Window {
    shell: Weak<Shell>,
    app: App,
    frame: adw::ApplicationWindow,
    shown: gtk::Stack,
    failure: adw::StatusPage,
    notes: adw::ToastOverlay,
    view: RefCell<Option<webkit::WebView>>,
    /// Whether the page was there: one that breaks down before would only do so again.
    has_loaded: Cell<bool>,
}

impl Window {
    /// Opens a window of `app`, which says that claudia is starting until it is given a page.
    pub(super) fn open(shell: &Rc<Shell>, app: App) -> Rc<Self> {
        let shown = gtk::Stack::new();
        shown.add_named(&starting(shell.words.starting), Some(STARTING));
        let again = gtk::Button::builder()
            .label(shell.words.try_again)
            .halign(gtk::Align::Center)
            .css_classes(["pill", "suggested-action"])
            .build();
        let failure = adw::StatusPage::builder()
            .icon_name("dialog-warning-symbolic")
            .child(&again)
            .build();
        shown.add_named(&failure, Some(FAILURE));
        let notes = adw::ToastOverlay::new();
        notes.set_child(Some(&shown));
        let content = adw::ToolbarView::new();
        content.add_top_bar(&adw::HeaderBar::new());
        content.set_content(Some(&notes));
        let frame = adw::ApplicationWindow::builder()
            .application(shell.application())
            .title(app.title())
            .default_width(1200)
            .default_height(800)
            .content(&content)
            .build();
        frame.connect_map(move |frame| belongs_to(frame, app));
        let open = Rc::new(Self {
            shell: Rc::downgrade(shell),
            app,
            frame,
            shown,
            failure,
            notes,
            view: RefCell::default(),
            has_loaded: Cell::new(false),
        });
        again.connect_clicked({
            let open = Rc::downgrade(&open);
            move |_| {
                if let Some((open, shell)) = with_shell(&open) {
                    open.show_starting();
                    shell.happened(Event::Asked);
                }
            }
        });
        open.frame.connect_close_request({
            let open = Rc::downgrade(&open);
            move |_| {
                if let Some((open, shell)) = with_shell(&open) {
                    shell.closed(&open);
                }
                glib::Propagation::Proceed
            }
        });
        open.frame.present();
        open
    }

    /// Closes it, as the person does.
    pub(super) fn close(&self) {
        self.frame.close();
    }

    /// Says that claudia is starting.
    pub(super) fn show_starting(&self) {
        self.shown.set_visible_child_name(STARTING);
    }

    /// Says what went wrong, and offers to try again.
    pub(super) fn show_failure(&self, failure: &Failure) {
        self.let_go_of_page();
        if let Some(shell) = self.shell.upgrade() {
            let (heading, words) = shell.words.failure(failure);
            self.failure.set_title(heading);
            // The words may name a folder, and are read as markup.
            self.failure.set_description(Some(&glib::markup_escape_text(&words)));
        }
        self.frame.set_title(Some(self.app.title()));
        self.shown.set_visible_child_name(FAILURE);
    }

    /// Shows the front page of the core, unless a page is shown already.
    pub(super) fn show_page(self: &Rc<Self>, core: &Core) {
        if self.view.borrow().is_some() {
            return;
        }
        let view = automation::offered(|| core.view(self.app));
        self.has_loaded.set(false);
        view.connect_load_changed({
            let open = Rc::downgrade(self);
            move |view, event| {
                if let Some(open) = open.upgrade().filter(|_| event == webkit::LoadEvent::Finished) {
                    open.has_loaded.set(true);
                    open.shown.set_visible_child_name(PAGE);
                    view.grab_focus();
                }
            }
        });
        view.connect_title_notify({
            let open = Rc::downgrade(self);
            move |view| {
                if let Some(open) = open.upgrade() {
                    open.frame
                        .set_title(Some(open.app.window_title(view.title().as_deref())));
                }
            }
        });
        view.connect_web_process_terminated({
            let open = Rc::downgrade(self);
            move |_, _| {
                if let Some(open) = open.upgrade() {
                    open.page_broke();
                }
            }
        });
        self.shown.add_named(&view, Some(PAGE));
        self.view.replace(Some(view));
    }

    /// The process of the page ended: it is shown anew, unless it never showed anything.
    fn page_broke(self: &Rc<Self>) {
        tracing::warn!("the page's process ended");
        if !self.has_loaded.get() {
            self.show_failure(&Failure::PageBroke);
            return;
        }
        self.show_starting();
        self.let_go_of_page();
        if let Some(shell) = self.shell.upgrade() {
            let note = adw::Toast::builder()
                .title(shell.words.page_shown_anew)
                .timeout(0)
                .build();
            self.notes.add_toast(note);
            shell.happened(Event::Asked);
        }
    }

    fn let_go_of_page(&self) {
        if let Some(view) = self.view.take() {
            self.shown.remove(&view);
        }
    }
}

fn with_shell(window: &Weak<Window>) -> Option<(Rc<Window>, Rc<Shell>)> {
    let window = window.upgrade()?;
    let shell = window.shell.upgrade()?;
    Some((window, shell))
}

fn starting(words: &str) -> adw::StatusPage {
    let turning = gtk::Spinner::builder()
        .spinning(true)
        .width_request(32)
        .height_request(32)
        .halign(gtk::Align::Center)
        .build();
    adw::StatusPage::builder().title(words).child(&turning).build()
}

/// Says to GNOME that `window` is of `app`, so that it gets that app's icon. GTK would say the program's own id for each
/// window; X11 has no way to say it, so there all three apps share one icon.
fn belongs_to(window: &adw::ApplicationWindow, app: App) {
    if let Some(toplevel) = window.surface().and_downcast_ref::<gdk4_wayland::WaylandToplevel>() {
        toplevel.set_application_id(app.window_id());
    }
}
