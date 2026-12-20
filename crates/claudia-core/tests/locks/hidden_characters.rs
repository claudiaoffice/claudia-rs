//! No step names a character a claim hid (Taiga #1115): a lock session's result goes after a character still in its
//! branch instead, and a step that names one is not made. Every id a step names is created by a step in its parents'
//! past, so a replica that receives the step before a hidden one ends with the same text.

use claudia_core::replication::{
    AllowAll, Branch, Dot, DotRange, LockEntry, MakeError, Pending, Primitive, Primitives, Replica, Session, Step,
    UndoError,
};

use super::{
    ANA, BEN, CARL, HER, HIM, at, body, claim, document, hello_world, make, receive, receive_lock, release, stretch,
    text, typing,
};

/// Ana's and Ben's replicas of "hello world", and Carl's "x" typed after its character at `position`, which Ana
/// received and Ben did not.
fn carl_types_x(position: usize) -> (Replica, Replica, Step<Primitives>) {
    let (mut ana, ben, typed) = hello_world();
    let mut carl = document::replica(CARL);
    receive(&mut carl, &typed);
    let primitives = typing(&carl, Some(position), "x");
    let x = make(&mut carl, HIM, primitives);
    receive(&mut ana, &x);
    (ana, ben, x)
}

/// Ana's session on the visible characters `stretch`, her cursor `cursor` characters into it.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn session_on(ana: &mut Replica, stretch: std::ops::Range<usize>, cursor: usize) -> Session {
    ana.begin_session(HER, 0, &Branch::Main, body(), stretch, cursor)
        .expect("nothing else holds it")
}

/// Ends Ana's session and returns its result.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a store failure or no result is the failure wanted"
)]
fn result_of(ana: &mut Replica, session: &mut Session) -> Step<Primitives> {
    ana.end_session(session, 2, &AllowAll)
        .expect("the store keeps it")
        .and_then(|ended| ended.step)
        .expect("the session changed something")
}

/// Ben receives Ana's `result` before Carl's `x`, then releases `his` claim, and both meet.
fn ben_receives_the_result_first(
    ana: &mut Replica,
    ben: &mut Replica,
    result: &Step<Primitives>,
    x: &Step<Primitives>,
    his: Dot,
) {
    receive(ben, result);
    receive(ben, x);
    release(ben, HIM, his);
    meet(ana, ben);
}

/// Each receives every step and lock entry of the other.
fn meet(ana: &mut Replica, ben: &mut Replica) {
    for step in ana.history().steps().to_vec() {
        receive(ben, &step);
    }
    for step in ben.history().steps().to_vec() {
        receive(ana, &step);
    }
    let entries = |replica: &Replica| -> Vec<LockEntry> { replica.lock_entries().into_iter().cloned().collect() };
    for entry in entries(ana) {
        receive_lock(ben, &entry);
    }
    for entry in entries(ben) {
        receive_lock(ana, &entry);
    }
}

fn inserts_after(after: Dot, typed: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: body(),
        after: Some(after),
        text: typed.to_owned(),
    }])
}

#[test]
fn a_result_typed_after_a_character_a_claim_hid_goes_after_the_kept_character_before_it() {
    let (mut ana, mut ben, x) = carl_types_x(10);
    let held = stretch(&ben, 6, 10);
    let his = claim(&mut ben, HIM, held);
    let mut session = session_on(&mut ana, 6..12, 6);
    session.type_text("y", 1);
    receive_lock(&mut ana, &his);
    assert_eq!(text(&ana), "hello world", "Carl's \"x\" is pending behind Ben's claim");
    let d = at(&ana, 10);
    let result = result_of(&mut ana, &mut session);
    assert_eq!(result.payload, inserts_after(d, "y"));
    assert!(
        matches!(ana.main().pending().get(&result.id), Some(Pending::Hidden { claim }) if *claim == his.id),
        "it touches the \"d\" Ben holds"
    );
    ben_receives_the_result_first(&mut ana, &mut ben, &result, &x, his.id);
    assert_eq!(
        text(&ana),
        "hello worldyx",
        "\"y\" stands before \"x\", both after \"d\" (D3033)"
    );
    assert_eq!(text(&ben), text(&ana));
}

#[test]
fn a_result_leaves_out_its_delete_of_a_character_a_claim_hid() {
    let (mut ana, mut ben, x) = carl_types_x(10);
    let held = stretch(&ben, 6, 10);
    let his = claim(&mut ben, HIM, held);
    let mut session = session_on(&mut ana, 6..12, 6);
    assert!(session.backspace(1), "she deletes the \"x\"");
    session.type_text("y", 1);
    receive_lock(&mut ana, &his);
    let d = at(&ana, 10);
    let result = result_of(&mut ana, &mut session);
    assert_eq!(result.payload, inserts_after(d, "y"), "the delete of \"x\" is lost");
    ben_receives_the_result_first(&mut ana, &mut ben, &result, &x, his.id);
    assert_eq!(text(&ana), "hello worldyx", "\"x\" is back at the release");
    assert_eq!(text(&ben), text(&ana));
}

#[test]
fn a_result_after_a_hidden_character_before_its_stretch_goes_after_the_one_before_that() {
    let (mut ana, mut ben, x) = carl_types_x(4);
    let held = stretch(&ben, 0, 4);
    let his = claim(&mut ben, HIM, held);
    let mut session = session_on(&mut ana, 6..12, 0);
    assert_eq!(
        session.before_stretch(),
        Some(x.id),
        "the \"x\" of \"hellox world\" is before the stretch"
    );
    session.type_text("y", 1);
    receive_lock(&mut ana, &his);
    assert_eq!(ana.claims(&Branch::Main).len(), 2, "the claims hold apart");
    let o = at(&ana, 4);
    let result = result_of(&mut ana, &mut session);
    assert_eq!(result.payload, inserts_after(o, "y"));
    ben_receives_the_result_first(&mut ana, &mut ben, &result, &x, his.id);
    assert_eq!(text(&ana), "helloyx world");
    assert_eq!(text(&ben), text(&ana));
}

/// A delete names what it deletes: made on a character a claim then hid, it waits with it (Taiga #1116), and so does
/// its undo, until the release.
#[test]
fn undoing_a_delete_of_a_character_a_claim_hid_waits_for_the_release() {
    let (mut ana, mut ben, x) = carl_types_x(10);
    let held = stretch(&ben, 6, 10);
    let his = claim(&mut ben, HIM, held);
    let x_range = DotRange::of(x.id);
    make(
        &mut ana,
        HER,
        Primitives(vec![Primitive::Delete {
            sequence: body(),
            ranges: vec![x_range],
        }]),
    );
    receive_lock(&mut ana, &his);
    assert_eq!(
        ana.undo(HER, 1, &Branch::Main, &AllowAll).map(|undone| undone.step.id),
        Err(UndoError::Held { claim: his.id })
    );
    receive(&mut ben, &x);
    release(&mut ben, HIM, his.id);
    meet(&mut ana, &mut ben);
    assert_eq!(
        text(&ana),
        "hello world",
        "her delete of \"x\" stands after the release"
    );
    let revive = ana
        .undo(HER, 2, &Branch::Main, &AllowAll)
        .map(|undone| undone.step.clone());
    assert!(revive.is_ok(), "{revive:?}");
    meet(&mut ana, &mut ben);
    assert_eq!(text(&ana), "hello worldx");
    assert_eq!(text(&ben), text(&ana));
}

#[test]
fn a_step_naming_a_character_not_in_its_branch_is_not_made() {
    let (mut ana, _, _) = hello_world();
    let unknown = Dot {
        opening: BEN,
        counter: 3,
    };
    let steps = ana.history().steps().len();
    assert_eq!(
        ana.make(HER, 0, inserts_after(unknown, "!"), &AllowAll)
            .map(|step| step.id),
        Err(MakeError::NotFound { id: unknown })
    );
    let h = at(&ana, 0);
    let half_known = Primitives(vec![Primitive::Delete {
        sequence: body(),
        ranges: vec![DotRange {
            opening: h.opening,
            first: h.counter,
            last: h.counter + 11,
        }],
    }]);
    assert_eq!(
        ana.make(HER, 0, half_known, &AllowAll).map(|step| step.id),
        Err(MakeError::NotFound {
            id: Dot {
                opening: h.opening,
                counter: h.counter + 11
            }
        }),
        "\"hello world\" has eleven characters"
    );
    assert_eq!(ana.history().steps().len(), steps, "nothing was made");
    assert_eq!(
        MakeError::<std::convert::Infallible>::NotFound { id: unknown }.to_string(),
        format!("the step names {unknown:?}, which is not in its branch")
    );
}

/// A merge names what the branches it merges hold: a removal repeated after the work it crossed (decision 14).
#[test]
fn a_merge_may_name_what_a_merged_branch_holds() {
    let (mut ana, _, typed) = hello_world();
    let apart = Branch::From([typed.last()].into());
    let primitives = typing(&ana, Some(10), "!");
    let started = ana
        .make_on(HER, 0, &apart, primitives, &AllowAll)
        .map(|step| step.id)
        .map_err(|error| format!("{error:?}"));
    let Ok(bang) = started else {
        panic!("the branch starts: {started:?}");
    };
    let deleted = Primitives(vec![Primitive::Delete {
        sequence: body(),
        ranges: vec![DotRange::of(bang)],
    }]);
    let merged = ana.merge(HER, 0, &Branch::Main, &[Branch::Id(bang)], deleted, &AllowAll);
    assert!(merged.is_ok(), "{merged:?}");
    assert_eq!(text(&ana), "hello world");
}

/// An undo of a step hidden behind someone's claim waits for the release (D3071), as one that touches what the claim
/// holds does: its reversal would name characters no replica holding the claim applied.
#[test]
fn undoing_a_step_a_claim_hid_waits_for_the_release() {
    let (mut ana, mut ben, _) = hello_world();
    let held = stretch(&ben, 6, 10);
    let his = claim(&mut ben, HIM, held);
    let primitives = typing(&ana, Some(10), "!");
    let bang = make(&mut ana, HER, primitives);
    receive_lock(&mut ana, &his);
    assert_eq!(text(&ana), "hello world", "her \"!\" is pending behind his claim");
    assert_eq!(
        ana.undo(HER, 1, &Branch::Main, &AllowAll).map(|undone| undone.step.id),
        Err(UndoError::Held { claim: his.id })
    );
    receive(&mut ben, &bang);
    release(&mut ben, HIM, his.id);
    meet(&mut ana, &mut ben);
    assert!(ana.undo(HER, 2, &Branch::Main, &AllowAll).is_ok(), "the release came");
    meet(&mut ana, &mut ben);
    assert_eq!(text(&ana), "hello world");
    assert_eq!(text(&ben), text(&ana));
    assert_eq!(
        UndoError::<std::convert::Infallible>::NotFound { id: bang.id }.to_string(),
        format!("the undo names {:?}, which is not in its branch", bang.id)
    );
}

/// A step's own dots are its own to name, and none past them: the dot after its last is no character yet.
#[test]
fn a_step_names_its_own_characters_and_none_after_them() {
    let (mut ana, _, _) = hello_world();
    // "hello world" took Ana's dots 1 to 11.
    let next = Dot {
        opening: ANA,
        counter: 12,
    };
    let after = |counter| Dot {
        opening: next.opening,
        counter,
    };
    let past_its_own = Primitives(vec![
        Primitive::Insert {
            sequence: body(),
            after: None,
            text: "ab".to_owned(),
        },
        Primitive::Insert {
            sequence: body(),
            after: Some(after(next.counter + 3)),
            text: "c".to_owned(),
        },
    ]);
    assert_eq!(
        ana.make(HER, 0, past_its_own, &AllowAll).map(|step| step.id),
        Err(MakeError::NotFound {
            id: after(next.counter + 3)
        }),
        "\"ab\" and \"c\" take three dots, the last of them its own"
    );
    let in_no_text = Primitives(vec![Primitive::Delete {
        sequence: claudia_core::replication::Key::of_document("caption"),
        ranges: vec![DotRange::of(at(&ana, 0))],
    }]);
    assert_eq!(
        ana.make(HER, 0, in_no_text, &AllowAll).map(|step| step.id),
        Err(MakeError::NotFound { id: at(&ana, 0) }),
        "the caption has no text yet"
    );
}

/// Typed at the start of its stretch, a result goes after the character before it, which the branch holds.
#[test]
fn a_result_at_the_start_of_its_stretch_goes_after_the_character_before_it() {
    let (mut ana, _, _) = hello_world();
    let mut session = session_on(&mut ana, 6..11, 0);
    session.type_text("big ", 1);
    let space = at(&ana, 5);
    let result = result_of(&mut ana, &mut session);
    assert_eq!(result.payload, inserts_after(space, "big "));
    assert_eq!(text(&ana), "hello big world");
}

/// A set names the sets it replaces (D3048): one hidden behind a claim is not one the branch holds, so a set replacing
/// it is not made, else the register would read otherwise where the claim holds once it is released.
#[test]
fn a_set_replacing_a_set_a_claim_hid_is_not_made() {
    let (mut ana, mut ben, typed) = hello_world();
    let mut carl = document::replica(CARL);
    receive(&mut carl, &typed);
    let (held, free) = (at(&ana, 0), at(&ana, 1));
    let set = |thing, value: i64, replaces: Vec<Dot>| Primitive::Set {
        register: claudia_core::replication::Key::of(thing, "colour"),
        value: Some(claudia_core::replication::Value::Integer(value)),
        replaces,
    };
    let his = claim(&mut ben, HIM, vec![DotRange::of(held)]);
    let both = make(
        &mut carl,
        HIM,
        Primitives(vec![set(held, 1, vec![]), set(free, 1, vec![])]),
    );
    receive(&mut ana, &both);
    receive_lock(&mut ana, &his);
    assert!(
        matches!(ana.main().pending().get(&both.id), Some(Pending::Hidden { .. })),
        "Carl's sets wait for Ben's release"
    );
    let replacing = Primitives(vec![set(free, 2, vec![both.id])]);
    assert_eq!(
        ana.make(HER, 0, replacing, &AllowAll).map(|step| step.id),
        Err(MakeError::NotFound { id: both.id })
    );
    let unknown = Dot {
        opening: BEN,
        counter: 9,
    };
    assert_eq!(
        ana.make(HER, 0, Primitives(vec![set(free, 2, vec![unknown])]), &AllowAll)
            .map(|step| step.id),
        Err(MakeError::NotFound { id: unknown })
    );
}

/// What an ending says when it fails: the store, or a result its branch would refuse, which is not reached.
#[test]
fn an_ending_that_failed_says_why() {
    let id = Dot {
        opening: ANA,
        counter: 3,
    };
    assert_eq!(
        claudia_core::replication::EndError::Store("the disk is full").to_string(),
        "the store failed: the disk is full"
    );
    assert_eq!(
        claudia_core::replication::EndError::<std::convert::Infallible>::NotFound { id }.to_string(),
        format!("the session's result names {id:?}, which is not in its branch")
    );
    assert_eq!(
        claudia_core::replication::RecoverError::<std::convert::Infallible>::NotFound { id }.to_string(),
        format!("the saved session's result names {id:?}, which is not in its branch")
    );
}
