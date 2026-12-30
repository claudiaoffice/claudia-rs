//! Ana's and Ben's devices in one test, each a document host over its own document folder, and the link between them
//! driven by hand, as a connection would drive it: the first haves, catch-up both ways, caught up, the live events,
//! and the link going. Each device has one window, whose events the test reads. Both clocks are one, in whole
//! seconds.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::hash::{DefaultHasher, Hash, Hasher};

use claudia_core::replication::{
    AllowAll, AuthorId, Dot, Key, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica, Step,
};
use claudia_core::storage::SealedStep;
use claudia_document_file::JsonLinesStore;
use claudia_encrypt::DeviceId;
use claudia_exchange::PageSetup;
use claudia_server::Error;
use claudia_server::host::{
    CatchUpPart, ConnectionEvent, ConnectionKey, DocumentHost, Have, HostNow, HostOutput, RequestToken, ShownText,
    TextEdit, ToPeer, WindowCharId, WindowEvent, WindowId,
};
use claudia_server::program::{AuthorPlace, DocumentFolder, Met, Settings};

use crate::common::Scratch;

/// A connection to a device that is none of the two.
pub(crate) const SOMEBODY: ToPeer = ToPeer {
    device: DeviceId([3; 32]),
    replaces_one: false,
};

/// Which of the two devices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Who {
    Ana,
    Ben,
}

/// One device: its document host, its window and what the window was told, and its end of the link.
pub(crate) struct Side {
    scratch: Scratch,
    /// By what other devices know this one.
    pub(crate) device: DeviceId,
    /// What the device's user is called.
    name: &'static str,
    host: Option<DocumentHost<JsonLinesStore>>,
    pub(crate) window: WindowId,
    /// What the window was told, but its text, held words, people and previews.
    pub(crate) told: Vec<WindowEvent>,
    /// This end of the link, while it is up.
    link: Option<ConnectionKey>,
}

/// The two devices, and whether the link between them is up.
pub(crate) struct Pair {
    pub(crate) ana: Side,
    pub(crate) ben: Side,
    /// The clock of both, in whole seconds.
    pub(crate) now: u64,
    /// Whether the link, as it comes up, is kept in place of an earlier connection (D3161).
    pub(crate) link_replaces_one: bool,
}

impl Pair {
    /// Two devices with a document of `paragraphs`, made elsewhere and copied to both, never linked yet: neither has
    /// met the other.
    pub(crate) fn new(test: &str, paragraphs: &[&str]) -> Self {
        let made = document(paragraphs);
        let now = 100;
        let ana = Side::new(&format!("offline-{test}-ana"), "Ana", &made, now);
        let ben = Side::new(&format!("offline-{test}-ben"), "Ben", &made, now);
        Self {
            ana,
            ben,
            now,
            link_replaces_one: false,
        }
    }

    /// Two devices as [`Pair::new`] gives them, linked once and unlinked again: each has met the other.
    pub(crate) fn met(test: &str, paragraphs: &[&str]) -> Self {
        let mut pair = Self::new(test, paragraphs);
        pair.link();
        pair.unlink();
        pair
    }

    /// Someone types `typed` right after `words` in a document of `paragraphs`, and goes on typing, while Ben copies the file:
    /// his device opens the copy, as the program opens a file that came from elsewhere (D3226), and Ana's has the document
    /// without the claim. Who typed is on neither device.
    pub(crate) fn copied_while_someone_typed(test: &str, paragraphs: &[&str], words: &str, typed: &str) -> Self {
        let mut pair = Self::new(test, paragraphs);
        let made = document(paragraphs);
        let mut typist = Side::new(&format!("offline-{test}-typist"), "Cleo", &made, pair.now);
        let edit = TextEdit {
            after: Some(typist.after(words, pair.time())),
            remove: None,
            text: typed.to_owned(),
        };
        let (window, now) = (typist.window, pair.time());
        let (done, _) = typist
            .host()
            .replace_text(window, RequestToken("1".to_owned()), edit, now);
        assert!(done.is_ok(), "{done:?}");
        pair.ben.opens_a_copy(&typist.scratch, pair.now);
        pair
    }

    /// Ben's device, which had nothing of the document, opens a copy of Ana's file as it is now.
    pub(crate) fn ben_copies_anas_file(&mut self) {
        self.ben.opens_a_copy(&self.ana.scratch, self.now);
    }

    pub(crate) fn side(&mut self, who: Who) -> &mut Side {
        match who {
            Who::Ana => &mut self.ana,
            Who::Ben => &mut self.ben,
        }
    }

    pub(crate) fn time(&self) -> HostNow {
        HostNow { wall_seconds: self.now }
    }

    /// The link comes up: each end attaches, sends its first have, catches the other up in parts, steps then lock
    /// entries, and says caught up; Ben's caught up reaches Ana first.
    pub(crate) fn link(&mut self) {
        self.link_until_caught_up();
        self.caught_up_received(Who::Ana);
        self.caught_up_received(Who::Ben);
    }

    /// The link comes up as [`Pair::link`] has it, up to the caught ups, which the test sends.
    pub(crate) fn link_until_caught_up(&mut self) {
        let haves = self.attach_link();
        self.catch_up_both(&haves);
    }

    /// The link comes up as [`Pair::link`] has it, up to the two first haves, Ana's and Ben's, which it returns.
    pub(crate) fn attach_link(&mut self) -> (Have, Have) {
        let now = self.time();
        let (to_ben, to_ana) = [self.ben.device, self.ana.device]
            .map(|device| ToPeer {
                device,
                replaces_one: self.link_replaces_one,
            })
            .into();
        let (ana_key, ana_have, ana_output) = self.ana.host().attach_connection(to_ben, now);
        self.route(Who::Ana, ana_output);
        let (ben_key, ben_have, ben_output) = self.ben.host().attach_connection(to_ana, now);
        self.route(Who::Ben, ben_output);
        self.ana.link = Some(ana_key);
        self.ben.link = Some(ben_key);
        self.ana.host().keep_first_have(ana_key, ben_have.clone());
        self.ben.host().keep_first_have(ben_key, ana_have.clone());
        (ana_have, ben_have)
    }

    /// Ana's end of the link catches Ben up, whose first have is `bens`, and nothing comes to her.
    pub(crate) fn catch_up_ben(&mut self, bens: &Have) {
        self.catch_up(Who::Ana, bens);
    }

    /// Each end of the link, attached with the first haves Ana's and Ben's, catches the other up.
    pub(crate) fn catch_up_both(&mut self, (ana_have, ben_have): &(Have, Have)) {
        self.catch_up(Who::Ana, ben_have);
        self.catch_up(Who::Ben, ana_have);
    }

    /// `who`'s end of one more connection to the other of the two attaches, whose other end has `theirs`. It is not the link:
    /// nothing is sent on it.
    pub(crate) fn attach_another(&mut self, who: Who, theirs: Have) -> ConnectionKey {
        let device = self.side(other(who)).device;
        self.attach_to(who, device, theirs)
    }

    /// As [`Pair::attach_another`], to `device`, maybe one that is none of the two.
    pub(crate) fn attach_to(&mut self, who: Who, device: DeviceId, theirs: Have) -> ConnectionKey {
        let to = ToPeer {
            device,
            replaces_one: false,
        };
        let now = self.time();
        let (key, _, output) = self.side(who).host().attach_connection(to, now);
        self.route(who, output);
        self.side(who).host().keep_first_have(key, theirs);
        key
    }

    /// The caught up of the other end of `connection`, one of `who`'s, comes.
    pub(crate) fn caught_up_on(&mut self, who: Who, connection: ConnectionKey) {
        let now = self.time();
        let output = self.side(who).host().caught_up_received(connection, now);
        self.route(who, output);
    }

    /// Each end subscribes the link to presence and previews, as a connection does once caught up (D3162), and the
    /// other takes in what it is sent first: the presence that names its author.
    pub(crate) fn share_presence(&mut self) {
        let now = self.time();
        for who in [Who::Ana, Who::Ben] {
            let key = self.side(who).link.unwrap();
            let places = self.side(who).host().subscribe_places(key, now);
            for place in places {
                self.deliver(other(who), ConnectionEvent::Place(place), now);
            }
        }
    }

    /// `who` catches the other up from `theirs`, the other's first have: steps in parts, then lock entries.
    fn catch_up(&mut self, who: Who, theirs: &Have) {
        let now = self.time();
        let key = self.side(who).link.unwrap();
        let mut sent = 0;
        loop {
            let part = self.side(who).host().catch_up(key, theirs, sent).unwrap();
            let (steps, last) = match part {
                CatchUpPart::Steps(steps) => (steps, false),
                CatchUpPart::LastSteps(steps) => (steps, true),
            };
            sent += steps.len();
            for step in steps {
                self.deliver(other(who), ConnectionEvent::Steps(vec![step]), now);
            }
            if last {
                break;
            }
        }
        let (parts, acknowledgements) = self.side(who).host().lock_catch_up(theirs).unwrap();
        for part in parts {
            self.deliver(other(who), ConnectionEvent::Locks(part), now);
        }
        for acknowledgement in acknowledgements {
            self.deliver(other(who), ConnectionEvent::Acknowledgement(acknowledgement), now);
        }
    }

    /// The other end's caught up reaches `who`.
    pub(crate) fn caught_up_received(&mut self, who: Who) {
        let key = self.side(who).link.unwrap();
        self.caught_up_on(who, key);
    }

    /// The link goes: each end detaches it, and its window is told.
    pub(crate) fn unlink(&mut self) {
        for who in [Who::Ana, Who::Ben] {
            let side = self.side(who);
            if let Some(key) = side.link.take() {
                let detached = side.host().detach_connection(key);
                side.keep_told(detached.windows);
            }
        }
    }

    /// `event`, sent by the other end, taken in by `who` at `now`.
    fn deliver(&mut self, who: Who, event: ConnectionEvent, now: HostNow) {
        let side = self.side(who);
        let Some(key) = side.link else {
            return;
        };
        let output = match event {
            ConnectionEvent::Steps(steps) => {
                let mut all = HostOutput::default();
                for step in steps {
                    let output = side.host().receive(Some(key), &step, now).unwrap();
                    all.windows.extend(output.windows);
                    all.connections.extend(output.connections);
                }
                all
            }
            ConnectionEvent::Locks(locks) => side.host().receive_locks(Some(key), &locks, now).unwrap(),
            ConnectionEvent::Acknowledgement(acknowledgement) => HostOutput {
                connections: side.host().receive_acknowledgement(key, acknowledgement),
                ..HostOutput::default()
            },
            ConnectionEvent::People(people) => side.host().take_people(Some(key), people, now).unwrap(),
            ConnectionEvent::Place(place) => side.host().peer_place(key, &place, now),
            ConnectionEvent::AskAnew(_) => HostOutput::default(),
        };
        self.route(who, output);
    }

    /// What `who`'s document host gave: its window's events kept, its connection's events taken in by the other
    /// while the link is up.
    fn route(&mut self, who: Who, output: HostOutput) {
        let now = self.time();
        let side = self.side(who);
        side.keep_told(output.windows);
        let link = side.link;
        for (key, event) in output.connections {
            if Some(key) == link {
                self.deliver(other(who), event, now);
            }
        }
    }

    /// `who` types `text` right after `words` in their window, and the session ends at the idle time.
    pub(crate) fn types_after(&mut self, who: Who, words: &str, text: &str) {
        self.types_live(who, words, text);
        self.tick(3);
    }

    /// `who` takes `text` away again, which stands right after `words`.
    pub(crate) fn removes_after(&mut self, who: Who, words: &str, text: &str) {
        let now = self.time();
        let side = self.side(who);
        let first = side.after(&format!("{words}{}", &text[..1]), now);
        let last = side.after(&format!("{words}{text}"), now);
        let edit = TextEdit {
            after: None,
            remove: Some((first, last)),
            text: String::new(),
        };
        let window = side.window;
        let (done, output) = side
            .host()
            .replace_text(window, RequestToken("1".to_owned()), edit, now);
        assert!(done.is_ok(), "{done:?}");
        self.route(who, output);
        self.tick(3);
    }

    /// `who` makes `page` the document's page in their window.
    pub(crate) fn sets_page(&mut self, who: Who, page: &PageSetup) {
        let now = self.time();
        let side = self.side(who);
        let window = side.window;
        let (done, output) = side.host().set_page(window, RequestToken("1".to_owned()), page, now);
        assert_eq!(done, Ok(()));
        self.route(who, output);
    }

    /// `step`, made by a changed claudia on some third device, comes to both.
    pub(crate) fn comes_to_both(&mut self, step: &Step<Primitives>) {
        for who in [Who::Ana, Who::Ben] {
            self.comes_to(who, step);
        }
    }

    /// `step`, made by a changed claudia on some third device, comes to `who`.
    pub(crate) fn comes_to(&mut self, who: Who, step: &Step<Primitives>) {
        let (now, sealed) = (self.time(), SealedStep::seal(step));
        let output = self.side(who).host().receive(None, &sealed, now).unwrap();
        self.route(who, output);
    }

    /// `who` types `text` right after `words` in their window, in a lock session that stays live.
    pub(crate) fn types_live(&mut self, who: Who, words: &str, text: &str) {
        let now = self.time();
        let side = self.side(who);
        let after = side.after(words, now);
        let edit = TextEdit {
            after: Some(after),
            remove: None,
            text: text.to_owned(),
        };
        let window = side.window;
        let (done, output) = side
            .host()
            .replace_text(window, RequestToken("1".to_owned()), edit, now);
        assert!(done.is_ok(), "{done:?}");
        self.route(who, output);
    }

    /// The clock moves on by `seconds`, and both devices are told.
    pub(crate) fn tick(&mut self, seconds: u64) {
        self.now += seconds;
        let now = self.time();
        for who in [Who::Ana, Who::Ben] {
            let output = self.side(who).host().tick(now);
            self.route(who, output);
        }
    }

    /// The grace is over on `who`'s device: it goes apart if it still waits to.
    pub(crate) fn grace_over(&mut self, who: Who) {
        let now = self.time();
        let output = self.side(who).host().grace_over(now);
        self.route(who, output);
    }

    /// `who` removed the last place that has the document, which goes on without the others.
    pub(crate) fn no_place_left(&mut self, who: Who) {
        assert!(self.asks_no_place_left(who));
    }

    /// `who`'s document host is told that no place is left: whether it is done.
    pub(crate) fn asks_no_place_left(&mut self, who: Who) -> bool {
        let now = self.time();
        let (done, output) = self.side(who).host().no_place_left(now);
        self.route(who, output);
        done
    }

    /// The text `who`'s window shows, with `¶` between paragraphs.
    pub(crate) fn text(&mut self, who: Who) -> String {
        let now = self.time();
        let side = self.side(who);
        let window = side.window;
        let (shown, output) = side.host().shown_text_now(window, now);
        self.route(who, output);
        text_of(&shown.unwrap())
    }

    /// `who`'s device is killed and started again, if its document opens.
    pub(crate) fn try_start_again(&mut self, who: Who) -> Result<(), Error> {
        let now = self.time();
        let side = self.side(who);
        side.link = None;
        drop(side.host.take());
        let (host, window, welcomed) = try_open_host(side.name, &side.scratch, now.wall_seconds)?;
        side.host = Some(host);
        side.window = window;
        side.told.push(welcomed);
        Ok(())
    }

    /// `who`'s device is stopped and started again, and nobody signs in yet: the document is locked (D3188).
    pub(crate) fn start_again_locked(&mut self, who: Who) {
        let now = self.time();
        let side = self.side(who);
        side.link = None;
        if let Some(host) = side.host.take() {
            assert!(!host.close(now).store_failed);
        }
        let folder = document_folder(side.scratch.path()).unwrap();
        let open_store = |folder: &DocumentFolder| Ok(open(folder.file(), folder.session()));
        side.host = Some(DocumentHost::open(folder, &settings(&side.scratch), open_store).unwrap());
    }

    /// `who`'s document is locked as it runs: its connections stay.
    pub(crate) fn locks(&mut self, who: Who) {
        let now = self.time();
        let output = self.side(who).host().lock(now);
        self.route(who, output);
        assert_eq!(self.side(who).host().user(), None);
    }

    /// Whether the link is up.
    pub(crate) fn is_linked(&self) -> bool {
        self.ana.link.is_some()
    }

    /// `who`'s device is killed and started again, and nobody signs in yet.
    pub(crate) fn kill_and_start_again_locked(&mut self, who: Who) {
        drop(self.side(who).host.take());
        self.start_again_locked(who);
    }

    /// `who` signs in to their locked document, in a new window.
    pub(crate) fn signs_in(&mut self, who: Who) {
        let now = self.time();
        let side = self.side(who);
        let (user, people) = (
            crate::signed_in::author_called(side.name),
            crate::signed_in::people_of(side.name),
        );
        let made = side.host().unlock(user, people, now).unwrap();
        self.route(who, made);
        let side = self.side(who);
        let (attached, _) = side.host().attach(now).unwrap();
        side.window = attached.window;
        side.told.clear();
    }

    /// The user called `name` signs in to `who`'s locked document.
    pub(crate) fn signs_in_as(&mut self, who: Who, name: &'static str) {
        self.side(who).name = name;
        self.signs_in(who);
    }

    /// `who`'s device is killed, and started again by the user called `name`.
    pub(crate) fn kill_and_start_again_as(&mut self, who: Who, name: &'static str) {
        self.side(who).name = name;
        self.kill_and_start_again(who);
    }

    /// `who`'s device is killed and started again: what the kill left is recovered.
    pub(crate) fn kill_and_start_again(&mut self, who: Who) {
        let now = self.time();
        let side = self.side(who);
        side.link = None;
        drop(side.host.take());
        side.open(now.wall_seconds);
    }
}

/// The id of the device whose document folder is `folder`: each has its own.
fn device_of(folder: &str) -> DeviceId {
    let mut hasher = DefaultHasher::new();
    folder.hash(&mut hasher);
    let mut id = [0; 32];
    id[..8].copy_from_slice(&hasher.finish().to_be_bytes());
    DeviceId(id)
}

/// Puts a folder in place of `file`.
fn block(file: &std::path::Path) {
    let _ = std::fs::remove_file(file);
    std::fs::create_dir_all(file.join("blocked")).unwrap();
}

fn other(who: Who) -> Who {
    match who {
        Who::Ana => Who::Ben,
        Who::Ben => Who::Ana,
    }
}

impl Side {
    /// A device of the user `name` whose document folder holds the steps of `made`, opened at `now`, with one window.
    fn new(folder: &str, name: &'static str, made: &Replica, now: u64) -> Self {
        let device = device_of(folder);
        let scratch = Scratch::new(folder);
        write_settings(&scratch);
        let folder = document_folder(scratch.path()).unwrap();
        let mut file = Replica::open(
            OpeningId::from_random(1),
            open(folder.file(), folder.session()),
            &AllowAll,
        )
        .unwrap();
        for step in made.history().steps() {
            file.receive(step.clone(), &AllowAll).unwrap();
        }
        drop(file);
        let (host, window, welcomed) = open_host(name, &scratch, now);
        Self {
            scratch,
            device,
            name,
            host: Some(host),
            window,
            told: vec![welcomed],
            link: None,
        }
    }

    /// Forgets the document and opens a copy of the file of the device in `other`.
    fn opens_a_copy(&mut self, other: &Scratch, now: u64) {
        drop(self.host.take());
        self.told.clear();
        std::fs::remove_dir_all(self.scratch.path().join("document")).unwrap();
        std::fs::create_dir_all(self.scratch.path().join("document")).unwrap();
        std::fs::copy(
            other.path().join("Letter.claudia"),
            self.scratch.path().join("Letter.claudia"),
        )
        .unwrap();
        self.write_met("format = 1\nhas_met = true\ncame_as_a_file = true\n");
        self.open(now);
    }

    /// Opens the document host again, which recovers what a kill left, and attaches a new window.
    fn open(&mut self, now: u64) {
        let (host, window, welcomed) = open_host(self.name, &self.scratch, now);
        self.host = Some(host);
        self.window = window;
        self.told.push(welcomed);
    }

    pub(crate) fn host(&mut self) -> &mut DocumentHost<JsonLinesStore> {
        self.host.as_mut().expect("the device runs")
    }

    /// Puts `text` in place of the place file.
    pub(crate) fn write_place(&self, text: &str) {
        std::fs::write(self.place_file(), text).unwrap();
    }

    fn place_file(&self) -> std::path::PathBuf {
        let user = crate::signed_in::author_called(self.name).0;
        self.scratch
            .path()
            .join("document")
            .join(format!("place-{user:016x}.toml"))
    }

    /// Puts a folder in place of the place file, so that it cannot be written.
    pub(crate) fn block_place(&self) {
        block(&self.place_file());
    }

    /// Puts a folder in place of the file that keeps whom the document met, so that it cannot be written.
    pub(crate) fn block_met(&self) {
        block(&self.scratch.path().join("document").join("met.toml"));
    }

    /// The place file as it is.
    pub(crate) fn place_text(&self) -> String {
        std::fs::read_to_string(self.place_file()).unwrap()
    }

    /// A connection of another end attaches and says caught up with no first have, as no honest peer does.
    pub(crate) fn caught_up_without_a_first_have(&mut self) {
        let now = HostNow { wall_seconds: 0 };
        let (key, _, _) = self.host().attach_connection(SOMEBODY, HostNow { wall_seconds: 0 });
        let output = self.host().caught_up_received(key, now);
        self.keep_told(output.windows);
    }

    /// A connection of another end attaches and goes before it caught up: what the window is told.
    pub(crate) fn attached_and_gone(&mut self) -> Vec<WindowEvent> {
        let (key, _, _) = self.host().attach_connection(SOMEBODY, HostNow { wall_seconds: 0 });
        let output = self.host().detach_connection(key);
        output.windows.into_iter().map(|(_, event)| event).collect()
    }

    /// Writes `text` as what the document's folder keeps of the document meeting others.
    pub(crate) fn write_met(&self, text: &str) {
        std::fs::write(self.scratch.path().join("document").join("met.toml"), text).unwrap();
    }

    /// The document's file as it is, and as a backup keeps it.
    pub(crate) fn backup(&self) -> Vec<u8> {
        std::fs::read(self.scratch.path().join("Letter.claudia")).unwrap()
    }

    /// Stops the device and puts `backup` in place of the document's file.
    pub(crate) fn put_back(&mut self, backup: &[u8]) {
        drop(self.host.take());
        std::fs::write(self.scratch.path().join("Letter.claudia"), backup).unwrap();
    }

    /// The author's place, as the document's folder keeps it.
    pub(crate) fn place(&self) -> AuthorPlace {
        let user = crate::signed_in::author_called(self.name);
        document_folder(self.scratch.path()).unwrap().place_of(user).unwrap()
    }

    /// What the device knows of the document meeting others, as the document's folder keeps it.
    pub(crate) fn met(&self) -> Met {
        document_folder(self.scratch.path()).unwrap().met().unwrap()
    }

    fn keep_told(&mut self, events: Vec<(WindowId, WindowEvent)>) {
        let window = self.window;
        self.told.extend(events.into_iter().filter_map(|(to, event)| {
            let kept = to == window
                && !matches!(
                    event,
                    WindowEvent::Text { .. } | WindowEvent::Held(_) | WindowEvent::People(_) | WindowEvent::Previews(_)
                );
            kept.then_some(event)
        }));
    }

    /// What the window was told since this was last asked.
    pub(crate) fn take_told(&mut self) -> Vec<WindowEvent> {
        std::mem::take(&mut self.told)
    }

    /// The last character of `words` in the text the window shows now, where it stands once.
    pub(crate) fn after(&mut self, words: &str, now: HostNow) -> WindowCharId {
        let window = self.window;
        let shown = self.host().shown_text_now(window, now).0.unwrap();
        let mut characters: Vec<(WindowCharId, char)> = Vec::new();
        for paragraph in &shown.paragraphs {
            for chunk in &paragraph.chunks {
                let WindowCharId::Real(first) = chunk.first else {
                    panic!("the window types in no session");
                };
                characters.extend(chunk.text.chars().enumerate().map(|(n, character)| {
                    let id = Dot {
                        counter: first.counter + n as u64,
                        ..first
                    };
                    (WindowCharId::Real(id), character)
                }));
            }
            characters.push((WindowCharId::Real(paragraph.id), '¶'));
        }
        let text: String = characters.iter().map(|(_, character)| character).collect();
        assert_eq!(text.matches(words).count(), 1, "{words:?} stands once in {text:?}");
        let at = text[..text.find(words).unwrap()].chars().count() + words.chars().count();
        characters[at - 1].0
    }
}

/// The document host of the folder in `scratch`, opened at `now`, with a window attached: the window, and whether its
/// welcome says connected and apart, as a `connected` event.
fn open_host(name: &str, scratch: &Scratch, now: u64) -> (DocumentHost<JsonLinesStore>, WindowId, WindowEvent) {
    try_open_host(name, scratch, now).unwrap()
}

/// As [`open_host`], or why the document did not open.
fn try_open_host(
    name: &str,
    scratch: &Scratch,
    now: u64,
) -> Result<(DocumentHost<JsonLinesStore>, WindowId, WindowEvent), Error> {
    let now = HostNow { wall_seconds: now };
    let folder = document_folder(scratch.path()).unwrap();
    let settings = settings(scratch);
    let (mut host, _recovered) = crate::signed_in::open_host(name, folder, &settings, now, |folder| {
        Ok(open(folder.file(), folder.session()))
    })?;
    let (attached, _) = host.attach(now).unwrap();
    let welcomed = WindowEvent::Connected {
        connected: attached.welcome.connected,
        apart: attached.welcome.apart,
    };
    Ok((host, attached.window, welcomed))
}

/// The text of `shown`, with `¶` between paragraphs.
pub(crate) fn text_of(shown: &ShownText) -> String {
    shown
        .paragraphs
        .iter()
        .map(|paragraph| {
            paragraph
                .chunks
                .iter()
                .map(|chunk| chunk.text.as_str())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("¶")
}

/// Main, by the dot of the document's creating step, which names it.
pub(crate) const MAIN: Dot = Dot {
    opening: OpeningId::from_random(0x5eed),
    counter: 1,
};

/// A replica of a document of `paragraphs`, made by someone else.
pub(crate) fn document(paragraphs: &[&str]) -> Replica {
    let maker = AuthorId(9);
    let mut made = Replica::new(MAIN.opening);
    let insert = |after: Option<Dot>, text: String| {
        Primitives(vec![Primitive::Insert {
            sequence: Key::of_document("body"),
            after,
            text,
        }])
    };
    let created = made
        .create(maker, 0, insert(None, PARAGRAPH_BREAK.to_string()), &AllowAll)
        .unwrap()
        .id;
    let text = paragraphs.join(&PARAGRAPH_BREAK.to_string());
    if !text.is_empty() {
        made.make(maker, 0, insert(Some(created), text), &AllowAll).unwrap();
    }
    made
}

/// The document's folder in `scratch`, and its file beside it, opened for a new opening.
fn document_folder(scratch: &std::path::Path) -> Result<DocumentFolder, Error> {
    DocumentFolder::open(scratch.join("document"), scratch.join("Letter.claudia"))
}

fn open(file: std::path::PathBuf, session: std::path::PathBuf) -> JsonLinesStore {
    if !file.exists() {
        JsonLinesStore::make(&file).unwrap();
    }
    JsonLinesStore::open(file, session)
        .map_err(|error| Error::Document(Box::new(error)))
        .unwrap()
}

/// Writes the scenarios' settings: 3 words of radius, idle 2 s, longest 10 s.
fn write_settings(scratch: &Scratch) {
    let data = scratch.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(
        data.join("settings.toml"),
        "format = 1\n[locks]\nidle = 2\nlongest = 10\nradius = 3\n",
    )
    .unwrap();
}

/// The scenarios' settings, as [`write_settings`] wrote them.
fn settings(scratch: &Scratch) -> Settings {
    Settings::load(&scratch.path().join("data")).unwrap()
}
