//! The lock stream on its own, against a small history: which claims hold, what they refuse where a step is made,
//! which steps are pending and which claims can be pruned (P2P design, decisions 24 and 25; D3032).

use super::{Attempt, Locks, Pending};
use crate::replication::footprint_index::FootprintIndex;
use crate::replication::{
    Acknowledged, AllowAll, AuthorId, Branch, DeviceId, Dot, DotRange, Footprint, History, Key, LockEntry, LockKind,
    Primitive, Primitives, Step,
};

const ANA: DeviceId = DeviceId::from_random(0xa11a);
const BEN: DeviceId = DeviceId::from_random(0xbe11);
const HER: AuthorId = AuthorId(1);
const HIM: AuthorId = AuthorId(2);
/// How long a claim refuses steps where they are made.
const LONGEST: u64 = 120;

fn dot(device: DeviceId, counter: u64) -> Dot {
    Dot { device, counter }
}

/// "lo wo" of Ana's "hello world": her characters 4 to 8.
fn her_part() -> Vec<DotRange> {
    vec![DotRange {
        device: ANA,
        first: 4,
        last: 8,
    }]
}

fn typing(after: Option<Dot>, text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after,
        text: text.to_owned(),
    }])
}

/// Ana's history with her "hello world", and Ben's step typed after `after`, made before he knew of any claim.
fn hello_world_and_his_step(after: u64) -> (History<Primitives>, Step<Primitives>) {
    let mut hers = History::new(ANA);
    let typed = hers.make(HER, 0, typing(None, "hello world"), &AllowAll).clone();
    let mut his = History::new(BEN);
    his.receive(typed, &AllowAll);
    let step = his.make(HIM, 0, typing(Some(dot(ANA, after)), "X"), &AllowAll).clone();
    (hers, step)
}

fn indexed(history: &History<Primitives>) -> FootprintIndex {
    let mut index = FootprintIndex::default();
    index.take_in(history, 0);
    index
}

/// A claim of `holds` on main by `author` on `device`, its `counter`th entry, after Ana's "hello world".
fn claim(device: DeviceId, author: AuthorId, counter: u64, lamport: u64, holds: Vec<DotRange>) -> LockEntry {
    LockEntry {
        id: dot(device, counter),
        author,
        time: 0,
        parents: vec![dot(ANA, 11)],
        lamport,
        kind: LockKind::Claim { holds },
    }
}

fn release_of(claim: &LockEntry, counter: u64, lamport: u64) -> LockEntry {
    LockEntry {
        id: dot(claim.id.device, counter),
        author: claim.author,
        time: 0,
        parents: claim.parents.clone(),
        lamport,
        kind: LockKind::Release { claim: claim.id },
    }
}

fn delivered(history: &History<Primitives>, entries: &[&LockEntry]) -> Locks {
    let mut locks = Locks::default();
    for &entry in entries {
        locks.deliver(entry.clone(), history);
    }
    locks
}

fn places(holds: Vec<DotRange>) -> Footprint {
    Footprint {
        places: holds,
        ..Footprint::default()
    }
}

#[test]
fn of_two_claims_at_once_the_smaller_stamp_holds_and_the_other_may_still_be_released() {
    let (history, _) = hello_world_and_his_step(5);
    let hers = claim(ANA, HER, 1, 2, her_part());
    let his = claim(BEN, HIM, 1, 3, her_part());
    let locks = delivered(&history, &[&hers, &his]);
    let holding: Vec<Dot> = locks.claims(&Branch::Main).map(|claim| claim.id).collect();
    assert_eq!(holding, [hers.id]);
    assert_eq!(locks.releasable(his.id), Some(Branch::Main));
    assert_eq!(locks.unreleased_of(BEN), [(HIM, his.id)]);
}

#[test]
fn a_released_claim_holds_no_more_and_is_not_released_again() {
    let (history, _) = hello_world_and_his_step(5);
    let hers = claim(ANA, HER, 1, 2, her_part());
    let released = release_of(&hers, 2, 3);
    let locks = delivered(&history, &[&hers, &released]);
    assert_eq!(locks.claims(&Branch::Main).count(), 0);
    assert_eq!(locks.releasable(hers.id), None);
    assert_eq!(locks.releasable(released.id), None, "a release is no claim");
    assert_eq!(locks.unreleased_of(ANA), []);
}

#[test]
fn a_live_claim_refuses_anothers_step_on_its_part_where_it_is_made() {
    let (history, _) = hello_world_and_his_step(5);
    let index = indexed(&history);
    let hers = claim(ANA, HER, 1, 2, her_part());
    let locks = delivered(&history, &[&hers]);
    let inside = places(vec![DotRange::of(dot(ANA, 5))]);
    let outside = places(vec![DotRange::of(dot(ANA, 10))]);
    let attempt = |claimant, time, footprint| Attempt {
        claimant,
        time,
        branch: &Branch::Main,
        footprint,
    };
    let refusing = |attempt: &Attempt<'_>| locks.refusing(attempt, &[], LONGEST, &index);
    assert_eq!(refusing(&attempt((HIM, BEN), 0, &inside)), Some(hers.id));
    assert_eq!(refusing(&attempt((HIM, BEN), 0, &outside)), None);
    assert_eq!(
        refusing(&attempt((HER, ANA), 0, &inside)),
        None,
        "the claimant may edit"
    );
    assert_eq!(refusing(&attempt((HIM, BEN), LONGEST, &inside)), Some(hers.id));
    assert_eq!(
        refusing(&attempt((HIM, BEN), LONGEST + 1, &inside)),
        None,
        "an expired claim stops refusing"
    );
}

#[test]
fn a_merge_is_refused_for_a_step_it_brings_in() {
    let (mut history, his) = hello_world_and_his_step(5);
    history.receive(his, &AllowAll);
    let index = indexed(&history);
    let hers = claim(ANA, HER, 1, 2, her_part());
    let locks = delivered(&history, &[&hers]);
    let merge = Attempt {
        claimant: (HIM, BEN),
        time: 0,
        branch: &Branch::Main,
        footprint: &Footprint::default(),
    };
    assert_eq!(locks.refusing(&merge, &[], LONGEST, &index), None);
    assert_eq!(
        locks.refusing(&merge, &[0], LONGEST, &index),
        None,
        "her text is no part of her claim"
    );
    assert_eq!(
        locks.refusing(&merge, &[1], LONGEST, &index),
        Some(hers.id),
        "his step inside her part"
    );
}

#[test]
fn a_step_on_a_held_part_made_without_the_claim_is_hidden_then_made_after_the_release() {
    let (mut history, his) = hello_world_and_his_step(5);
    history.receive(his.clone(), &AllowAll);
    let index = indexed(&history);
    let hers = claim(ANA, HER, 1, 2, her_part());
    let mut locks = delivered(&history, &[&hers]);
    assert_eq!(
        locks.pending(&Branch::Main, 1, &history, &index),
        Some(Pending::Hidden { claim: hers.id })
    );
    assert_eq!(locks.pending(&Branch::Main, 0, &history, &index), None, "her own step");
    let released = release_of(&hers, 2, 4);
    locks.deliver(released.clone(), &history);
    assert_eq!(
        locks.pending(&Branch::Main, 1, &history, &index),
        Some(Pending::After {
            claim: hers.id,
            lamport: 5
        })
    );
}

#[test]
fn a_step_outside_the_held_part_is_not_pending() {
    let (mut history, his) = hello_world_and_his_step(10);
    history.receive(his, &AllowAll);
    let index = indexed(&history);
    let locks = delivered(&history, &[&claim(ANA, HER, 1, 2, her_part())]);
    assert_eq!(locks.pending(&Branch::Main, 1, &history, &index), None);
}

fn everyone_has(history: &History<Primitives>, locks: &Locks) -> Acknowledged {
    Acknowledged {
        steps: history.version_vector().clone(),
        locks: locks.floor().version_vector,
    }
}

#[test]
fn a_released_claim_everyone_acknowledged_is_pruned_with_its_release_after_it() {
    let (history, _) = hello_world_and_his_step(5);
    let index = indexed(&history);
    let hers = claim(ANA, HER, 1, 2, her_part());
    let released = release_of(&hers, 2, 3);
    let locks = delivered(&history, &[&hers, &released]);
    let members = [everyone_has(&history, &locks)];
    let prune = locks.prunable(&members, &history, &index);
    assert_eq!(prune.claims, [hers.id]);
    assert_eq!(prune.entries, [hers.id, released.id]);
}

#[test]
fn a_claim_is_kept_while_a_member_lacks_its_release_or_while_unreleased() {
    let (history, _) = hello_world_and_his_step(5);
    let index = indexed(&history);
    let hers = claim(ANA, HER, 1, 2, her_part());
    let unreleased = delivered(&history, &[&hers]);
    let lacking = everyone_has(&history, &unreleased);
    assert_eq!(
        unreleased
            .prunable(std::slice::from_ref(&lacking), &history, &index)
            .claims,
        []
    );
    let released = delivered(&history, &[&hers, &release_of(&hers, 2, 3)]);
    assert_eq!(released.prunable(&[lacking], &history, &index).claims, []);
}

#[test]
fn a_claim_that_made_a_step_pending_is_kept_for_good() {
    let (mut history, his) = hello_world_and_his_step(5);
    history.receive(his, &AllowAll);
    let index = indexed(&history);
    let hers = claim(ANA, HER, 1, 2, her_part());
    let locks = delivered(&history, &[&hers, &release_of(&hers, 2, 3)]);
    let members = [everyone_has(&history, &locks)];
    assert_eq!(locks.prunable(&members, &history, &index).claims, []);
}
