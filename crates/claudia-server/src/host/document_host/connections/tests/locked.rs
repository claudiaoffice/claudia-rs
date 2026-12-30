//! A locked document (D3188, D3267): other devices get the same from it as from one somebody is signed in to, but for what that one
//! makes itself; and what stays, and goes, as it is locked, or can't be unlocked.

use claudia_core::people::DocumentApp;
use claudia_core::replication::{Branch, DotRange, LockEntry, LockKind};
use claudia_core::storage::SealedLock;
use proptest::prelude::*;

use super::*;
use crate::Error;
use crate::host::{
    LockEntries, OfferedAs, PREVIEWS_WAITING, PeerPlace, PresenceBody, PresenceBranch, PreviewBody, RequestToken,
    TextEdit, ToPeer, WindowCharId,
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
    assert_eq!(presence.windows, []);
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

/// Of a locked document the front page shows what it was offered with, and when this device last kept something of it, by its own clock.
#[test]
fn a_locked_document_says_what_it_was_offered_with_and_when_something_last_came() {
    let scratch = Scratch::new("overview");
    let mut host = locked_host(&scratch);
    let steps = sealed(&steps_of_a_peer(&["a", "a", "a"]));
    host.receive(None, &steps[0], NOW).unwrap();
    let first = host.overview();
    assert_eq!((first.name.as_deref(), first.windows), (None, 0));
    host.is_offered_as(OfferedAs {
        title: "Thesis".to_owned(),
        app: DocumentApp::Unknown(9),
    })
    .unwrap();
    host.receive(None, &steps[1], HostNow { wall_seconds: 77 }).unwrap();
    host.receive(None, &steps[1], HostNow { wall_seconds: 99 }).unwrap();
    let then = host.overview();
    assert_eq!(
        (then.name.as_deref(), then.app, then.changed),
        (Some("Thesis"), DocumentApp::Unknown(9), 77)
    );
    let said = |host: &DocumentHost<MemoryStore>| host.store().cover().unwrap().unwrap().changed;
    assert_eq!(said(&host), Some(77), "also in the file");
    host.receive(None, &steps[2], HostNow { wall_seconds: 136 }).unwrap();
    assert_eq!(
        (host.overview().changed, said(&host)),
        (136, Some(77)),
        "at most once a minute"
    );
    host.receive(None, &steps[3], HostNow { wall_seconds: 137 }).unwrap();
    assert_eq!(said(&host), Some(137));
    assert_eq!(host.main_fingerprint(), None, "nobody can read it");
    host.unlock(author_called("Ana"), people_of("Ana"), NOW).unwrap();
    assert_eq!(host.main_fingerprint().unwrap().texts[0].text, "aaa");
    host.lock(HostNow { wall_seconds: 999 });
    let kept = host.store().cover().unwrap().unwrap();
    assert_eq!((kept.title.as_str(), kept.changed), ("Thesis", Some(137)));
}

/// Must not break: E18.9. A locked document can't tell whether a claim still holds, so somebody could have it keep previews of
/// claims long over, or never made, without end.
#[test]
fn must_not_break_a_locked_document_keeps_no_more_previews_of_a_connection_than_the_limit() {
    let scratch = Scratch::new("previews-limit");
    let mut host = locked_host(&scratch);
    let keys = subscribed(&mut host);
    for came in made(1) {
        passed_on(&mut host, keys[0], &came);
    }
    let claim = host.keeper().locks().lasts().next().unwrap();
    let never_made = |number: u64| Dot {
        opening: OpeningId::from_random((1000 + number).into()),
        counter: 0,
    };
    let claims = std::iter::once(claim).chain((0..100).map(never_made));
    let kept = claims.filter(|&claim| {
        let place = PeerPlace::Preview {
            claim,
            number: 9,
            body: Vec::new(),
        };
        !passed_on(&mut host, keys[1], &Came::Place(place)).is_empty()
    });
    assert_eq!(kept.count(), PREVIEWS_WAITING);
}

/// A body that is none is passed on, as nobody here can read it, and forgotten as somebody can.
#[test]
fn presence_and_previews_that_came_while_locked_are_read_as_somebody_signs_in() {
    let scratch = Scratch::new("places-read");
    let mut host = locked_host(&scratch);
    let [from, to, _] = subscribed(&mut host);
    let presence = PresenceBody {
        author: AuthorId(9),
        name: "Ben".to_owned(),
        colour: "#d6477a".to_owned(),
        branch: PresenceBranch::Main,
        windows: vec![crate::host::PeerWindowPlace {
            window: 3,
            caret: None,
            selection: None,
        }],
    };
    let bodies = [(5, presence.encode()), (6, vec![1, 0xff])];
    for (opening, body) in bodies {
        let place = PeerPlace::Presence {
            opening: OpeningId::from_random(opening),
            number: 1,
            body,
        };
        let sent = passed_on(&mut host, from, &Came::Place(place.clone()));
        assert!(sent.contains(&(to, ConnectionEvent::Place(place))));
    }
    let preview = PeerPlace::Preview {
        claim: Dot {
            opening: OpeningId::from_random(6),
            counter: 4,
        },
        number: 1,
        body: vec![1, 0xff],
    };
    assert_eq!(passed_on(&mut host, from, &Came::Place(preview)).len(), 2);
    let ana = |host: &mut DocumentHost<MemoryStore>| host.unlock(author_called("Ana"), people_of("Ana"), NOW).unwrap();
    ana(&mut host);
    let names = |host: &DocumentHost<MemoryStore>| -> Vec<String> {
        host.peer_people().into_iter().map(|person| person.name).collect()
    };
    assert_eq!(names(&host), ["Ben"]);
    let again = subscribed(&mut host)[0];
    let known = host.subscribe_places(again, NOW);
    assert!(known.iter().all(|place| !matches!(place, PeerPlace::Preview { .. })));
    host.lock(NOW);
    assert_eq!(names(&host), Vec::<String>::new(), "nobody can read who is there");
    ana(&mut host);
    assert_eq!(names(&host), ["Ben"], "he still is");
}

/// Kept first, it would have the document taken for another at the next start.
#[test]
fn a_step_before_the_creating_step_of_an_empty_document_is_passed_over() {
    let scratch = Scratch::new("begun");
    let steps = sealed(&steps_of_a_peer(&["a"]));
    let id = crate::program::DocumentId::of_creating_step(steps[0].id);
    let folder = DocumentFolder::open(&scratch.0, scratch.0.join("Letter.claudia")).unwrap();
    let folder = folder.of_document(id);
    let mut host = DocumentHost::open(folder, &Settings::default(), |_| Ok(MemoryStore::default())).unwrap();
    let mut other = Replica::new(OpeningId::from_random(80));
    let foreign = SealedStep::seal(other.create(AuthorId(9), 0, typing("z"), &AllowAll).unwrap());
    assert_eq!(host.receive(None, &foreign, NOW), Ok(HostOutput::default()));
    assert_eq!(host.have(), Have::default());
    for step in &steps {
        host.receive(None, step, NOW).unwrap();
    }
    host.receive(None, &foreign, NOW).unwrap();
    assert_eq!(host.keeper().first_step(), Some(steps[0].id));
    assert_eq!(host.keeper().number_kept(), 3, "later it is kept as any is");
}

/// By last entries older than the file, the next start would take the file for another copy, and let go of claims of people who
/// still type.
#[test]
fn a_document_whose_last_entries_can_t_be_kept_does_not_count_as_closed_cleanly() {
    for fails in [false, true] {
        let scratch = Scratch::new(&format!("last-entries-{fails}"));
        let file = scratch.0.join("file.toml");
        std::fs::create_dir_all(&scratch.0).unwrap();
        std::fs::write(&file, "format = 1\nname = \"Letter.claudia\"\n").unwrap();
        let mut host = locked_host(&scratch);
        host.receive(None, &sealed(&steps_of_a_peer(&[]))[0], NOW).unwrap();
        if fails {
            std::fs::remove_file(&file).unwrap();
            std::fs::create_dir_all(file.join("blocked")).unwrap();
        }
        assert!(!host.close(NOW).store_failed);
        let next = DocumentFolder::open(&scratch.0, scratch.0.join("Letter.claudia")).unwrap();
        assert_eq!(next.is_after_a_crash(), fails);
    }
}

/// An entry in the file that is none: the document can't be read, for nobody and for nothing, and is kept all the same.
#[test]
fn a_document_that_can_t_be_read_stays_locked_and_is_passed_on() {
    let scratch = Scratch::new("not-read");
    let folder = DocumentFolder::open(&scratch.0, scratch.0.join("Letter.claudia")).unwrap();
    let steps = sealed(&steps_of_a_peer(&["a"]));
    let mut store = MemoryStore::default();
    let Ok(()) = store.append(steps[0].clone());
    let Ok(()) = store.append_lock(SealedLock {
        id: Dot {
            opening: OpeningId::from_random(5),
            counter: 1,
        },
        bytes: vec![0xff],
    });
    let mut host = DocumentHost::open(folder, &Settings::default(), |_| Ok(store)).unwrap();
    let refused = host.unlock(author_called("Ana"), people_of("Ana"), NOW);
    assert!(matches!(refused, Err(Error::Document(_))), "{refused:?}");
    assert_eq!(host.main_fingerprint(), None);
    let connection = subscribed(&mut host)[0];
    host.receive(None, &steps[1], NOW).unwrap();
    assert!(host.user().is_none() && host.is_attached(connection));
    assert!(host.have().steps.contains(steps[1].id));
}

/// What is kept to be judged counts the steps of the file: it says nothing of a file that went back in time.
#[test]
fn what_is_to_be_judged_goes_with_the_file_it_counts() {
    let scratch = Scratch::new("judged-backup");
    std::fs::create_dir_all(&scratch.0).unwrap();
    std::fs::write(scratch.0.join("file.toml"), "format = 1\nname = \"Letter.claudia\"\n").unwrap();
    let steps = sealed(&steps_of_a_peer(&["a", "b"]));
    let holding = |number: usize| {
        let mut store = MemoryStore::default();
        for step in &steps[..number] {
            let Ok(()) = store.append(step.clone());
        }
        let folder = DocumentFolder::open(&scratch.0, scratch.0.join("Letter.claudia")).unwrap();
        DocumentHost::open(folder, &Settings::default(), |_| Ok(store)).unwrap()
    };
    let mut host = holding(2);
    let mut met = host.met.clone();
    (met.alone, met.has_met) = (true, false);
    host.keep_met(met).unwrap();
    let (connection, _, _) = host.attach_connection(ToPeer::SOME, NOW);
    host.keep_first_have(connection, have_of(&steps));
    host.receive(Some(connection), &steps[2], NOW).unwrap();
    host.caught_up_received(connection, NOW);
    assert!(!host.close(NOW).store_failed);
    for (number, kept) in [(3, true), (1, false)] {
        let host = holding(number);
        let found = (host.met.unjudged.len(), host.met.together_once);
        assert_eq!(found, if kept { (1, Some(3)) } else { (0, None) });
        host.close(NOW);
    }
}
