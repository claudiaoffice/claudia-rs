//! What the convergence harness compares once everyone met everyone (coding standards §2, "Copies converge").

use super::*;

/// Every replica is identical to the first: content (texts, id lists, registers with their losers), version vector,
/// heads, the steps it has, which of them are applied and which refused, and nothing waiting. The first has every
/// step made, and applies exactly those that count (D3042, D3197). Each, opened again from its store, is identical to
/// itself. Parents read never loop, and the list is in one total order.
pub(crate) fn assert_converged<S: Stores>(played: &mut Played<S::Store>, stores: &mut S) -> Result<(), TestCaseError> {
    let replicas = &played.replicas;
    let first = &replicas[0];
    let judge = played.records.judge(&played.records.all());
    let made: BTreeSet<Dot> = played.made.iter().map(|&(id, _)| id).collect();
    let allowed: BTreeSet<Dot> = played
        .made
        .iter()
        .filter(|&&(id, author)| played.records.counts(id, author))
        .map(|&(id, _)| id)
        .collect();
    prop_assert_eq!(ids(first, |_| true), made);
    prop_assert_eq!(applied(first), allowed);
    prop_assert!(first.history().creating_step().is_some());
    for replica in replicas {
        // Main is named by the creating step on every replica (D3055).
        prop_assert_eq!(replica.history().creating_step(), first.history().creating_step());
        prop_assert_eq!(replica.history().buffered(), 0);
        prop_assert_eq!(replica.locks_buffered(), 0);
        prop_assert_eq!(lock_entries(replica), lock_entries(first));
        prop_assert_eq!(replica.content(), first.content());
        prop_assert_eq!(replica.history().version_vector(), first.history().version_vector());
        prop_assert_eq!(replica.history().heads(), first.history().heads());
        prop_assert_eq!(ids(replica, |_| true), ids(first, |_| true));
        prop_assert_eq!(applied(replica), applied(first));
    }
    let mut reopened = Vec::new();
    for (number, replica) in replicas.iter().enumerate() {
        let opened = Replica::open(opening(number), stores.reopen(number, replica.store()), &judge)
            .expect("a replica's own store opens");
        prop_assert_eq!(opened.content(), replica.content());
        prop_assert_eq!(opened.history().steps(), replica.history().steps());
        prop_assert_eq!(opened.history().heads(), replica.history().heads());
        prop_assert_eq!(opened.history().version_vector(), replica.history().version_vector());
        prop_assert_eq!(applied(&opened), applied(replica));
        prop_assert_eq!(lock_entries(&opened), lock_entries(replica));
        reopened.push(opened);
        // Opened while nobody knew who counts, and judged again once it is known (D3197): the same.
        let mut judged = Replica::open(opening(number), stores.reopen(number, replica.store()), &AllowAll)
            .expect("a replica's own store opens");
        for branch in branches(&judged) {
            judged.branch(&branch);
        }
        judged.judge_again(&judge);
        prop_assert_eq!(judged.content(), replica.content());
        prop_assert_eq!(applied(&judged), applied(replica));
        prop_assert!(!judged.judge_again(&judge));
        reopened.push(judged);
    }
    assert_parents_end(first)?;
    assert_one_total_order(first)?;
    // The branches peers worked on were kept up step by step; opened, every branch is made from the history at once.
    assert_same_branches(played.replicas.iter_mut().chain(&mut reopened))
}

/// What a branch holds on a replica: content, heads, crossed removals, pending steps, and the undo stacks of every
/// author on every device.
type Held = (
    Content,
    BTreeSet<Dot>,
    BTreeMap<Dot, BTreeSet<Dot>>,
    BTreeMap<Dot, Pending>,
    BTreeMap<(AuthorId, OpeningId), Stacks>,
);

fn held<S: Store>(replica: &mut Replica<S>, branch: &Branch) -> Held {
    let makers: BTreeSet<(AuthorId, OpeningId)> = replica
        .history()
        .steps()
        .iter()
        .map(|step| (step.author, step.id.opening))
        .collect();
    let stacks = makers
        .into_iter()
        .map(|(author, opening)| ((author, opening), replica.stacks(branch, author, opening)))
        .collect();
    let view = replica.branch(branch);
    (
        view.content().clone(),
        view.heads().clone(),
        view.crossings().clone(),
        view.pending(),
        stacks,
    )
}

/// Every replica knows the same branches as the first, each with the same content, heads, crossed removals (D3036),
/// pending steps (P2P design, decision 25) and undo stacks (D3031).
fn assert_same_branches<'a, S: Store + 'a>(
    mut replicas: impl Iterator<Item = &'a mut Replica<S>>,
) -> Result<(), TestCaseError> {
    let first = replicas.next().expect("there are peers");
    let known = branches(first);
    let expected: Vec<Held> = known.iter().map(|branch| held(first, branch)).collect();
    for replica in replicas {
        prop_assert_eq!(branches(replica), known.clone());
        for (branch, expected) in known.iter().zip(&expected) {
            prop_assert_eq!(&held(replica, branch), expected, "on {:?}", branch);
        }
    }
    Ok(())
}

fn ids<S: Store>(replica: &Replica<S>, keep: impl Fn(Dot) -> bool) -> BTreeSet<Dot> {
    replica
        .history()
        .steps()
        .iter()
        .map(|step| step.id)
        .filter(|&id| keep(id))
        .collect()
}

fn applied<S: Store>(replica: &Replica<S>) -> BTreeSet<Dot> {
    ids(replica, |id| !replica.history().is_refused(id))
}

/// Following parents from any thing ends (D3049), within as many steps as there are things.
fn assert_parents_end<S: Store>(replica: &Replica<S>) -> Result<(), TestCaseError> {
    let registers = replica.content().registers();
    for start in things() {
        let mut at = start;
        let mut steps = 0;
        while let Some(parent) = registers.parent(at, PARENT) {
            at = parent;
            steps += 1;
            prop_assert!(steps <= things().count(), "the parents of {:?} loop", start);
        }
    }
    Ok(())
}

/// The list is strictly ordered by (place key, dot): one total order, the same everywhere (D3047).
fn assert_one_total_order<S: Store>(replica: &Replica<S>) -> Result<(), TestCaseError> {
    let registers = replica.content().registers();
    let places: Vec<_> = registers
        .ordered(PLACE)
        .into_iter()
        .map(|thing| (place_of(registers, thing), thing))
        .collect();
    prop_assert!(places.windows(2).all(|pair| pair[0] < pair[1]));
    Ok(())
}
