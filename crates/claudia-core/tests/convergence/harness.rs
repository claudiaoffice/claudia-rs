//! The convergence harness of the kernel (coding standards §2, "Copies converge"): the first peer creates the document,
//! with the first paragraph break of its body, and every other peer receives the creating step first (D3055); then
//! three to five replicas make random
//! edits of every kind, some of them refused, and pass on to each other what they have in random partial syncs, with
//! duplicates and in any order (P2P design, decision 7), undo and redo their steps, and claim and release parts, so
//! that some steps are refused where made and some pending everywhere (decisions 22–25). One author is cut off now and then
//! and let back in, which each peer hears of at its own time (D3197). Then everyone meets everyone,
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

#[path = "leaving.rs"]
mod leaving;
#[path = "locking.rs"]
mod locking;
#[path = "lowering.rs"]
mod lowering;
#[path = "shuffler.rs"]
mod shuffler;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use claudia_core::replication::{
    Acknowledged, AllowAll, AuthorId, Branch, Content, Dot, Key, LockEntry, MakeError, OpeningId, PARAGRAPH_BREAK,
    Pending, Primitive, Primitives, Replica, Stacks, Step,
};
use claudia_core::storage::Store;
use leaving::{Judge, Records, WRITER, claimant, maker};
use locking::{claim, lock_entries, release_all, release_oldest};
use lowering::{Edit, PARENT, PLACE, edit, lower, place_of, row_edit, things};
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;
use shuffler::Shuffler;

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
    /// A peer makes a step of one or two edits, as `author`.
    Edit {
        peer: usize,
        author: AuthorId,
        edits: Vec<Edit>,
    },
    /// A peer restores the checkpoint after the `step`-th step it has, as many as there are, and goes on there: a
    /// branch from it starts with the first step made there (P2P design, decision 20).
    Restore { peer: usize, step: usize },
    /// A peer goes over to main or to one of the branches it knows, without a step (D3036).
    Switch { peer: usize, to: usize },
    /// A peer merges one of the branches it knows into the one it is on, in one step (D3036).
    Merge { peer: usize, from: usize },
    /// A peer undoes, or redoes, its last step on the branch it is on, as `author` (D3031); refused when
    /// it would meet someone's work, or when there is nothing to undo.
    Undo { peer: usize, author: AuthorId, redo: bool },
    /// A peer claims a thing, a few characters or a row on the branch it is on (P2P design, decision 23); its program
    /// refuses the claim when someone it knows holds one of them, or on a branch not started yet.
    Claim {
        peer: usize,
        author: AuthorId,
        what: u64,
        position: usize,
    },
    /// A peer releases its oldest claim.
    Release { peer: usize },
    /// A peer cuts the leaver off after what it has.
    CutOff { peer: usize },
    /// A peer lets the leaver write again after the cut-offs it knows of, in openings begun since.
    LetBack { peer: usize },
    /// A peer's program stops, holding what it holds, and opens its replica again in a new opening.
    Reopen { peer: usize },
    /// The peer `to` receives part of what `from` has (about `share` quarters of it, at least one quarter), steps and
    /// lock entries, in an order drawn from `seed`, some twice; and, `told`, what `from` knows of the leaver, before
    /// or after them.
    Sync {
        from: usize,
        to: usize,
        share: u8,
        seed: u64,
        told: Option<bool>,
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
        6 => (0..5_usize, maker(), prop::collection::vec(edit, 1..3))
            .prop_map(|(peer, author, edits)| Event::Edit { peer, author, edits }),
        4 => (0..5_usize, 0..5_usize, 1..5_u8, any::<u64>(), any::<Option<bool>>())
            .prop_map(|(from, to, share, seed, told)| Event::Sync { from, to, share, seed, told }),
        2 => (0..5_usize, maker(), prop::bool::weighted(0.3))
            .prop_map(|(peer, author, redo)| Event::Undo { peer, author, redo }),
        2 => prop_oneof![
            (0..5_usize, claimant(), any::<u64>(), any::<usize>())
                .prop_map(|(peer, author, what, position)| Event::Claim { peer, author, what, position }),
            (0..5_usize).prop_map(|peer| Event::Release { peer }),
        ],
        1 => prop_oneof![
            2 => (0..5_usize).prop_map(|peer| Event::CutOff { peer }),
            1 => (0..5_usize).prop_map(|peer| Event::LetBack { peer }),
            1 => (0..5_usize).prop_map(|peer| Event::Reopen { peer }),
        ],
        2 => prop_oneof![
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

/// The first opening of replica number `replica`; the newcomer's number is the number of peers.
fn opening(replica: usize) -> OpeningId {
    OpeningId::from_random(0x5eed_0000 + u64::try_from(replica).unwrap_or_default())
}

/// The opening of replica number `replica` at the event number `event`, when it is opened again.
fn opening_again(replica: usize, event: usize) -> OpeningId {
    let event = u64::try_from(event).unwrap_or_default();
    OpeningId::from_random(0x5eed_0000 + (event + 1) * 0x100 + u64::try_from(replica).unwrap_or_default())
}

/// A peer while it works.
struct Peer<S> {
    replica: Replica<S>,
    /// The branch it is on.
    on: Branch,
    /// The claims it holds, by author.
    holding: Vec<(AuthorId, Dot)>,
    /// What it knows of the leaver, and what it judges by, knowing that.
    known: BTreeSet<usize>,
    judge: Judge,
}

impl<S: Store<Error: Debug>> Peer<S> {
    /// Hears of `told` among `records`, and judges its history again.
    fn hears(&mut self, told: &BTreeSet<usize>, records: &Records) {
        self.known.extend(told);
        self.judge = records.judge(&self.known);
        self.replica.judge_again(&self.judge);
    }
}

/// The replicas after a scenario, and the steps the peers made.
pub(crate) struct Played<S> {
    /// The peers, then the newcomer.
    replicas: Vec<Replica<S>>,
    /// Every step made, and by whom.
    made: Vec<(Dot, AuthorId)>,
    /// What became of the leaver, which every replica knows by now.
    records: Records,
}

/// What `scenario` leaves.
pub(crate) fn play<S: Stores>(scenario: &Scenario, stores: &mut S) -> Played<S::Store> {
    let mut records = Records::default();
    let judge = records.judge(&BTreeSet::new());
    let mut replicas: Vec<Replica<S::Store>> = (0..scenario.peers)
        .map(|number| empty(number, stores, &judge))
        .collect();
    let mut made = vec![(create(&mut replicas, &judge), WRITER)];
    let mut peers: Vec<Peer<S::Store>> = replicas
        .into_iter()
        .map(|replica| Peer {
            replica,
            on: Branch::Main,
            holding: Vec::new(),
            known: BTreeSet::new(),
            judge: judge.clone(),
        })
        .collect();
    for number in 0..scenario.peers {
        records.begins(opening(number), &BTreeSet::new());
    }
    for (at, event) in scenario.events.iter().enumerate() {
        match event {
            Event::CutOff { peer } => {
                let peer = &mut peers[peer % scenario.peers];
                let record = records.cut_off(&peer.replica);
                peer.hears(&[record].into(), &records);
            }
            Event::LetBack { peer } => {
                let peer = &mut peers[peer % scenario.peers];
                let record = records.let_back(&peer.known);
                peer.hears(&[record].into(), &records);
            }
            Event::Reopen { peer: number } => {
                let number = number % scenario.peers;
                let peer = &mut peers[number];
                let opening = opening_again(number, at);
                records.begins(opening, &peer.known);
                peer.judge = records.judge(&peer.known);
                peer.replica = Replica::open(opening, stores.reopen(number, peer.replica.store()), &peer.judge)
                    .expect("a replica's own store opens");
                peer.holding.clear();
            }
            Event::Sync {
                from,
                to,
                share,
                seed,
                told,
            } => {
                let from = &peers[from % scenario.peers];
                let known = from.known.clone();
                let (steps, entries) = (from.replica.history().steps().to_vec(), lock_entries(&from.replica));
                let to = &mut peers[to % scenario.peers];
                if *told == Some(true) {
                    to.hears(&known, &records);
                }
                // An opening's record comes before its steps, so what it knew is known by now.
                to.judge = records.judge(&to.known);
                pass_on(&steps, &entries, &mut to.replica, &to.judge, *share, *seed);
                if *told == Some(false) {
                    to.hears(&known, &records);
                }
            }
            _ => made.extend(work(&mut peers[peer_of(event) % scenario.peers], event)),
        }
    }
    finish(scenario, peers, made, records, stores)
}

/// The peer that does `event` alone, on its own replica.
fn peer_of(event: &Event) -> usize {
    match event {
        Event::Edit { peer, .. }
        | Event::Restore { peer, .. }
        | Event::Switch { peer, .. }
        | Event::Merge { peer, .. }
        | Event::Undo { peer, .. }
        | Event::Claim { peer, .. }
        | Event::Release { peer }
        | Event::CutOff { peer }
        | Event::LetBack { peer }
        | Event::Reopen { peer } => *peer,
        Event::Sync { to, .. } => *to,
    }
}

/// `peer` works on its replica as `event` says. Returns the step it made, if any, and by whom.
fn work<S: Store<Error: Debug>>(peer: &mut Peer<S>, event: &Event) -> Option<(Dot, AuthorId)> {
    match event {
        Event::Edit { author, edits, .. } => {
            let opening = peer.replica.history().opening();
            let content = peer.replica.branch(&peer.on).content();
            let primitives = edits.iter().flat_map(|edit| lower(content, opening, edit)).collect();
            make(peer, &[], *author, primitives)
        }
        Event::Restore { step, .. } => {
            release_all(&mut peer.replica, &mut peer.holding);
            let steps = peer.replica.history().steps();
            if let Some(step) = steps.get(step % steps.len().max(1)) {
                peer.on = Branch::From([step.last()].into());
            }
            None
        }
        Event::Switch { to, .. } => {
            release_all(&mut peer.replica, &mut peer.holding);
            peer.on = known(&peer.replica, *to);
            None
        }
        Event::Merge { from, .. } => {
            let merged = known(&peer.replica, *from);
            make(peer, &[merged], WRITER, vec![])
        }
        Event::Undo { author, redo, .. } => reverse(peer, *author, *redo),
        Event::Claim {
            author, what, position, ..
        } => {
            let holds = lowering::held(peer.replica.branch(&peer.on).content(), *what, *position);
            let claimed = claim(&mut peer.replica, *author, &peer.on, holds);
            peer.holding.extend(claimed.map(|claim| (*author, claim)));
            None
        }
        Event::Release { .. } => {
            release_oldest(&mut peer.replica, &mut peer.holding);
            None
        }
        Event::Sync { .. } | Event::CutOff { .. } | Event::LetBack { .. } | Event::Reopen { .. } => None,
    }
}

/// Everyone meets everyone, a newcomer catches up from one peer, everyone hears of all that became of the leaver, and every
/// replica prunes its lock stream.
fn finish<S: Stores>(
    scenario: &Scenario,
    mut peers: Vec<Peer<S::Store>>,
    made: Vec<(Dot, AuthorId)>,
    records: Records,
    stores: &mut S,
) -> Played<S::Store> {
    let mut shuffler = Shuffler::new(scenario.seed);
    for (from, to) in shuffler.deal(&pairs(scenario.peers), 0) {
        let from = &peers[from].replica;
        let (steps, entries) = (from.history().steps().to_vec(), lock_entries(from));
        let to = &mut peers[to];
        pass_on(&steps, &entries, &mut to.replica, &to.judge, 4, shuffler.next());
    }
    let judge = records.judge(&records.all());
    for peer in &mut peers {
        peer.hears(&records.all(), &records);
    }
    let mut newcomer = empty(scenario.peers, stores, &judge);
    let from = &peers[scenario.newcomer_from].replica;
    let (steps, entries) = (from.history().steps().to_vec(), lock_entries(from));
    pass_on(&steps, &entries, &mut newcomer, &judge, 4, shuffler.next());
    let mut replicas: Vec<Replica<S::Store>> = peers.into_iter().map(|peer| peer.replica).collect();
    replicas.push(newcomer);
    // Every member acknowledges what it has; each prunes what can no longer matter (D3032).
    let members: Vec<Acknowledged> = replicas.iter().map(Replica::acknowledged).collect();
    for replica in &mut replicas {
        let before = replica.content().clone();
        replica.prune_locks(&members).expect("the store failed");
        assert_eq!(replica.content(), &before, "pruning changes no content");
    }
    Played {
        replicas,
        made,
        records,
    }
}

/// The first replica creates the document, its body holding one paragraph break, and the others receive the creating
/// step (D3055). Returns its id.
fn create<S: Store<Error: Debug>>(replicas: &mut [Replica<S>], judge: &Judge) -> Dot {
    let first_break = Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: PARAGRAPH_BREAK.to_string(),
    };
    let creating = replicas[0]
        .create(WRITER, 0, Primitives(vec![first_break]), judge)
        .expect("an empty replica creates the document")
        .clone();
    for replica in &mut replicas[1..] {
        replica.receive(creating.clone(), judge).expect("the store failed");
    }
    creating.id
}

/// `peer` makes a step of `primitives` as `author` on the branch it is on, merging `merged`; a step that starts a branch puts
/// it there. Returns its id and author; `None` when someone it knows holds a part it touches, or when the branch has no heads,
/// as one whose only steps were refused: a step there would come after nothing (D3055).
fn make<S: Store<Error: Debug>>(
    peer: &mut Peer<S>,
    merged: &[Branch],
    author: AuthorId,
    primitives: Vec<Primitive>,
) -> Option<(Dot, AuthorId)> {
    let primitives = Primitives(primitives);
    let step = match peer.replica.merge(author, 0, &peer.on, merged, primitives, &peer.judge) {
        Ok(step) => step,
        Err(MakeError::Held { .. } | MakeError::Unstarted) => return None,
        Err(error) => unreachable!("the step failed: {error:?}"),
    };
    if step.branch == step.id {
        peer.on = Branch::Id(step.id);
    }
    Some((step.id, author))
}

/// `peer` undoes, or redoes, the last step of `author` on the branch it is on, if there is one and nothing it would meet; an
/// undo that starts a branch puts it there, as [`make`] does. Returns its id and author.
fn reverse<S: Store<Error: Debug>>(peer: &mut Peer<S>, author: AuthorId, redo: bool) -> Option<(Dot, AuthorId)> {
    let reversed = if redo {
        peer.replica.redo(author, 0, &peer.on, &peer.judge)
    } else {
        peer.replica.undo(author, 0, &peer.on, &peer.judge)
    };
    let step = reversed.ok()?.step;
    if step.branch == step.id {
        peer.on = Branch::Id(step.id);
    }
    Some((step.id, author))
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

fn empty<S: Stores>(number: usize, stores: &mut S, judge: &Judge) -> Replica<S::Store> {
    Replica::open(opening(number), stores.empty(number), judge).expect("an empty store opens")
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
    judge: &Judge,
    share: u8,
    seed: u64,
) {
    let mut shuffler = Shuffler::new(seed);
    for step in shuffler.share(steps, share) {
        to.receive(step, judge).expect("the store failed");
    }
    for entry in shuffler.share(entries, share) {
        to.receive_lock(entry, judge).expect("the store failed");
    }
}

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
