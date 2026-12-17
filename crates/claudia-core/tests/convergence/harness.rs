//! The convergence harness of the kernel (coding standards §2, "Copies converge"): the first peer creates the document,
//! with the first paragraph break of its body, and every other peer receives the creating step first (D3055); then
//! three to five replicas make random
//! edits of every kind, some of them refused, and pass on to each other what they have in random partial syncs, with
//! duplicates and in any order (P2P design, decision 7), undo and redo their steps, and claim and release parts, so
//! that some steps are refused where made and some pending everywhere (decisions 22–25); then everyone meets everyone,
//! a newcomer catches up from one peer alone, and every replica prunes its lock stream. [`assert_converged`] checks
//! that every replica ends identical, undo stacks and pending steps included, and that each, opened again from its
//! store, is identical too.
//!
//! It uses only the public interface of `claudia-core`, and is generic over the store, so that the plain-file store's
//! tests run it too (they include this file by its path).
#![expect(
    clippy::expect_used,
    reason = "helpers of the tests, where a failing store or a store that does not open is the failure wanted"
)]

#[path = "locking.rs"]
mod locking;
#[path = "lowering.rs"]
mod lowering;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use claudia_core::replication::{
    Acknowledged, AuthorId, Branch, Content, DeviceId, Dot, Key, LockEntry, MakeError, PARAGRAPH_BREAK, Pending,
    Primitive, Primitives, Replica, Rights, Stacks, Step,
};
use claudia_core::storage::Store;
use locking::{claim, lock_entries, release_all, release_oldest};
use lowering::{Edit, PARENT, PLACE, edit, lower, place_of, row_edit, things};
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
    /// A peer restores the checkpoint after the `step`-th step it has, as many as there are, and goes on there: a
    /// branch from it starts with the first step made there (P2P design, decision 20).
    Restore { peer: usize, step: usize },
    /// A peer goes over to main or to one of the branches it knows, without a step (D3036).
    Switch { peer: usize, to: usize },
    /// A peer merges one of the branches it knows into the one it is on, in one step (D3036).
    Merge { peer: usize, from: usize },
    /// A peer undoes, or redoes, its last step on the branch it is on, as a reader or a writer (D3031); refused when
    /// it would meet someone's work, or when there is nothing to undo.
    Undo { peer: usize, reader: bool, redo: bool },
    /// A peer claims a thing, a few characters or a row on the branch it is on (P2P design, decision 23); its program
    /// refuses the claim when someone it knows holds one of them, or on a branch not started yet.
    Claim { peer: usize, what: u64, position: usize },
    /// A peer releases its oldest claim.
    Release { peer: usize },
    /// The peer `to` receives part of what `from` has (about `share` quarters of it, at least one quarter), steps and
    /// lock entries, in an order drawn from `seed`, some twice.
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

/// A random scenario: three to five peers, `events` events among them; their edits are of every kind, or only on
/// rows when `on_rows`, so that removals often cross work (D3036).
pub(crate) fn scenario(events: std::ops::Range<usize>, on_rows: bool) -> impl Strategy<Value = Scenario> {
    let edit = if on_rows { row_edit().boxed() } else { edit().boxed() };
    let event = prop_oneof![
        3 => (0..5_usize, prop::bool::weighted(0.15), prop::collection::vec(edit, 1..3))
            .prop_map(|(peer, reader, edits)| Event::Edit { peer, reader, edits }),
        2 => (0..5_usize, 0..5_usize, 1..5_u8, any::<u64>())
            .prop_map(|(from, to, share, seed)| Event::Sync { from, to, share, seed }),
        1 => (0..5_usize, prop::bool::weighted(0.1), prop::bool::weighted(0.3))
            .prop_map(|(peer, reader, redo)| Event::Undo { peer, reader, redo }),
        1 => prop_oneof![
            (0..5_usize, any::<u64>(), any::<usize>()).prop_map(|(peer, what, position)| Event::Claim { peer, what, position }),
            (0..5_usize).prop_map(|peer| Event::Release { peer }),
        ],
        1 => prop_oneof![
            (0..5_usize, any::<usize>()).prop_map(|(peer, step)| Event::Restore { peer, step }),
            (0..5_usize, any::<usize>()).prop_map(|(peer, to)| Event::Switch { peer, to }),
            (0..5_usize, any::<usize>()).prop_map(|(peer, from)| Event::Merge { peer, from }),
        ],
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
    let mut replicas: Vec<Replica<S::Store>> = (0..scenario.peers).map(|number| empty(number, stores)).collect();
    let mut made = vec![(create(&mut replicas), true)];
    let mut on = vec![Branch::Main; scenario.peers];
    let mut holding: Vec<Vec<Dot>> = vec![Vec::new(); scenario.peers];
    for event in &scenario.events {
        match event {
            Event::Edit { peer, reader, edits } => {
                let peer = peer % scenario.peers;
                let author = if *reader { READER } else { WRITER };
                let primitives = {
                    let content = replicas[peer].branch(&on[peer]).content();
                    edits
                        .iter()
                        .flat_map(|edit| lower(content, device(peer), edit))
                        .collect()
                };
                made.extend(make(&mut replicas[peer], &mut on[peer], &[], author, primitives));
            }
            Event::Restore { peer, step } => {
                let peer = peer % scenario.peers;
                release_all(&mut replicas[peer], &mut holding[peer]);
                let steps = replicas[peer].history().steps();
                if let Some(step) = steps.get(step % steps.len().max(1)) {
                    on[peer] = Branch::From([step.last()].into());
                }
            }
            Event::Switch { peer, to } => {
                let peer = peer % scenario.peers;
                release_all(&mut replicas[peer], &mut holding[peer]);
                on[peer] = known(&replicas[peer], *to);
            }
            Event::Merge { peer, from } => {
                let peer = peer % scenario.peers;
                let merged = known(&replicas[peer], *from);
                made.extend(make(&mut replicas[peer], &mut on[peer], &[merged], WRITER, vec![]));
            }
            Event::Undo { peer, reader, redo } => {
                let peer = peer % scenario.peers;
                made.extend(reverse(&mut replicas[peer], &mut on[peer], *reader, *redo));
            }
            Event::Claim { peer, what, position } => {
                let peer = peer % scenario.peers;
                let holds = lowering::held(replicas[peer].branch(&on[peer]).content(), *what, *position);
                holding[peer].extend(claim(&mut replicas[peer], &on[peer], holds));
            }
            Event::Release { peer } => {
                let peer = peer % scenario.peers;
                release_oldest(&mut replicas[peer], &mut holding[peer]);
            }
            Event::Sync { from, to, share, seed } => {
                let from = &replicas[from % scenario.peers];
                let (steps, entries) = (from.history().steps().to_vec(), lock_entries(from));
                pass_on(&steps, &entries, &mut replicas[to % scenario.peers], *share, *seed);
            }
        }
    }
    finish(scenario, replicas, made, stores)
}

/// Everyone meets everyone, a newcomer catches up from one peer, and every replica prunes its lock stream.
fn finish<S: Stores>(
    scenario: &Scenario,
    mut replicas: Vec<Replica<S::Store>>,
    made: Vec<(Dot, bool)>,
    stores: &mut S,
) -> Played<S::Store> {
    let mut shuffler = Shuffler::new(scenario.seed);
    for (from, to) in shuffler.deal(&pairs(scenario.peers), 0) {
        let (steps, entries) = (replicas[from].history().steps().to_vec(), lock_entries(&replicas[from]));
        pass_on(&steps, &entries, &mut replicas[to], 4, shuffler.next());
    }
    let mut newcomer = empty(scenario.peers, stores);
    let from = &replicas[scenario.newcomer_from];
    let (steps, entries) = (from.history().steps().to_vec(), lock_entries(from));
    pass_on(&steps, &entries, &mut newcomer, 4, shuffler.next());
    replicas.push(newcomer);
    // Every member acknowledges what it has; each prunes what can no longer matter (D3032).
    let members: Vec<Acknowledged> = replicas.iter().map(Replica::acknowledged).collect();
    for replica in &mut replicas {
        let before = replica.content().clone();
        replica.prune_locks(&members).expect("the store failed");
        assert_eq!(replica.content(), &before, "pruning changes no content");
    }
    Played { replicas, made }
}

/// The first replica creates the document, its body holding one paragraph break, and the others receive the creating
/// step (D3055). Returns its id.
fn create<S: Store<Error: Debug>>(replicas: &mut [Replica<S>]) -> Dot {
    let first_break = Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: PARAGRAPH_BREAK.to_string(),
    };
    let creating = replicas[0]
        .create(WRITER, 0, Primitives(vec![first_break]), &RefuseReaders)
        .expect("an empty replica creates the document")
        .clone();
    for replica in &mut replicas[1..] {
        replica
            .receive(creating.clone(), &RefuseReaders)
            .expect("the store failed");
    }
    creating.id
}

/// Makes a step of `primitives` on the branch `on`, merging `merged`; a step that starts a branch puts its maker on
/// it. Returns its id and whether a writer made it; `None` when someone it knows holds a part it touches, or when the
/// branch has no heads, as one whose only steps were refused: a step there would come after nothing (D3055).
fn make<S: Store<Error: Debug>>(
    replica: &mut Replica<S>,
    on: &mut Branch,
    merged: &[Branch],
    author: AuthorId,
    primitives: Vec<Primitive>,
) -> Option<(Dot, bool)> {
    let step = match replica.merge(author, 0, on, merged, Primitives(primitives), &RefuseReaders) {
        Ok(step) => step,
        Err(MakeError::Held { .. } | MakeError::Unstarted) => return None,
        Err(error) => unreachable!("the step failed: {error:?}"),
    };
    if step.branch == step.id {
        *on = Branch::Id(step.id);
    }
    Some((step.id, author == WRITER))
}

/// Undoes, or redoes, the last step of a reader or a writer on the branch `on`, if there is one and nothing it would
/// meet; an undo that starts a branch puts its maker on it, as [`make`] does. Returns its id and whether a writer
/// made it.
fn reverse<S: Store<Error: Debug>>(
    replica: &mut Replica<S>,
    on: &mut Branch,
    reader: bool,
    redo: bool,
) -> Option<(Dot, bool)> {
    let author = if reader { READER } else { WRITER };
    let reversed = if redo {
        replica.redo(author, 0, on, &RefuseReaders)
    } else {
        replica.undo(author, 0, on, &RefuseReaders)
    };
    let step = reversed.ok()?;
    if step.branch == step.id {
        *on = Branch::Id(step.id);
    }
    Some((step.id, !reader))
}

/// Every branch `replica` knows, in order: main, those started by a step, and those after the removals held out of
/// main.
fn branches<S: Store>(replica: &Replica<S>) -> Vec<Branch> {
    let started = replica
        .history()
        .steps()
        .iter()
        .filter(|step| step.branch == step.id)
        .map(|step| Branch::Id(step.id));
    let removals = replica.main().crossings();
    let crossed = replica
        .history()
        .steps()
        .iter()
        .filter(|step| removals.contains_key(&step.id))
        .map(Branch::after);
    let known: BTreeSet<Branch> = std::iter::once(Branch::Main).chain(started).chain(crossed).collect();
    known.into_iter().collect()
}

/// The `number`-th of the branches `replica` knows, as many as there are.
fn known<S: Store>(replica: &Replica<S>, number: usize) -> Branch {
    let mut branches = branches(replica);
    branches.swap_remove(number % branches.len())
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

/// `to` receives about `share` quarters of `steps`, then of `entries`, each in an order drawn from `seed`, about a
/// third of them twice.
fn pass_on<S: Store<Error: Debug>>(
    steps: &[Step<Primitives>],
    entries: &[LockEntry],
    to: &mut Replica<S>,
    share: u8,
    seed: u64,
) {
    let mut shuffler = Shuffler::new(seed);
    for step in shuffler.share(steps, share) {
        to.receive(step, &RefuseReaders).expect("the store failed");
    }
    for entry in shuffler.share(entries, share) {
        to.receive_lock(entry).expect("the store failed");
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

    /// About `share` quarters of `items`, in a random order, about a third of them twice.
    fn share<T: Clone>(&mut self, items: &[T], share: u8) -> Vec<T> {
        let shared: Vec<T> = items
            .iter()
            .filter(|_| self.below(4) < usize::from(share))
            .cloned()
            .collect();
        self.deal(&shared, 3)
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
pub(crate) fn assert_converged<S: Stores>(played: &mut Played<S::Store>, stores: &mut S) -> Result<(), TestCaseError> {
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
        let opened = Replica::open(device(number), stores.reopen(number, replica.store()), &RefuseReaders)
            .expect("a replica's own store opens");
        prop_assert_eq!(opened.content(), replica.content());
        prop_assert_eq!(opened.history().steps(), replica.history().steps());
        prop_assert_eq!(opened.history().heads(), replica.history().heads());
        prop_assert_eq!(opened.history().version_vector(), replica.history().version_vector());
        prop_assert_eq!(applied(&opened), applied(replica));
        prop_assert_eq!(lock_entries(&opened), lock_entries(replica));
        reopened.push(opened);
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
    BTreeMap<(AuthorId, DeviceId), Stacks>,
);

fn held<S: Store>(replica: &mut Replica<S>, branch: &Branch) -> Held {
    let makers: BTreeSet<(AuthorId, DeviceId)> = replica
        .history()
        .steps()
        .iter()
        .map(|step| (step.author, step.id.device))
        .collect();
    let stacks = makers
        .into_iter()
        .map(|(author, device)| ((author, device), replica.stacks(branch, author, device)))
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
