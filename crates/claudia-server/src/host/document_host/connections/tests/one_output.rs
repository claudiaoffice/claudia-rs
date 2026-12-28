//! D3094: one `receive` gives, in one output, the step delivered, each window's text event, the end of a live session
//! whose claim the step made lose, and the step passed on to the other connections.

use claudia_core::replication::{Branch, DotRange, LockEntry, LockKind, PARAGRAPH_BREAK};

use super::*;
use crate::host::{MadeHere, RequestToken, ShownTextOperation, TextEdit, WindowCharId, WindowEvent, WindowId};

const TEXT: &str = "The quick brown fox jumps over the lazy dog";

/// The dot of the `n`-th character of the text after its first break `first_break`, counted from 1.
fn nth(first_break: Dot, n: u64) -> Dot {
    Dot {
        counter: first_break.counter + n,
        ..first_break
    }
}

fn insert(after: Option<Dot>, text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after,
        text: text.to_owned(),
    }])
}

fn edit(host: &mut DocumentHost<MemoryStore>, window: WindowId, after: Dot, text: &str, seconds: u64) -> HostOutput {
    let edit = TextEdit {
        after: Some(WindowCharId::Real(after)),
        remove: None,
        text: text.to_owned(),
    };
    let (done, output) = host.replace_text(
        window,
        RequestToken("1".to_owned()),
        edit,
        HostNow { wall_seconds: seconds },
    );
    assert!(done.is_ok(), "{done:?}");
    output
}

/// Ana's device typing " red" after "brown" in a second session, with connections from Ana and Ben subscribed, and
/// Carl's claim on "brown" waiting there for Carl's step, which it follows; and that step. Carl saw none of Ana's lock
/// entries, so his claim has the smaller stamp (D3062).
fn waiting_for_carls_step(
    scratch: &Scratch,
) -> (
    DocumentHost<MemoryStore>,
    WindowId,
    [ConnectionKey; 2],
    Step<Primitives>,
) {
    let mut peer = Replica::new(OpeningId::from_random(77));
    let created = peer
        .create(
            AuthorId(7),
            0,
            insert(None, &format!("{PARAGRAPH_BREAK}{TEXT}")),
            &AllowAll,
        )
        .unwrap()
        .clone();
    let mut host = host_with(scratch, &sealed(std::slice::from_ref(&created)));
    let window = host.attach(HostNow { wall_seconds: 100 }).unwrap().0.window;
    let mut subscribed = || {
        let (connection, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
        host.catch_up(connection, &host.have(), 0).unwrap();
        connection
    };
    let connections = [subscribed(), subscribed()];
    // A first session and its release, so that Ana's next claim has a greater stamp than Carl's.
    edit(&mut host, window, nth(created.id, 43), "s", 100);
    let released = host.tick(HostNow { wall_seconds: 110 });
    let Some(MadeHere::Step(result)) = released.made.first() else {
        panic!("the session's result: {released:?}");
    };
    let mut carl = Replica::new(OpeningId::from_random(0xca11));
    for step in host.replica.history().steps() {
        carl.receive(step.clone(), &AllowAll).unwrap();
    }
    let carls_step = carl
        .make(AuthorId(3), 110, insert(Some(result.id), "!"), &AllowAll)
        .unwrap()
        .clone();
    let brown = DotRange {
        opening: created.id.opening,
        first: created.id.counter + 11,
        last: created.id.counter + 15,
    };
    let carls_claim = carl
        .claim(AuthorId(3), 110, &Branch::Main, vec![brown])
        .unwrap()
        .clone();
    edit(&mut host, window, nth(created.id, 15), " red", 110);
    let waiting = host.receive_lock(&carls_claim, HostNow { wall_seconds: 110 });
    assert_eq!(waiting.windows, [], "Carl's claim waits for his step");
    (host, window, connections, carls_step)
}

/// Must not break: E18.2. The key risk of D3094: a step from another device that the core takes in leaves a follow-up
/// for no caller: the windows are shown it, a live session whose claim it made lose ends, and the other connections
/// are passed it, all in the one output of the one call.
#[test]
fn must_not_break_one_receive_delivers_refreshes_settles_and_passes_on() {
    let scratch = Scratch::new("one-output");
    let (mut host, window, [ana, ben], carls_step) = waiting_for_carls_step(&scratch);
    let sealed_step = SealedStep::seal(&carls_step);
    let output = host
        .receive(Some(ana), &sealed_step, HostNow { wall_seconds: 111 })
        .unwrap();

    let told: Vec<&WindowEvent> = output.windows.iter().map(|(_, event)| event).collect();
    assert!(output.windows.iter().all(|(to, _)| *to == window));
    assert!(
        matches!(
            told.as_slice(),
            [
                WindowEvent::Named { .. },
                WindowEvent::Waiting { .. },
                WindowEvent::Text { cause: None, operations },
                WindowEvent::StepsListed { cause: None, lines, .. },
                WindowEvent::Held(held),
            ] if matches!(operations.as_slice(), [ShownTextOperation::Insert { chunk, .. }] if chunk.text == "!")
                && lines.len() == 1
                && held.len() == 1
        ),
        "named and waiting for the session that lost, then Carl's \"!\" and its line in the history, then \
         the words his claim holds, drawn with no preview of his (D3176): {told:?}"
    );
    let Some(MadeHere::Step(result)) = output.made.first() else {
        panic!("the lost session's result is made: {output:?}");
    };
    let result = SealedStep::seal(result);
    let Some(MadeHere::Lock(release)) = output.made.get(1) else {
        panic!("the lost session's release is made after its result: {output:?}");
    };
    let carls_claim = host
        .replica
        .lock_entries()
        .into_iter()
        .find(|entry| entry.id.opening == carls_step.id.opening)
        .map(SealedLock::seal)
        .expect("Carl's claim, delivered with his step");
    let locks = |entry: SealedLock| {
        ConnectionEvent::Locks(LockEntries {
            entries: vec![entry],
            floor: None,
        })
    };
    let release = SealedLock::seal(release);
    assert_eq!(
        output.connections,
        [
            (ben, ConnectionEvent::Steps(vec![sealed_step])),
            (ana, locks(carls_claim.clone())),
            (ben, locks(carls_claim)),
            (ana, ConnectionEvent::Steps(vec![result.clone()])),
            (ben, ConnectionEvent::Steps(vec![result])),
            (ana, locks(release.clone())),
            (ben, locks(release)),
        ],
        "Carl's step to Ben, who did not bring it, and his claim it delivered to both, as which brought it is not \
         kept; then the lost session's result and release to both, after them"
    );
}

/// A document host on "Hi", with a connection subscribed, and a window that typed "!" after it at the time 1, which
/// begins its live session; and the window's id.
fn typed_with_a_connection(scratch: &Scratch) -> (DocumentHost<MemoryStore>, ConnectionKey, WindowId) {
    let mut peer = Replica::new(OpeningId::from_random(77));
    let created = peer
        .create(AuthorId(7), 0, insert(None, &format!("{PARAGRAPH_BREAK}Hi")), &AllowAll)
        .unwrap()
        .clone();
    let mut host = host_with(scratch, &sealed(std::slice::from_ref(&created)));
    let (connection, _, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    host.catch_up(connection, &host.have(), 0).unwrap();
    let window = host.attach(HostNow { wall_seconds: 1 }).unwrap().0.window;
    let typed = edit(&mut host, window, nth(created.id, 2), "!", 1);
    let [MadeHere::Lock(claim)] = typed.made.as_slice() else {
        panic!("only the claim is made while the session is live: {typed:?}");
    };
    assert_eq!(
        typed.connections,
        [(connection, lock_event(claim))],
        "the claim goes out at once (Taiga #1060)"
    );
    (host, connection, window)
}

/// `entry`, sealed as a connection is sent it.
fn lock_event(entry: &LockEntry) -> ConnectionEvent {
    ConnectionEvent::Locks(LockEntries {
        entries: vec![SealedLock::seal(entry)],
        floor: None,
    })
}

/// The result `made` holds first, as sealed as a connection is sent it, and whether a release follows it.
fn result_and_release(made: &[MadeHere]) -> (SealedStep, bool) {
    let [MadeHere::Step(result), rest @ ..] = made else {
        panic!("the session's result first: {made:?}");
    };
    let released = matches!(rest, [MadeHere::Lock(release)] if matches!(release.kind, LockKind::Release { .. }));
    (SealedStep::seal(result), released)
}

/// D3094, Taiga #1059, #1060: the result of a lock session, made here, goes to every connection subscribed in the
/// output of the command that ended it, sealed as stored, and the release after it.
#[test]
fn what_a_command_makes_goes_to_the_connections_in_its_output() {
    let scratch = Scratch::new("command-routes");
    let (mut host, connection, window) = typed_with_a_connection(&scratch);
    let detached = host.detach(window, HostNow { wall_seconds: 2 });
    let (result, released) = result_and_release(&detached.made);
    assert!(released, "and its release: {:?}", detached.made);
    let Some(MadeHere::Lock(release)) = detached.made.last() else {
        panic!("a release");
    };
    assert_eq!(
        detached.connections,
        [
            (connection, ConnectionEvent::Steps(vec![result])),
            (connection, lock_event(release))
        ]
    );
}

/// D3094, Taiga #1059: closing ends the live session, and its result goes to the connections in the closing's output;
/// no window is told, as each is let go.
#[test]
fn what_closing_makes_goes_to_the_connections_in_its_output() {
    let scratch = Scratch::new("closing-routes");
    let (host, connection, _window) = typed_with_a_connection(&scratch);
    let closed = host.close(HostNow { wall_seconds: 2 });
    let (result, released) = result_and_release(&closed.output.made);
    assert!(released, "and its release: {:?}", closed.output.made);
    let Some(MadeHere::Lock(release)) = closed.output.made.last() else {
        panic!("a release");
    };
    assert_eq!(
        closed.output.connections,
        [
            (connection, ConnectionEvent::Steps(vec![result])),
            (connection, lock_event(release))
        ]
    );
    assert_eq!(closed.output.windows, []);
}
