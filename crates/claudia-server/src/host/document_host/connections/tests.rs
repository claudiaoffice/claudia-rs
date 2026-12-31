use claudia_core::replication::{AllowAll, AuthorId, Key, LockEntry, OpeningId, Primitive, Primitives, Replica, Step};
use claudia_core::storage::{MemoryStore, PARENTS_LIMIT};

use super::*;
use crate::program::{DocumentFolder, Settings};

mod buffer_shares;
mod locked;
mod one_output;
mod openings;

/// The time the tests take steps in at.
const NOW: HostNow = HostNow { wall_seconds: 0 };

/// A folder of its own for one test, deleted when the test ends.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir()
            .join("claudia-server-tests")
            .join(format!("{}-connections-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    fn host(&self) -> DocumentHost<MemoryStore> {
        let folder = DocumentFolder::open(&self.0, self.0.join("Letter.claudia")).unwrap();
        let now = HostNow { wall_seconds: 0 };
        crate::signed_in::open_host("Ana", folder, &Settings::default(), now, |_| Ok(MemoryStore::default()))
            .unwrap()
            .0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn typing(text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: text.to_owned(),
    }])
}

/// Steps another device made: the creating step, then one step for each of `texts`, in the order made.
fn steps_of_a_peer(texts: &[&str]) -> Vec<Step<Primitives>> {
    let mut other = Replica::new(OpeningId::from_random(77));
    let author = AuthorId(7);
    let mut steps = vec![
        other
            .create(author, 0, Primitives::default(), &AllowAll)
            .unwrap()
            .clone(),
    ];
    for text in texts {
        steps.push(other.make(author, 0, typing(text), &AllowAll).unwrap().clone());
    }
    steps
}

/// Steps a third device made after the creating step `creating` of [`steps_of_a_peer`]: `creating` itself, then
/// `more` steps.
fn steps_of_another_peer(creating: &SealedStep, more: usize) -> Vec<Step<Primitives>> {
    let mut other = Replica::new(OpeningId::from_random(78));
    let creating = creating.unseal().unwrap();
    other.receive(creating.clone(), &AllowAll).unwrap();
    let mut steps = vec![creating];
    for _ in 0..more {
        steps.push(other.make(AuthorId(8), 0, typing("z"), &AllowAll).unwrap().clone());
    }
    steps
}

fn sealed(steps: &[Step<Primitives>]) -> Vec<SealedStep> {
    steps.iter().map(SealedStep::seal).collect()
}

/// A host that took in `steps`, from no connection.
fn host_with(scratch: &Scratch, steps: &[SealedStep]) -> DocumentHost<MemoryStore> {
    let mut host = scratch.host();
    for step in steps {
        host.receive(None, step, NOW).unwrap();
    }
    host
}

fn ids(steps: &[SealedStep]) -> Vec<Dot> {
    steps.iter().map(|step| step.id).collect()
}

fn have_of(steps: &[SealedStep]) -> Have {
    let mut replica = Replica::new(OpeningId::from_random(1));
    for step in steps {
        replica.receive(step.unseal().unwrap(), &AllowAll).unwrap();
    }
    Have {
        steps: replica.history().version_vector().clone(),
        locks: replica.acknowledged().locks,
    }
}

#[test]
fn a_connection_attached_is_told_what_is_here() {
    let scratch = Scratch::new("attach");
    let steps = sealed(&steps_of_a_peer(&["a"]));
    let mut host = host_with(&scratch, &steps);
    let (first, have, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    assert_eq!(have, have_of(&steps));
    assert_eq!(have, host.have());
    let (second, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    assert_ne!(first, second);
}

#[test]
fn catch_up_sends_what_the_other_lacks_in_the_order_stored_and_subscribes_with_the_last_part() {
    let scratch = Scratch::new("catch-up");
    let steps = sealed(&steps_of_a_peer(&["a", "b", "c"]));
    let mut host = host_with(&scratch, &steps);
    let (connection, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    let theirs = have_of(&steps[..2]);
    let part = host.catch_up(connection, &theirs, 0).unwrap();
    assert_eq!(part, CatchUpPart::LastSteps(steps[2..].to_vec()));
    let more = sealed(&steps_of_a_peer(&["a", "b", "c", "d"]));
    let events = host.receive(None, &more[4], NOW).unwrap();
    assert_eq!(
        events.connections,
        [(connection, ConnectionEvent::Steps(vec![more[4].clone()]))]
    );
}

#[test]
fn catch_up_of_one_that_lacks_nothing_is_an_empty_last_part() {
    let scratch = Scratch::new("nothing");
    let steps = sealed(&steps_of_a_peer(&["a"]));
    let mut host = host_with(&scratch, &steps);
    let (connection, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    assert_eq!(
        host.catch_up(connection, &have_of(&steps), 0),
        Ok(CatchUpPart::LastSteps(Vec::new()))
    );
}

#[test]
fn catch_up_goes_in_parts_of_at_most_200_steps_and_a_connection_is_not_subscribed_before_the_last() {
    let scratch = Scratch::new("parts");
    let texts = vec!["a"; 250];
    let steps = sealed(&steps_of_a_peer(&texts));
    let mut host = host_with(&scratch, &steps[..250]);
    let (connection, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    let theirs = Have::default();
    let Ok(CatchUpPart::Steps(first)) = host.catch_up(connection, &theirs, 0) else {
        panic!("a first part, with more after it");
    };
    assert_eq!(ids(&first), ids(&steps[..PART_STEPS]));
    assert_eq!(host.receive(None, &steps[250], NOW).unwrap().connections, []);
    let last = host.catch_up(connection, &theirs, PART_STEPS).unwrap();
    assert_eq!(last, CatchUpPart::LastSteps(steps[PART_STEPS..].to_vec()));
}

#[test]
fn a_part_may_hold_exactly_64_kib() {
    let half = "h".repeat(PART_BYTES / 2);
    let of = |last: &str| sealed(&steps_of_a_peer(&[&half, last]));
    let bytes = |steps: &[SealedStep]| steps[1..].iter().map(|step| step.bytes.len()).sum::<usize>();
    // As long as it takes for both to fill the part, and one byte longer.
    let rough = "r".repeat(PART_BYTES / 4);
    let fits = "f".repeat(rough.len() + PART_BYTES - bytes(&of(&rough)));
    let longer = format!("{fits}f");
    assert_eq!(bytes(&of(&fits)), PART_BYTES);
    for (last, sent_at_once) in [(&fits, 2), (&longer, 1)] {
        let scratch = Scratch::new(&format!("exactly-{sent_at_once}"));
        let steps = of(last);
        let mut host = host_with(&scratch, &steps);
        let (connection, _, _) = host.attach_connection(crate::host::ToPeer::SOME, NOW);
        let part = host.catch_up(connection, &have_of(&steps[..1]), 0).unwrap();
        let (CatchUpPart::Steps(sent) | CatchUpPart::LastSteps(sent)) = part;
        assert_eq!(sent.len(), sent_at_once);
    }
}

/// What the store can't give is said, and nothing is sent for it.
#[test]
fn nothing_is_sent_for_what_was_made_here_and_the_store_can_t_give() {
    let scratch = Scratch::new("not-given");
    let steps = steps_of_a_peer(&["a", "b"]);
    let mut host = host_with(&scratch, &sealed(&steps[..2]));
    let (connection, have, _) = host.attach_connection(crate::host::ToPeer::SOME, NOW);
    host.catch_up(connection, &have, 0).unwrap();
    let mut other = Replica::new(OpeningId::from_random(77));
    other.receive(steps[0].clone(), &AllowAll).unwrap();
    let claim = other
        .begin_session(
            AuthorId(7),
            0,
            &claudia_core::replication::Branch::Main,
            Key::of_document("body"),
            0..0,
            0,
        )
        .unwrap()
        .claim()
        .unwrap();
    let entries = other.lock_entries();
    let entry = entries.iter().find(|entry| entry.id == claim).unwrap();
    let step = |at: usize| MadeHere::Step(steps[at].clone());
    assert_eq!(host.made_to_connections(&[step(2)]), []);
    assert_eq!(host.made_to_connections(&[MadeHere::Lock(LockEntry::clone(entry))]), []);
    assert_eq!(host.made_to_connections(&[step(1)]).len(), 1);
}

#[test]
fn a_part_holds_at_most_64_kib_unless_one_step_alone_is_larger() {
    let scratch = Scratch::new("bytes");
    let quarter = "q".repeat(PART_BYTES / 4);
    let larger = "l".repeat(PART_BYTES + 1);
    let steps = sealed(&steps_of_a_peer(&[&quarter, &quarter, &quarter, &larger, &quarter]));
    let mut host = host_with(&scratch, &steps);
    let (connection, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    let theirs = have_of(&steps[..1]);
    // Three quarters and the bytes around them fit; a fourth step would not.
    assert_eq!(
        host.catch_up(connection, &theirs, 0),
        Ok(CatchUpPart::Steps(steps[1..4].to_vec()))
    );
    assert_eq!(
        host.catch_up(connection, &theirs, 3),
        Ok(CatchUpPart::Steps(steps[4..5].to_vec()))
    );
    assert_eq!(
        host.catch_up(connection, &theirs, 4),
        Ok(CatchUpPart::LastSteps(steps[5..].to_vec()))
    );
}

/// Must not break: E18.9. The key risk of syncing steps: a step a device received must reach every other device it
/// is connected to, stored first (D3050), and never go back to the one it came from.
#[test]
fn must_not_break_a_step_received_is_passed_on_to_every_other_connection_subscribed() {
    let scratch = Scratch::new("pass-on");
    let steps = sealed(&steps_of_a_peer(&["a"]));
    let mut host = host_with(&scratch, &steps[..1]);
    let mut subscribed = || {
        let (connection, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
        host.catch_up(connection, &host.have(), 0).unwrap();
        connection
    };
    let (came_from, ben, cleo) = (subscribed(), subscribed(), subscribed());
    let (catching_up, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    let events = host.receive(Some(came_from), &steps[1], NOW).unwrap();
    let passed = ConnectionEvent::Steps(vec![steps[1].clone()]);
    assert_eq!(events.connections, [(ben, passed.clone()), (cleo, passed)]);
    assert!(host.replica().unwrap().store().step(steps[1].id).unwrap().is_some());
    assert!(!events.connections.iter().any(|&(key, _)| key == catching_up));
}

#[test]
fn a_step_that_waited_for_the_one_it_follows_is_passed_on_with_it_as_stored() {
    let scratch = Scratch::new("waited");
    let steps = sealed(&steps_of_a_peer(&["a", "b"]));
    let mut host = host_with(&scratch, &steps[..1]);
    let (connection, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    host.catch_up(connection, &host.have(), 0).unwrap();
    assert_eq!(host.receive(None, &steps[2], NOW).unwrap(), HostOutput::default());
    let events = host.receive(None, &steps[1], NOW).unwrap();
    assert_eq!(
        events.connections,
        [(connection, ConnectionEvent::Steps(steps[1..].to_vec()))]
    );
}

#[test]
fn a_step_here_already_is_passed_on_to_no_one() {
    let scratch = Scratch::new("twice");
    let steps = sealed(&steps_of_a_peer(&[]));
    let mut host = host_with(&scratch, &steps);
    let (connection, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    host.catch_up(connection, &Have::default(), 0).unwrap();
    assert_eq!(host.receive(None, &steps[0], NOW), Ok(HostOutput::default()));
}

#[test]
fn bytes_that_are_no_step_are_refused_as_malformed() {
    let scratch = Scratch::new("malformed");
    let mut host = scratch.host();
    let mut damaged = sealed(&steps_of_a_peer(&[])).remove(0);
    damaged.bytes.push(0);
    assert_eq!(host.receive(None, &damaged, NOW), Err(StepRefusal::Malformed));
}

/// A locked document can't count them, and passes the step on (D3267): were it refused here, no two honest devices could go on.
#[test]
fn a_step_with_more_parents_than_the_limit_is_kept_and_passed_on_and_delivered_nowhere() {
    let scratch = Scratch::new("parents");
    let mut host = scratch.host();
    let mut step = steps_of_a_peer(&["a"]).remove(1);
    let parent = step.parents[0];
    step.parents = vec![parent; PARENTS_LIMIT + 1];
    let creating = SealedStep::seal(&steps_of_a_peer(&[]).remove(0));
    host.receive(None, &creating, NOW).unwrap();
    let (connection, _, _) = host.attach_connection(crate::host::ToPeer::SOME, NOW);
    host.catch_up(connection, &host.have(), 0).unwrap();
    let sealed = SealedStep::seal(&step);
    let taken = host.receive(None, &sealed, NOW).unwrap();
    assert_eq!(taken.connections, [(connection, ConnectionEvent::Steps(vec![sealed]))]);
    assert!(host.have().steps.contains(step.id));
    assert!(!host.version_vector().contains(step.id));
}

#[test]
fn the_first_haves_are_kept_and_a_later_have_does_not_replace_them() {
    let scratch = Scratch::new("first-haves");
    let steps = sealed(&steps_of_a_peer(&["a"]));
    let mut host = host_with(&scratch, &steps[..1]);
    let (connection, ours, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    assert_eq!(host.first_haves(connection), None);
    let theirs = have_of(&steps);
    host.keep_first_have(connection, theirs.clone());
    host.keep_first_have(connection, Have::default());
    assert_eq!(host.first_haves(connection), Some(FirstHaves { ours, theirs }));
}

/// Taiga #1248: the first have of the later of two connections to a device may come before that of the earlier one, by which
/// the meeting is judged all the same (D3182).
#[test]
fn the_earlier_connection_judges_the_meeting_also_when_its_first_have_comes_last() {
    let scratch = Scratch::new("judging");
    let steps = sealed(&steps_of_a_peer(&["a"]));
    let mut host = host_with(&scratch, &steps[..1]);
    let (earlier, _, _) = host.attach_connection(crate::host::ToPeer::SOME, NOW);
    host.receive(None, &steps[1], NOW).unwrap();
    let (later, _, _) = host.attach_connection(crate::host::ToPeer::SOME, NOW);
    let theirs = have_of(&steps);
    host.keep_first_have(later, theirs.clone());
    assert_eq!(host.connections.judging(later), host.first_haves(later));
    host.keep_first_have(earlier, theirs);
    assert_ne!(host.first_haves(earlier), host.first_haves(later));
    for connection in [earlier, later] {
        assert_eq!(host.connections.judging(connection), host.first_haves(earlier));
    }
}

#[test]
fn whether_the_other_said_caught_up_is_kept_until_the_connection_detaches() {
    let scratch = Scratch::new("caught-up");
    let mut host = scratch.host();
    let (connection, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    let (other, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    assert!(!host.has_caught_up_received(connection));
    host.caught_up_received(connection, NOW);
    assert!(host.has_caught_up_received(connection));
    assert!(!host.has_caught_up_received(other));
    host.detach_connection(connection);
    assert!(!host.has_caught_up_received(connection));
    assert_eq!(host.first_haves(connection), None);
}

#[test]
fn a_connection_detached_is_sent_nothing_more() {
    let scratch = Scratch::new("detached");
    let steps = sealed(&steps_of_a_peer(&[]));
    let mut host = scratch.host();
    let (connection, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    host.catch_up(connection, &Have::default(), 0).unwrap();
    host.detach_connection(connection);
    host.keep_first_have(connection, Have::default());
    host.caught_up_received(connection, NOW);
    assert_eq!(
        host.catch_up(connection, &Have::default(), 0),
        Ok(CatchUpPart::LastSteps(Vec::new()))
    );
    assert_eq!(host.receive(None, &steps[0], NOW).unwrap().connections, []);
}

/// Taiga #1062: the connections a first replica attached before its document came keep their keys and how they stood,
/// those caught up are handed back to be told again, and no key given then, also to a connection closed since, is
/// given again.
#[test]
fn connections_taken_over_keep_their_keys_and_no_key_given_before_is_given_again() {
    let scratch = Scratch::new("taken-over");
    let mut host = scratch.host();
    let mut awaiting = AttachedConnections::default();
    let keys: Vec<ConnectionKey> = (0..3)
        .map(|_| awaiting.attach(crate::host::ToPeer::SOME, Have::default()))
        .collect();
    awaiting.caught_up_received(keys[1]);
    awaiting.detach(keys[2]);
    assert_eq!(host.take_over_connections(awaiting), [keys[1]]);
    assert!(!host.has_caught_up_received(keys[1]));
    assert_eq!(host.attached_connections(), 2);
    let (next, _, _) = host.attach_connection(crate::host::ToPeer::SOME, NOW);
    assert_eq!(next, ConnectionKey(3));
}

mod kept_and_delivered;

/// The other end passes over all it is sent, as with an opening it doesn't take: each part comes once, and catch-up ends.
#[test]
fn must_not_break_catch_up_ends_when_the_other_end_keeps_nothing() {
    let scratch = Scratch::new("keeps-nothing");
    let steps = sealed(&steps_of_a_peer(&vec!["a"; 2 * PART_STEPS + 50]));
    let mut host = host_with(&scratch, &steps);
    let (connection, ..) = host.attach_connection(crate::host::ToPeer::SOME, NOW);
    let nothing = Have::default();
    let (mut sent, mut parts) = (Vec::new(), 0);
    loop {
        parts += 1;
        assert!(parts < 10, "it repeats itself");
        match host.catch_up(connection, &nothing, sent.len()).unwrap() {
            CatchUpPart::Steps(part) => sent.extend(part),
            CatchUpPart::LastSteps(part) => {
                sent.extend(part);
                break;
            }
        }
    }
    assert_eq!((parts, sent), (3, steps));
}
