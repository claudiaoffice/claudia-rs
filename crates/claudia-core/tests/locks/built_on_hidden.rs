//! A step made on top of a hidden step waits with it (Taiga #1116, D3063): a claim that reaches a device late can hide
//! a step that the device already built on. The step built on it is hidden behind the same claim until the release,
//! is pending on every replica, and is shown, marked, only in its own author's view.

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, LockEntry, MakeError, Pending, Primitive, Primitives, Replica, Sequence, Step,
    UndoError,
};

use super::{
    BEN, CARL, HER, HIM, body, claim, hello_world, make, receive, receive_lock, release, stretch, text, typing,
};

/// Carl, the author on a third device.
const CARL_AUTHOR: AuthorId = AuthorId(3);

/// Ana claimed "lo wo" of "hello world". Ben, not knowing it, typed "X" after "hello"; Carl received the "X", not
/// the claim, and typed "Y" after it. Then the claim reached Carl.
struct BuiltOnHidden {
    ana: Replica,
    ben: Replica,
    carl: Replica,
    hers: LockEntry,
    x: Step<Primitives>,
    y: Step<Primitives>,
}

fn built_on_hidden() -> BuiltOnHidden {
    let (mut ana, mut ben, typed) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    let primitives = typing(&ben, Some(4), "X");
    let x = make(&mut ben, HIM, primitives);
    let mut carl = crate::document::replica(CARL);
    receive(&mut carl, &typed);
    receive(&mut carl, &x);
    let primitives = typing(&carl, Some(5), "Y");
    let y = make(&mut carl, CARL_AUTHOR, primitives);
    receive_lock(&mut carl, &hers);
    BuiltOnHidden {
        ana,
        ben,
        carl,
        hers,
        x,
        y,
    }
}

fn shown(replica: &mut Replica, author: AuthorId) -> String {
    replica
        .author_branch_view(&Branch::Main, author)
        .text(&body())
        .map_or_default(Sequence::text)
}

fn after(step: &Step<Primitives>, typed: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: body(),
        after: Some(step.id),
        text: typed.to_owned(),
    }])
}

/// Must not break: #1116. The key risk of a claim reaching a device late: words typed on top of a step it hides
/// vanish, unmarked, and the replicas disagree on what waits.
#[test]
fn must_not_break_a_step_made_on_a_hidden_step_waits_with_it_on_every_replica() {
    let BuiltOnHidden {
        mut ana,
        mut ben,
        mut carl,
        hers,
        x,
        y,
    } = built_on_hidden();
    receive(&mut ana, &x);
    receive(&mut ana, &y);
    receive(&mut ben, &y);
    receive_lock(&mut ben, &hers);
    let waiting = [
        (x.id, Pending::Hidden { claim: hers.id }),
        (y.id, Pending::Hidden { claim: hers.id }),
    ];
    let shown_steps = |replica: &mut Replica| {
        let (history, main) = replica.history_and_branch(&Branch::Main);
        let steps = history.steps().iter().enumerate();
        let shown: Vec<_> = steps.filter(|(number, _)| main.shows(*number)).collect();
        shown.iter().map(|(_, step)| step.id).collect::<Vec<_>>()
    };
    for replica in [&mut ana, &mut ben, &mut carl] {
        let shown = shown_steps(replica);
        assert_eq!(shown.len(), 2, "the creating step and the typing");
        assert!(!shown.contains(&x.id) && !shown.contains(&y.id), "neither is shown");
    }
    for replica in [&ana, &ben, &carl] {
        assert_eq!(text(replica), "hello world");
        assert_eq!(replica.main().pending(), waiting.into(), "both wait, on every replica");
    }
    let released = release(&mut ana, HER, hers.id);
    receive_lock(&mut ben, &released);
    receive_lock(&mut carl, &released);
    for replica in [&mut ana, &mut ben, &mut carl] {
        assert_eq!(shown_steps(replica).len(), 4, "the release shows both");
    }
    for replica in [&ana, &ben, &carl] {
        assert_eq!(text(replica), "helloXY world", "the release shows both");
        assert_eq!(
            replica.main().pending(),
            [(
                x.id,
                Pending::After {
                    claim: hers.id,
                    lamport: released.lamport + 1
                }
            )]
            .into(),
            "only the step that touched the claim counts as made after it"
        );
    }
}

/// A replica that has the claim before either step judges the same.
#[test]
fn a_replica_with_the_claim_first_judges_alike() {
    let BuiltOnHidden { carl, hers, x, y, .. } = built_on_hidden();
    let mut dan = crate::document::replica(BEN);
    for step in carl
        .history()
        .steps()
        .iter()
        .filter(|step| ![x.id, y.id].contains(&step.id))
    {
        receive(&mut dan, step);
    }
    receive_lock(&mut dan, &hers);
    receive(&mut dan, &x);
    receive(&mut dan, &y);
    assert_eq!(text(&dan), "hello world");
    assert_eq!(dan.main().pending(), carl.main().pending());
}

/// Carl's window drew "XY": his view shows both where the release puts them, marked as waiting with his step.
#[test]
fn its_author_sees_it_marked_with_what_it_built_on() {
    let BuiltOnHidden { mut carl, x, y, .. } = built_on_hidden();
    assert_eq!(shown(&mut carl, CARL_AUTHOR), "helloXY world");
    let view = carl.author_branch_view(&Branch::Main, CARL_AUTHOR);
    assert_eq!(view.hidden_steps().keys().copied().collect::<Vec<_>>(), [y.id]);
    assert_eq!(view.hidden_step_of(y.id), Some(y.id));
    assert_eq!(view.hidden_step_of(x.id), Some(y.id), "the X waits with his Y");
}

/// Ben's view shows his own "X", not Carl's "Y" built on it: that is hidden from everyone but Carl.
#[test]
fn another_authors_view_does_not_show_it() {
    let BuiltOnHidden { mut carl, x, .. } = built_on_hidden();
    assert_eq!(shown(&mut carl, HIM), "helloX world");
    let view = carl.author_branch_view(&Branch::Main, HIM);
    assert_eq!(view.hidden_steps().keys().copied().collect::<Vec<_>>(), [x.id]);
}

/// A waiting step is no head, so nothing is built on it until the release (D3063, Taiga #1115).
#[test]
fn building_on_it_waits_for_the_release() {
    let BuiltOnHidden {
        mut ana,
        mut carl,
        hers,
        y,
        ..
    } = built_on_hidden();
    assert!(!carl.main().heads().contains(&y.last()), "no head");
    assert_eq!(
        carl.make(CARL_AUTHOR, 1, after(&y, "Z"), &AllowAll).map(|step| step.id),
        Err(MakeError::NotFound { id: y.id })
    );
    assert_eq!(
        carl.undo(CARL_AUTHOR, 1, &Branch::Main, &AllowAll)
            .map(|undone| undone.step.id),
        Err(UndoError::Held { claim: hers.id })
    );
    let released = release(&mut ana, HER, hers.id);
    receive_lock(&mut carl, &released);
    assert!(carl.main().heads().contains(&y.last()));
    make(&mut carl, CARL_AUTHOR, after(&y, "Z"));
    assert_eq!(text(&carl), "helloXYZ world");
}

/// Carl types "A" at the start after receiving the "X", then "Y" after the "X": his "A" waits too, since the "X" is in
/// its past, and so the "Y" made on it waits whether or not the walk finds the "X" behind it.
#[test]
fn every_step_made_after_a_hidden_step_waits_with_it() {
    let (mut ana, mut ben, typed) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    let primitives = typing(&ben, Some(4), "X");
    let x = make(&mut ben, HIM, primitives);
    let mut carl = crate::document::replica(CARL);
    receive(&mut carl, &typed);
    receive(&mut carl, &x);
    let primitives = typing(&carl, None, "A");
    let a = make(&mut carl, CARL_AUTHOR, primitives);
    let primitives = typing(&carl, Some(6), "Y");
    let y = make(&mut carl, CARL_AUTHOR, primitives);
    assert_eq!(y.parents, vec![a.last()], "made on the A alone");
    receive_lock(&mut carl, &hers);
    assert_eq!(text(&carl), "hello world");
    assert_eq!(carl.main().pending().len(), 3, "the X, the A and the Y wait");
    assert_eq!(shown(&mut carl, CARL_AUTHOR), "AhelloXY world");
    let view = carl.author_branch_view(&Branch::Main, CARL_AUTHOR);
    assert_eq!(view.hidden_steps().keys().copied().collect::<Vec<_>>(), [a.id, y.id]);
    assert_eq!(
        view.hidden_step_of(x.id),
        Some(a.id),
        "the smaller id of the steps it waits with"
    );
    let released = release(&mut ana, HER, hers.id);
    receive_lock(&mut carl, &released);
    assert_eq!(text(&carl), "AhelloXY world");
}

/// Dan receives Ben's "X" and types "D" at the start; Carl receives both and types "Y" after the "X", on the "D". The
/// claim reaches Carl: his view shows the "X" too, two steps back behind Dan's waiting "D", so that his "Y" stands.
#[test]
fn its_author_sees_what_it_was_made_on_through_another_authors_waiting_step() {
    let (mut ana, mut ben, typed) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    let primitives = typing(&ben, Some(4), "X");
    let x = make(&mut ben, HIM, primitives);
    let mut carl = crate::document::replica(CARL);
    receive(&mut carl, &typed);
    receive(&mut carl, &x);
    let primitives = typing(&carl, None, "D");
    let d = make(&mut carl, HER, primitives);
    let primitives = typing(&carl, Some(6), "Y");
    let y = make(&mut carl, CARL_AUTHOR, primitives);
    receive_lock(&mut carl, &hers);
    assert_eq!(shown(&mut carl, CARL_AUTHOR), "DhelloXY world");
    let view = carl.author_branch_view(&Branch::Main, CARL_AUTHOR);
    assert_eq!(view.hidden_steps().keys().copied().collect::<Vec<_>>(), [y.id]);
    assert_eq!(view.hidden_step_of(x.id), Some(y.id));
    assert_eq!(view.hidden_step_of(d.id), Some(y.id));
}
