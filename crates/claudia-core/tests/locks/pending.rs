//! Pending steps (P2P design, decision 25; core.md, "Locks"): a step that touched a held part without knowing the claim
//! is hidden on every replica until the release, then counts as made after it; every replica decides it alike, also
//! one that joins later or opens from its store.

use claudia_core::replication::{AllowAll, Branch, Key, LockEntry, Pending, Primitives, Replica, Step, Value};

use super::{CARL, HER, HIM, claim, hello_world, make, receive, receive_lock, release, stretch, text, typing};

fn colour() -> Key {
    Key::of_document("colour")
}

fn set(replica: &Replica, value: i64) -> Primitives {
    Primitives(vec![
        replica
            .content()
            .registers()
            .setting(colour(), Some(Value::Integer(value))),
    ])
}

fn colour_of(replica: &Replica) -> Option<&Value> {
    replica.content().registers().value(&colour())
}

/// Ana claims "lo wo" of "hello world"; Ben, not knowing it, types "X" inside. Returns their replicas, her claim and
/// his step; neither has received the other's.
fn crossing() -> (Replica, Replica, LockEntry, Step<Primitives>) {
    let (mut ana, mut ben, _) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    let primitives = typing(&ben, Some(4), "X");
    let his = make(&mut ben, HIM, primitives);
    (ana, ben, hers, his)
}

#[test]
fn a_crossing_step_is_pending_on_every_replica_until_the_release() {
    let (mut ana, mut ben, hers, his) = crossing();
    receive(&mut ana, &his);
    assert_eq!(text(&ana), "hello world", "hidden where the claim was first");
    receive_lock(&mut ben, &hers);
    assert_eq!(
        text(&ben),
        "hello world",
        "hidden on its own author's replica once the claim comes"
    );
    let mut carl = crate::document::replica(CARL);
    for step in ana.history().steps().to_vec() {
        receive(&mut carl, &step);
    }
    receive_lock(&mut carl, &hers);
    assert_eq!(text(&carl), "hello world");
    for replica in [&ana, &ben, &carl] {
        assert_eq!(
            replica.main().pending(),
            [(his.id, Pending::Hidden { claim: hers.id })].into()
        );
    }
    let released = release(&mut ana, HER, hers.id);
    receive_lock(&mut ben, &released);
    receive_lock(&mut carl, &released);
    for replica in [&ana, &ben, &carl] {
        assert_eq!(text(replica), "helloX world");
        let after = Pending::After {
            claim: hers.id,
            lamport: released.lamport + 1,
        };
        assert_eq!(
            replica.main().pending(),
            [(his.id, after)].into(),
            "both are to be told"
        );
    }
}

#[test]
fn a_pending_step_waits_also_where_it_arrives_before_the_claim() {
    let (mut ana, ben, hers, his) = crossing();
    let mut carl = crate::document::replica(CARL);
    receive(&mut carl, &ana.history().steps()[1]);
    receive(&mut carl, &his);
    assert_eq!(text(&carl), "helloX world", "nobody there knows the claim yet");
    receive_lock(&mut carl, &hers);
    assert_eq!(text(&carl), "hello world");
    receive(&mut ana, &his);
    assert_eq!(carl.content(), ana.content());
    drop(ben);
}

#[test]
fn a_pending_set_counts_as_made_after_the_release_and_wins_over_the_claimants() {
    let (mut ana, mut ben, _) = hello_world();
    let thing = super::at(&ana, 0);
    let hers = claim(&mut ana, HER, vec![claudia_core::replication::DotRange::of(thing)]);
    // Ana's result sets the colour after her claim; Ben's set, made at once, is stamped before hers.
    let keyed = |replica: &Replica, value| {
        Primitives(vec![
            replica
                .content()
                .registers()
                .setting(Key::of(thing, "colour"), Some(Value::Integer(value))),
        ])
    };
    let primitives = keyed(&ben, 2);
    let his = make(&mut ben, HIM, primitives);
    let primitives = keyed(&ana, 1);
    let mine = make(&mut ana, HER, primitives);
    assert!(his.lamport < mine.lamport, "without the lock, hers would win");
    receive(&mut ana, &his);
    let read = |replica: &Replica| replica.content().registers().value(&Key::of(thing, "colour")).cloned();
    assert_eq!(read(&ana), Some(Value::Integer(1)));
    let released = release(&mut ana, HER, hers.id);
    receive(&mut ben, &mine);
    receive_lock(&mut ben, &hers);
    assert_eq!(
        read(&ben),
        Some(Value::Integer(1)),
        "his set waits for the release on his replica too"
    );
    receive_lock(&mut ben, &released);
    for replica in [&ana, &ben] {
        assert_eq!(
            read(replica),
            Some(Value::Integer(2)),
            "his set counts as made after the release"
        );
    }
}

#[test]
fn a_step_made_after_the_release_is_not_pending() {
    let (mut ana, mut ben, hers, _) = crossing();
    let released = release(&mut ana, HER, hers.id);
    receive_lock(&mut ben, &hers);
    receive_lock(&mut ben, &released);
    // After the "l" she held, which his "X" does not follow.
    let primitives = typing(&ben, Some(3), "Y");
    let later = make(&mut ben, HIM, primitives);
    receive(&mut ana, &ben.history().steps()[2]);
    receive(&mut ana, &later);
    assert!(!ana.main().pending().contains_key(&later.id));
    assert_eq!(ana.content(), ben.content());
}

#[test]
fn the_claimants_own_steps_and_steps_the_claim_had_seen_are_not_pending() {
    let (mut ana, mut ben, _) = hello_world();
    let primitives = typing(&ben, Some(4), "X");
    let before = make(&mut ben, HIM, primitives);
    receive(&mut ana, &before);
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    let primitives = typing(&ana, Some(4), ",");
    make(&mut ana, HER, primitives);
    receive_lock(&mut ben, &hers);
    assert!(ana.main().pending().is_empty());
    assert_eq!(text(&ana), "hello,X world");
}

#[test]
fn a_claim_that_lost_makes_nothing_pending() {
    let (mut ana, mut ben, _) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    let holds = stretch(&ben, 3, 7);
    let his = claim(&mut ben, HIM, holds);
    let primitives = typing(&ben, Some(4), "X");
    let typed = make(&mut ben, HIM, primitives);
    receive_lock(&mut ana, &his);
    receive(&mut ana, &typed);
    assert_eq!(text(&ana), "hello world", "his step waits for her claim, which won");
    assert_eq!(
        ana.main().pending(),
        [(typed.id, Pending::Hidden { claim: hers.id })].into()
    );
}

#[test]
fn a_hidden_step_is_no_head_and_what_follows_it_shows_with_it() {
    let (mut ana, mut ben, hers, his) = crossing();
    let primitives = typing(&ben, Some(5), "Y");
    let more = make(&mut ben, HIM, primitives);
    receive(&mut ana, &his);
    receive(&mut ana, &more);
    assert_eq!(text(&ana), "hello world");
    assert!(!ana.main().heads().contains(&his.last()));
    let released = release(&mut ana, HER, hers.id);
    receive_lock(&mut ben, &hers);
    receive_lock(&mut ben, &released);
    assert_eq!(text(&ana), "helloXY world");
    assert_eq!(ana.content(), ben.content());
}

#[test]
fn a_newcomer_and_a_replica_opened_again_decide_alike() {
    let (mut ana, _, hers, his) = crossing();
    receive(&mut ana, &his);
    let mut carl = crate::document::replica(CARL);
    for entry in ana.lock_entries().into_iter().cloned().collect::<Vec<_>>() {
        receive_lock(&mut carl, &entry);
    }
    for step in ana.history().steps().to_vec() {
        receive(&mut carl, &step);
    }
    assert_eq!(carl.content(), ana.content());
    let opened = Replica::open(super::ANA, ana.store().clone(), &AllowAll).expect("her store opens");
    assert_eq!(opened.content(), ana.content());
    assert_eq!(opened.main().pending(), ana.main().pending());
    let next = ana.release(HER, 0, hers.id).expect("the claim is held").clone();
    let mut reopened = Replica::open(super::ANA, ana.store().clone(), &AllowAll).expect("her store opens");
    assert_eq!(reopened.content(), ana.content());
    assert!(
        reopened
            .claim(HER, 0, &Branch::Main, stretch(&ana, 0, 1))
            .is_ok_and(|claim| claim.id.counter == next.id.counter + 1)
    );
}

/// Starts a branch of Ben's from `restored` with `primitives`.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn start_branch(ben: &mut Replica, restored: &Branch, primitives: Primitives) -> Step<Primitives> {
    ben.make_on(HIM, 0, restored, primitives, &AllowAll)
        .expect("nothing holds the branch")
        .clone()
}

/// A merge of two branches at once into main brings in the work of both: one of them touching a held part makes the
/// merge pending.
#[test]
fn a_merge_of_two_branches_at_once_is_pending_when_either_touches_a_held_part() {
    let (mut ana, mut ben, typed) = hello_world();
    let restored = Branch::From([typed.last()].into());
    let (beyond, within) = (typing(&ben, Some(9), "Y"), typing(&ben, Some(4), "X"));
    let outside = start_branch(&mut ben, &restored, beyond);
    let inside = start_branch(&mut ben, &restored, within);
    receive(&mut ana, &outside);
    receive(&mut ana, &inside);
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    let merge = ben
        .merge(
            HIM,
            0,
            &Branch::Main,
            &[Branch::Id(outside.id), Branch::Id(inside.id)],
            Primitives::default(),
            &AllowAll,
        )
        .expect("he does not know her claim")
        .clone();
    receive(&mut ana, &merge);
    assert_eq!(
        ana.main().pending(),
        [(merge.id, Pending::Hidden { claim: hers.id })].into()
    );
}

#[test]
fn a_merge_that_touches_a_held_part_is_pending_as_a_whole() {
    let (mut ana, mut ben, typed) = hello_world();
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
    receive(&mut ana, &started);
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    let merge = ben
        .merge(
            HIM,
            0,
            &Branch::Main,
            &[Branch::Id(started.id)],
            Primitives::default(),
            &AllowAll,
        )
        .expect("he does not know her claim")
        .clone();
    receive(&mut ana, &merge);
    assert_eq!(text(&ana), "hello world", "the step it brings in waits with it");
    assert_eq!(
        ana.main().pending(),
        [(merge.id, Pending::Hidden { claim: hers.id })].into()
    );
    assert_eq!(
        ana.branch(&Branch::Id(started.id)).pending(),
        [].into(),
        "her claim covers main only"
    );
    release(&mut ana, HER, hers.id);
    assert_eq!(text(&ana), "helloX world");
}

/// A step made after a hidden one waits with it, though it touches nothing held (Taiga #1116): no head has a hidden
/// step in its past, so no step made later counts as having seen what its author never saw applied.
#[test]
fn a_step_after_a_hidden_one_waits_with_it_though_it_touches_nothing_held() {
    let (mut ana, mut ben, hers, his) = crossing();
    let primitives = set(&ben, 3);
    let elsewhere = make(&mut ben, HIM, primitives);
    receive(&mut ana, &his);
    receive(&mut ana, &elsewhere);
    assert_eq!(colour_of(&ana), None);
    assert_eq!(
        ana.main().pending(),
        [
            (his.id, Pending::Hidden { claim: hers.id }),
            (elsewhere.id, Pending::Hidden { claim: hers.id })
        ]
        .into()
    );
    assert!(!ana.main().heads().contains(&elsewhere.last()), "no head");
    release(&mut ana, HER, hers.id);
    assert_eq!(colour_of(&ana), Some(&Value::Integer(3)), "it keeps its own stamp");
    assert!(ana.main().heads().contains(&elsewhere.last()));
}

#[test]
fn a_claim_on_a_branch_makes_steps_on_that_branch_pending_and_none_on_main() {
    let (mut ana, mut ben, typed) = hello_world();
    let primitives = typing(&ana, Some(10), "!");
    let started = ana
        .make_on(HER, 0, &Branch::From([typed.last()].into()), primitives, &AllowAll)
        .expect("nothing holds it")
        .clone();
    let branch = Branch::Id(started.id);
    receive(&mut ben, &started);
    let holds = stretch(&ana, 3, 7);
    let hers = ana.claim(HER, 0, &branch, holds).expect("nothing holds it").clone();
    let on_branch = ben
        .make_on(HIM, 0, &branch, typing(&ben, Some(4), "X"), &AllowAll)
        .expect("he knows no claim")
        .clone();
    let primitives = typing(&ben, Some(4), "Y");
    let on_main = make(&mut ben, HIM, primitives);
    receive(&mut ana, &on_branch);
    receive(&mut ana, &on_main);
    assert_eq!(
        ana.branch(&branch).pending(),
        [(on_branch.id, Pending::Hidden { claim: hers.id })].into()
    );
    assert_eq!(ana.main().pending(), [].into());
    assert_eq!(text(&ana), "helloY world");
}

#[test]
fn a_refused_step_in_a_held_part_is_not_pending() {
    struct RefuseHim;
    impl claudia_core::replication::Rights<Primitives> for RefuseHim {
        fn allows(&self, step: &Step<Primitives>) -> bool {
            step.author != HIM
        }

        fn allows_lock(&self, _entry: &claudia_core::replication::LockEntry) -> bool {
            true
        }
    }
    let (mut ana, mut ben, hers, _) = crossing();
    let primitives = typing(&ben, Some(3), "Z");
    let refused = ben
        .make(HIM, 0, primitives, &RefuseHim)
        .expect("he knows no claim")
        .clone();
    for step in ben.history().steps().to_vec() {
        let Ok(_) = ana.receive(step, &RefuseHim);
    }
    assert!(!ana.main().pending().contains_key(&refused.id));
    assert_eq!(ana.claims(&Branch::Main)[0].id, hers.id);
}

#[test]
fn only_the_merge_is_pending_not_the_steps_it_brings_in() {
    let (mut ana, mut ben, typed) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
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
    let merge = ben
        .merge(
            HIM,
            0,
            &Branch::Main,
            &[Branch::Id(started.id)],
            Primitives::default(),
            &AllowAll,
        )
        .expect("he does not know her claim")
        .clone();
    receive(&mut ana, &started);
    receive(&mut ana, &merge);
    let released = release(&mut ana, HER, hers.id);
    let after = Pending::After {
        claim: hers.id,
        lamport: released.lamport + 1,
    };
    assert_eq!(ana.main().pending(), [(merge.id, after)].into());
    assert_eq!(text(&ana), "helloX world");
}
