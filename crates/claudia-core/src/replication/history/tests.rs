//! What a refused step had seen (D3042, D3197), on steps put together by hand.

use super::*;
use crate::replication::Primitives;

const OPENING: OpeningId = OpeningId::from_random(1);
const REFUSED: AuthorId = AuthorId(9);

struct RefuseOne;

impl Rights<Primitives> for RefuseOne {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        step.author != REFUSED
    }

    fn allows_lock(&self, _entry: &LockEntry) -> bool {
        true
    }
}

fn dot(counter: u64) -> Dot {
    Dot {
        opening: OPENING,
        counter,
    }
}

/// Step number `number`, on the branch that step number `branch` starts, after those numbered `parents`.
fn step(number: u64, author: AuthorId, branch: u64, parents: &[u64]) -> Step<Primitives> {
    Step {
        id: dot(number),
        author,
        time: 0,
        parents: parents.iter().map(|&parent| dot(parent)).collect(),
        branch: dot(branch),
        undoes: None,
        lamport: number,
        payload: Primitives::default(),
    }
}

/// What the last step, by `author` on the branch `branch` after `parents`, has seen: of a history in which main is 1, 2 and 3, 2
/// and 3 beside each other, and 4 starts a branch from 2, on which 5 follows.
fn seen_by_the_last(author: AuthorId, branch: u64, parents: &[u64]) -> Vec<u64> {
    let ana = AuthorId(1);
    let steps = vec![
        step(1, ana, 1, &[]),
        step(2, ana, 1, &[1]),
        step(3, ana, 1, &[1]),
        step(4, ana, 4, &[2]),
        step(5, ana, 4, &[4]),
        step(6, author, branch, parents),
    ];
    let history = History::replay(OPENING, steps, &RefuseOne).unwrap();
    assert_eq!(history.is_refused(dot(6)), author == REFUSED);
    history.seen_by(5).map(|number| number as u64 + 1).collect()
}

#[test]
fn a_refused_step_has_seen_its_own_branch_and_brings_in_no_other() {
    // On main, after both its heads; and a merge of the other branch into it.
    assert_eq!(seen_by_the_last(REFUSED, 1, &[2, 3]), [2, 3]);
    assert_eq!(seen_by_the_last(REFUSED, 1, &[3, 5]), [3]);
    assert_eq!(seen_by_the_last(REFUSED, 4, &[3, 5]), [5]);
    assert_eq!(
        seen_by_the_last(AuthorId(2), 1, &[3, 5]),
        [3, 5],
        "one that counts merges"
    );
}

#[test]
fn a_refused_step_that_starts_a_branch_has_seen_the_one_it_started_from() {
    assert_eq!(seen_by_the_last(REFUSED, 6, &[5]), [5]);
    assert_eq!(seen_by_the_last(REFUSED, 6, &[2, 3]), [2, 3]);
    assert_eq!(
        seen_by_the_last(REFUSED, 6, &[3, 5]),
        [0_u64; 0],
        "it would merge the two"
    );
    assert_eq!(seen_by_the_last(AuthorId(2), 6, &[3, 5]), [3, 5]);
}

/// Seen here only: what a replica's store has too costs memory without end when a device sends steps that never can be delivered.
#[test]
fn what_waits_is_held_until_it_is_let_go_of_and_waits_still() {
    let ana = AuthorId(1);
    let mut late = step(1, ana, 1, &[]);
    late.id.opening = OpeningId::from_random(2);
    late.parents = vec![dot(9)];
    let mut history = History::replay(OPENING, [step(1, ana, 1, &[]), late.clone()], &RefuseOne).unwrap();
    assert_eq!(history.held.keys().copied().collect::<Vec<_>>(), [late.id]);
    history.hold_none();
    assert!(history.held.is_empty());
    assert!(history.is_undelivered(late.id));
}
