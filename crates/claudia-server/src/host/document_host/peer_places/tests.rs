use claudia_composes::TextAnchor;
use claudia_core::replication::AuthorId;
use claudia_core::storage::MemoryStore;

use super::*;
use crate::host::{PeerWindow, PlaceWindow, WindowCharId, WindowEvent, WindowId, WindowPlace};
use crate::program::{DocumentFolder, Settings};

/// Ben's device, as another device: its opening.
const BEN: OpeningId = OpeningId::from_random(0xbe2);

/// A folder of its own for one test, deleted when the test ends.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir()
            .join("claudia-server-tests")
            .join(format!("{}-peer-places-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    /// Ana's document host, its author named Ana, opened at second 0.
    fn host(&self) -> DocumentHost<MemoryStore> {
        let folder = DocumentFolder::open(&self.0).unwrap();
        let settings: Settings = toml::from_str("author_name = \"Ana\"").unwrap();
        DocumentHost::open(folder, &settings, at(0), |_| Ok(MemoryStore::default()))
            .unwrap()
            .0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn at(wall_seconds: u64) -> HostNow {
    HostNow { wall_seconds }
}

/// A connection attached and subscribed to presence.
fn connection(host: &mut DocumentHost<MemoryStore>) -> ConnectionKey {
    let (connection, _) = host.attach_connection();
    host.subscribe_places(connection, at(0));
    connection
}

/// Ben's presence numbered `number`: on `branch`, one window whose caret is at the head of the text.
fn bens_presence(number: u64, branch: PresenceBranch) -> PeerPlace {
    PeerPlace::Presence {
        opening: BEN,
        number,
        body: PresenceBody {
            author: AuthorId(20),
            name: "Ben".to_owned(),
            colour: author_colour(AuthorId(20)).to_owned(),
            branch,
            windows: vec![PeerWindowPlace {
                window: 0,
                caret: Some(PresenceCaret::Start),
                selection: None,
            }],
        }
        .encode(),
    }
}

fn bens_claim(counter: u64) -> Dot {
    Dot { opening: BEN, counter }
}

fn bens_preview(counter: u64, number: u64, text: &str) -> PeerPlace {
    PeerPlace::Preview {
        claim: bens_claim(counter),
        number,
        body: PreviewBody {
            after: None,
            char_range: None,
            text: text.to_owned(),
            caret: 1,
        }
        .encode(),
    }
}

/// Ben's window at the head of the text, as Ana's windows are shown it.
fn bens_place() -> WindowPlace {
    WindowPlace {
        window: PlaceWindow::OtherDevice(PeerWindow {
            opening: BEN,
            window: 0,
            name: Some("Ben".to_owned()),
        }),
        caret: Some(TextAnchor::Start),
        selection: None,
    }
}

/// The places sent to `connection` in `output`.
fn sent_to(output: &HostOutput, connection: ConnectionKey) -> Vec<PeerPlace> {
    output
        .connections
        .iter()
        .filter(|(to, _)| *to == connection)
        .filter_map(|(_, event)| match event {
            ConnectionEvent::Place(place) => Some(place.clone()),
            _ => None,
        })
        .collect()
}

/// The `people` events `window` is sent in `output`.
fn people(output: &HostOutput, window: WindowId) -> Vec<Vec<WindowPlace>> {
    output
        .windows
        .iter()
        .filter(|(to, _)| *to == window)
        .filter_map(|(_, event)| match event {
            WindowEvent::People(places) => Some(places.clone()),
            _ => None,
        })
        .collect()
}

/// The previews `window` is sent in `output`, the last set.
fn previews(output: &HostOutput, window: WindowId) -> Option<Vec<TypingPreview>> {
    output
        .windows
        .iter()
        .filter(|(to, _)| *to == window)
        .filter_map(|(_, event)| match event {
            WindowEvent::Previews(previews) => Some(previews.clone()),
            _ => None,
        })
        .next_back()
}

fn presence_body(place: &PeerPlace) -> PresenceBody {
    let PeerPlace::Presence { body, .. } = place else {
        panic!("a presence");
    };
    match PresenceBody::decode(body) {
        ReadBody::Read(read) => read,
        other => panic!("a presence body of this format, not {other:?}"),
    }
}

#[test]
fn a_windows_caret_goes_to_the_connections_in_the_authors_presence_numbered_anew_at_each_change() {
    let scratch = Scratch::new("own");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0));
    let (ben, _) = host.attach_connection();
    let first = host.subscribe_places(ben, at(0));
    assert_eq!(first.len(), 1, "the author is present with no places");
    assert_eq!(presence_body(&first[0]).windows, []);
    let looked = host.look(window.window, None, at(0));
    let sent = sent_to(&looked, ben);
    let [place] = sent.as_slice() else {
        panic!("one presence, not {sent:?}");
    };
    let PeerPlace::Presence { opening, number, .. } = place else {
        panic!("a presence");
    };
    assert_eq!(*opening, host.folder.opening());
    assert!(*number > first[0].number());
    let body = presence_body(place);
    assert_eq!((body.name.as_str(), body.branch), ("Ana", PresenceBranch::Main));
    assert_eq!(
        body.windows,
        [PeerWindowPlace {
            window: window.window.number(),
            caret: Some(PresenceCaret::Start),
            selection: None,
        }]
    );
    assert_eq!(
        sent_to(&host.look(window.window, None, at(1)), ben),
        [],
        "nothing changed"
    );
}

#[test]
fn the_authors_presence_is_sent_again_every_2_seconds_while_a_connection_is_subscribed() {
    let scratch = Scratch::new("resend");
    let mut host = scratch.host();
    assert_eq!(
        host.deadline(),
        None,
        "nothing to send while no connection is subscribed"
    );
    let (ben, _) = host.attach_connection();
    let first = host.subscribe_places(ben, at(10));
    assert_eq!(host.deadline(), Some(at(10 + PRESENCE_RESENT)));
    assert_eq!(sent_to(&host.tick(at(11)), ben), []);
    let again = sent_to(&host.tick(at(12)), ben);
    assert_eq!(again.len(), 1);
    assert!(again[0].number() > first[0].number());
}

#[test]
fn anothers_presence_is_shown_with_their_name_and_passed_on_to_the_other_connections_only_when_it_is_news() {
    let scratch = Scratch::new("people");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0));
    let (came_on, other) = (connection(&mut host), connection(&mut host));
    let output = host.peer_place(came_on, &bens_presence(2, PresenceBranch::Main), at(0));
    assert_eq!(people(&output, window.window), [vec![bens_place()]]);
    assert_eq!(sent_to(&output, other), [bens_presence(2, PresenceBranch::Main)]);
    assert_eq!(sent_to(&output, came_on), [], "never back where it came from");
    let older = host.peer_place(other, &bens_presence(1, PresenceBranch::Main), at(0));
    assert_eq!(
        (sent_to(&older, came_on), people(&older, window.window)),
        (vec![], vec![])
    );
    let same = host.peer_place(other, &bens_presence(2, PresenceBranch::Main), at(0));
    assert_eq!(
        sent_to(&same, came_on),
        [],
        "the same one, come another way, is no news"
    );
    assert_eq!(host.peer_author_name(AuthorId(20)), Some("Ben".to_owned()));
    assert_eq!(host.peer_author_name(AuthorId(21)), None);
}

#[test]
fn a_device_just_subscribed_is_given_every_presence_known_and_the_authors_own() {
    let scratch = Scratch::new("known");
    let mut host = scratch.host();
    let came_on = connection(&mut host);
    host.peer_place(came_on, &bens_presence(4, PresenceBranch::Main), at(0));
    let (later, _) = host.attach_connection();
    let known = host.subscribe_places(later, at(0));
    assert_eq!(known.len(), 2);
    assert_eq!(presence_body(&known[0]).name, "Ana");
    assert_eq!(known[1], bens_presence(4, PresenceBranch::Main));
}

#[test]
fn anothers_presence_is_forgotten_5_seconds_after_it_last_came() {
    let scratch = Scratch::new("forgotten");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0));
    let came_on = connection(&mut host);
    host.peer_place(came_on, &bens_presence(1, PresenceBranch::Main), at(0));
    host.peer_place(came_on, &bens_presence(2, PresenceBranch::Main), at(3));
    assert_eq!(
        people(&host.tick(at(3 + PRESENCE_KEPT)), window.window),
        Vec::<Vec<_>>::new()
    );
    assert_eq!(people(&host.tick(at(4 + PRESENCE_KEPT)), window.window), [vec![]]);
}

/// Must not break: E18.9. The key risk of presence between devices: a vanished device's carets stay on the others'
/// screens. Presence goes at once when the only connection it came on closes (D3162, D3164).
#[test]
fn must_not_break_anothers_presence_goes_at_once_when_every_connection_it_came_on_closed() {
    let scratch = Scratch::new("closed");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0));
    let (first, second) = (connection(&mut host), connection(&mut host));
    host.peer_place(first, &bens_presence(1, PresenceBranch::Main), at(0));
    host.peer_place(second, &bens_presence(1, PresenceBranch::Main), at(0));
    assert_eq!(
        people(&host.forget_places_of(first, at(0)), window.window),
        Vec::<Vec<_>>::new()
    );
    assert_eq!(people(&host.forget_places_of(second, at(0)), window.window), [vec![]]);
    let to_first = sent_to(&host.tick(at(PRESENCE_RESENT)), first);
    assert_eq!(to_first, [], "a closed connection is sent nothing more");
}

#[test]
fn presence_on_another_branch_or_naming_a_character_not_here_is_not_shown() {
    let scratch = Scratch::new("branch");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0));
    let came_on = connection(&mut host);
    let offline = host.peer_place(
        came_on,
        &bens_presence(1, PresenceBranch::Started(bens_claim(1))),
        at(0),
    );
    assert_eq!(people(&offline, window.window), Vec::<Vec<_>>::new());
    let body = PresenceBody {
        author: AuthorId(20),
        name: String::new(),
        colour: author_colour(AuthorId(20)).to_owned(),
        branch: PresenceBranch::Main,
        windows: vec![PeerWindowPlace {
            window: 3,
            caret: Some(PresenceCaret::After(bens_claim(40))),
            selection: Some((bens_claim(40), bens_claim(41))),
        }],
    };
    let elsewhere = PeerPlace::Presence {
        opening: BEN,
        number: 2,
        body: body.encode(),
    };
    let output = host.peer_place(came_on, &elsewhere, at(0));
    assert_eq!(people(&output, window.window), Vec::<Vec<_>>::new());
}

#[test]
fn presence_of_this_opening_or_of_bytes_that_are_no_body_is_not_kept_and_one_of_another_format_is_passed_on_only() {
    let scratch = Scratch::new("bodies");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0));
    let (came_on, other) = (connection(&mut host), connection(&mut host));
    let own = PeerPlace::Presence {
        opening: host.folder.opening(),
        number: 99,
        body: vec![1],
    };
    assert_eq!(sent_to(&host.peer_place(came_on, &own, at(0)), other), []);
    let malformed = PeerPlace::Presence {
        opening: BEN,
        number: 1,
        body: vec![1, 0xff],
    };
    assert_eq!(sent_to(&host.peer_place(came_on, &malformed, at(0)), other), []);
    let later = PeerPlace::Presence {
        opening: BEN,
        number: 1,
        body: vec![2, 0xff],
    };
    let output = host.peer_place(came_on, &later.clone(), at(0));
    assert_eq!(sent_to(&output, other), [later]);
    assert_eq!(people(&output, window.window), Vec::<Vec<_>>::new());
}

#[test]
fn presence_of_more_than_256_openings_is_not_kept() {
    let scratch = Scratch::new("openings");
    let mut host = scratch.host();
    let (came_on, other) = (connection(&mut host), connection(&mut host));
    let presence = |opening: u64| PeerPlace::Presence {
        opening: OpeningId::from_random(opening),
        number: 1,
        body: vec![2],
    };
    for opening in 0..u64::try_from(PRESENCE_OPENINGS).unwrap() {
        host.peer_place(came_on, &presence(1000 + opening), at(0));
    }
    assert_eq!(sent_to(&host.peer_place(came_on, &presence(1), at(0)), other), []);
}

#[test]
fn anothers_preview_is_shown_named_by_its_claim_and_typed_by_the_author_their_presence_names() {
    let scratch = Scratch::new("preview");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0));
    let (came_on, other) = (connection(&mut host), connection(&mut host));
    host.peer_place(came_on, &bens_presence(1, PresenceBranch::Main), at(0));
    let output = host.peer_place(came_on, &bens_preview(3, 1, "red"), at(0));
    assert_eq!(sent_to(&output, other), [bens_preview(3, 1, "red")]);
    assert_eq!(
        previews(&output, window.window),
        Some(vec![TypingPreview {
            id: PreviewId::Claim(bens_claim(3)),
            typist: Typist::OtherDevice(Some("Ben".to_owned())),
            after: None,
            char_range: None,
            text: "red".to_owned(),
            caret: 1,
        }])
    );
    let older = host.peer_place(came_on, &bens_preview(3, 1, "re"), at(0));
    assert_eq!(
        (sent_to(&older, other), previews(&older, window.window)),
        (vec![], None)
    );
}

#[test]
fn a_preview_whose_claim_is_not_here_stays_the_longest_session_time_also_when_its_connection_closes() {
    let scratch = Scratch::new("preview-kept");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0));
    let came_on = connection(&mut host);
    host.peer_place(came_on, &bens_preview(3, 1, "red"), at(0));
    assert_eq!(previews(&host.forget_places_of(came_on, at(1)), window.window), None);
    let longest = host.replica.lock_times().longest;
    assert_eq!(host.deadline(), Some(at(longest)));
    assert_eq!(previews(&host.tick(at(longest - 1)), window.window), None);
    assert_eq!(previews(&host.tick(at(longest)), window.window), Some(vec![]));
}

#[test]
fn a_connection_brings_at_most_64_previews_whose_claim_is_not_here() {
    let scratch = Scratch::new("previews-waiting");
    let mut host = scratch.host();
    let (came_on, other) = (connection(&mut host), connection(&mut host));
    for counter in 0..u64::try_from(PREVIEWS_WAITING).unwrap() {
        host.peer_place(came_on, &bens_preview(100 + counter, 1, "a"), at(0));
    }
    assert_eq!(
        sent_to(&host.peer_place(came_on, &bens_preview(1, 1, "a"), at(0)), other),
        []
    );
    let from_other = host.peer_place(other, &bens_preview(1, 1, "a"), at(0));
    assert_eq!(sent_to(&from_other, came_on), [bens_preview(1, 1, "a")]);
}

/// Ben's replica with the document's creating step, which Ana's document host takes in, and his claim of what the
/// creating step put in, made at `time`, which she takes in too.
fn bens_replica_with_claim(
    host: &mut DocumentHost<MemoryStore>,
    time: u64,
) -> (claudia_core::replication::Replica, claudia_core::replication::LockEntry) {
    use claudia_core::replication::{AllowAll, DotRange, Key, Primitive, Primitives, Replica};
    use claudia_core::storage::SealedStep;
    let mut ben = Replica::new(BEN);
    let typing = Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("text"),
        after: None,
        text: "\u{2029}fox".to_owned(),
    }]);
    let creating = SealedStep::seal(ben.create(AuthorId(20), time, typing, &AllowAll).unwrap());
    host.receive(None, &creating, at(time)).unwrap();
    let holds = vec![DotRange {
        opening: BEN,
        first: 2,
        last: 4,
    }];
    let claim = ben.claim(AuthorId(20), time, &Branch::Main, holds).unwrap().clone();
    host.receive_lock(claim.clone(), at(time));
    (ben, claim)
}

/// Ben's claim, as [`bens_replica_with_claim`] makes it.
fn bens_claim_taken_in(host: &mut DocumentHost<MemoryStore>, time: u64) -> claudia_core::replication::LockEntry {
    bens_replica_with_claim(host, time).1
}

/// The `held` events `window` is sent in `output`.
fn held(output: &HostOutput, window: WindowId) -> Vec<Vec<crate::host::HeldWords>> {
    output
        .windows
        .iter()
        .filter(|(to, _)| *to == window)
        .filter_map(|(_, event)| match event {
            WindowEvent::Held(held) => Some(held.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_words_another_device_holds_are_shown_held_by_its_author_as_its_preview_places_them_until_the_longest_time() {
    let scratch = Scratch::new("held");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0));
    let came_on = connection(&mut host);
    let claim = bens_claim_taken_in(&mut host, 10);
    host.peer_place(came_on, &bens_presence(1, PresenceBranch::Main), at(10));
    let preview = PeerPlace::Preview {
        claim: claim.id,
        number: 1,
        body: PreviewBody {
            after: Some(bens_claim(1)),
            char_range: Some((bens_claim(2), bens_claim(4))),
            text: "fax".to_owned(),
            caret: 2,
        }
        .encode(),
    };
    let output = host.peer_place(came_on, &preview, at(10));
    let bens_words = crate::host::HeldWords {
        holder: crate::host::HeldBy::OtherDevice {
            claim: claim.id,
            name: Some("Ben".to_owned()),
        },
        after: Some(bens_claim(1)),
        stretch: Some((bens_claim(2), bens_claim(4))),
    };
    assert_eq!(held(&output, window.window), [vec![bens_words]]);
    let longest = host.replica.lock_times().longest;
    assert_eq!(host.deadline().map(|due| due.wall_seconds), Some(10 + PRESENCE_RESENT));
    host.peer_place(came_on, &bens_presence(2, PresenceBranch::Main), at(longest + 9));
    assert_eq!(held(&host.tick(at(longest + 9)), window.window), Vec::<Vec<_>>::new());
    assert_eq!(held(&host.tick(at(longest + 10)), window.window), [vec![]]);
}

#[test]
fn a_preview_that_names_characters_not_here_is_shown_once_they_come() {
    let scratch = Scratch::new("preview-not-here");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0));
    let came_on = connection(&mut host);
    let preview = PeerPlace::Preview {
        claim: bens_claim(9),
        number: 1,
        body: PreviewBody {
            after: Some(bens_claim(1)),
            char_range: Some((bens_claim(2), bens_claim(4))),
            text: "fax".to_owned(),
            caret: 2,
        }
        .encode(),
    };
    assert_eq!(
        previews(&host.peer_place(came_on, &preview, at(1)), window.window),
        None
    );
    bens_claim_taken_in(&mut host, 1);
    let (later, _) = host.attach(at(1));
    let shown = &later.welcome.previews;
    assert_eq!(
        shown.iter().map(|preview| preview.text.as_str()).collect::<Vec<_>>(),
        ["fax"]
    );
}

/// A device whose author is on a branch not started yet sends no presence, and so waits for no time to send it again.
#[test]
fn a_device_apart_on_a_branch_not_started_sends_no_presence_and_waits_for_no_resend() {
    let scratch = Scratch::new("apart");
    let mut host = scratch.host();
    bens_claim_taken_in(&mut host, 0);
    let ben = connection(&mut host);
    host.device_apart(at(1));
    assert_eq!(sent_to(&host.tick(at(5)), ben), []);
    assert!(host.deadline().is_none_or(|due| due > at(5)), "{:?}", host.deadline());
}

#[test]
fn a_device_just_subscribed_is_given_every_preview_known() {
    let scratch = Scratch::new("subscribe-previews");
    let mut host = scratch.host();
    let came_on = connection(&mut host);
    host.peer_place(came_on, &bens_preview(3, 1, "red"), at(0));
    let (later, _) = host.attach_connection();
    let known = host.subscribe_places(later, at(0));
    assert!(known.contains(&bens_preview(3, 1, "red")), "{known:?}");
}

#[test]
fn a_preview_of_this_opening_or_of_bytes_that_are_no_body_is_not_kept_and_one_of_another_format_is_passed_on_only() {
    let scratch = Scratch::new("preview-bodies");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0));
    let (came_on, other) = (connection(&mut host), connection(&mut host));
    let own = PeerPlace::Preview {
        claim: Dot {
            opening: host.folder.opening(),
            counter: 1,
        },
        number: 99,
        body: vec![1],
    };
    assert_eq!(sent_to(&host.peer_place(came_on, &own, at(0)), other), []);
    let malformed = PeerPlace::Preview {
        claim: bens_claim(3),
        number: 1,
        body: vec![1, 0xff],
    };
    assert_eq!(sent_to(&host.peer_place(came_on, &malformed, at(0)), other), []);
    let later = PeerPlace::Preview {
        claim: bens_claim(3),
        number: 1,
        body: vec![2, 0xff],
    };
    let output = host.peer_place(came_on, &later.clone(), at(0));
    assert_eq!(sent_to(&output, other), [later]);
    assert_eq!(previews(&output, window.window), None);
}

#[test]
fn a_preview_goes_when_its_claim_ends_and_one_of_a_claim_ended_is_not_kept() {
    let scratch = Scratch::new("preview-ended");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0));
    let (came_on, other) = (connection(&mut host), connection(&mut host));
    let (mut ben, claim) = bens_replica_with_claim(&mut host, 1);
    let preview = |number| PeerPlace::Preview {
        claim: claim.id,
        number,
        body: PreviewBody {
            after: Some(bens_claim(1)),
            char_range: Some((bens_claim(2), bens_claim(4))),
            text: "fax".to_owned(),
            caret: 2,
        }
        .encode(),
    };
    host.peer_place(came_on, &preview(1), at(1));
    let release = ben.release(AuthorId(20), 2, claim.id).unwrap().clone();
    host.receive_lock(release, at(2));
    assert_eq!(previews(&host.tick(at(2)), window.window), None, "gone already");
    let (later, _) = host.attach(at(2));
    assert_eq!(later.welcome.previews, []);
    assert_eq!(sent_to(&host.peer_place(came_on, &preview(2), at(2)), other), []);
}

#[test]
fn the_authors_presence_names_a_windows_caret_and_selection_by_the_characters_they_stand_at() {
    let scratch = Scratch::new("own-real");
    let mut host = scratch.host();
    bens_claim_taken_in(&mut host, 0);
    let (window, _) = host.attach(at(0));
    let ben = connection(&mut host);
    host.look(window.window, Some(WindowCharId::Real(bens_claim(2))), at(0));
    let selected = host.select(
        window.window,
        Some((WindowCharId::Real(bens_claim(2)), WindowCharId::Real(bens_claim(3)))),
        at(0),
    );
    let sent = sent_to(&selected, ben);
    let body = presence_body(sent.last().expect("a presence"));
    assert_eq!(
        body.windows,
        [PeerWindowPlace {
            window: window.window.number(),
            caret: Some(PresenceCaret::After(bens_claim(2))),
            selection: Some((bens_claim(2), bens_claim(3))),
        }]
    );
}
