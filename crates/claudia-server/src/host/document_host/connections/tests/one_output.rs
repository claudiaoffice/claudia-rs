//! D3094: one `receive` gives, in one output, the step delivered, each window's text event, the end of a live session
//! whose claim the step made lose, and the step passed on to the other connections.

use claudia_core::replication::{Branch, DotRange, PARAGRAPH_BREAK};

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
        sequence: Key::of_document("text"),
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
    let window = host.attach().window;
    let mut subscribed = || {
        let (connection, _) = host.attach_connection();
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
    let waiting = host.receive_lock(carls_claim, HostNow { wall_seconds: 110 });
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
            [WindowEvent::Named { .. }, WindowEvent::Waiting { .. }, WindowEvent::Text { cause: None, operations }]
                if matches!(operations.as_slice(), [ShownTextOperation::Insert { chunk, .. }] if chunk.text == "!")
        ),
        "named and waiting for the session that lost, then Carl's \"!\": {told:?}"
    );
    assert!(
        matches!(output.made.first(), Some(MadeHere::Step(_))),
        "the lost session's result is made"
    );
    assert_eq!(output.connections, [(ben, ConnectionEvent::Steps(vec![sealed_step]))]);
}
