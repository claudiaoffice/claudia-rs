//! Kept and delivered are two things (D3265), as the document host shows it: what comes goes on at once, whatever it follows, and
//! is shown once that is here.

use super::*;
use crate::host::ToPeer;

const fn at(wall_seconds: u64) -> HostNow {
    HostNow { wall_seconds }
}

/// A host that has the creating step, with two connections subscribed and caught up; the creating step, a step "a" after it, and
/// a step "z" that another device made after "a".
fn waiting_for_a(scratch: &Scratch) -> (DocumentHost<MemoryStore>, [ConnectionKey; 2], [SealedStep; 3]) {
    let hers = steps_of_a_peer(&["a"]);
    let mut other = Replica::new(OpeningId::from_random(78));
    for step in &hers {
        other.receive(step.clone(), &AllowAll).unwrap();
    }
    let his = other.make(AuthorId(8), 0, typing("z"), &AllowAll).unwrap();
    let steps = [&hers[0], &hers[1], his].map(SealedStep::seal);
    let mut host = host_with(scratch, &steps[..1]);
    let keys = [(); 2].map(|()| {
        let (key, have, _) = host.attach_connection(ToPeer::SOME, NOW);
        host.keep_first_have(key, have.clone());
        host.catch_up(key, &have, 0).unwrap();
        host.caught_up_received(key, NOW);
        key
    });
    (host, keys, steps)
}

fn steps_in(output: &HostOutput) -> Vec<(ConnectionKey, Vec<Dot>)> {
    let steps = output.connections.iter().filter_map(|(key, event)| match event {
        ConnectionEvent::Steps(steps) => Some((*key, ids(steps))),
        _ => None,
    });
    steps.collect()
}

fn asked_in(output: &HostOutput) -> Vec<ConnectionKey> {
    let asked = output.connections.iter();
    let asked = asked.filter(|(_, event)| matches!(event, ConnectionEvent::AskAnew(_)));
    asked.map(|(key, _)| *key).collect()
}

#[test]
fn a_step_whose_parent_is_not_here_goes_on_at_once_and_is_delivered_with_it() {
    let scratch = Scratch::new("kept-goes-on");
    let (mut host, [ana, ben], [_, a, z]) = waiting_for_a(&scratch);

    let output = host.receive(Some(ana), &z, NOW).unwrap();

    assert_eq!(steps_in(&output), [(ben, vec![z.id])]);
    assert!(host.have().steps.contains(z.id));
    assert!(!host.version_vector().contains(z.id), "not delivered");
    assert_eq!(host.buffer_shares.share_of(ana), (0, 0));
    let output = host.receive(Some(ben), &a, NOW).unwrap();
    assert_eq!(steps_in(&output), [(ana, vec![a.id])], "the other went on before");
    assert!(host.version_vector().contains(z.id));
}

#[test]
fn a_step_kept_stays_when_the_connection_that_brought_it_goes() {
    let scratch = Scratch::new("kept-stays");
    let (mut host, [ana, ben], [_, a, z]) = waiting_for_a(&scratch);
    host.receive(Some(ana), &z, NOW).unwrap();
    assert_eq!(asked_in(&host.detach_connection(ana)), []);
    host.receive(Some(ben), &a, NOW).unwrap();
    assert!(host.version_vector().contains(z.id));
}

#[test]
fn everybody_is_asked_for_what_a_kept_step_follows_a_few_times_and_again_once_somebody_new_connects() {
    let scratch = Scratch::new("kept-asks");
    let (mut host, [ana, ben], [_, a, z]) = waiting_for_a(&scratch);
    host.receive(Some(ana), &z, NOW).unwrap();
    assert_eq!(host.deadline(), Some(at(3)));
    let mut asked = Vec::new();
    for now in 0..200 {
        let to = asked_in(&host.tick(at(now)));
        if !to.is_empty() {
            assert_eq!(to, [ana, ben]);
            asked.push(now);
        }
    }
    assert_eq!(asked, [3, 8, 17, 34, 67]);
    host.attach_connection(ToPeer::SOME, at(200));
    assert_eq!(
        asked_in(&host.tick(at(203))),
        [ana, ben],
        "the new one is not caught up yet"
    );
    host.receive(Some(ben), &a, at(204)).unwrap();
    assert!(
        (204..400).all(|now| asked_in(&host.tick(at(now))).is_empty()),
        "nothing is missing"
    );
}

#[test]
fn a_meeting_that_brings_a_step_too_early_is_kept_once_and_forgotten_when_nothing_waits_and_nobody_is_connected() {
    let scratch = Scratch::new("kept-meeting");
    let (_, _, steps) = waiting_for_a(&scratch);
    let scratch = Scratch::new("kept-meeting-again");
    let mut host = host_with(&scratch, &steps[..1]);
    let (key, _, _) = host.attach_connection(ToPeer::SOME, NOW);
    host.keep_first_have(key, have_of(&steps));
    host.receive(Some(key), &steps[2], NOW).unwrap();
    let [kept] = host.met.unjudged.as_slice() else {
        panic!("one meeting is kept: {:?}", host.met.unjudged);
    };
    assert_eq!((kept.kept_before, kept.first), (1, true));
    host.receive(Some(key), &steps[2], NOW).unwrap();
    assert_eq!(host.met.unjudged.len(), 1);
    host.receive(Some(key), &steps[1], NOW).unwrap();
    assert_eq!(host.met.unjudged.len(), 1, "it may bring more");
    host.detach_connection(key);
    assert_eq!(host.met.unjudged, []);
}
