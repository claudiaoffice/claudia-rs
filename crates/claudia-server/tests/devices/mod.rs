//! Devices in one process, headless (the architecture note, "Tests"): each a data folder of its own with the document
//! [`DOCUMENT`], its document hosts and its connections to the others over real sockets on 127.0.0.1, with no browser and
//! no text model. Steps are written by authors of the tests, each a replica of its own that has the document's
//! creating step: into a device's store before it starts, as written while it was offline, or into its running
//! document host from no connection, standing in for typing until Taiga #1044.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use claudia_encrypt::PasswordCost;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use claudia_core::replication::{
    AllowAll, AuthorId, Dot, Key, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica,
};
use claudia_core::storage::{KeptPeople, SealedStep, Store};
use claudia_server::Error;
use claudia_server::connection::wire::OfferedApp;
use claudia_server::connection::{Connections, KeptCounts, ListenerCaps};
use claudia_server::documents::Documents;
use claudia_server::host::{
    AttachedWindow, MainFingerprint, PART_BYTES, PeopleBytes, ShownTextOperation, WindowCharId, WindowEvent,
};
use claudia_server::places::{DeviceAddress, OfferedFile, Places, SendTo};
use claudia_server::program::{DataFolder, DocumentId};
use tokio::net::TcpListener;
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout, timeout_at};

use crate::common::Scratch;

#[path = "../new_document/mod.rs"]
mod new_document;
pub(crate) mod scripted;
pub(crate) mod scripted_place;

/// The document every device has, named by the dot of its creating step (D3161), which [`creating_step`] makes.
pub(crate) const DOCUMENT: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x1),
    counter: 1,
});

/// How long a test waits for devices to agree before it fails, so that a broken build fails rather than hangs. Longer than a
/// catch-up or a first replica takes on a slow disk: each step is flushed on its own, and a device that stores them says
/// nothing meanwhile.
const AGREE_WITHIN: Duration = Duration::from_secs(60);

/// Text for a step so long that catch-up sends no second one in the same part (D3162): a few such steps come in several
/// parts, and need no more flushes of the disk than a few short ones.
pub(crate) fn long_text() -> String {
    "a".repeat(PART_BYTES / 2)
}

/// The creating step of the document, made by Ana, whom every device signs in: the first paragraph break of its text (D3111),
/// so that the steps typed at its head show in a window, in the first paragraph (D3073).
pub(crate) fn creating_step() -> SealedStep {
    let mut replica = Replica::new(OpeningId::from_random(1));
    let first_break = Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: PARAGRAPH_BREAK.to_string(),
    }]);
    SealedStep::seal(
        replica
            .create(crate::signed_in::founding_author(DOCUMENT), 0, first_break, &AllowAll)
            .unwrap(),
    )
}

/// The name of the test that runs, for a folder of its own: tests of one process (`cargo test`) run side by side, each
/// on a thread named after it, as `#[tokio::test]` runs on that thread.
fn this_test() -> String {
    let thread = std::thread::current();
    thread.name().unwrap_or("test").replace("::", "-")
}

/// Someone who writes on a device: a replica of the document of their own.
pub(crate) struct Author {
    replica: Replica,
    author: AuthorId,
}

impl Author {
    /// An author of [`DOCUMENT`] whose steps are named by `opening`.
    pub(crate) fn new(opening: u64) -> Self {
        Self::of(&creating_step(), opening)
    }

    /// An author of the document `creating` creates, whose steps are named by `opening`: who created it, as on one more device of
    /// theirs, since only a user's steps count.
    pub(crate) fn of(creating: &SealedStep, opening: u64) -> Self {
        let mut replica = Replica::new(OpeningId::from_random(opening.into()));
        let creating = creating.unseal().unwrap();
        let author = creating.author;
        replica.receive(creating, &AllowAll).unwrap();
        Self { replica, author }
    }

    /// This author, whose steps say `author` made them, as only a changed claudia would.
    pub(crate) fn by(mut self, author: AuthorId) -> Self {
        self.author = author;
        self
    }

    /// `count` steps that each type `text`, sealed.
    pub(crate) fn types(&mut self, text: &str, count: usize) -> Vec<SealedStep> {
        (0..count)
            .map(|_| {
                let typing = Primitives(vec![Primitive::Insert {
                    sequence: Key::of_document("body"),
                    after: None,
                    text: text.to_owned(),
                }]);
                SealedStep::seal(self.replica.make(self.author, 0, typing, &AllowAll).unwrap())
            })
            .collect()
    }

    /// Takes in `steps`, as when the author has read them.
    pub(crate) fn receives(&mut self, steps: &[SealedStep]) {
        for step in steps {
            self.replica.receive(step.unseal().unwrap(), &AllowAll).unwrap();
        }
    }

    /// A step that types `text` after the character `after`, sealed: made without any lock entry, as by an author
    /// who had seen none.
    pub(crate) fn types_after(&mut self, after: Dot, text: &str) -> SealedStep {
        let typing = Primitives(vec![Primitive::Insert {
            sequence: Key::of_document("body"),
            after: Some(after),
            text: text.to_owned(),
        }]);
        SealedStep::seal(self.replica.make(self.author, 0, typing, &AllowAll).unwrap())
    }
}

/// One device: its data folder, its documents and, while it is connected, its connections.
pub(crate) struct Device {
    scratch: Scratch,
    documents: Arc<Documents>,
    places: Arc<Places>,
    connections: Option<Connections>,
    /// Its person, who accepts every document offered.
    _accepting: JoinSet<()>,
}

impl Device {
    /// A device named `name` whose document holds the creating step and `written`, written while it was offline,
    /// connected: listening on a free port of 127.0.0.1 and dialling `dials`.
    pub(crate) async fn start(name: &str, written: &[SealedStep], dials: &[SocketAddr]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        Self::start_on(name, written, listener, dials)
    }

    /// As [`start`](Self::start), listening on `listener`, so that devices can dial each other.
    pub(crate) fn start_on(name: &str, written: &[SealedStep], listener: TcpListener, dials: &[SocketAddr]) -> Self {
        Self::start_holding(name, written, &[], listener, dials)
    }

    /// As [`start_on`](Self::start_on), its data folder holding a copy of each of `copied` too: the file of a
    /// document of another device, and the document's id.
    pub(crate) fn start_holding(
        name: &str,
        written: &[SealedStep],
        copied: &[(DocumentId, PathBuf)],
        listener: TcpListener,
        dials: &[SocketAddr],
    ) -> Self {
        let scratch = Scratch::new(&format!("{}-{name}", this_test()));
        let mut store = crate::claudia_file::open(scratch.path(), &DOCUMENT.to_string()).unwrap();
        crate::signed_in::add_people(&mut store, DOCUMENT);
        for step in std::iter::once(creating_step()).chain(written.iter().cloned()) {
            store.append(step).unwrap();
        }
        drop(store);
        for (id, file) in copied {
            // As a person copies one, under any name.
            let copy = format!("A copy of {id}.claudia");
            std::fs::copy(file, scratch.path().join("Claudia").join(copy)).unwrap();
        }
        // The task runs on the wall clock: an hour of idle time keeps it from ending a lock session in a test.
        std::fs::write(
            scratch.path().join("settings.toml"),
            "format = 1\n[locks]\nidle = 3600\nlongest = 3600\n",
        )
        .unwrap();
        Self::open(scratch, Some(listener), dials)
    }

    /// A device on the data folder `scratch`, its documents opened, connected: listening on `listener`, if others
    /// can reach it, and dialling `dials`.
    pub(crate) fn open(scratch: Scratch, listener: Option<TcpListener>, dials: &[SocketAddr]) -> Self {
        let documents = Documents::new(DataFolder::lock(scratch.path()).unwrap());
        let documents = Arc::new(documents.with_password_cost(PasswordCost::cheap()));
        let places = Arc::new(Places::open(scratch.path()).unwrap());
        documents.open_all().unwrap();
        let mut device = Self {
            _accepting: scripted::accepting_everything(&places),
            scratch,
            documents,
            places,
            connections: None,
        };
        device.connect_on(listener, dials);
        device
    }

    /// The device's data folder as a kill would leave it now, copied to a folder named after `name`: what it saved of
    /// its live session, and its opening listed as not closed cleanly. Its data folder's lock is left behind.
    pub(crate) fn killed_copy(&self, name: &str) -> Scratch {
        let copy = Scratch::new(&format!("{}-{name}", this_test()));
        copy_folder(self.scratch.path(), copy.path());
        copy
    }

    /// A device started again on `data`, as after a kill, connected: listening on a free port of 127.0.0.1 and
    /// dialling `dials`. Opening its document recovers what the kill left (D3095).
    pub(crate) async fn start_again(data: Scratch, dials: &[SocketAddr]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        Self::open(data, Some(listener), dials)
    }

    /// As [`start_again`](Self::start_again), listening on `listener`, as at the address its places know, and dialling them
    /// only.
    pub(crate) fn start_again_on(data: Scratch, listener: TcpListener) -> Self {
        Self::open(data, Some(listener), &[])
    }

    /// Connects the device again: listening on a free port of 127.0.0.1 and dialling `dials`.
    pub(crate) async fn connect(&mut self, dials: &[SocketAddr]) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        self.connect_on(Some(listener), dials);
    }

    /// Connects the device: the one way tests connect devices of the program (E18.14), as people do it. It sends its
    /// document to each device at `dials`, whose person accepts, so that both are places of each other from then on.
    fn connect_on(&mut self, listener: Option<TcpListener>, dials: &[SocketAddr]) {
        let (documents, places) = (Arc::clone(&self.documents), Arc::clone(&self.places));
        let connections = Connections::start(documents, places, listener, ListenerCaps::default());
        self.connections = Some(connections.unwrap());
        for &address in dials {
            self.dials(address);
        }
    }

    /// Sends its document to the device at `address`, which takes connections already: an offer nobody answers within
    /// seconds is given up, until the person sends it again (D3212).
    pub(crate) fn dials(&self, address: SocketAddr) {
        self.sends_to(DOCUMENT, address);
    }

    /// Sends the document `id` to the device at `address`.
    pub(crate) fn sends_to(&self, id: DocumentId, address: SocketAddr) {
        let address = DeviceAddress::typed(&address.to_string()).unwrap();
        self.offer(id, &SendTo::Address(address));
    }

    fn offer(&self, document: DocumentId, to: &SendTo) {
        let file = OfferedFile {
            name: String::new(),
            app: OfferedApp::Composes,
            size: 0,
        };
        assert!(self.places.send(document, &file, to).unwrap().is_some());
    }

    /// Offers the document `id` to `other`, once it is a place of this device and connected: one that is not back yet after it
    /// started again is not reached, and the offer is given up (D3212).
    async fn offers_to_place(&self, id: DocumentId, other: &Self) {
        let to = other.places.this_device().id;
        let halves = to.0.iter().flat_map(|byte| [byte >> 4, byte & 0xf]);
        let digits: String = halves.filter_map(|half| char::from_digit(half.into(), 16)).collect();
        let mut shown = self.places.shown();
        // Looked for in what is shown, not asked of the places: they change it while they hold their state, and `wait_for`
        // holds what is shown, so that each would wait for the other.
        let online = shown.wait_for(|shown| {
            shown
                .places
                .iter()
                .any(|place| place.id == digits && place.state == "online")
        });
        timeout(AGREE_WITHIN, online).await.unwrap().unwrap();
        self.offer(id, &SendTo::Place(to));
    }

    /// Sends the document `id` to `other`, a place of this device or about to become one, whose person accepts: completes
    /// once `other` fetches it.
    pub(crate) async fn sends(&self, id: DocumentId, other: &Self) {
        self.offers_to_place(id, other).await;
        let fetched = async {
            while !other.documents.here().contains(&id) {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        timeout(AGREE_WITHIN, fetched).await.unwrap();
    }

    /// Sends the document `id` to `other`, a place of this device or about to become one, which can't keep it, and says so.
    pub(crate) async fn sends_in_vain(&self, id: DocumentId, other: &Self) {
        self.offers_to_place(id, other).await;
        let mut shown = other.places.shown();
        let failed = shown.wait_for(|shown| shown.received.iter().any(|received| received.state == "failed"));
        timeout(AGREE_WITHIN, failed).await.unwrap().unwrap();
    }

    /// How many connections the device met and keeps, from now on (D3161).
    pub(crate) fn counts(&self) -> tokio::sync::watch::Receiver<KeptCounts> {
        self.connections.as_ref().unwrap().counts()
    }

    /// Closes every connection of the device, as when its network goes; its document stays open.
    pub(crate) fn disconnect(&mut self) {
        self.connections = None;
    }

    /// A window attached to the device's document.
    pub(crate) async fn window(&self) -> AttachedWindow {
        crate::signed_in::window(&self.documents, DOCUMENT).await.unwrap()
    }

    /// The address the other devices dial.
    pub(crate) fn address(&self) -> SocketAddr {
        self.connections.as_ref().unwrap().address().unwrap()
    }

    /// Creates a new document on the device, as a window does (Taiga #1046), and returns its id and the path of its
    /// file.
    pub(crate) async fn create(&self) -> (DocumentId, PathBuf) {
        self.create_called("").await
    }

    /// As [`create`](Self::create), the document called `name`.
    pub(crate) async fn create_called(&self, name: &str) -> (DocumentId, PathBuf) {
        let names = new_document::new_document("Ana", name);
        let id = self.documents.create(names).await.unwrap().document();
        let file = self.documents.data().open_document(id).unwrap().file();
        (id, file)
    }

    /// A window attached to the document `id`: for one that is being fetched, once a connection caught up (Taiga #1062). It
    /// comes again when a slow disk makes that take longer than a window waits.
    pub(crate) async fn window_on(&self, id: DocumentId) -> AttachedWindow {
        let attached = async {
            loop {
                match crate::signed_in::window(&self.documents, id).await {
                    Err(Error::NoSuchDocument) if self.documents.here().contains(&id) => {}
                    attached => return attached.unwrap(),
                }
            }
        };
        timeout(AGREE_WITHIN, attached).await.unwrap()
    }

    /// The device's documents.
    pub(crate) fn documents(&self) -> &Documents {
        &self.documents
    }

    /// Its places, and the offers.
    pub(crate) fn places(&self) -> &Places {
        &self.places
    }

    /// The device's data folder, which its programs lock.
    pub(crate) fn data(&self) -> &std::path::Path {
        self.scratch.path()
    }

    /// Stops the device, every document closed cleanly: its data folder, to [start it again](Self::start_again) on.
    pub(crate) async fn stopped(mut self) -> Scratch {
        self.connections = None;
        self.documents.stop().await;
        // Its connections' tasks end in a moment, and let go of the documents, which hold the data folder's lock.
        while Arc::strong_count(&self.documents) > 1 {
            tokio::task::yield_now().await;
        }
        self.scratch
    }

    /// Whether the device's data folder holds a folder for the document `id`.
    pub(crate) fn holds(&self, id: DocumentId) -> bool {
        self.scratch.path().join("documents").join(id.to_string()).exists()
    }

    /// Takes `steps` in, as if typed on this device (standing in for Taiga #1044).
    pub(crate) async fn types(&self, steps: &[SealedStep]) {
        self.types_into(DOCUMENT, steps).await;
    }

    /// Takes `steps` in, as if typed on this device into the document `id`.
    pub(crate) async fn types_into(&self, id: DocumentId, steps: &[SealedStep]) {
        let host = self.documents.connect(id).unwrap();
        for step in steps {
            assert!(host.receive(step.clone()).await);
        }
    }

    /// Completes once the device has delivered, and so stored, every one of `steps`.
    pub(crate) async fn has(&self, steps: &[SealedStep]) {
        self.has_in(DOCUMENT, steps).await;
    }

    /// Completes once the device has delivered, and so stored, every one of `steps` of the document `id`. It fails once
    /// none of them came for [`AGREE_WITHIN`], however long all of them take: each is synced to the disk on its own, and
    /// a slow disk takes longer than that for a few hundred.
    pub(crate) async fn has_in(&self, id: DocumentId, steps: &[SealedStep]) {
        let mut lacking: Vec<Dot> = steps.iter().map(|step| step.id).collect();
        let attach = || async { self.window_on(id).await };
        let mut window = attach().await;
        lacking.retain(|&id| !window.version_vector().contains(id));
        let mut until = Instant::now() + AGREE_WITHIN;
        while !lacking.is_empty() {
            let before = lacking.len();
            let event = timeout_at(until, window.next_event()).await.unwrap();
            if let Some(WindowEvent::Text { operations, .. }) = event {
                // A step's id is the dot of the first character it puts in.
                let shown = shown_ids(&operations);
                lacking.retain(|id| !shown.contains(id));
            } else {
                // A window that falls behind a long catch-up is detached (D3081): attached again, it is told what is
                // there.
                window = attach().await;
                lacking.retain(|&id| !window.version_vector().contains(id));
            }
            if lacking.len() < before {
                until = Instant::now() + AGREE_WITHIN;
            }
        }
    }

    /// Adds `people` to the device's document, as made on this device (D3203).
    pub(crate) async fn adds_people(&self, people: PeopleBytes) {
        self.adds_people_to(DOCUMENT, people).await;
    }

    /// Adds `people` to the document `id`, as made on this device (D3203).
    pub(crate) async fn adds_people_to(&self, id: DocumentId, people: PeopleBytes) {
        let host = self.documents.connect(id).unwrap();
        assert_eq!(host.take_people(None, people).await, Some(Ok(())));
    }

    /// The file of the device's document, as [`start_holding`](Self::start_holding) made it. The document's folder is not
    /// opened for it: that writes in the folder, as its document host may be doing.
    pub(crate) fn file(&self) -> PathBuf {
        self.data().join("Claudia").join(format!("{DOCUMENT}.claudia"))
    }

    /// The people records and key slots in the file of the device's document.
    fn kept_people(&self) -> KeptPeople {
        claudia_document_file::read(&self.file()).unwrap().people().unwrap()
    }

    /// How many people records the file of the device's document has.
    pub(crate) fn kept_records(&self) -> usize {
        self.kept_people().records.len()
    }

    /// Completes once the device's document holds just the records and slots of `people`, in whatever order they came.
    pub(crate) async fn has_people(&self, people: &PeopleBytes) {
        let sorted = |mut bytes: Vec<Vec<u8>>| {
            bytes.sort();
            bytes
        };
        let wanted = (sorted(people.records.clone()), sorted(people.key_slots.clone()));
        let waiting = async {
            loop {
                let kept = self.kept_people();
                let records = kept.records.into_iter().map(|record| record.bytes).collect();
                let key_slots = kept.key_slots.into_iter().map(|slot| slot.bytes).collect();
                if (sorted(records), sorted(key_slots)) == wanted {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        timeout(AGREE_WITHIN, waiting).await.unwrap();
    }

    /// Main's fingerprint of the document (D3100).
    pub(crate) async fn main(&self) -> MainFingerprint {
        self.main_of(DOCUMENT).await
    }

    /// Main's fingerprint of the document `id` (D3100).
    pub(crate) async fn main_of(&self, id: DocumentId) -> MainFingerprint {
        self.documents.debug_fingerprint(id).await.unwrap()
    }

    /// Stops the device's document hosts, each closing its store.
    pub(crate) async fn stop(mut self) {
        self.disconnect();
        self.documents.stop().await;
    }
}

/// Copies the folder `from` to `to`, all but a data folder's lock.
fn copy_folder(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            copy_folder(&path, &to.join(entry.file_name()));
        } else if entry.file_name() != "lock" {
            std::fs::copy(&path, to.join(entry.file_name())).unwrap();
        }
    }
}

/// The real ids of every character `operations` put in, paragraph breaks included.
fn shown_ids(operations: &[ShownTextOperation]) -> Vec<Dot> {
    let mut shown = Vec::new();
    for operation in operations {
        match operation {
            ShownTextOperation::Insert { chunk, .. } => {
                if let WindowCharId::Real(first) = chunk.first {
                    shown.extend((0..chunk.text.chars().count()).map(|k| Dot {
                        counter: first.counter + u64::try_from(k).unwrap_or(u64::MAX),
                        ..first
                    }));
                }
            }
            ShownTextOperation::ParagraphBreak { paragraph, .. } => shown.push(*paragraph),
            ShownTextOperation::Delete { .. } => {}
        }
    }
    shown
}
