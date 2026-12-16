//! What a replica delivers, kept in step: a view kept up as steps and lock entries come is the view built from them at
//! once (D3056), and each step and lock entry is stored before it is delivered (D3050).

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;

use super::{Replicated, StoreFirst};
use crate::replication::{
    AllowAll, AuthorId, Branch, DeviceId, Dot, DotRange, Key, LockEntry, Pending, Primitive, Primitives, Replica,
    Sequence, Step,
};

const ANA: DeviceId = DeviceId::from_random(0xa11a);
const BEN: DeviceId = DeviceId::from_random(0xbe11);
const HER: AuthorId = AuthorId(1);
const HIM: AuthorId = AuthorId(2);

fn body() -> Key {
    Key::of_document("body")
}

/// Records what it is asked to store, in order, and fails lock entries when told to.
#[derive(Default)]
struct Recording {
    stored: Vec<Dot>,
    refuse_locks: bool,
}

impl StoreFirst for Recording {
    type Error = &'static str;

    fn step(&mut self, step: &Step<Primitives>) -> Result<(), Self::Error> {
        self.stored.push(step.id);
        Ok(())
    }

    fn lock(&mut self, entry: &LockEntry) -> Result<(), Self::Error> {
        if self.refuse_locks {
            return Err("full");
        }
        self.stored.push(entry.id);
        Ok(())
    }
}

/// What a view shows, to compare two views of one branch.
type Seen = (
    String,
    BTreeSet<Dot>,
    BTreeMap<Dot, BTreeSet<Dot>>,
    BTreeMap<Dot, Pending>,
);

fn seen(replicated: &mut Replicated, branch: &Branch) -> Seen {
    let view = replicated.branch(branch);
    let text = view.content().text(&body()).map_or_default(Sequence::text);
    (text, view.heads().clone(), view.crossings().clone(), view.pending())
}

/// Something Ana or Ben does.
#[derive(Debug, Clone)]
enum Act {
    /// Ana types after the character at a position of her main, if any.
    AnaTypes(usize),
    /// Ben types on main.
    BenTypes(usize),
    /// Ben types on his branch, starting it from his main if it is not started.
    BenTypesOnBranch(usize),
    /// Ben merges his branch into main.
    BenMerges,
    /// Ana claims a stretch of her main, or releases her claim.
    AnaLocks(usize, usize),
    /// They exchange what they have.
    Exchange,
}

fn act() -> impl Strategy<Value = Act> {
    prop_oneof![
        (0..12_usize).prop_map(Act::AnaTypes),
        (0..12_usize).prop_map(Act::BenTypes),
        (0..12_usize).prop_map(Act::BenTypesOnBranch),
        Just(Act::BenMerges),
        (0..12_usize, 0..4_usize).prop_map(|(first, length)| Act::AnaLocks(first, length)),
        Just(Act::Exchange),
    ]
}

fn typing(replica: &mut Replica, branch: &Branch, position: usize) -> Primitives {
    let text = replica
        .branch(branch)
        .content()
        .text(&body())
        .cloned()
        .unwrap_or_default();
    let length = text.text().chars().count();
    let after = (length > 0).then(|| position % length).and_then(|at| text.id_at(at));
    Primitives(vec![Primitive::Insert {
        sequence: body(),
        after,
        text: "x".to_owned(),
    }])
}

/// Ana's and Ben's replicas after `acts`, with Ben's branch, if he started one. A step a lock refuses is not made.
fn play(acts: &[Act]) -> (Replica, Replica, Option<Branch>) {
    let (mut ana, mut ben) = (Replica::new(ANA), Replica::new(BEN));
    let mut branch: Option<Branch> = None;
    let mut claim: Option<Dot> = None;
    for act in acts {
        match *act {
            Act::AnaTypes(at) => {
                let primitives = typing(&mut ana, &Branch::Main, at);
                let _ = ana.make(HER, 0, primitives, &AllowAll);
            }
            Act::BenTypes(at) => {
                let primitives = typing(&mut ben, &Branch::Main, at);
                let _ = ben.make(HIM, 0, primitives, &AllowAll);
            }
            Act::BenTypesOnBranch(at) => {
                let on = branch
                    .clone()
                    .unwrap_or_else(|| Branch::From(ben.main().heads().clone()));
                let primitives = typing(&mut ben, &on, at);
                if let Ok(step) = ben.make_on(HIM, 0, &on, primitives, &AllowAll) {
                    branch.get_or_insert(Branch::Id(step.id));
                }
            }
            Act::BenMerges => {
                if let Some(merged) = branch.clone() {
                    let _ = ben.merge(HIM, 0, &Branch::Main, &[merged], Primitives::default(), &AllowAll);
                }
            }
            Act::AnaLocks(first, length) => {
                if let Some(held) = claim.take() {
                    let _ = ana.release(HER, 0, held);
                } else {
                    claim = claim_stretch(&mut ana, first, length);
                }
            }
            Act::Exchange => exchange(&mut ana, &mut ben),
        }
    }
    (ana, ben, branch)
}

/// Ana's claim of the characters of her main from `first` to `first + length`, if they are one range of ids and nobody
/// holds them.
fn claim_stretch(ana: &mut Replica, first: usize, length: usize) -> Option<Dot> {
    let holds = ana.content().text(&body()).and_then(|text| {
        let (from, to) = (text.id_at(first)?, text.id_at(first + length)?);
        (from.device == to.device && from.counter <= to.counter).then_some(DotRange {
            device: from.device,
            first: from.counter,
            last: to.counter,
        })
    })?;
    ana.claim(HER, 0, &Branch::Main, vec![holds]).ok().map(|made| made.id)
}

fn exchange(ana: &mut Replica, ben: &mut Replica) {
    let (hers, his) = (ana.clone(), ben.clone());
    pass(&hers, ben);
    pass(&his, ana);
}

/// Gives `to` every step and lock entry of `from`.
fn pass(from: &Replica, to: &mut Replica) {
    for step in from.history().steps() {
        let Ok(_) = to.receive(step.clone(), &AllowAll);
    }
    for entry in from.lock_entries() {
        let Ok(_) = to.receive_lock(entry.clone());
    }
}

/// Every step and lock entry of both, in an order `seed` mixes: each arrives before or after what it follows.
fn arrivals(ana: &Replica, ben: &Replica, seed: u64) -> Vec<Result<Step<Primitives>, LockEntry>> {
    let mut all: Vec<Result<Step<Primitives>, LockEntry>> = Vec::new();
    let mut ids = BTreeSet::new();
    for replica in [ana, ben] {
        for step in replica.history().steps() {
            if ids.insert(step.id) {
                all.push(Ok(step.clone()));
            }
        }
        for entry in replica.lock_entries() {
            if ids.insert(entry.id) {
                all.push(Err(entry.clone()));
            }
        }
    }
    let mut state = seed | 1;
    for at in (1..all.len()).rev() {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let other = usize::try_from(state >> 33).unwrap_or(0) % (at + 1);
        all.swap(at, other);
    }
    all
}

fn take_in(replicated: &mut Replicated, arrivals: &[Result<Step<Primitives>, LockEntry>]) {
    let mut store = Recording::default();
    for arrival in arrivals {
        let delivered = match arrival {
            Ok(step) => replicated.receive(step.clone(), &AllowAll, &mut store),
            Err(entry) => replicated.receive_lock(Some(entry.clone()), &mut store),
        };
        assert!(delivered.is_ok(), "the store takes everything");
    }
}

proptest! {
    /// A branch view read before anything arrives, and so kept up as each step and lock entry comes, ends as the view
    /// read only once everything is here (D3056): main, Ben's branch, and a branch restored from main as it ended.
    #[test]
    fn a_view_kept_up_step_by_step_is_the_view_built_at_once(
        acts in prop::collection::vec(act(), 1..24),
        seed in any::<u64>(),
    ) {
        let (ana, ben, branch) = play(&acts);
        let arrivals = arrivals(&ana, &ben, seed);
        let branches: Vec<Branch> = [Some(Branch::Main), branch].into_iter().flatten().collect();
        let mut kept_up = Replicated::new(DeviceId::from_random(0xce11));
        for branch in &branches {
            kept_up.branch(branch);
        }
        take_in(&mut kept_up, &arrivals);
        let mut at_once = Replicated::new(DeviceId::from_random(0xce11));
        take_in(&mut at_once, &arrivals);
        for branch in &branches {
            prop_assert_eq!(seen(&mut kept_up, branch), seen(&mut at_once, branch));
        }
        let restored = Branch::From(at_once.main().heads().clone());
        prop_assert_eq!(seen(&mut kept_up, &restored), seen(&mut at_once, &restored));
    }
}

/// Ana's "hello" and her claim of it, made after it, as Ben receives them: the claim first, so that it waits.
fn hello_and_her_claim() -> (Step<Primitives>, LockEntry) {
    let mut ana = Replica::new(ANA);
    let primitives = Primitives(vec![Primitive::Insert {
        sequence: body(),
        after: None,
        text: "hello".to_owned(),
    }]);
    let typed = ana
        .make(HER, 0, primitives, &AllowAll)
        .expect("nothing holds a new document")
        .clone();
    let holds = vec![DotRange::of(typed.id)];
    let claim = ana
        .claim(HER, 0, &Branch::Main, holds)
        .expect("nothing holds it yet")
        .clone();
    (typed, claim)
}

#[test]
fn a_step_and_the_lock_entry_that_waited_for_it_are_stored_in_the_order_delivered() {
    let (typed, claim) = hello_and_her_claim();
    let mut ben = Replicated::new(BEN);
    let mut store = Recording::default();
    assert_eq!(
        ben.receive_lock(Some(claim.clone()), &mut store),
        Ok(Vec::new()),
        "it waits for the step"
    );
    assert_eq!(ben.receive(typed.clone(), &AllowAll, &mut store), Ok(vec![typed.id]));
    assert_eq!(store.stored, [typed.id, claim.id]);
    let held: Vec<Dot> = ben.locks().claims(&Branch::Main).map(|claim| claim.id).collect();
    assert_eq!(held, [claim.id]);
}

#[test]
fn a_lock_entry_that_cannot_be_stored_waits_and_the_error_names_the_steps_delivered() {
    let (typed, claim) = hello_and_her_claim();
    let mut ben = Replicated::new(BEN);
    let mut store = Recording {
        refuse_locks: true,
        ..Recording::default()
    };
    assert_eq!(ben.receive_lock(Some(claim.clone()), &mut store), Ok(Vec::new()));
    assert_eq!(
        ben.receive(typed.clone(), &AllowAll, &mut store),
        Err((vec![typed.id], "full"))
    );
    assert_eq!(ben.locks().claims(&Branch::Main).count(), 0);
    store.refuse_locks = false;
    assert_eq!(
        ben.receive_lock(None, &mut store),
        Ok(vec![claim.id]),
        "it is delivered once stored"
    );
}
