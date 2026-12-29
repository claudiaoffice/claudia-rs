//! A locked document (D3188, D3267): other devices get the same from it as from one somebody is signed in to, but for what that one
//! makes itself; and what stays, and goes, as it is locked, or can't be unlocked.

use claudia_core::replication::{Branch, DotRange, LockEntry, LockKind};
use claudia_core::storage::SealedLock;
use proptest::prelude::*;

use super::*;
use crate::Error;
use crate::host::{
    LockEntries, PeerPlace, PresenceBody, PresenceBranch, PreviewBody, RequestToken, TextEdit, ToPeer, WindowCharId,
};
use crate::signed_in::{author_called, people_of};

const CONNECTIONS: usize = 3;

/// What comes over a connection.
#[derive(Debug, Clone)]
enum Came {
    Step(SealedStep),
    Lock(SealedLock),
    Place(PeerPlace),
}

/// What two devices made of a document, each typing in turn with a claim, and what they said of where they are.
fn made(rounds: u64) -> Vec<Came> {
    let mut devices = [77, 78].map(|opening| Replica::new(OpeningId::from_random(opening)));
    let creating = devices[0]
        .create(AuthorId(7), 0, Primitives::default(), &AllowAll)
        .unwrap()
        .clone();
    devices[1].receive(creating.clone(), &AllowAll).unwrap();
    let mut all = vec![Came::Step(SealedStep::seal(&creating))];
    for round in 1..=rounds {
        let [writer, other] = if round % 2 == 0 { [0, 1] } else { [1, 0] };
        let author = AuthorId(7 + writer as u64);
        let step = devices[writer]
            .make(author, 0, typing("ab"), &AllowAll)
            .unwrap()
            .clone();
        let holds = vec![DotRange::of(step.id)];
        let claim = devices[writer].claim(author, 0, &Branch::Main, holds).unwrap().clone();
        let preview = PreviewBody {
            after: Some(step.id),
            char_range: None,
            text: "c".to_owned(),
            caret: 1,
        };
        let presence = PresenceBody {
            author,
            name: "Ben".to_owned(),
            colour: "#d6477a".to_owned(),
            branch: PresenceBranch::Main,
            windows: Vec::new(),
        };
        let release = devices[writer].release(author, 0, claim.id).unwrap().clone();
        devices[other].receive(step.clone(), &AllowAll).unwrap();
        for entry in [&claim, &release] {
            devices[other].receive_lock(entry.clone(), &AllowAll).unwrap();
        }
        all.extend([
            Came::Step(SealedStep::seal(&step)),
            // A claim released already has no preview, which only who reads it knows: so one that is not here.
            Came::Place(PeerPlace::Preview {
                claim: Dot {
                    counter: 1000 + round,
                    ..claim.id
                },
                number: round,
                body: preview.encode(),
            }),
            Came::Lock(SealedLock::seal(&claim)),
            Came::Place(PeerPlace::Presence {
                opening: claim.id.opening,
                number: round,
                body: presence.encode(),
            }),
            Came::Lock(SealedLock::seal(&release)),
        ]);
    }
    all
}

fn locked_host(scratch: &Scratch) -> DocumentHost<MemoryStore> {
    let folder = DocumentFolder::open(&scratch.0, scratch.0.join("Letter.claudia")).unwrap();
    DocumentHost::open(folder, &Settings::default(), |_| Ok(MemoryStore::default())).unwrap()
}

/// A host's connections, subscribed to all it passes on.
fn subscribed(host: &mut DocumentHost<MemoryStore>) -> [ConnectionKey; CONNECTIONS] {
    std::array::from_fn(|_| {
        let (connection, have, _) = host.attach_connection(ToPeer::SOME, NOW);
        host.catch_up(connection, &have, 0).unwrap();
        host.subscribe_places(connection, NOW);
        connection
    })
}

/// What `host` sends as `came` comes over `from`, without what it makes itself, and asks for as it can't deliver something.
fn passed_on(
    host: &mut DocumentHost<MemoryStore>,
    from: ConnectionKey,
    came: &Came,
) -> Vec<(ConnectionKey, ConnectionEvent)> {
    let output = match came {
        Came::Step(step) => host.receive(Some(from), step, NOW).unwrap(),
        Came::Lock(entry) => {
            let entries = LockEntries {
                entries: vec![entry.clone()],
                floor: None,
            };
            host.receive_locks(Some(from), &entries, NOW).unwrap()
        }
        Came::Place(place) => host.peer_place(from, place, NOW),
    };
    assert!(!host.store_failed());
    let own = host.folder.opening();
    let is_own = |event: &ConnectionEvent| match event {
        ConnectionEvent::Acknowledgement(_) => true,
        ConnectionEvent::Place(PeerPlace::Presence { opening, .. }) => *opening == own,
        _ => false,
    };
    output
        .connections
        .into_iter()
        .filter(|(_, event)| !is_own(event))
        .collect()
}

proptest! {
    /// Must not break: E18.9. The key risk of a locked document: a device that relays only while somebody is signed in to it keeps
    /// words from others, or sends them something else.
    #[test]
    fn must_not_break_other_devices_get_the_same_from_a_locked_document(
        arrivals in (1_u64..6).prop_flat_map(|rounds| {
            let made = made(rounds);
            let length = made.len();
            let twice: Vec<Came> = made.iter().chain(&made).cloned().collect();
            (Just(twice).prop_shuffle(), prop::collection::vec(0..CONNECTIONS, 2 * length))
        })
    ) {
        let scratch = [Scratch::new("same-read"), Scratch::new("same-locked")];
        let (mut read, mut locked) = (scratch[0].host(), locked_host(&scratch[1]));
        let keys = subscribed(&mut read);
        prop_assert_eq!(keys, subscribed(&mut locked));
        for (came, from) in arrivals.0.iter().zip(arrivals.1) {
            let sent = passed_on(&mut locked, keys[from], came);
            prop_assert_eq!(sent, passed_on(&mut read, keys[from], came), "{:?}", came);
            prop_assert_eq!(locked.have(), read.have());
        }
        let nothing = Have::default();
        let caught_up = |host: &mut DocumentHost<MemoryStore>| host.catch_up(keys[0], &nothing, 0).unwrap();
        prop_assert_eq!(caught_up(&mut locked), caught_up(&mut read));
        prop_assert_eq!(locked.lock_catch_up(&nothing).unwrap().0, read.lock_catch_up(&nothing).unwrap().0);
        prop_assert!(locked.replica().is_none());
    }
}

/// Ana's host with a document of Ben's and her window, in which she has typed "Oh ", and one connection.
fn ana_types(scratch: &Scratch) -> (DocumentHost<MemoryStore>, ConnectionKey, OpeningId) {
    let mut host = scratch.host();
    for came in made(2) {
        if let Came::Step(step) = came {
            host.receive(None, &step, NOW).unwrap();
        }
    }
    let connection = subscribed(&mut host)[0];
    host.caught_up_received(connection, NOW);
    let window = host.attach(NOW).unwrap().0.window;
    let after = host.replica().unwrap().history().steps()[1].id;
    let edit = TextEdit {
        after: Some(WindowCharId::Real(after)),
        remove: None,
        text: "Oh ".to_owned(),
    };
    let (done, _) = host.replace_text(window, RequestToken("1".to_owned()), edit, NOW);
    assert!(done.is_ok(), "{done:?}");
    let opening = host.folder.opening();
    (host, connection, opening)
}

/// What she is typing is finished and goes out, others see her no more, and the connection stays (D3188).
#[test]
fn as_a_document_is_locked_what_is_typed_is_finished_and_the_connections_stay() {
    let scratch = Scratch::new("lock");
    let (mut host, connection, opening) = ana_types(&scratch);
    let output = host.lock(NOW);
    let to_it: Vec<&ConnectionEvent> = (output.connections.iter())
        .filter(|(to, _)| *to == connection)
        .map(|(_, event)| event)
        .collect();
    assert!(
        matches!(
            to_it[..],
            [
                ConnectionEvent::Steps(_),
                ConnectionEvent::Locks(_),
                ConnectionEvent::Place(_)
            ]
        ),
        "{to_it:?}"
    );
    let ConnectionEvent::Place(PeerPlace::Presence { body, .. }) = to_it[2] else {
        panic!("her presence");
    };
    let crate::host::ReadBody::Read(presence) = PresenceBody::decode(body) else {
        panic!("of this format");
    };
    assert!(presence.windows.is_empty());
    assert!(host.user().is_none() && host.connected() && host.is_attached(connection));
    assert_eq!(host.attach(NOW), None);
    assert_eq!(host.lock(NOW), HostOutput::default(), "it is locked already");
    let mut other = Replica::new(OpeningId::from_random(80));
    other.receive(steps_of_a_peer(&[]).remove(0), &AllowAll).unwrap();
    let late = SealedStep::seal(other.make(AuthorId(9), 0, typing("z"), &AllowAll).unwrap());
    let passed = host.receive(None, &late, NOW).unwrap();
    assert!(
        passed.connections.iter().any(|(to, _)| *to == connection),
        "it still passes on"
    );
    // Nobody's opening runs, and she gets one of her own again.
    assert_eq!(host.folder.not_closed_cleanly(), []);
    host.unlock(author_called("Ana"), people_of("Ana"), NOW).unwrap();
    assert_ne!(host.folder.opening(), opening);
    assert!(host.folder.made_here(opening));
    assert_eq!(host.folder.not_closed_cleanly(), [host.folder.opening()]);
    assert!(host.attach(NOW).is_some());
    assert_eq!(host.main_fingerprint().unwrap().texts[0].text, "abzaOh b");
}

/// Nothing is due in a locked document but to forget who was there.
#[test]
fn a_document_locked_as_something_was_due_asks_for_no_time() {
    let scratch = Scratch::new("lock-due");
    let (mut host, connection, _) = ana_types(&scratch);
    let claim = LockEntry {
        id: Dot {
            opening: OpeningId::from_random(79),
            counter: 1,
        },
        author: AuthorId(9),
        time: 0,
        parents: vec![Dot {
            opening: OpeningId::from_random(0xfa15e),
            counter: 1,
        }],
        lamport: 90,
        kind: LockKind::Claim { holds: Vec::new() },
    };
    host.receive_lock(&claim, NOW);
    assert!(host.deadline().is_some());
    host.lock(NOW);
    assert_eq!(host.deadline(), None);
    let later = HostNow { wall_seconds: 100 };
    assert_eq!(host.tick(later), HostOutput::default());
    host.unlock(author_called("Ana"), people_of("Ana"), later).unwrap();
    let asked = host.tick(HostNow { wall_seconds: 103 }).connections;
    let is_asked = |(to, event): &(ConnectionKey, ConnectionEvent)| {
        *to == connection && matches!(event, ConnectionEvent::AskAnew(_))
    };
    assert!(
        asked.iter().any(is_asked),
        "what the claim follows is asked for again: {asked:?}"
    );
}

/// The list of openings can't be written, and then it can: the document is kept meanwhile, and nothing is lost.
#[test]
fn a_document_that_can_t_be_unlocked_stays_locked_and_goes_on() {
    let scratch = Scratch::new("not-unlocked");
    let mut host = locked_host(&scratch);
    let connection = subscribed(&mut host)[0];
    let steps = sealed(&steps_of_a_peer(&["a", "b"]));
    host.receive(Some(connection), &steps[0], NOW).unwrap();
    let list = scratch.0.join("openings.toml");
    let kept = std::fs::read(&list).unwrap();
    std::fs::remove_file(&list).unwrap();
    std::fs::create_dir_all(list.join("blocked")).unwrap();
    let unlock = |host: &mut DocumentHost<MemoryStore>| host.unlock(author_called("Ana"), people_of("Ana"), NOW);
    assert!(unlock(&mut host).is_err());
    assert_eq!(host.user(), None);
    host.receive(Some(connection), &steps[1], NOW).unwrap();
    std::fs::remove_dir_all(&list).unwrap();
    std::fs::write(&list, kept).unwrap();
    unlock(&mut host).unwrap();
    assert!(host.version_vector().contains(steps[1].id));
    assert!(matches!(
        host.unlock(author_called("Ben"), people_of("Ana"), NOW),
        Err(Error::SignedInAsAnother(_))
    ));
    assert_eq!(host.user(), Some(author_called("Ana")));
}

/// Of a locked document the front page shows its name and when it changed: read for it, and only once until something comes.
#[test]
fn a_locked_document_is_read_for_the_list_once_until_something_comes() {
    let scratch = Scratch::new("overview");
    let mut host = locked_host(&scratch);
    let steps = sealed(&steps_of_a_peer(&["a"]));
    host.receive(None, &steps[0], NOW).unwrap();
    assert!(host.overview_reads());
    let first = host.overview().unwrap();
    assert_eq!((first.name.as_deref(), first.windows), (None, 0));
    assert!(!host.overview_reads() && host.overview().unwrap() == first);
    host.receive(None, &steps[1], NOW).unwrap();
    assert!(host.overview_reads());
    let locked = host.main_fingerprint().unwrap();
    host.unlock(author_called("Ana"), people_of("Ana"), NOW).unwrap();
    assert!(!host.overview_reads());
    assert_eq!(host.main_fingerprint().unwrap(), locked);
    assert_eq!(locked.texts[0].text, "a");
}
