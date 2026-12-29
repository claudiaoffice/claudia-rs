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

#[path = "comparing.rs"]
mod comparing;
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
    Pending, Primitive, Primitives, Replica, Rights, Stacks, Step, UndoError,
};
use claudia_core::storage::{SealedLock, SealedOpening, SealedStep, Store};
pub(crate) use comparing::assert_converged;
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
    /// A replica with `store`, in the opening `opening`.
    fn replica(opening: OpeningId, store: Self::Store, judge: &impl Rights<Primitives>) -> Replica<Self::Store> {
        Replica::open(opening, store, judge).expect("a replica's own store opens")
    }
    /// The steps that `replica` passes on.
    fn steps(replica: &Replica<Self::Store>) -> Vec<Sent> {
        replica.history().steps().iter().cloned().map(Sent::Step).collect()
    }
    /// The lock entries that `replica` passes on.
    fn locks(replica: &Replica<Self::Store>) -> Vec<Sent> {
        lock_entries(replica).into_iter().map(Sent::Lock).collect()
    }
}

/// What one replica passes on to another: as it reads it, or, of a sealed document, as it keeps it, with the record of its opening.
#[derive(Debug, Clone)]
pub(crate) enum Sent {
    Step(Step<Primitives>),
    Lock(LockEntry),
    SealedStep(SealedOpening, SealedStep),
    SealedLock(SealedOpening, SealedLock),
}

/// Only some of the tests that share this file have a sealed document.
const _: () = {
    let _ = (Sent::SealedStep, Sent::SealedLock);
};

impl Sent {
    /// `to` takes it in.
    fn reaches<S: Store<Error: Debug>>(self, to: &mut Replica<S>, judge: &Judge) {
        let taken = match self {
            Self::Step(step) => to.receive(step, judge).map(drop),
            Self::Lock(entry) => to.receive_lock(entry, judge).map(drop),
            Self::SealedStep(record, step) => {
                to.keeper_mut().keep_opening(record).expect("the store failed");
                to.receive_sealed(step, judge).map(drop)
            }
            Self::SealedLock(record, entry) => {
                to.keeper_mut().keep_opening(record).expect("the store failed");
                to.receive_sealed_lock(entry, judge).map(drop)
            }
        };
        assert!(taken.is_ok(), "the store failed");
    }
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
    OpeningId::from_random((0x5eed_0000 + u64::try_from(replica).unwrap_or_default()).into())
}

/// The opening of replica number `replica` at the event number `event`, when it is opened again.
fn opening_again(replica: usize, event: usize) -> OpeningId {
    let event = u64::try_from(event).unwrap_or_default();
    OpeningId::from_random((0x5eed_0000 + (event + 1) * 0x100 + u64::try_from(replica).unwrap_or_default()).into())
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
    let mut made = vec![(create::<S>(&mut replicas, &judge), WRITER)];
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
                peer.replica = S::replica(opening, stores.reopen(number, peer.replica.store()), &peer.judge);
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
                let (steps, entries) = (S::steps(&from.replica), S::locks(&from.replica));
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
        let (steps, entries) = (S::steps(from), S::locks(from));
        let to = &mut peers[to];
        pass_on(&steps, &entries, &mut to.replica, &to.judge, 4, shuffler.next());
    }
    let judge = records.judge(&records.all());
    for peer in &mut peers {
        peer.hears(&records.all(), &records);
    }
    let mut newcomer = empty(scenario.peers, stores, &judge);
    let from = &peers[scenario.newcomer_from].replica;
    let (steps, entries) = (S::steps(from), S::locks(from));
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
fn create<S: Stores>(replicas: &mut [Replica<S::Store>], judge: &Judge) -> Dot {
    let first_break = Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: PARAGRAPH_BREAK.to_string(),
    };
    let creating = replicas[0]
        .create(WRITER, 0, Primitives(vec![first_break]), judge)
        .expect("an empty replica creates the document")
        .id;
    for sent in S::steps(&replicas[0]) {
        for replica in &mut replicas[1..] {
            sent.clone().reaches(replica, judge);
        }
    }
    creating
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
    let step = match reversed {
        Ok(undone) => undone.step,
        Err(UndoError::NotFound { id }) => unreachable!("the undo is stuck: {id:?} is not on the branch"),
        Err(_) => return None,
    };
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
    S::replica(opening(number), stores.empty(number), judge)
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
    steps: &[Sent],
    entries: &[Sent],
    to: &mut Replica<S>,
    judge: &Judge,
    share: u8,
    seed: u64,
) {
    let mut shuffler = Shuffler::new(seed);
    for step in shuffler.share(steps, share) {
        step.reaches(to, judge);
    }
    for entry in shuffler.share(entries, share) {
        entry.reaches(to, judge);
    }
}
