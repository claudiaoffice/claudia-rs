//! The convergence harness of the kernel (coding standards §2, "Copies converge"): three to five replicas make random
//! edits of every kind, some of them refused, and pass on to each other what they have in random partial syncs, with
//! duplicates and in any order (P2P design, decision 7); then everyone meets everyone, and a newcomer catches up
//! from one peer alone. [`assert_converged`] checks that every replica ends identical, and that each, opened again
//! from its store, is identical too.
//!
//! It uses only the public interface of `claudia-core`, and is generic over the store, so that the plain-file store's
//! tests run it too (they include this file by its path).
#![expect(
    clippy::expect_used,
    reason = "helpers of the tests, where a failing store or a store that does not open is the failure wanted"
)]

#[path = "lowering.rs"]
mod lowering;

use std::collections::BTreeSet;
use std::fmt::Debug;

use claudia_core::replication::{AuthorId, DeviceId, Dot, Primitives, Replica, Rights, Step};
use claudia_core::storage::Store;
use lowering::{Edit, PARENT, PLACE, edit, lower, place_of, things};
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;

/// The author of most steps.
const WRITER: AuthorId = AuthorId(7);
/// An author who may only read: every replica refuses the steps it makes, also where they are made (D3042).
const READER: AuthorId = AuthorId(8);

/// The rights check of the harness: it refuses every step of [`READER`]. It depends only on the step, as every
/// rights check must (D3038).
pub(crate) struct RefuseReaders;

impl Rights<Primitives> for RefuseReaders {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        step.author != READER
    }
}

/// Where the replicas of a run keep their steps.
pub(crate) trait Stores {
    /// The store of a replica.
    type Store: Store<Error: Debug>;
    /// An empty store for replica number `replica`.
    fn empty(&mut self, replica: usize) -> Self::Store;
    /// The store of replica number `replica`, `store`, as a replica opened later would find it.
    fn reopen(&mut self, replica: usize, store: &Self::Store) -> Self::Store;
}

/// One thing that happens while the peers work.
#[derive(Debug, Clone)]
pub(crate) enum Event {
    /// A peer makes a step of one or two edits, as a reader or a writer.
    Edit {
        peer: usize,
        reader: bool,
        edits: Vec<Edit>,
    },
    /// The peer `to` receives part of what `from` has (about `share` quarters of it, at least one quarter), in an
    /// order drawn from `seed`, some steps twice.
    Sync {
        from: usize,
        to: usize,
        share: u8,
        seed: u64,
    },
}

/// A run of the harness.
#[derive(Debug, Clone)]
pub(crate) struct Scenario {
    peers: usize,
    events: Vec<Event>,
    seed: u64,
    newcomer_from: usize,
}

/// A random scenario: three to five peers, `events` events among them.
pub(crate) fn scenario(events: std::ops::Range<usize>) -> impl Strategy<Value = Scenario> {
    let event = prop_oneof![
        3 => (0..5_usize, prop::bool::weighted(0.15), prop::collection::vec(edit(), 1..3))
            .prop_map(|(peer, reader, edits)| Event::Edit { peer, reader, edits }),
        2 => (0..5_usize, 0..5_usize, 1..5_u8, any::<u64>())
            .prop_map(|(from, to, share, seed)| Event::Sync { from, to, share, seed }),
    ];
    (
        3..=5_usize,
        prop::collection::vec(event, events),
        any::<u64>(),
        0..5_usize,
    )
        .prop_map(|(peers, events, seed, newcomer_from)| Scenario {
            peers,
            events,
            seed,
            newcomer_from: newcomer_from % peers,
        })
}

/// The device of replica number `replica`; the newcomer's number is the number of peers.
fn device(replica: usize) -> DeviceId {
    DeviceId::from_random(0x5eed_0000 + u64::try_from(replica).unwrap_or_default())
}

/// The replicas after a scenario, and the steps the peers made.
pub(crate) struct Played<S> {
    /// The peers, then the newcomer.
    replicas: Vec<Replica<S>>,
    /// Every step made, and whether a writer made it.
    made: Vec<(Dot, bool)>,
}

/// What `scenario` leaves.
pub(crate) fn play<S: Stores>(scenario: &Scenario, stores: &mut S) -> Played<S::Store> {
    let mut made = Vec::new();
    let mut replicas: Vec<Replica<S::Store>> = (0..scenario.peers).map(|number| empty(number, stores)).collect();
    for event in &scenario.events {
        match event {
            Event::Edit { peer, reader, edits } => {
                let replica = &mut replicas[peer % scenario.peers];
                let primitives = edits
                    .iter()
                    .flat_map(|edit| lower(replica.content(), device(peer % scenario.peers), edit))
                    .collect();
                let author = if *reader { READER } else { WRITER };
                let step = replica
                    .make(author, 0, Primitives(primitives), &RefuseReaders)
                    .expect("the store failed");
                made.push((step.id, !*reader));
            }
            Event::Sync { from, to, share, seed } => {
                let steps = replicas[from % scenario.peers].history().steps().to_vec();
                pass_on(&steps, &mut replicas[to % scenario.peers], *share, *seed);
            }
        }
    }
    let mut shuffler = Shuffler::new(scenario.seed);
    for (from, to) in shuffler.deal(&pairs(scenario.peers), 0) {
        let steps = replicas[from].history().steps().to_vec();
        pass_on(&steps, &mut replicas[to], 4, shuffler.next());
    }
    let mut newcomer = empty(scenario.peers, stores);
    let steps = replicas[scenario.newcomer_from].history().steps().to_vec();
    pass_on(&steps, &mut newcomer, 4, shuffler.next());
    replicas.push(newcomer);
    Played { replicas, made }
}

fn empty<S: Stores>(number: usize, stores: &mut S) -> Replica<S::Store> {
    Replica::open(device(number), stores.empty(number), &RefuseReaders).expect("an empty store opens")
}

/// Every ordered pair of different peers.
fn pairs(peers: usize) -> Vec<(usize, usize)> {
    (0..peers)
        .flat_map(|from| (0..peers).filter(move |&to| to != from).map(move |to| (from, to)))
        .collect()
}

/// `to` receives about `share` quarters of `steps`, in an order drawn from `seed`, about a third of them twice.
fn pass_on<S: Store<Error: Debug>>(steps: &[Step<Primitives>], to: &mut Replica<S>, share: u8, seed: u64) {
    let mut shuffler = Shuffler::new(seed);
    let shared: Vec<Step<Primitives>> = steps
        .iter()
        .filter(|_| shuffler.below(4) < usize::from(share))
        .cloned()
        .collect();
    for step in shuffler.deal(&shared, 3) {
        to.receive(step, &RefuseReaders).expect("the store failed");
    }
}

/// A small seeded generator (xorshift): a deal drawn from a seed is the same on every run.
struct Shuffler(u64);

impl Shuffler {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(bound).unwrap_or(u64::MAX)).unwrap_or_default()
    }

    /// `items` in a random order; with `twice` above 0, about one in `twice` of them a second time.
    fn deal<T: Clone>(&mut self, items: &[T], twice: usize) -> Vec<T> {
        let mut dealt: Vec<T> = items.to_vec();
        if twice > 0 {
            dealt.extend(items.iter().filter(|_| self.below(twice) == 0).cloned());
        }
        for index in (1..dealt.len()).rev() {
            let other = self.below(index + 1);
            dealt.swap(index, other);
        }
        dealt
    }
}

/// Every replica is identical to the first: content (texts, id lists, registers with their losers), version vector,
/// heads, the steps it has, which of them are applied and which refused, and nothing waiting. The first has every
/// step made, and applies exactly those of the writer (D3042). Each, opened again from its store, is identical to
/// itself. Parents read never loop, and the list is in one total order.
pub(crate) fn assert_converged<S: Stores>(played: &Played<S::Store>, stores: &mut S) -> Result<(), TestCaseError> {
    let replicas = &played.replicas;
    let first = &replicas[0];
    let made: BTreeSet<Dot> = played.made.iter().map(|&(id, _)| id).collect();
    let allowed: BTreeSet<Dot> = played
        .made
        .iter()
        .filter(|&&(_, writer)| writer)
        .map(|&(id, _)| id)
        .collect();
    prop_assert_eq!(ids(first, |_| true), made);
    prop_assert_eq!(applied(first), allowed);
    for replica in replicas {
        prop_assert_eq!(replica.history().buffered(), 0);
        prop_assert_eq!(replica.content(), first.content());
        prop_assert_eq!(replica.history().version_vector(), first.history().version_vector());
        prop_assert_eq!(replica.history().heads(), first.history().heads());
        prop_assert_eq!(ids(replica, |_| true), ids(first, |_| true));
        prop_assert_eq!(applied(replica), applied(first));
    }
    for (number, replica) in replicas.iter().enumerate() {
        let opened = Replica::open(device(number), stores.reopen(number, replica.store()), &RefuseReaders)
            .expect("a replica's own store opens");
        prop_assert_eq!(opened.content(), replica.content());
        prop_assert_eq!(opened.history().steps(), replica.history().steps());
        prop_assert_eq!(opened.history().heads(), replica.history().heads());
        prop_assert_eq!(opened.history().version_vector(), replica.history().version_vector());
        prop_assert_eq!(applied(&opened), applied(replica));
    }
    assert_parents_end(first)?;
    assert_one_total_order(first)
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
