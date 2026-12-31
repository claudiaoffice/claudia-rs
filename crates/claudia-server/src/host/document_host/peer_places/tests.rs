use claudia_composes::TextAnchor;
use claudia_core::replication::AuthorId;
use claudia_core::storage::MemoryStore;

use super::*;
use crate::host::{
    BODY_FORMAT, PeerWindow, PlaceWindow, ReadBody, RequestToken, TextEdit, WindowCharId, WindowEvent, WindowId,
    WindowPlace,
};
use crate::program::{DocumentFolder, Settings};
use crate::signed_in::author_called;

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

    /// Ana's document host, opened at second 0.
    fn host(&self) -> DocumentHost<MemoryStore> {
        let folder = DocumentFolder::open(&self.0, self.0.join("Letter.claudia")).unwrap();
        crate::signed_in::open_host("Ana", folder, &Settings::default(), at(0), |_| {
            Ok(MemoryStore::default())
        })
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
    let (connection, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    host.subscribe_places(connection, at(0));
    connection
}

/// Ben's presence numbered `number`: on `branch`, one window whose caret is at the head of the text.
fn bens_presence(number: u64, branch: PresenceBranch) -> PeerPlace {
    PeerPlace::Presence {
        opening: BEN,
        number,
        body: PresenceBody {
            author: author_called("Ben"),
            colour: author_colour(author_called("Ben")).to_owned(),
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
            id: FIRST_PEER_WINDOW_ID,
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
    let (window, _) = host.attach(at(0)).unwrap();
    let (ben, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    let first = host.subscribe_places(ben, at(0));
    assert_eq!(first.len(), 1, "the author is present");
    assert_eq!(
        presence_body(&first[0]).windows,
        [PeerWindowPlace {
            window: window.window.number(),
            caret: None,
            selection: None,
        }],
        "a window that shows no caret yet is in the presence, for Who is here"
    );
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
    assert_eq!((body.author, body.branch), (author_called("Ana"), PresenceBranch::Main));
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
    let (ben, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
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
    let (window, _) = host.attach(at(0)).unwrap();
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
}

#[test]
fn a_device_just_subscribed_is_given_every_presence_known_and_the_authors_own() {
    let scratch = Scratch::new("known");
    let mut host = scratch.host();
    let came_on = connection(&mut host);
    host.peer_place(came_on, &bens_presence(4, PresenceBranch::Main), at(0));
    let (later, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    let known = host.subscribe_places(later, at(0));
    assert_eq!(known.len(), 2);
    assert_eq!(presence_body(&known[0]).author, author_called("Ana"));
    assert_eq!(known[1], bens_presence(4, PresenceBranch::Main));
}

#[test]
fn anothers_presence_is_forgotten_5_seconds_after_it_last_came() {
    let scratch = Scratch::new("forgotten");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0)).unwrap();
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
    let (window, _) = host.attach(at(0)).unwrap();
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
    let (window, _) = host.attach(at(0)).unwrap();
    let came_on = connection(&mut host);
    let offline = host.peer_place(
        came_on,
        &bens_presence(1, PresenceBranch::Started(bens_claim(1))),
        at(0),
    );
    assert_eq!(people(&offline, window.window), Vec::<Vec<_>>::new());
    let body = PresenceBody {
        author: author_called("Ben"),
        colour: author_colour(author_called("Ben")).to_owned(),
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
    let (window, _) = host.attach(at(0)).unwrap();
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
        body: vec![BODY_FORMAT, 0xff],
    };
    assert_eq!(sent_to(&host.peer_place(came_on, &malformed, at(0)), other), []);
    let later = PeerPlace::Presence {
        opening: BEN,
        number: 1,
        body: vec![9, 0xff],
    };
    let output = host.peer_place(came_on, &later.clone(), at(0));
    assert_eq!(sent_to(&output, other), [later]);
    assert_eq!(people(&output, window.window), Vec::<Vec<_>>::new());
}

/// The presence of somebody in the opening `opening`.
fn presence_in(opening: u64) -> PeerPlace {
    let PeerPlace::Presence { number, body, .. } = bens_presence(1, PresenceBranch::Main) else {
        panic!("a presence");
    };
    PeerPlace::Presence {
        opening: OpeningId::from_random(opening.into()),
        number,
        body,
    }
}

#[test]
fn presence_of_more_than_256_openings_is_not_kept() {
    let scratch = Scratch::new("openings");
    let mut host = scratch.host();
    let (came_on, other) = (connection(&mut host), connection(&mut host));
    for opening in 0..u64::try_from(PRESENCE_OPENINGS).unwrap() {
        host.peer_place(came_on, &presence_in(1000 + opening), at(0));
    }
    assert_eq!(sent_to(&host.peer_place(came_on, &presence_in(1), at(0)), other), []);
}

/// Must not break: E18.9. The key risk of passing on what can't be read: somebody makes up openings without end, and nobody sees any more who is there.
#[test]
fn must_not_break_presence_that_cannot_be_read_keeps_nobody_out() {
    let scratch = Scratch::new("made-up");
    let mut host = scratch.host();
    let keys: Vec<ConnectionKey> = (0..6).map(|_| connection(&mut host)).collect();
    let made_up = |opening: usize| PeerPlace::Presence {
        opening: OpeningId::from_random(1000 + opening as u128),
        number: 1,
        body: vec![9],
    };
    let mut kept = Vec::new();
    for (number, &from) in keys[..5].iter().enumerate() {
        let openings = (0..100).map(|opening| made_up(100 * number + opening));
        let passed_on = openings.filter(|place| !host.peer_place(from, place, at(0)).connections.is_empty());
        kept.push(passed_on.count());
    }
    assert_eq!(kept, [PRESENCES_UNREAD, 64, 64, 64, 0], "a share each, and 256 in all");
    let ben = host.peer_place(keys[5], &bens_presence(1, PresenceBranch::Main), at(0));
    assert_eq!(sent_to(&ben, keys[0]), [bens_presence(1, PresenceBranch::Main)]);
    assert_eq!(host.peer_people().len(), 1);
    assert_eq!(host.places.presences.len(), PRESENCE_OPENINGS);
}

/// Must not break: E18.9. Somebody on the way kept what Ben sent, and sends it again after he left: he would seem to be there.
#[test]
fn must_not_break_an_older_presence_sent_again_shows_nobody_who_left() {
    let scratch = Scratch::new("again");
    let mut host = scratch.host();
    let came_on = connection(&mut host);
    for number in [4, 5] {
        host.peer_place(came_on, &bens_presence(number, PresenceBranch::Main), at(0));
    }
    host.tick(at(PRESENCE_KEPT + 1));
    assert_eq!(host.peer_people(), []);
    host.peer_place(came_on, &bens_presence(4, PresenceBranch::Main), at(7));
    assert_eq!(host.peer_people(), []);
    host.peer_place(came_on, &bens_presence(6, PresenceBranch::Main), at(7));
    assert_eq!(host.peer_people().len(), 1, "he is back");
}

/// The connection it came on closed, and it comes another way before Ben's device sends the next: he was there all the time.
#[test]
fn the_same_presence_that_comes_another_way_after_its_connection_closed_is_shown() {
    let scratch = Scratch::new("another-way");
    let mut host = scratch.host();
    let (first, second) = (connection(&mut host), connection(&mut host));
    let presence = bens_presence(5, PresenceBranch::Main);
    host.peer_place(first, &presence, at(0));
    host.forget_places_of(first, at(0));
    assert_eq!(host.peer_people(), []);
    host.peer_place(second, &presence, at(1));
    assert_eq!(host.peer_people().len(), 1);
}

/// What somebody types is shown only if what they write is: not of who may only look, is out, or is not confirmed yet.
#[test]
fn a_preview_of_somebody_who_may_not_write_is_not_shown() {
    let scratch = Scratch::new("typist");
    let mut host = scratch.host();
    let came_on = connection(&mut host);
    host.peer_place(came_on, &bens_preview(3, 1, "red"), at(0));
    for (typist, shown) in [(author_called("Ben"), 1), (author_called("Mallory"), 0)] {
        host.places
            .previews
            .values_mut()
            .for_each(|preview| preview.typist = Some(typist));
        assert_eq!(host.peer_previews().len(), shown);
    }
}

#[test]
fn anothers_preview_is_shown_named_by_its_claim_and_typed_by_the_author_their_presence_names() {
    let scratch = Scratch::new("preview");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0)).unwrap();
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
    let (window, _) = host.attach(at(0)).unwrap();
    let came_on = connection(&mut host);
    host.peer_place(came_on, &bens_preview(3, 1, "red"), at(0));
    assert_eq!(previews(&host.forget_places_of(came_on, at(1)), window.window), None);
    let longest = host.replica().unwrap().lock_times().longest;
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
/// creating step put in, made at `time` on his clock, which she takes in at `seen` on hers.
fn bens_replica_with_claim(
    host: &mut DocumentHost<MemoryStore>,
    time: u64,
    seen: u64,
) -> (claudia_core::replication::Replica, claudia_core::replication::LockEntry) {
    use claudia_core::replication::{AllowAll, DotRange, Key, Primitive, Primitives, Replica};
    use claudia_core::storage::SealedStep;
    let mut ben = Replica::new(BEN);
    let typing = Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: "\u{2029}fox".to_owned(),
    }]);
    let creating = SealedStep::seal(ben.create(author_called("Ben"), time, typing, &AllowAll).unwrap());
    host.receive(None, &creating, at(seen)).unwrap();
    let holds = vec![DotRange {
        opening: BEN,
        first: 2,
        last: 4,
    }];
    let claim = ben
        .claim(author_called("Ben"), time, &Branch::Main, holds)
        .unwrap()
        .clone();
    host.receive_lock(&claim, at(seen));
    (ben, claim)
}

/// Ben's claim, as [`bens_replica_with_claim`] makes it.
fn bens_claim_taken_in(host: &mut DocumentHost<MemoryStore>, time: u64) -> claudia_core::replication::LockEntry {
    bens_replica_with_claim(host, time, time).1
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
    let (window, _) = host.attach(at(0)).unwrap();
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
    assert_eq!(
        held(&output, window.window),
        Vec::<Vec<_>>::new(),
        "shown already from the text, where the preview places them too"
    );
    assert_eq!(host.attach(at(10)).unwrap().0.welcome.held, [bens_words]);
    let longest = host.replica().unwrap().lock_times().longest;
    assert_eq!(host.deadline().map(|due| due.wall_seconds), Some(10 + PRESENCE_RESENT));
    host.peer_place(came_on, &bens_presence(2, PresenceBranch::Main), at(longest + 9));
    assert_eq!(held(&host.tick(at(longest + 9)), window.window), Vec::<Vec<_>>::new());
    assert_eq!(held(&host.tick(at(longest + 10)), window.window), [vec![]]);
}

#[test]
fn a_preview_that_names_characters_not_here_is_shown_once_they_come() {
    let scratch = Scratch::new("preview-not-here");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0)).unwrap();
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
    let (later, _) = host.attach(at(1)).unwrap();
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
    let (later, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    let known = host.subscribe_places(later, at(0));
    assert!(known.contains(&bens_preview(3, 1, "red")), "{known:?}");
}

#[test]
fn a_preview_of_this_opening_or_of_bytes_that_are_no_body_is_not_kept_and_one_of_another_format_is_passed_on_only() {
    let scratch = Scratch::new("preview-bodies");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0)).unwrap();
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
        body: vec![BODY_FORMAT, 0xff],
    };
    assert_eq!(sent_to(&host.peer_place(came_on, &malformed, at(0)), other), []);
    let later = PeerPlace::Preview {
        claim: bens_claim(3),
        number: 1,
        body: vec![9, 0xff],
    };
    let output = host.peer_place(came_on, &later.clone(), at(0));
    assert_eq!(sent_to(&output, other), [later]);
    assert_eq!(previews(&output, window.window), None);
}

#[test]
fn a_preview_goes_when_its_claim_ends_and_one_of_a_claim_ended_is_not_kept() {
    let scratch = Scratch::new("preview-ended");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0)).unwrap();
    let (came_on, other) = (connection(&mut host), connection(&mut host));
    let (mut ben, claim) = bens_replica_with_claim(&mut host, 1, 1);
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
    let release = ben.release(author_called("Ben"), 2, claim.id).unwrap().clone();
    host.receive_lock(&release, at(2));
    assert_eq!(previews(&host.tick(at(2)), window.window), None, "gone already");
    let (later, _) = host.attach(at(2)).unwrap();
    assert_eq!(later.welcome.previews, []);
    assert_eq!(sent_to(&host.peer_place(came_on, &preview(2), at(2)), other), []);
}

#[test]
fn the_authors_presence_names_a_windows_caret_and_selection_by_the_characters_they_stand_at() {
    let scratch = Scratch::new("own-real");
    let mut host = scratch.host();
    bens_claim_taken_in(&mut host, 0);
    let (window, _) = host.attach(at(0)).unwrap();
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

/// What [`PeerPlaces::deadline`] waits for, each alone, with a longest session time of 100 s.
#[test]
fn the_places_wait_for_a_presence_to_be_forgotten_a_preview_or_claim_to_end_and_the_next_resend() {
    let presence = PeerPresence {
        number: 1,
        body: vec![],
        read: None,
        came_at: 10,
        came_on: BTreeSet::new(),
    };
    let forgetting = PeerPlaces {
        presences: BTreeMap::from([(BEN, presence)]),
        ..PeerPlaces::default()
    };
    assert_eq!(forgetting.deadline(100), Some(10 + PRESENCE_KEPT + 1));

    let scratch = Scratch::new("deadline");
    let (ben, _, _) = scratch
        .host()
        .attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    let preview = PeerPreview {
        typist: None,
        number: 1,
        body: vec![],
        read: None,
        first_came: 30,
        came_on: ben,
    };
    let mut previewed = PeerPlaces {
        previews: BTreeMap::from([(bens_claim(1), preview)]),
        ..PeerPlaces::default()
    };
    assert_eq!(previewed.deadline(100), Some(130), "the preview's longest time");
    previewed.claims_seen = BTreeMap::from([(bens_claim(1), (25, 20))]);
    previewed.now = 50;
    assert_eq!(
        previewed.deadline(100),
        Some(120),
        "the claim's, from the earlier of made and seen"
    );
    previewed.claims_seen = BTreeMap::from([(bens_claim(1), (20, 25))]);
    assert_eq!(
        previewed.deadline(100),
        Some(120),
        "the claim's, from the earlier of made and seen"
    );
    previewed.now = 120;
    assert_eq!(
        previewed.deadline(100),
        Some(130),
        "a claim's time that is now waits no more"
    );

    let resending = PeerPlaces {
        subscribed: BTreeSet::from([ben]),
        own_presence: Some(OwnSent {
            plain: Vec::new(),
            number: 1,
            body: vec![],
            at: 40,
        }),
        now: 40,
        ..PeerPlaces::default()
    };
    assert_eq!(resending.deadline(100), Some(40 + PRESENCE_RESENT));
    let set_back = PeerPlaces { now: 30, ..resending };
    assert_eq!(
        set_back.deadline(100),
        Some(30 + PRESENCE_RESENT),
        "the clock went back"
    );
}

/// Ben's preview of his claim of what the creating step put in, numbered `number`.
fn bens_held_preview(claim: Dot, number: u64, text: &str) -> PeerPlace {
    PeerPlace::Preview {
        claim,
        number,
        body: PreviewBody {
            after: Some(bens_claim(1)),
            char_range: Some((bens_claim(2), bens_claim(4))),
            text: text.to_owned(),
            caret: 2,
        }
        .encode(),
    }
}

#[test]
fn a_caret_on_a_character_here_is_shown_and_a_selection_one_of_whose_ends_is_not_here_is_not() {
    let scratch = Scratch::new("caret-here");
    let mut host = scratch.host();
    bens_claim_taken_in(&mut host, 0);
    let (window, _) = host.attach(at(0)).unwrap();
    let came_on = connection(&mut host);
    let body = PresenceBody {
        author: author_called("Ben"),
        colour: author_colour(author_called("Ben")).to_owned(),
        branch: PresenceBranch::Main,
        windows: vec![PeerWindowPlace {
            window: 0,
            caret: Some(PresenceCaret::After(bens_claim(2))),
            selection: Some((bens_claim(2), bens_claim(40))),
        }],
    };
    let presence = PeerPlace::Presence {
        opening: BEN,
        number: 1,
        body: body.encode(),
    };
    let output = host.peer_place(came_on, &presence, at(0));
    assert_eq!(
        people(&output, window.window),
        [vec![WindowPlace {
            caret: Some(TextAnchor::After(bens_claim(2))),
            ..bens_place()
        }]]
    );
}

#[test]
fn a_newer_preview_takes_the_place_of_the_one_before() {
    let scratch = Scratch::new("preview-newer");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0)).unwrap();
    let (came_on, other) = (connection(&mut host), connection(&mut host));
    host.peer_place(came_on, &bens_preview(3, 1, "re"), at(0));
    let output = host.peer_place(came_on, &bens_preview(3, 2, "red"), at(0));
    assert_eq!(sent_to(&output, other), [bens_preview(3, 2, "red")]);
    let shown = previews(&output, window.window).expect("previews");
    assert_eq!(
        shown.iter().map(|preview| preview.text.as_str()).collect::<Vec<_>>(),
        ["red"]
    );
}

/// The texts of the previews a window attached at `now`, after the host's tick then, is shown, and the number of held
/// words it is shown.
fn shown_to_a_new_window(host: &mut DocumentHost<MemoryStore>, now: u64) -> (Vec<String>, usize) {
    host.tick(at(now));
    let (window, _) = host.attach(at(now)).unwrap();
    let texts = window
        .welcome
        .previews
        .iter()
        .map(|preview| preview.text.clone())
        .collect();
    (texts, window.welcome.held.len())
}

#[test]
fn held_words_and_their_preview_go_the_longest_time_after_the_claim_was_made_when_that_was_before_it_was_seen() {
    let scratch = Scratch::new("held-made");
    let mut host = scratch.host();
    let came_on = connection(&mut host);
    let (_, claim) = bens_replica_with_claim(&mut host, 0, 10);
    host.peer_place(came_on, &bens_held_preview(claim.id, 1, "fax"), at(10));
    let longest = host.replica().unwrap().lock_times().longest;
    assert_eq!(shown_to_a_new_window(&mut host, 10), (vec!["fax".to_owned()], 1));
    assert_eq!(
        shown_to_a_new_window(&mut host, longest - 1),
        (vec!["fax".to_owned()], 1)
    );
    assert_eq!(shown_to_a_new_window(&mut host, longest), (vec![], 0));
}

#[test]
fn held_words_and_their_preview_go_the_longest_time_after_the_claim_was_first_seen_when_that_was_before_it_was_made() {
    let scratch = Scratch::new("held-seen");
    let mut host = scratch.host();
    let came_on = connection(&mut host);
    let (_, claim) = bens_replica_with_claim(&mut host, 20, 10);
    host.peer_place(came_on, &bens_held_preview(claim.id, 1, "fax"), at(15));
    let longest = host.replica().unwrap().lock_times().longest;
    assert_eq!(
        shown_to_a_new_window(&mut host, longest + 9),
        (vec!["fax".to_owned()], 1)
    );
    assert_eq!(shown_to_a_new_window(&mut host, longest + 10), (vec![], 0));
}

/// The previews of this device's own in `places`: their claim and text.
fn own_previews(places: &[PeerPlace]) -> Vec<(Dot, String)> {
    places
        .iter()
        .filter_map(|place| match place {
            PeerPlace::Preview { claim, body, .. } => match PreviewBody::decode(body) {
                ReadBody::Read(read) => Some((*claim, read.text)),
                other => panic!("a preview body of this format, not {other:?}"),
            },
            PeerPlace::Presence { .. } => None,
        })
        .collect()
}

#[test]
fn what_the_author_types_goes_to_the_connections_as_the_preview_of_their_claim_each_time_it_changes() {
    let scratch = Scratch::new("own-preview");
    let mut host = scratch.host();
    let (mut ben, claim) = bens_replica_with_claim(&mut host, 0, 0);
    let release = ben.release(author_called("Ben"), 0, claim.id).unwrap().clone();
    host.receive_lock(&release, at(0));
    let (window, _) = host.attach(at(0)).unwrap();
    let ben = connection(&mut host);
    let own_opening = host.folder.opening();
    let mut typed = |text: &str, token: &str| {
        let edit = TextEdit {
            after: Some(WindowCharId::Real(bens_claim(4))),
            remove: None,
            text: text.to_owned(),
        };
        let (done, output) = host.replace_text(window.window, RequestToken(token.to_owned()), edit, at(1));
        assert!(done.is_ok(), "{done:?}");
        own_previews(&sent_to(&output, ben))
    };
    let first = typed("s", "1");
    let [(own_claim, _)] = first.as_slice() else {
        panic!("one preview, not {first:?}");
    };
    assert_eq!(own_claim.opening, own_opening);
    let second = typed("e", "2");
    assert_eq!(second.iter().map(|(claim, _)| claim).collect::<Vec<_>>(), [own_claim]);
    assert_ne!(first[0].1, second[0].1, "the text changed");
    drop(typed);
    let ticked = host.tick(at(1));
    assert_eq!(own_previews(&sent_to(&ticked, ben)), [], "nothing changed");
}

#[test]
fn presence_is_on_this_devices_branch_when_both_are_on_main_or_on_the_same_started_branch() {
    assert!(on_branch(PresenceBranch::Main, &Branch::Main));
    assert!(on_branch(
        PresenceBranch::Started(bens_claim(1)),
        &Branch::Id(bens_claim(1))
    ));
    assert!(!on_branch(
        PresenceBranch::Started(bens_claim(1)),
        &Branch::Id(bens_claim(2))
    ));
    assert!(!on_branch(PresenceBranch::Started(bens_claim(1)), &Branch::Main));
    assert!(!on_branch(PresenceBranch::Main, &Branch::Id(bens_claim(1))));
}

/// The `joined` and `left` events `window` is sent in `output`, in order.
fn joins_and_leaves(output: &HostOutput, window: WindowId) -> Vec<WindowEvent> {
    output
        .windows
        .iter()
        .filter(|(to, event)| *to == window && matches!(event, WindowEvent::Joined(_) | WindowEvent::Left(_)))
        .map(|(_, event)| event.clone())
        .collect()
}

/// Ben's window `window` as "Who is here" lists it, named by `id`.
fn ben_listed(id: u32) -> crate::host::PeerPerson {
    crate::host::PeerPerson {
        id,
        name: "Ben".to_owned(),
        colour: author_colour(author_called("Ben")).to_owned(),
    }
}

/// Ben's presence numbered `number` on main, with a window for each of `windows`, each at the head of the text.
fn bens_presence_with_windows(number: u64, windows: &[u64]) -> PeerPlace {
    PeerPlace::Presence {
        opening: BEN,
        number,
        body: PresenceBody {
            author: author_called("Ben"),
            colour: author_colour(author_called("Ben")).to_owned(),
            branch: PresenceBranch::Main,
            windows: windows
                .iter()
                .map(|&window| PeerWindowPlace {
                    window,
                    caret: Some(PresenceCaret::Start),
                    selection: None,
                })
                .collect(),
        }
        .encode(),
    }
}

#[test]
fn a_window_of_another_device_joins_who_is_here_with_its_authors_name_and_colour_and_leaves_when_it_goes() {
    let scratch = Scratch::new("joined");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0)).unwrap();
    let came_on = connection(&mut host);
    let first = FIRST_PEER_WINDOW_ID;
    assert_eq!(
        first, 0x8000_0000,
        "2^31, far above the numbers of the device's own windows"
    );
    let came = host.peer_place(came_on, &bens_presence_with_windows(1, &[0, 4]), at(0));
    assert_eq!(
        joins_and_leaves(&came, window.window),
        [
            WindowEvent::Joined(ben_listed(first)),
            WindowEvent::Joined(ben_listed(first + 1))
        ]
    );
    let (later, _) = host.attach(at(0)).unwrap();
    assert_eq!(later.welcome.peers, [ben_listed(first), ben_listed(first + 1)]);
    let closed = host.peer_place(came_on, &bens_presence_with_windows(2, &[4, 7]), at(1));
    assert_eq!(
        joins_and_leaves(&closed, window.window),
        [
            WindowEvent::Left(ben_listed(first)),
            WindowEvent::Joined(ben_listed(first + 2))
        ],
        "a window keeps its number"
    );
    let forgotten = host.tick(at(1 + PRESENCE_KEPT + 1));
    assert_eq!(
        joins_and_leaves(&forgotten, window.window),
        [
            WindowEvent::Left(ben_listed(first + 1)),
            WindowEvent::Left(ben_listed(first + 2))
        ]
    );
    assert!(host.places.window_ids.is_empty(), "{:?}", host.places.window_ids);
}

#[test]
fn a_window_of_another_device_on_another_branch_is_not_listed_and_its_numbers_go_with_its_connection() {
    let scratch = Scratch::new("joined-branch");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0)).unwrap();
    let came_on = connection(&mut host);
    let offline = host.peer_place(
        came_on,
        &bens_presence(1, PresenceBranch::Started(bens_claim(1))),
        at(0),
    );
    assert_eq!(joins_and_leaves(&offline, window.window), []);
    let (later, _) = host.attach(at(0)).unwrap();
    assert_eq!(later.welcome.peers, []);
    assert_eq!(host.places.window_ids.len(), 1);
    host.forget_places_of(came_on, at(0));
    assert!(host.places.window_ids.is_empty());
}

#[test]
fn the_words_another_device_holds_are_shown_from_the_text_while_its_preview_is_not_here_until_the_longest_time() {
    let scratch = Scratch::new("held-no-preview");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(0)).unwrap();
    let (mut ben, claim) = bens_replica_with_claim(&mut host, 0, 0);
    let unnamed = crate::host::HeldWords {
        holder: crate::host::HeldBy::OtherDevice {
            claim: claim.id,
            name: None,
        },
        after: Some(bens_claim(1)),
        stretch: Some((bens_claim(2), bens_claim(4))),
    };
    assert_eq!(shown_to_a_new_window(&mut host, 0), (vec![], 1));
    assert_eq!(host.attach(at(0)).unwrap().0.welcome.held, [unnamed]);
    let longest = host.replica().unwrap().lock_times().longest;
    assert_eq!(host.deadline(), Some(at(longest)), "the claim's longest time");
    assert_eq!(held(&host.tick(at(longest - 1)), window.window), Vec::<Vec<_>>::new());
    assert_eq!(held(&host.tick(at(longest)), window.window), [vec![]]);
    let _ = ben.release(author_called("Ben"), longest, claim.id);
}

#[test]
fn the_words_of_a_claim_with_no_preview_are_placed_by_the_held_characters_that_show() {
    let scratch = Scratch::new("held-in-text");
    let host = scratch.host();
    let holds = |first, last| {
        vec![claudia_core::replication::DotRange {
            opening: BEN,
            first,
            last,
        }]
    };
    assert_eq!(host.held_in_the_text(&holds(2, 4)), None, "no text yet");
    let mut host = host;
    bens_claim_taken_in(&mut host, 0);
    assert_eq!(
        host.held_in_the_text(&holds(1, 2)),
        Some((None, Some((bens_claim(1), bens_claim(2))))),
        "at the head of the text"
    );
    assert_eq!(
        host.held_in_the_text(&holds(3, 3)),
        Some((Some(bens_claim(2)), Some((bens_claim(3), bens_claim(3)))))
    );
    assert_eq!(host.held_in_the_text(&holds(40, 41)), None, "not in the text");
}

#[test]
fn deleted_characters_a_claim_holds_take_no_place_in_its_words_but_where_they_stand() {
    use claudia_core::replication::{AllowAll, DotRange, Key, Primitive, Primitives, Replica};
    use claudia_core::storage::SealedStep;
    let scratch = Scratch::new("held-deleted");
    let mut host = scratch.host();
    let mut ben = Replica::new(BEN);
    let typing = Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: "\u{2029}fox".to_owned(),
    }]);
    let creating = SealedStep::seal(ben.create(author_called("Ben"), 0, typing, &AllowAll).unwrap());
    host.receive(None, &creating, at(0)).unwrap();
    let range = |first, last| DotRange {
        opening: BEN,
        first,
        last,
    };
    let deleting = Primitives(vec![Primitive::Delete {
        sequence: Key::of_document("body"),
        ranges: vec![range(2, 2), range(4, 4)],
    }]);
    let deleted = SealedStep::seal(ben.make(author_called("Ben"), 0, deleting, &AllowAll).unwrap());
    host.receive(None, &deleted, at(0)).unwrap();
    assert_eq!(
        host.held_in_the_text(&[range(2, 4)]),
        Some((Some(bens_claim(1)), Some((bens_claim(3), bens_claim(3))))),
        "only the \"o\" shows"
    );
    assert_eq!(
        host.held_in_the_text(&[range(4, 4)]),
        Some((Some(bens_claim(3)), None)),
        "nothing shows: after the \"o\""
    );
}

#[test]
fn held_words_follow_the_preview_when_its_characters_are_here_and_the_text_when_they_are_not() {
    let scratch = Scratch::new("held-preview-or-text");
    let mut host = scratch.host();
    let came_on = connection(&mut host);
    let claim = bens_claim_taken_in(&mut host, 0);
    let preview = |number, after, char_range| PeerPlace::Preview {
        claim: claim.id,
        number,
        body: PreviewBody {
            after: Some(after),
            char_range: Some(char_range),
            text: "fa".to_owned(),
            caret: 2,
        }
        .encode(),
    };
    let placed = |host: &mut DocumentHost<MemoryStore>| {
        let held = host.attach(at(0)).unwrap().0.welcome.held;
        held.iter()
            .map(|words| (words.after, words.stretch))
            .collect::<Vec<_>>()
    };
    host.peer_place(
        came_on,
        &preview(1, bens_claim(1), (bens_claim(2), bens_claim(3))),
        at(0),
    );
    assert_eq!(
        placed(&mut host),
        [(Some(bens_claim(1)), Some((bens_claim(2), bens_claim(3))))],
        "by the preview"
    );
    host.peer_place(
        came_on,
        &preview(2, bens_claim(40), (bens_claim(41), bens_claim(42))),
        at(0),
    );
    assert_eq!(
        placed(&mut host),
        [(Some(bens_claim(1)), Some((bens_claim(2), bens_claim(4))))],
        "by the text, as the preview names characters not here"
    );
}

#[test]
fn the_windows_of_two_devices_keep_their_numbers_as_each_ones_presence_comes() {
    let scratch = Scratch::new("joined-two");
    let mut host = scratch.host();
    let came_on = connection(&mut host);
    host.peer_place(came_on, &bens_presence_with_windows(1, &[0]), at(0));
    let carl = OpeningId::from_random(0xca7);
    let carls = PeerPlace::Presence {
        opening: carl,
        number: 1,
        body: PresenceBody {
            author: AuthorId(30),
            colour: author_colour(AuthorId(30)).to_owned(),
            branch: PresenceBranch::Main,
            windows: vec![PeerWindowPlace {
                window: 5,
                caret: None,
                selection: None,
            }],
        }
        .encode(),
    };
    host.peer_place(came_on, &carls, at(0));
    let ids: Vec<(String, u32)> = host
        .attach(at(0))
        .unwrap()
        .0
        .welcome
        .peers
        .iter()
        .map(|person| (person.name.clone(), person.id))
        .collect();
    assert_eq!(
        ids,
        [
            ("Ben".to_owned(), FIRST_PEER_WINDOW_ID),
            ("Writer 30".to_owned(), FIRST_PEER_WINDOW_ID + 1)
        ]
    );
}

#[test]
fn the_authors_presence_is_sent_again_at_once_when_the_clock_was_set_back() {
    let scratch = Scratch::new("clock-back");
    let mut host = scratch.host();
    let (window, _) = host.attach(at(100)).unwrap();
    let ben = connection(&mut host);
    host.look(window.window, None, at(100));
    assert_eq!(sent_to(&host.tick(at(101)), ben), [], "not due yet");
    assert_eq!(sent_to(&host.tick(at(50)), ben).len(), 1, "the clock went back");
    assert_eq!(host.deadline(), Some(at(50 + PRESENCE_RESENT)));
    assert_eq!(sent_to(&host.tick(at(51)), ben), [], "due again from the new time");
}

#[test]
fn a_presence_colour_that_is_not_rrggbb_is_replaced_by_the_authors_own() {
    let body = |colour: &str| PresenceBody {
        author: author_called("Ben"),
        colour: colour.to_owned(),
        branch: PresenceBranch::Main,
        windows: vec![],
    };
    assert_eq!(shown_colour(&body("#A0b1C2")), "#A0b1C2");
    for colour in ["red", "#a0b1c", "#a0b1c2d", "url(x)", "#a0b1cg", "a0b1c2d"] {
        assert_eq!(
            shown_colour(&body(colour)),
            author_colour(author_called("Ben")),
            "{colour}"
        );
    }
}
