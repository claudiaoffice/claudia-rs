//! Ana's device, as the lock sessions' tests drive it: her document host over the document's file, its clock in whole
//! seconds, and Ben's replica, which takes in everything her device made, in the order made, as a connection would.
//! The tests find characters by Ben's text, since his replica names every one of them by its dot.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::path::PathBuf;

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, Key, LockEntry, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica, Step,
};
use claudia_core::storage::{SealedStep, Store};
use claudia_document_file::JsonLinesStore;
use claudia_exchange::PageSetup;
use claudia_server::Error;
use claudia_server::host::{
    DocumentHost, EditDone, EditRefusal, HostNow, HostOutput, MadeHere, RequestToken, ShownText, TextEdit, Welcome,
    WindowCharId, WindowEvent, WindowId,
};
use claudia_server::program::{DocumentFolder, Settings};

use crate::common::Scratch;

/// The token of a window's request, where the test does not look at it.
pub(crate) fn token() -> RequestToken {
    RequestToken("1".to_owned())
}

/// Ben's opening.
pub(crate) const BEN: OpeningId = OpeningId::from_random(0xbe11);
const HIM: AuthorId = AuthorId(2);

/// The text the windows type in, as the document host names it.
pub(crate) fn text_key() -> Key {
    Key::of_document("body")
}

/// Ana's device and Ben's replica of the document.
pub(crate) struct Device {
    scratch: Scratch,
    host: Option<DocumentHost<JsonLinesStore>>,
    pub(crate) ben: Replica,
    /// The device's clock, in whole seconds.
    pub(crate) now: u64,
}

impl Device {
    /// Ana's device with a document of `paragraphs`, made by Ben, whose replica has it; 3 words of radius, idle 2 s,
    /// longest 10 s, as the scenarios say (`one-device.feature`).
    pub(crate) fn new(test: &str, paragraphs: &[&str]) -> Self {
        let scratch = Scratch::new(&format!("lock-sessions-{test}"));
        let ben = document(paragraphs);
        let folder = document_folder(scratch.path()).unwrap();
        let mut file = Replica::open(
            OpeningId::from_random(1),
            open(folder.file(), folder.session()),
            &AllowAll,
        )
        .unwrap();
        for step in ben.history().steps() {
            file.receive(step.clone(), &AllowAll).unwrap();
        }
        drop(file);
        let mut device = Self {
            scratch,
            host: None,
            ben,
            now: 100,
        };
        assert_eq!(device.start_again(), [], "a new document has nothing to recover");
        device
    }

    /// Ana's device starts (again): it opens the document, which recovers the openings not closed cleanly (D3095);
    /// what recovering made goes to Ben, as events.
    pub(crate) fn start_again(&mut self) -> Vec<Event> {
        assert!(self.host.is_none(), "the device was stopped or killed");
        let folder = document_folder(self.scratch.path()).unwrap();
        let settings = settings(&self.scratch);
        let (host, output) = crate::signed_in::open_host("Ana", folder, &settings, self.time(), |folder| {
            Ok(open(folder.file(), folder.session()))
        })
        .unwrap();
        self.host = Some(host);
        self.take(output)
    }

    /// The saved session in the document's folder, as the store reads it, while the device is stopped or killed.
    pub(crate) fn saved_session(&self) -> Option<Vec<u8>> {
        assert!(self.host.is_none(), "the device was stopped or killed");
        let folder = document_folder(self.scratch.path()).unwrap();
        anas_store(&folder).session().unwrap()
    }

    /// The document's file, which a person may copy, and put back later.
    pub(crate) fn file(&self) -> PathBuf {
        document_folder(self.scratch.path()).unwrap().file()
    }

    /// Puts `sealed` in place of the saved session, as a version of another format left it, while the device is
    /// stopped or killed.
    pub(crate) fn save_session(&self, sealed: &[u8]) {
        assert!(self.host.is_none(), "the device was stopped or killed");
        let folder = document_folder(self.scratch.path()).unwrap();
        anas_store(&folder).save_session(sealed).unwrap();
    }

    /// The id of the running opening.
    pub(crate) fn opening(&self) -> OpeningId {
        let listed = self.not_closed_cleanly();
        *listed.last().expect("the running opening is listed last")
    }

    pub(crate) fn host(&mut self) -> &mut DocumentHost<JsonLinesStore> {
        self.host.as_mut().expect("the device runs")
    }

    fn time(&self) -> HostNow {
        HostNow { wall_seconds: self.now }
    }

    pub(crate) fn attach(&mut self) -> WindowId {
        self.attach_shown().0
    }

    /// A window attached now, and the text it is shown.
    pub(crate) fn attach_shown(&mut self) -> (WindowId, ShownText) {
        let now = self.time();
        let (attached, output) = self.host().attach(now).unwrap();
        assert_eq!(output, HostOutput::default(), "attaching changes nothing");
        (attached.window, attached.welcome.text)
    }

    /// A window attached now, and its welcome.
    pub(crate) fn attach_welcome(&mut self) -> (WindowId, Welcome) {
        let now = self.time();
        let (attached, output) = self.host().attach(now).unwrap();
        assert_eq!(output, HostOutput::default(), "attaching changes nothing");
        (attached.window, attached.welcome)
    }

    /// `edit` of `window` now; what the device made goes to Ben.
    pub(crate) fn edit(&mut self, window: WindowId, edit: TextEdit) -> (Result<EditDone, EditRefusal>, Vec<Event>) {
        self.edit_for(window, token(), edit)
    }

    /// `edit` of `window` now, for its request `token`.
    pub(crate) fn edit_for(
        &mut self,
        window: WindowId,
        token: RequestToken,
        edit: TextEdit,
    ) -> (Result<EditDone, EditRefusal>, Vec<Event>) {
        let now = self.time();
        let (done, output) = self.host().replace_text(window, token, edit, now);
        (done, self.take(output))
    }

    /// The text `window` is shown now, its live session ended first; what ending it made, as events.
    pub(crate) fn shown_text_now(&mut self, window: WindowId) -> (Option<ShownText>, Vec<Event>) {
        let now = self.time();
        let (text, output) = self.host().shown_text_now(window, now);
        (text, self.take(output))
    }

    /// `text` typed by `window` after `after`; panics if refused.
    pub(crate) fn type_after(
        &mut self,
        window: WindowId,
        after: Option<WindowCharId>,
        text: &str,
    ) -> Option<WindowCharId> {
        let edit = TextEdit {
            after,
            remove: None,
            text: text.replace('¶', &PARAGRAPH_BREAK.to_string()),
        };
        self.edit(window, edit).0.expect("the edit is made").caret
    }

    /// `window` makes `page` the document's page, for its request `token`.
    pub(crate) fn set_page(
        &mut self,
        window: WindowId,
        token: RequestToken,
        page: &PageSetup,
    ) -> (Result<(), EditRefusal>, Vec<Event>) {
        let now = self.time();
        let (done, output) = self.host().set_page(window, token, page, now);
        (done, self.take(output))
    }

    pub(crate) fn look(&mut self, window: WindowId, at: Option<WindowCharId>) -> Vec<Event> {
        let now = self.time();
        let output = self.host().look(window, at, now);
        self.take(output)
    }

    /// `window`'s selection is now `selection` (protocol 4's `presence`).
    pub(crate) fn select(&mut self, window: WindowId, selection: Option<(WindowCharId, WindowCharId)>) -> Vec<Event> {
        let now = self.time();
        let output = self.host().select(window, selection, now);
        self.take(output)
    }

    pub(crate) fn detach(&mut self, window: WindowId) -> Vec<Event> {
        let now = self.time();
        let output = self.host().detach(window, now);
        self.take(output)
    }

    pub(crate) fn undo(&mut self, window: WindowId) -> Vec<Event> {
        let now = self.time();
        let output = self.host().undo(window, now);
        self.take(output)
    }

    /// The clock moves on to `now`, and the document host is told.
    pub(crate) fn tick(&mut self, now: u64) -> Vec<Event> {
        self.now = now;
        let now = self.time();
        let output = self.host().tick(now);
        self.take(output)
    }

    pub(crate) fn device_apart(&mut self) -> Vec<Event> {
        let now = self.time();
        let output = self.host().device_apart(now);
        self.take(output)
    }

    /// Ana's device takes in `entry` from another device.
    pub(crate) fn receive_lock(&mut self, entry: &LockEntry) -> Vec<Event> {
        let now = self.time();
        let output = self.host().receive_lock(entry, now);
        self.take(output)
    }

    /// Ana's device takes in `step` from another device, which also settles whether its live session's claim lost
    /// (D3094, D3102).
    pub(crate) fn receive_step(&mut self, step: &Step<Primitives>) -> Vec<Event> {
        let now = self.time();
        let output = self
            .host()
            .receive(None, &SealedStep::seal(step), now)
            .unwrap_or_default();
        self.take(output)
    }

    /// When the document host is to be ticked next.
    pub(crate) fn deadline(&self) -> Option<u64> {
        self.host
            .as_ref()
            .and_then(DocumentHost::deadline)
            .map(|deadline| deadline.wall_seconds)
    }

    /// Ben takes in what Ana's device made, each item in the order made; the events and the items, for the test.
    fn take(&mut self, output: HostOutput) -> Vec<Event> {
        let mut events: Vec<Event> = output
            .windows
            .into_iter()
            .map(|(window, event)| Event::Window(window, event))
            .collect();
        for made in output.made {
            match &made {
                MadeHere::Step(step) => {
                    self.ben.receive(step.clone(), &AllowAll).unwrap();
                }
                MadeHere::Lock(entry) => {
                    self.ben.receive_lock(entry.clone(), &AllowAll).unwrap();
                }
            }
            events.push(Event::Made(made));
        }
        events
    }

    /// The dot of the last character of `words` in Ben's main text, where it stands once.
    pub(crate) fn after(&self, words: &str) -> WindowCharId {
        let characters = self.ben.content().text(&text_key()).unwrap();
        let text = characters.text();
        assert_eq!(text.matches(words).count(), 1, "{words:?} stands once in {text:?}");
        let byte = text.find(words).unwrap() + words.len();
        let at = text[..byte].chars().count();
        WindowCharId::Real(characters.id_at(at - 1).unwrap())
    }

    /// Ben's main text, with `¶` for a paragraph break and the first one left out.
    pub(crate) fn ben_text(&self) -> String {
        let text = self
            .ben
            .content()
            .text(&text_key())
            .map_or_else(String::new, claudia_core::replication::Sequence::text);
        text.replace(PARAGRAPH_BREAK, "¶").trim_start_matches('¶').to_owned()
    }

    /// The claims that hold on main at Ben's.
    pub(crate) fn ben_claims(&self) -> Vec<Dot> {
        self.ben.claims(&Branch::Main).iter().map(|claim| claim.id).collect()
    }

    /// The device is killed: its document host is gone without closing.
    pub(crate) fn kill(&mut self) {
        // A drop is a kill only while neither `DocumentHost` nor `JsonLinesStore` has a `Drop` that writes.
        drop(self.host.take());
    }

    /// The device closes its document host cleanly.
    /// The device closes its document host cleanly; what closing made, as events.
    pub(crate) fn close(&mut self) -> Vec<Event> {
        let now = self.time();
        let closed = self.host.take().expect("the device runs").close(now);
        assert!(!closed.store_failed, "the file store works");
        self.take(closed.output)
    }

    /// What the next opening of the document reads, once it recovered the openings not closed cleanly (D3074): main's
    /// text, as [`Device::ben_text`] gives it.
    pub(crate) fn recovered_text(&self) -> String {
        let folder = document_folder(self.scratch.path()).unwrap();
        let crashed = folder.not_closed_cleanly();
        let mut replica = Replica::open(folder.opening(), anas_store(&folder), &AllowAll).unwrap();
        replica.recover(&crashed, self.now, &AllowAll).unwrap();
        let text = replica
            .content()
            .text(&text_key())
            .map_or_else(String::new, claudia_core::replication::Sequence::text);
        text.replace(PARAGRAPH_BREAK, "¶").trim_start_matches('¶').to_owned()
    }

    /// That the last opening crashed is no longer known, and the saved session goes, while the device is stopped or killed.
    pub(crate) fn forget_the_crash(&self) {
        let mut folder = document_folder(self.scratch.path()).unwrap();
        let crashed = folder.not_closed_cleanly();
        folder.close_openings(&crashed).unwrap();
        anas_store(&folder).clear_session().unwrap();
    }

    /// The openings of the document not closed cleanly.
    pub(crate) fn not_closed_cleanly(&self) -> Vec<OpeningId> {
        document_folder(self.scratch.path()).unwrap().not_closed_cleanly()
    }
}

/// What a call to Ana's device gave: an event for a window, or a step or lock entry made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Event {
    Window(WindowId, WindowEvent),
    Made(MadeHere),
}

/// The events for `window` among `events`, but its text events, its previews and the lines of the history, which the
/// tests of the text events, of the previews and of the history look at.
pub(crate) fn told(events: &[Event], window: WindowId) -> Vec<WindowEvent> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Window(to, event) if *to == window => Some(event.clone()),
            _ => None,
        })
        .filter(|event| {
            !matches!(
                event,
                WindowEvent::Text { .. }
                    | WindowEvent::StepsListed { .. }
                    | WindowEvent::Held(_)
                    | WindowEvent::People(_)
                    | WindowEvent::Previews(_)
            )
        })
        .collect()
}

/// The lock entries among `events`, in the order made.
pub(crate) fn locks(events: &[Event]) -> Vec<LockEntry> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Made(MadeHere::Lock(entry)) => Some(entry.clone()),
            _ => None,
        })
        .collect()
}

/// Ben's replica of a document he made, holding `paragraphs`.
fn document(paragraphs: &[&str]) -> Replica {
    let mut ben = Replica::new(BEN);
    let insert = |after: Option<Dot>, text: String| {
        Primitives(vec![Primitive::Insert {
            sequence: text_key(),
            after,
            text,
        }])
    };
    let created = ben
        .create(HIM, 0, insert(None, PARAGRAPH_BREAK.to_string()), &AllowAll)
        .unwrap()
        .id;
    let text = paragraphs.join(&PARAGRAPH_BREAK.to_string());
    if !text.is_empty() {
        ben.make(HIM, 0, insert(Some(created), text), &AllowAll).unwrap();
    }
    ben
}

/// The document's folder in `scratch`, and its file beside it, opened for a new opening.
pub(super) fn document_folder(scratch: &std::path::Path) -> Result<DocumentFolder, Error> {
    DocumentFolder::open(scratch.join("document"), scratch.join("Letter.claudia"))
}

/// The store of the document in `folder`, for Ana, whose device it is.
fn anas_store(folder: &DocumentFolder) -> JsonLinesStore {
    let mut store = open(folder.file(), folder.session());
    store.use_session_of(crate::signed_in::author_called("Ana")).unwrap();
    store
}

fn open(file: PathBuf, session: PathBuf) -> JsonLinesStore {
    if !file.exists() {
        // No program finds it: which document it says it is does not matter.
        let some = claudia_core::replication::Dot {
            opening: claudia_core::replication::OpeningId::from_random(1),
            counter: 1,
        };
        JsonLinesStore::make(&file, some).unwrap();
    }
    JsonLinesStore::open(file, session)
        .map_err(|error| Error::Document(Box::new(error)))
        .unwrap()
}

/// The scenarios' settings: 3 words of radius, idle 2 s, longest 10 s.
fn settings(scratch: &Scratch) -> Settings {
    let data = scratch.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(
        data.join("settings.toml"),
        "format = 1\n[locks]\nidle = 2\nlongest = 10\nradius = 3\n",
    )
    .unwrap();
    Settings::load(&data).unwrap()
}
