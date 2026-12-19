//! What a replica delivers, kept in step: a view kept up as steps and lock entries come is the view built from them at
//! once (D3056), and each step and lock entry is stored before it is delivered (D3050).

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;

use super::{Replicated, StoreFirst};
use crate::replication::branch::Steps;
use crate::replication::{
    AllowAll, AuthorId, Branch, BranchView, Dot, DotRange, Key, LockEntry, OpeningId, Pending, Primitive, Primitives,
    Replica, Sequence, Step, Value,
};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
/// The opening that only receives.
const CEM: OpeningId = OpeningId::from_random(0xce11);
const HER: AuthorId = AuthorId(1);
const HIM: AuthorId = AuthorId(2);

/// The opening the test document was created in: none of the tests' own.
const CREATED_ON: OpeningId = OpeningId::from_random(0xd0c);

/// The creating step of the test document (D3055), holding nothing.
fn creating_step() -> Step<Primitives> {
    Replica::new(CREATED_ON)
        .create(HER, 0, Primitives::default(), &AllowAll)
        .expect("an empty replica creates a document")
        .clone()
}

/// An empty replica opened as `opening` that has received the creating step.
fn replica(opening: OpeningId) -> Replica {
    let mut replica = Replica::new(opening);
    let Ok(_) = replica.receive(creating_step(), &AllowAll);
    replica
}

/// Nothing delivered, opened as `opening`, but the creating step.
fn replicated(opening: OpeningId) -> Replicated {
    let mut replicated = Replicated::new(opening);
    replicated
        .receive(creating_step(), &AllowAll, &mut Recording::default())
        .expect("the recording stores everything");
    replicated
}

fn body() -> Key {
    Key::of_document("body")
}

fn rows() -> Key {
    Key::of_document("rows")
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
    usize,
    BTreeSet<Dot>,
    BTreeMap<Dot, BTreeSet<Dot>>,
    BTreeMap<Dot, Pending>,
);

fn seen(view: &BranchView) -> Seen {
    let content = view.content();
    let text = content.text(&body()).map_or_default(Sequence::text);
    let rows = content.id_list(&rows()).map_or(0, Sequence::len);
    (
        text,
        rows,
        view.heads().clone(),
        view.crossings().clone(),
        view.pending(),
    )
}

/// The view of `branch` built at once from everything `replicated` has delivered.
fn built(replicated: &Replicated, branch: &Branch) -> BranchView {
    let steps = Steps {
        history: &replicated.history,
        index: replicated.branches.index(),
        locks: &replicated.locks,
    };
    BranchView::build(branch, &steps)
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
    /// Ana adds two rows to her main.
    AnaAddsRows,
    /// Ana writes in a row of her main.
    AnaWritesInRow(usize),
    /// Ben removes a row of his main.
    BenRemovesRow(usize),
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
        Just(Act::AnaAddsRows),
        (0..6_usize).prop_map(Act::AnaWritesInRow),
        (0..6_usize).prop_map(Act::BenRemovesRow),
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

/// The row at `position` of `replica`'s main, counted round, if it has rows.
fn row(replica: &Replica, position: usize) -> Option<Dot> {
    let rows = replica.content().id_list(&rows())?;
    let count = rows.len();
    (count > 0).then(|| rows.id_at(position % count)).flatten()
}

/// The primitives of Ana's or Ben's act on rows, if it has any to act on.
fn on_rows(replica: &Replica, act: &Act) -> Option<Primitives> {
    let primitive = match *act {
        Act::AnaAddsRows => Primitive::InsertIds {
            sequence: rows(),
            after: None,
            count: 2,
        },
        Act::AnaWritesInRow(at) => Primitive::Set {
            register: Key::of(row(replica, at)?, "cell"),
            value: Some(Value::Integer(1)),
            replaces: Vec::new(),
        },
        Act::BenRemovesRow(at) => Primitive::DeleteIds {
            sequence: rows(),
            ranges: vec![DotRange::of(row(replica, at)?)],
        },
        _ => return None,
    };
    Some(Primitives(vec![primitive]))
}

/// Ana's and Ben's replicas after `acts`, with Ben's branch, if he started one. A step a lock refuses is not made.
fn play(acts: &[Act]) -> (Replica, Replica, Option<Branch>) {
    let (mut ana, mut ben) = (replica(ANA), replica(BEN));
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
            Act::AnaAddsRows | Act::AnaWritesInRow(_) => {
                if let Some(primitives) = on_rows(&ana, act) {
                    let _ = ana.make(HER, 0, primitives, &AllowAll);
                }
            }
            Act::BenRemovesRow(_) => {
                if let Some(primitives) = on_rows(&ben, act) {
                    let _ = ben.make(HIM, 0, primitives, &AllowAll);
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
        (from.opening == to.opening && from.counter <= to.counter).then_some(DotRange {
            opening: from.opening,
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

/// A step or a lock entry, as it arrives from another replica.
#[derive(Debug, Clone)]
enum Arrival {
    Step(Step<Primitives>),
    Lock(LockEntry),
}

/// Every step and lock entry of both, once each.
fn arrivals(ana: &Replica, ben: &Replica) -> Vec<Arrival> {
    let mut all = Vec::new();
    let mut ids = BTreeSet::new();
    for replica in [ana, ben] {
        for step in replica.history().steps() {
            if ids.insert(step.id) {
                all.push(Arrival::Step(step.clone()));
            }
        }
        for entry in replica.lock_entries() {
            if ids.insert(entry.id) {
                all.push(Arrival::Lock(entry.clone()));
            }
        }
    }
    all
}

/// Ana's and Ben's replicas after some acts, Ben's branch, and everything they made in a mixed order: each step and
/// lock entry arrives before or after what it follows.
fn scenario() -> impl Strategy<Value = (Replica, Replica, Option<Branch>, Vec<Arrival>)> {
    prop::collection::vec(act(), 1..24).prop_flat_map(|acts| {
        let (ana, ben, branch) = play(&acts);
        let all = arrivals(&ana, &ben);
        (Just(ana), Just(ben), Just(branch), Just(all).prop_shuffle())
    })
}

fn take_in(replicated: &mut Replicated, arrivals: &[Arrival]) {
    let mut store = Recording::default();
    for arrival in arrivals {
        let delivered = match arrival {
            Arrival::Step(step) => replicated.receive(step.clone(), &AllowAll, &mut store),
            Arrival::Lock(entry) => replicated.receive_lock(Some(entry.clone()), &mut store),
        };
        assert!(delivered.is_ok(), "the store takes everything");
    }
}

proptest! {
    /// A view read before anything arrives, and so kept up as each step and lock entry comes, is the view built at
    /// once from everything delivered (D3056), for main and Ben's branch.
    #[test]
    fn a_view_kept_up_as_steps_and_lock_entries_arrive_is_the_view_built_at_once(
        (_, _, branch, arrivals) in scenario(),
    ) {
        let branches: Vec<Branch> = [Some(Branch::Main), branch].into_iter().flatten().collect();
        let mut kept_up = Replicated::new(CEM);
        for branch in &branches {
            kept_up.branch(branch);
        }
        take_in(&mut kept_up, &arrivals);
        for branch in &branches {
            let at_once = built(&kept_up, branch);
            prop_assert_eq!(seen(kept_up.branch(branch)), seen(&at_once));
        }
    }

    /// The views of the replicas that made the steps and lock entries, kept up as each was made or received, are the
    /// views of their stores opened again, built from everything at once.
    #[test]
    fn a_view_kept_up_as_steps_and_lock_entries_are_made_is_the_view_opened_again(
        (ana, ben, branch, _) in scenario(),
    ) {
        let branches: Vec<Branch> = [Some(Branch::Main), branch].into_iter().flatten().collect();
        for (mut replica, opening) in [(ana, ANA), (ben, BEN)] {
            let reopened = Replica::open(opening, replica.store().clone(), &AllowAll);
            prop_assert!(reopened.is_ok());
            let mut reopened = reopened.expect("checked");
            for branch in &branches {
                prop_assert_eq!(seen(replica.branch(branch)), seen(reopened.branch(branch)));
            }
        }
    }
}

/// Ana's "hello" and her claim of it, made after it, as Ben receives them: the claim first, so that it waits.
fn hello_and_her_claim() -> (Step<Primitives>, LockEntry) {
    let mut ana = replica(ANA);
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
    let mut ben = replicated(BEN);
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
    let mut ben = replicated(BEN);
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

/// A release made here changes at once what is pending in the views kept up here: Ben's step on Ana's part, hidden
/// behind her claim, counts as made after her release, as it does when her store is opened again (D3056).
#[test]
fn a_release_made_here_changes_the_views_kept_up_here() {
    let (typed, _) = hello_and_her_claim();
    let mut ana = replica(ANA);
    let mut ben = replica(BEN);
    let Ok(_) = ana.receive(typed.clone(), &AllowAll);
    let Ok(_) = ben.receive(typed.clone(), &AllowAll);
    let hers = ana
        .claim(HER, 0, &Branch::Main, vec![DotRange::of(typed.id)])
        .expect("nothing holds it")
        .clone();
    let inside = typing(&mut ben, &Branch::Main, 0);
    let his = ben.make(HIM, 0, inside, &AllowAll).expect("he knows no claim").clone();
    let Ok(_) = ana.receive(his.clone(), &AllowAll);
    assert_eq!(
        ana.main().pending(),
        [(his.id, Pending::Hidden { claim: hers.id })].into()
    );
    ana.release(HER, 0, hers.id).expect("she holds it");
    assert!(matches!(ana.main().pending().get(&his.id), Some(Pending::After { .. })));
    let reopened = Replica::open(ANA, ana.store().clone(), &AllowAll).expect("her store opens");
    assert_eq!(seen(ana.main()), seen(reopened.main()));
}

/// Whether `author` has a hidden step on main that their view shows, as `replicated` has it.
fn shows_hidden_of(replicated: &Replicated, author: AuthorId) -> bool {
    let steps = Steps {
        history: &replicated.history,
        index: replicated.branches.index(),
        locks: &replicated.locks,
    };
    built(replicated, &Branch::Main).shows_hidden_of(author, &Branch::Main, &steps)
}

/// An author's view is made apart from the kept one only while that author has a hidden step it shows (D3075). Tested
/// here and not through `Replica::author_branch_view`: a view made with nothing to lift is the branch, so where this
/// says no wrongly, the read shows the same text and only costs more.
#[test]
fn an_authors_view_is_made_apart_only_while_they_have_a_hidden_step() {
    let (typed, _) = hello_and_her_claim();
    let mut ana = replica(ANA);
    let mut ben = replica(BEN);
    let Ok(_) = ana.receive(typed.clone(), &AllowAll);
    let Ok(_) = ben.receive(typed.clone(), &AllowAll);
    let hers = ana
        .claim(HER, 0, &Branch::Main, vec![DotRange::of(typed.id)])
        .expect("nothing holds it")
        .clone();
    let inside = typing(&mut ben, &Branch::Main, 0);
    let his = ben.make(HIM, 0, inside, &AllowAll).expect("he knows no claim").clone();
    let mut cem = replicated(CEM);
    let mut store = Recording::default();
    cem.receive(typed, &AllowAll, &mut store).expect("stored");
    cem.receive_lock(Some(hers.clone()), &mut store).expect("stored");
    cem.receive(his, &AllowAll, &mut store).expect("stored");
    assert!(shows_hidden_of(&cem, HIM), "his step is hidden behind her claim");
    assert!(
        !shows_hidden_of(&cem, HER),
        "a step hidden on main is not hers to see when he made it"
    );
    let released = ana.release(HER, 0, hers.id).expect("she holds it").clone();
    cem.receive_lock(Some(released), &mut store).expect("stored");
    assert!(!shows_hidden_of(&cem, HIM), "once she lets go nothing of his waits");
}
