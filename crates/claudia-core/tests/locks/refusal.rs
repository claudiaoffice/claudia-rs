//! Where a step is made (P2P design, decision 25; core.md, "Locks"): my own program refuses a held part, the owner may
//! edit, one held part blocks a whole batch, an expired lock stops blocking, presence alone never blocks; an undo is
//! held while someone else holds the part; a merge waits only for locks on its target.

use claudia_core::replication::{
    AllowAll, Branch, Key, LockTimes, MakeError, Primitive, Primitives, Replica, Sequence, UndoError, Value,
};

use super::{BEN, HER, HIM, at, claim, hello_world, make, receive, receive_lock, release, stretch, text, typing};

/// Ben's replica, knowing Ana's claim of "lo wo" in "hello world".
fn ben_knowing_her_claim() -> (Replica, Replica, claudia_core::replication::LockEntry) {
    let (mut ana, mut ben, _) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    receive_lock(&mut ben, &hers);
    (ana, ben, hers)
}

#[test]
fn my_own_program_refuses_a_held_part() {
    let (_, mut ben, hers) = ben_knowing_her_claim();
    let held = Err(MakeError::Held { claim: hers.id });
    let inside = typing(&ben, Some(4), "X");
    assert_eq!(ben.make(HIM, 0, inside, &AllowAll).map(|_| ()), held);
    let deleting = Primitives(vec![Primitive::Delete {
        sequence: super::body(),
        ranges: stretch(&ben, 5, 5),
    }]);
    assert_eq!(ben.make(HIM, 0, deleting, &AllowAll).map(|_| ()), held);
    let message = MakeError::<std::convert::Infallible>::Held { claim: hers.id }.to_string();
    assert!(message.starts_with("the part is held by the claim "), "{message}");
    let naming = Primitives(vec![Primitive::Set {
        register: Key::of(at(&ben, 4), "language"),
        value: Some(Value::Integer(1)),
        replaces: vec![],
    }]);
    assert_eq!(ben.make(HIM, 0, naming, &AllowAll).map(|_| ()), held);
    assert_eq!(ben.claim(HIM, 0, &Branch::Main, stretch(&ben, 7, 9)).map(|_| ()), held);
    assert_eq!(text(&ben), "hello world");
    assert_eq!(
        ben.history().steps().len(),
        2,
        "the creating step and her typing: nothing was made"
    );
}

#[test]
fn outside_the_held_part_anyone_may_edit() {
    let (_, mut ben, _) = ben_knowing_her_claim();
    let primitives = typing(&ben, Some(9), "!");
    make(&mut ben, HIM, primitives);
    let primitives = typing(&ben, None, "(");
    make(&mut ben, HIM, primitives);
    assert_eq!(text(&ben), "(hello worl!d");
}

#[test]
fn the_owner_of_a_lock_may_edit_it() {
    let (mut ana, _, _) = ben_knowing_her_claim();
    let primitives = typing(&ana, Some(4), ",");
    make(&mut ana, HER, primitives);
    assert_eq!(text(&ana), "hello, world");
}

#[test]
fn one_held_part_blocks_a_whole_batch() {
    let (_, mut ben, hers) = ben_knowing_her_claim();
    let mut batch = typing(&ben, Some(9), "!");
    batch.0.extend(typing(&ben, Some(5), "X").0);
    assert_eq!(
        ben.make(HIM, 0, batch, &AllowAll).map(|_| ()),
        Err(MakeError::Held { claim: hers.id })
    );
    assert_eq!(text(&ben), "hello world");
}

#[test]
fn an_expired_lock_stops_blocking() {
    let (_, mut ben, hers) = ben_knowing_her_claim();
    ben.set_lock_times(LockTimes {
        longest: 60,
        ..LockTimes::default()
    });
    assert_eq!(ben.lock_times().longest, 60);
    let inside = typing(&ben, Some(4), "X");
    assert_eq!(
        ben.make(HIM, 60, inside.clone(), &AllowAll).map(|_| ()),
        Err(MakeError::Held { claim: hers.id })
    );
    assert!(ben.make(HIM, 61, inside, &AllowAll).is_ok());
}

#[test]
fn presence_alone_never_blocks() {
    let (_, mut ben, _) = hello_world();
    let primitives = typing(&ben, Some(4), "X");
    make(&mut ben, HIM, primitives);
    assert_eq!(text(&ben), "helloX world");
}

#[test]
fn a_released_lock_stops_blocking() {
    let (mut ana, mut ben, hers) = ben_knowing_her_claim();
    receive_lock(&mut ben, &release(&mut ana, HER, hers.id));
    let primitives = typing(&ben, Some(4), "X");
    make(&mut ben, HIM, primitives);
    assert_eq!(text(&ben), "helloX world");
}

#[test]
fn a_lock_on_main_does_not_hold_a_branch() {
    let (_, mut ben, _) = ben_knowing_her_claim();
    let heads = ben.main().heads().clone();
    let step = ben
        .make_on(HIM, 0, &Branch::From(heads), typing(&ben, Some(4), "X"), &AllowAll)
        .expect("a claim covers one branch only")
        .clone();
    assert_eq!(
        ben.branch(&Branch::Id(step.id))
            .content()
            .text(&super::body())
            .map(Sequence::text),
        Some("helloX world".to_owned())
    );
    let restored = ben.claim(HIM, 0, &Branch::Id(step.id), super::stretch(&ben, 3, 7));
    assert!(restored.is_ok(), "her claim covers main only");
}

#[test]
fn an_undo_is_held_while_someone_else_holds_the_part() {
    let (mut ana, mut ben, _) = hello_world();
    let primitives = typing(&ben, Some(4), "X");
    let his = make(&mut ben, HIM, primitives);
    receive(&mut ana, &his);
    let holds = vec![claudia_core::replication::DotRange::of(his.id)];
    let hers = claim(&mut ana, HER, holds);
    receive_lock(&mut ben, &hers);
    assert_eq!(
        ben.undo(HIM, 0, &Branch::Main, &AllowAll).map(|_| ()),
        Err(UndoError::Held { claim: hers.id })
    );
    assert_eq!(ben.stacks(&Branch::Main, HIM, BEN).undo, [his.id], "the unit stays");
    receive_lock(&mut ben, &release(&mut ana, HER, hers.id));
    assert!(ben.undo(HIM, 0, &Branch::Main, &AllowAll).is_ok());
}

#[test]
fn a_merge_waits_only_for_locks_on_its_target() {
    let (mut ana, mut ben, typed) = hello_world();
    // A step on main first, so that the step the merge brings in is not the second the replica has.
    let primitives = typing(&ben, Some(10), "!");
    let elsewhere = make(&mut ben, HIM, primitives);
    receive(&mut ana, &elsewhere);
    let started = ben
        .make_on(
            HIM,
            0,
            &Branch::From([typed.last()].into()),
            typing(&ben, Some(4), "X"),
            &AllowAll,
        )
        .expect("nothing holds the branch")
        .clone();
    let branch = Branch::Id(started.id);
    receive(&mut ana, &started);
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    receive_lock(&mut ben, &hers);
    let merging = ben.merge(
        HIM,
        0,
        &Branch::Main,
        std::slice::from_ref(&branch),
        Primitives::default(),
        &AllowAll,
    );
    assert_eq!(
        merging.map(|_| ()),
        Err(MakeError::Held { claim: hers.id }),
        "it brings in a step that touches her part"
    );
    // Ana's lock on main does not hold the merge of main into the branch.
    assert!(
        ben.merge(HIM, 0, &branch, &[Branch::Main], Primitives::default(), &AllowAll)
            .is_ok()
    );
}

/// A merge brings in what its parents had seen and the heads of its target had not, as every replica counts it when
/// the merge arrives. Ben's step inside Ana's part, made before he knew her claim, is hidden on main, so main's
/// heads have not seen it; his branch had. Merging the branch brings the hidden step in, so it is held where it is made,
/// rather than made and then pending on every replica, his own too.
#[test]
fn a_merge_that_brings_in_a_step_hidden_on_its_target_is_held() {
    let (mut ana, mut ben, _) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    let primitives = typing(&ben, Some(4), "X");
    make(&mut ben, HIM, primitives);
    let heads = ben.main().heads().clone();
    let started = ben
        .make_on(HIM, 0, &Branch::From(heads), typing(&ben, Some(10), "Y"), &AllowAll)
        .expect("nothing holds the branch")
        .clone();
    receive_lock(&mut ben, &hers);
    let merging = ben.merge(
        HIM,
        0,
        &Branch::Main,
        &[Branch::Id(started.id)],
        Primitives::default(),
        &AllowAll,
    );
    assert_eq!(merging.map(|_| ()), Err(MakeError::Held { claim: hers.id }));
}

/// A refused step passes on nothing, so a merge never brings one in (D3042): a refused step inside Ana's part on Ben's
/// branch holds no merge of that branch, where it is made as where it arrives.
#[test]
fn a_refused_step_on_the_merged_branch_holds_no_merge() {
    struct RefuseZ;
    impl claudia_core::replication::Rights<Primitives> for RefuseZ {
        fn allows(&self, step: &claudia_core::replication::Step<Primitives>) -> bool {
            !step
                .payload
                .0
                .iter()
                .any(|primitive| matches!(primitive, Primitive::Insert { text, .. } if text == "Z"))
        }

        fn allows_lock(&self, _entry: &claudia_core::replication::LockEntry) -> bool {
            true
        }
    }
    let (mut ana, mut ben, typed) = hello_world();
    let started = ben
        .make_on(
            HIM,
            0,
            &Branch::From([typed.last()].into()),
            typing(&ben, Some(10), "Y"),
            &RefuseZ,
        )
        .expect("nothing holds the branch")
        .clone();
    let branch = Branch::Id(started.id);
    let refused = ben
        .make_on(HIM, 0, &branch, typing(&ben, Some(4), "Z"), &RefuseZ)
        .expect("he knows no claim yet")
        .clone();
    assert!(ben.history().is_refused(refused.id));
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    receive_lock(&mut ben, &hers);
    let merge = ben
        .merge(HIM, 0, &Branch::Main, &[branch], Primitives::default(), &RefuseZ)
        .expect("the refused step is not brought in")
        .clone();
    assert!(!ben.main().pending().contains_key(&merge.id));
    for step in ben.history().steps().to_vec() {
        let Ok(_) = ana.receive(step, &RefuseZ);
    }
    assert!(!ana.main().pending().contains_key(&merge.id));
}
