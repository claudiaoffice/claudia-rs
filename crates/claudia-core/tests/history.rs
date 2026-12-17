//! A history: steps made on a device, steps received from others in any order, the rights hook and replay.

mod common;

use std::collections::BTreeSet;

use claudia_core::replication::{AllowAll, Dot, History, ReplayError, Stamp, Step};
use common::{ANA, AUTHOR, BEN, CEM, RefuseSpan, Toy, creating_step, document, own, toy, typed};

/// What a call delivers when it delivers nothing.
const NOTHING: [Dot; 0] = [];

fn dot(opening: claudia_core::replication::OpeningId, counter: u64) -> Dot {
    Dot { opening, counter }
}

fn steps(history: &History<Toy>) -> Vec<Step<Toy>> {
    history.steps().to_vec()
}

/// The steps applied, but the creating step, which every history of the tests has.
fn applied(history: &History<Toy>) -> BTreeSet<Dot> {
    let creating = creating_step().id;
    history
        .applied()
        .map(|step| step.id)
        .filter(|&id| id != creating)
        .collect()
}

#[test]
fn the_counters_of_an_opening_go_on_without_gaps_one_per_dot() {
    let ana = typed(ANA, &[5, 1, 2]);
    let ids: Vec<Dot> = own(&ana).iter().map(|step| step.id).collect();
    assert_eq!(ids, [dot(ANA, 1), dot(ANA, 6), dot(ANA, 7)]);
    assert_eq!(own(&ana)[0].last(), dot(ANA, 5));
    assert_eq!(ana.version_vector().last(ANA), 8);
    assert_eq!(ana.version_vector().last(BEN), 0);
}

#[test]
fn a_new_step_names_the_heads_its_author_had_seen_as_parents() {
    let mut ana = typed(ANA, &[3]);
    assert_eq!(own(&ana)[0].parents, [creating_step().id]);
    let ben = typed(BEN, &[2]);
    ana.receive(own(&ben)[0].clone(), &AllowAll);
    assert_eq!(ana.heads(), &BTreeSet::from([dot(ANA, 3), dot(BEN, 2)]));

    let step = ana.make(AUTHOR, 1_700_000_060, toy(1), &AllowAll);
    assert_eq!(step.parents, [dot(ANA, 3), dot(BEN, 2)]);
    assert_eq!(step.time, 1_700_000_060);
    assert_eq!(ana.heads(), &BTreeSet::from([dot(ANA, 4)]));
}

#[test]
fn a_new_step_is_stamped_after_everything_its_author_had_seen() {
    let ben = typed(BEN, &[1, 1, 1]);
    let mut ana = typed(ANA, &[1]);
    assert_eq!(own(&ana)[0].lamport, 2, "after the creating step");
    ana.receive(own(&ben)[2].clone(), &AllowAll);
    ana.receive(own(&ben)[1].clone(), &AllowAll);
    ana.receive(own(&ben)[0].clone(), &AllowAll);
    assert_eq!(ana.make(AUTHOR, 0, toy(4), &AllowAll).lamport, 5);
    assert_eq!(ana.make(AUTHOR, 0, toy(1), &AllowAll).lamport, 6);
}

#[test]
fn steps_are_ordered_by_lamport_timestamp_then_opening() {
    let first = Stamp {
        lamport: 1,
        opening: BEN,
    };
    assert!(
        first
            < Stamp {
                lamport: 2,
                opening: ANA
            }
    );
    assert!(
        Stamp {
            lamport: 2,
            opening: ANA
        } < Stamp {
            lamport: 2,
            opening: BEN
        }
    );
    assert_eq!(
        own(&typed(BEN, &[2]))[0].stamp(),
        Stamp {
            lamport: 2,
            opening: BEN
        }
    );
}

#[test]
fn a_step_received_before_its_parents_waits_in_the_causal_buffer() {
    let ana = typed(ANA, &[2, 1, 3]);
    let sent = own(&ana);
    let mut ben = document(BEN);
    assert_eq!(ben.receive(sent[2].clone(), &AllowAll), NOTHING);
    assert_eq!(ben.receive(sent[1].clone(), &AllowAll), NOTHING);
    assert_eq!(ben.buffered(), 2);
    assert_eq!(ben.version_vector().last(ANA), 0);

    let delivered = ben.receive(sent[0].clone(), &AllowAll);
    assert_eq!(delivered, [dot(ANA, 1), dot(ANA, 3), dot(ANA, 4)]);
    assert_eq!(ben.buffered(), 0);
    assert_eq!(ben.version_vector(), ana.version_vector());
}

#[test]
fn a_step_waits_for_a_parent_of_another_opening() {
    let mut ana = typed(ANA, &[1]);
    let ben = typed(BEN, &[1]);
    ana.receive(own(&ben)[0].clone(), &AllowAll);
    let joined = ana.make(AUTHOR, 0, toy(1), &AllowAll).clone();

    let mut cem = document(CEM);
    cem.receive(own(&ana)[0].clone(), &AllowAll);
    assert_eq!(cem.receive(joined.clone(), &AllowAll), NOTHING);
    assert_eq!(cem.receive(own(&ben)[0].clone(), &AllowAll), [dot(BEN, 1), joined.id]);
}

#[test]
fn a_step_whose_counter_skips_one_waits_for_the_one_skipped() {
    let ana = typed(ANA, &[1, 1]);
    let mut orphan = own(&ana)[1].clone();
    orphan.parents = vec![creating_step().id];
    let mut ben = document(BEN);
    assert_eq!(ben.receive(orphan, &AllowAll), NOTHING);
    assert_eq!(ben.receive(own(&ana)[0].clone(), &AllowAll).len(), 2);
    assert_eq!(ben.heads(), &BTreeSet::from([dot(ANA, 2)]));
}

#[test]
fn a_step_received_twice_is_delivered_once() {
    let ana = typed(ANA, &[1, 1]);
    let mut ben = document(BEN);
    assert_eq!(ben.receive(own(&ana)[1].clone(), &AllowAll), NOTHING);
    assert_eq!(ben.receive(own(&ana)[1].clone(), &AllowAll), NOTHING);
    assert_eq!(ben.buffered(), 1);
    assert_eq!(ben.receive(own(&ana)[0].clone(), &AllowAll).len(), 2);
    assert_eq!(ben.receive(own(&ana)[0].clone(), &AllowAll), NOTHING);
    assert_eq!(ben.steps().len(), 3, "the creating step and Ana's two");
}

#[test]
fn a_step_whose_first_dot_is_taken_is_ignored_whole() {
    let ana = typed(ANA, &[3]);
    let mut ben = document(BEN);
    ben.receive(own(&ana)[0].clone(), &AllowAll);
    let mut overlapping = own(&ana)[0].clone();
    overlapping.id = dot(ANA, 3);
    assert_eq!(ben.receive(overlapping, &AllowAll), NOTHING);
    assert_eq!(ben.version_vector().last(ANA), 3);
    assert_eq!(ben.buffered(), 0);
}

#[test]
fn a_step_that_would_count_past_the_last_counter_ends_at_it() {
    let mut step = own(&typed(ANA, &[3]))[0].clone();
    step.id = dot(ANA, u64::MAX - 1);
    assert_eq!(step.last(), dot(ANA, u64::MAX));
}

#[test]
fn a_peer_timestamp_at_the_greatest_value_does_not_stop_making_steps() {
    let mut late = own(&typed(BEN, &[1]))[0].clone();
    late.lamport = u64::MAX;
    let mut ana = document(ANA);
    ana.receive(late, &AllowAll);
    assert_eq!(ana.make(AUTHOR, 0, toy(1), &AllowAll).lamport, u64::MAX);
    assert_eq!(ana.make(AUTHOR, 0, toy(1), &AllowAll).id, dot(ANA, 2));
}

#[test]
fn a_refused_step_is_kept_and_passed_on_but_never_applied() {
    let ana = typed(ANA, &[2, 1]);
    let mut ben = document(BEN);
    let delivered = ben.receive(own(&ana)[0].clone(), &RefuseSpan(2));
    assert_eq!(delivered, [dot(ANA, 1)]);
    assert_eq!(ben.steps().len(), 2, "the creating step and Ana's");
    assert_eq!(applied(&ben), BTreeSet::new());
    assert_eq!(ben.heads(), &BTreeSet::from([dot(ANA, 2)]));

    ben.receive(own(&ana)[1].clone(), &RefuseSpan(2));
    assert_eq!(applied(&ben), BTreeSet::from([dot(ANA, 3)]));
    assert_eq!(ben.version_vector(), ana.version_vector());
}

#[test]
fn a_refused_step_still_moves_the_lamport_clock() {
    let ana = typed(ANA, &[1, 2]);
    let mut ben = document(BEN);
    ben.receive(own(&ana)[0].clone(), &AllowAll);
    ben.receive(own(&ana)[1].clone(), &RefuseSpan(2));
    assert_eq!(ben.make(AUTHOR, 0, toy(1), &AllowAll).lamport, 4);
}

#[test]
fn replaying_a_history_gives_the_same_history() {
    let mut ana = typed(ANA, &[2, 1]);
    let ben = typed(BEN, &[2]);
    ana.receive(own(&ben)[0].clone(), &AllowAll);
    ana.make(AUTHOR, 0, toy(1), &AllowAll);

    let mut replayed = History::replay(ANA, steps(&ana), &RefuseSpan(2)).unwrap();
    assert_eq!(replayed.steps(), ana.steps());
    assert_eq!(replayed.version_vector(), ana.version_vector());
    assert_eq!(replayed.heads(), ana.heads());
    assert_eq!(applied(&replayed), BTreeSet::from([dot(ANA, 3), dot(ANA, 4)]));
    assert_eq!(replayed.make(AUTHOR, 0, toy(1), &AllowAll).id, dot(ANA, 5));
}

#[test]
fn a_replay_failure_names_its_step() {
    let ana = typed(ANA, &[1, 1, 1]);
    let mut sent = steps(&ana);
    sent.swap(2, 3);
    let failure = History::replay(BEN, sent, &AllowAll).unwrap_err();
    assert_eq!(failure, ReplayError { step: dot(ANA, 3) });

    let twice = [creating_step(), own(&ana)[0].clone(), own(&ana)[0].clone()];
    let failure = History::replay(BEN, twice, &AllowAll).unwrap_err();
    assert_eq!(failure.step, dot(ANA, 1));
    let error: Box<dyn std::error::Error> = Box::new(failure);
    assert!(error.to_string().contains("could not be replayed"));
}

/// A step after nothing is delivered only as the creating step of an empty history (D3055): a second document's
/// creating step, or a step after nothing that starts no main, waits, so that two documents never mix.
#[test]
fn only_the_creating_step_of_an_empty_history_comes_after_nothing() {
    let mut ana = document(ANA);
    let other_document = History::new(BEN).make(AUTHOR, 0, toy(1), &AllowAll).clone();
    assert!(other_document.is_creating());
    assert_eq!(ana.receive(other_document, &AllowAll), NOTHING);
    assert_eq!(ana.buffered(), 1);

    let mut after_nothing = own(&typed(CEM, &[1]))[0].clone();
    after_nothing.parents.clear();
    assert!(!after_nothing.is_creating());
    let mut empty = History::new(BEN);
    assert_eq!(empty.receive(after_nothing, &AllowAll), NOTHING);
    assert_eq!(empty.creating_step(), None);
    assert_eq!(empty.receive(creating_step(), &AllowAll), [creating_step().id]);
    assert_eq!(empty.creating_step(), Some(creating_step().id));
}

/// The first step made on an empty history is the creating step; every later one names it as its branch (D3055).
#[test]
fn a_history_names_main_by_its_creating_step() {
    let mut ana = History::new(ANA);
    let creating = ana.make(AUTHOR, 0, toy(1), &AllowAll).clone();
    assert!(creating.is_creating());
    assert_eq!(ana.creating_step(), Some(creating.id));
    let next = ana.make(AUTHOR, 0, toy(2), &AllowAll).clone();
    assert!(!next.is_creating());
    assert_eq!(next.branch, creating.id);
    assert_eq!(own(&typed(BEN, &[1]))[0].branch, creating_step().id);
}
