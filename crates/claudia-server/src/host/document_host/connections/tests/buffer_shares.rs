//! Each connection's buffer share (D3163) and where a step that waited goes (D3162), as the
//! document host keeps them.

use super::*;
use crate::host::{BUFFER_SHARE_BYTES, BUFFER_SHARE_STEPS};

/// A host that has `steps[0]`, the creating step, and `count` connections subscribed to it.
fn subscribed(
    scratch: &Scratch,
    steps: &[SealedStep],
    count: usize,
) -> (DocumentHost<MemoryStore>, Vec<ConnectionKey>) {
    let mut host = host_with(scratch, &steps[..1]);
    let connections = (0..count)
        .map(|_| {
            let (connection, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
            host.catch_up(connection, &host.have(), 0).unwrap();
            connection
        })
        .collect();
    (host, connections)
}

/// The haves sent in `events`, by connection.
fn asked_anew(events: &HostOutput) -> Vec<ConnectionKey> {
    events
        .connections
        .iter()
        .filter(|(_, event)| matches!(event, ConnectionEvent::AskAnew(_)))
        .map(|&(connection, _)| connection)
        .collect()
}

/// Found in #1059's review: a step that waited went back to the connection that brought it.
#[test]
fn a_step_released_from_the_buffer_goes_to_every_connection_but_the_one_that_brought_it() {
    let scratch = Scratch::new("released");
    let steps = sealed(&steps_of_a_peer(&["a", "b"]));
    let (mut host, connections) = subscribed(&scratch, &steps, 3);
    let [ana, ben, cem] = <[_; 3]>::try_from(connections).unwrap();
    assert_eq!(host.receive(Some(ana), &steps[2], NOW).unwrap(), HostOutput::default());

    let events = host.receive(Some(ben), &steps[1], NOW).unwrap();

    assert_eq!(
        events.connections,
        [
            (ana, ConnectionEvent::Steps(vec![steps[1].clone()])),
            (ben, ConnectionEvent::Steps(vec![steps[2].clone()])),
            (cem, ConnectionEvent::Steps(steps[1..].to_vec())),
        ]
    );
}

#[test]
fn a_full_buffer_share_drops_only_that_connections_steps_and_asks_it_anew() {
    let scratch = Scratch::new("full-share");
    let texts = vec!["a"; BUFFER_SHARE_STEPS + 1];
    let steps = sealed(&steps_of_a_peer(&texts));
    let other = sealed(&steps_of_another_peer(&steps[0], 2));
    let (mut host, connections) = subscribed(&scratch, &steps, 2);
    let [ana, ben] = <[_; 2]>::try_from(connections).unwrap();
    host.connections.caught_up_received(ana);
    host.receive(Some(ben), &other[2], NOW).unwrap();
    // Steps 2 to 1001 wait for step 1, which does not come.
    for step in &steps[2..=BUFFER_SHARE_STEPS] {
        assert_eq!(host.receive(Some(ana), step, NOW).unwrap(), HostOutput::default());
    }
    assert_eq!(host.buffer_shares.share_of(ana).0, BUFFER_SHARE_STEPS - 1);

    let events = host.receive(Some(ana), &steps[BUFFER_SHARE_STEPS + 1], NOW).unwrap();

    assert_eq!(asked_anew(&events), [ana]);
    assert_eq!(
        events.connections,
        [(ana, ConnectionEvent::AskAnew(have_of(&steps[..1])))],
        "the have holds only what was delivered"
    );
    assert!(
        steps[2..]
            .iter()
            .all(|step| !host.replica().unwrap().keeper().is_waiting(step.id))
    );
    assert!(
        host.replica().unwrap().keeper().is_waiting(other[2].id),
        "another connection's share stays"
    );
    assert_eq!(host.replica().unwrap().keeper().waiting(), 1);
    assert_eq!(host.buffer_shares.share_of(ana), (0, 0));
    // Catch-up offers them again, in the order stored, each after what it follows.
    for step in &steps[1..] {
        host.receive(Some(ana), step, NOW).unwrap();
    }
    assert_eq!(host.have(), have_of(&steps));
}

/// A peer's steps: the creating step, a step "a" the tests hold back, then five large steps whose sealed bytes come to
/// `waiting` exactly, the last sized to make it so.
fn steps_of_sealed_bytes(waiting: usize) -> Vec<SealedStep> {
    let mut other = Replica::new(OpeningId::from_random(77));
    let author = AuthorId(7);
    let mut steps = vec![SealedStep::seal(
        other.create(author, 0, Primitives::default(), &AllowAll).unwrap(),
    )];
    steps.push(SealedStep::seal(other.make(author, 0, typing("a"), &AllowAll).unwrap()));
    let large = "x".repeat(BUFFER_SHARE_BYTES / 5);
    for _ in 0..4 {
        steps.push(SealedStep::seal(
            other.make(author, 0, typing(&large), &AllowAll).unwrap(),
        ));
    }
    let so_far: usize = steps[2..].iter().map(|step| step.bytes.len()).sum();
    let mut length = waiting - so_far - 64;
    loop {
        let last = SealedStep::seal(
            other
                .clone()
                .make(author, 0, typing(&"x".repeat(length)), &AllowAll)
                .unwrap(),
        );
        let total = so_far + last.bytes.len();
        if total == waiting {
            steps.push(last);
            return steps;
        }
        length = length + waiting - total;
    }
}

#[test]
fn a_buffer_share_is_full_at_exactly_16_mib_of_sealed_bytes() {
    for (waiting, full) in [(BUFFER_SHARE_BYTES - 1, false), (BUFFER_SHARE_BYTES, true)] {
        let scratch = Scratch::new(&format!("bytes-{waiting}"));
        let steps = steps_of_sealed_bytes(waiting);
        let (mut host, connections) = subscribed(&scratch, &steps, 1);
        host.connections.caught_up_received(connections[0]);
        for step in &steps[2..6] {
            assert_eq!(
                host.receive(Some(connections[0]), step, NOW).unwrap(),
                HostOutput::default()
            );
        }

        let events = host.receive(Some(connections[0]), &steps[6], NOW).unwrap();

        let asked: &[ConnectionKey] = if full { &connections } else { &[] };
        assert_eq!(asked_anew(&events), asked, "{waiting} bytes waiting");
        assert_eq!(host.replica().unwrap().keeper().waiting(), if full { 0 } else { 5 });
    }
}

#[test]
fn a_connection_that_closes_drops_what_it_brought_that_waits_and_asks_anew_those_that_brought_it_again() {
    let scratch = Scratch::new("closes");
    let steps = sealed(&steps_of_a_peer(&["a", "b"]));
    let (mut host, connections) = subscribed(&scratch, &steps, 3);
    let [ana, ben, cem] = <[_; 3]>::try_from(connections).unwrap();
    host.receive(Some(ana), &steps[2], NOW).unwrap();
    assert_eq!(host.receive(Some(ben), &steps[2], NOW).unwrap(), HostOutput::default());

    let asked = host.detach_connection(ana);

    assert_eq!(
        asked.connections,
        [(ben, ConnectionEvent::AskAnew(have_of(&steps[..1])))]
    );
    assert!(!host.replica().unwrap().keeper().is_waiting(steps[2].id));
    assert_eq!(host.detach_connection(cem).connections, [], "nothing of it waited");
    let events = host.receive(Some(ben), &steps[1], NOW).unwrap();
    assert_eq!(events.connections, [], "the step dropped is not released");
}

#[test]
fn a_step_from_no_connection_that_waits_counts_in_no_buffer_share() {
    let scratch = Scratch::new("no-connection");
    let steps = sealed(&steps_of_a_peer(&["a", "b"]));
    let (mut host, connections) = subscribed(&scratch, &steps, 1);
    host.receive(None, &steps[2], NOW).unwrap();
    assert_eq!(host.detach_connection(connections[0]).connections, []);
    assert!(host.replica().unwrap().keeper().is_waiting(steps[2].id));
}

#[test]
fn a_step_released_from_the_buffer_goes_to_none_of_the_connections_that_brought_it() {
    let scratch = Scratch::new("brought-again");
    let steps = sealed(&steps_of_a_peer(&["a", "b"]));
    let (mut host, connections) = subscribed(&scratch, &steps, 3);
    let [ana, ben, cem] = <[_; 3]>::try_from(connections).unwrap();
    host.receive(Some(ana), &steps[2], NOW).unwrap();
    host.receive(Some(ben), &steps[2], NOW).unwrap();

    let events = host.receive(Some(cem), &steps[1], NOW).unwrap();

    assert_eq!(
        events.connections,
        [
            (ana, ConnectionEvent::Steps(vec![steps[1].clone()])),
            (ben, ConnectionEvent::Steps(vec![steps[1].clone()])),
            (cem, ConnectionEvent::Steps(vec![steps[2].clone()])),
        ]
    );
}

#[test]
fn a_step_from_a_connection_detached_counts_in_no_buffer_share() {
    let scratch = Scratch::new("detached-share");
    let steps = sealed(&steps_of_a_peer(&["a", "b"]));
    let (mut host, connections) = subscribed(&scratch, &steps, 1);
    host.detach_connection(connections[0]);

    host.receive(Some(connections[0]), &steps[2], NOW).unwrap();

    assert_eq!(host.buffer_shares.share_of(connections[0]), (0, 0));
    assert_eq!(host.buffer_shares.bringers(Waiting::Step(steps[2].id)), []);
}

/// Steps a window makes (Taiga #1044) go to every connection subscribed, as from no connection.
#[test]
fn steps_from_no_connection_go_to_every_connection_subscribed() {
    let scratch = Scratch::new("to-connections");
    let steps = sealed(&steps_of_a_peer(&["a"]));
    let (host, connections) = subscribed(&scratch, &steps, 2);
    let passed = ConnectionEvent::Steps(steps[1..].to_vec());
    assert_eq!(
        host.to_connections(&steps[1..], None),
        [(connections[0], passed.clone()), (connections[1], passed.clone())]
    );
    assert_eq!(
        host.to_connections(&steps[1..], Some(connections[0])),
        [(connections[1], passed)]
    );
}

/// Taiga #1201: a step lost on a connection that stays up is asked for again by the connection that brought the step
/// that waits for it, 2 s after it began to wait and again while it waits; once it came, nothing is asked.
#[test]
fn a_connection_whose_step_waits_is_asked_anew_after_2_seconds_and_again_while_it_waits() {
    let scratch = Scratch::new("waits-asked-anew");
    let steps = sealed(&steps_of_a_peer(&["lost", "after"]));
    let (mut host, connections) = subscribed(&scratch, &steps, 2);
    let [ana, ben] = <[_; 2]>::try_from(connections).unwrap();
    let at = |wall_seconds| HostNow { wall_seconds };
    host.caught_up_received(ana, at(0));
    assert_eq!(host.deadline(), None, "nothing waits");
    host.receive(Some(ana), &steps[2], at(10)).unwrap();
    // Ben brings it again, but his end has not said caught up: his catch-up asks for what follows anyway.
    host.receive(Some(ben), &steps[2], at(11)).unwrap();
    assert_eq!(host.deadline(), Some(at(13)));

    assert_eq!(asked_anew(&host.tick(at(12))), [], "not before it waited 2 s");
    let events = host.tick(at(13));
    assert_eq!(
        events.connections,
        [(ana, ConnectionEvent::AskAnew(have_of(&steps[..1])))],
        "only a connection that brought what waits and whose other end said caught up, with what is here"
    );
    assert_eq!(asked_anew(&host.tick(at(15))), []);
    assert_eq!(asked_anew(&host.tick(at(16))), [ana], "again while it waits");

    host.receive(Some(ana), &steps[1], at(17)).unwrap();
    assert_eq!(host.deadline(), None, "nothing waits once the lost step came");
    assert_eq!(asked_anew(&host.tick(at(20))), []);
}

/// Before the other end said caught up, it goes on with what comes next: asked at once, it would only send a part more.
#[test]
fn what_is_dropped_during_catch_up_is_asked_for_once_the_other_end_is_caught_up() {
    let scratch = Scratch::new("dropped-in-catch-up");
    let steps = sealed(&steps_of_a_peer(&vec!["a"; BUFFER_SHARE_STEPS + 1]));
    let mut host = host_with(&scratch, &steps[..1]);
    let (ana, ..) = host.attach_connection(crate::host::ToPeer::SOME, NOW);
    host.catch_up(ana, &host.have(), 0).unwrap();
    for step in &steps[2..] {
        assert_eq!(asked_anew(&host.receive(Some(ana), step, NOW).unwrap()), []);
    }
    assert_eq!(host.keeper().waiting(), 0, "dropped");
    assert_eq!(asked_anew(&host.caught_up_received(ana, NOW)), [ana]);
    assert_eq!(asked_anew(&host.caught_up_received(ana, NOW)), []);
}

/// What it brings may never fit: an opening made two different steps under one id (D3274). Asked without end, it would send them without
/// end.
#[test]
fn a_connection_that_brings_nothing_that_can_be_kept_is_not_asked_for_ever() {
    let scratch = Scratch::new("in-vain");
    let steps = sealed(&steps_of_a_peer(&["a", "b", "c"]));
    let (mut host, connections) = subscribed(&scratch, &steps, 1);
    let ana = connections[0];
    host.connections.caught_up_received(ana);
    host.receive(Some(ana), &steps[2], NOW).unwrap();
    let asked = |host: &mut DocumentHost<MemoryStore>, from: u64| {
        let seconds = (from..from + 100).map(|wall_seconds| HostNow { wall_seconds });
        seconds.map(|now| host.ask_anew_for_waiting(now).len()).sum::<usize>()
    };
    assert_eq!(asked(&mut host, 10), 5);
    assert_eq!(asked(&mut host, 200), 0);
    // Something fits: it is worth asking again.
    host.receive(Some(ana), &steps[1], NOW).unwrap();
    host.receive(Some(ana), &steps_of_another_peer_late(&steps[0]), NOW)
        .unwrap();
    assert_eq!(asked(&mut host, 400), 5);
}

/// A step that waits for the one before it.
fn steps_of_another_peer_late(creating: &SealedStep) -> SealedStep {
    sealed(&steps_of_another_peer(creating, 2)).swap_remove(2)
}
