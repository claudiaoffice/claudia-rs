//! Locks (P2P design, decisions 22–25; D3032), case by case: the lock stream and which claim wins here, core.md's
//! behaviours of locks where a step is made in `refusal.rs`, pending steps on every replica in `pending.rs`.

#[path = "../document/mod.rs"]
mod document;

mod author_branch_view;
mod built_on_hidden;
mod hidden_characters;
mod host_sessions;
mod judged_again;
mod locked_text;
mod pending;
mod pruning;
mod refusal;
mod session_chars;
mod session_names;
mod sessions;

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, DotRange, Key, LockEntry, LockKind, OpeningId, Primitive, Primitives, Replica,
    Sequence, Step,
};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
const CARL: OpeningId = OpeningId::from_random(0xca11);
/// Ana's replica opened again, after a crash: a new opening, with an id of its own (D3074).
const REOPENED: OpeningId = OpeningId::from_random(0xa12a);
/// Ana, the author on her device.
const HER: AuthorId = AuthorId(1);
/// Ben, the author on his.
const HIM: AuthorId = AuthorId(2);

fn body() -> Key {
    Key::of_document("body")
}

fn text(replica: &Replica) -> String {
    replica.content().text(&body()).map_or_default(Sequence::text)
}

/// The dot of the visible character at `position` of the body.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a missing character is the failure wanted"
)]
fn at(replica: &Replica, position: usize) -> Dot {
    replica
        .content()
        .text(&body())
        .and_then(|text| text.id_at(position))
        .expect("there is a character there")
}

/// The ids of the visible characters from `first` to `last`, positions both included, as one range: they were typed
/// by one step.
fn stretch(replica: &Replica, first: usize, last: usize) -> Vec<DotRange> {
    let (first, last) = (at(replica, first), at(replica, last));
    vec![DotRange {
        opening: first.opening,
        first: first.counter,
        last: last.counter,
    }]
}

/// The insert of `typed` after the visible character at `position`, or at the start.
fn typing(replica: &Replica, position: Option<usize>, typed: &str) -> Primitives {
    let after = position.map(|position| at(replica, position));
    Primitives(vec![Primitive::Insert {
        sequence: body(),
        after,
        text: typed.to_owned(),
    }])
}

#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn make(replica: &mut Replica, author: AuthorId, primitives: Primitives) -> Step<Primitives> {
    replica
        .make(author, 0, primitives, &AllowAll)
        .expect("nothing holds what it touches")
        .clone()
}

#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn claim(replica: &mut Replica, author: AuthorId, holds: Vec<DotRange>) -> LockEntry {
    replica
        .claim(author, 0, &Branch::Main, holds)
        .expect("nothing else holds it")
        .clone()
}

#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn release(replica: &mut Replica, author: AuthorId, claim: Dot) -> LockEntry {
    replica.release(author, 0, claim).expect("the claim is held").clone()
}

fn receive(replica: &mut Replica, step: &Step<Primitives>) {
    let Ok(_) = replica.receive(step.clone(), &AllowAll);
}

fn receive_lock(replica: &mut Replica, entry: &LockEntry) -> Vec<Dot> {
    let Ok(delivered) = replica.receive_lock(entry.clone(), &AllowAll);
    delivered
}

/// Ana's and Ben's replicas, both with Ana's "hello world".
fn hello_world() -> (Replica, Replica, Step<Primitives>) {
    let mut ana = document::replica(ANA);
    let mut ben = document::replica(BEN);
    let primitives = typing(&ana, None, "hello world");
    let typed = make(&mut ana, HER, primitives);
    receive(&mut ben, &typed);
    (ana, ben, typed)
}

#[test]
fn a_claim_is_an_entry_of_the_lock_stream_after_the_branchs_heads_and_takes_no_step_counter() {
    let (mut ana, _, typed) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let claimed = claim(&mut ana, HER, holds);
    assert_eq!(
        claimed.id,
        Dot {
            opening: ANA,
            counter: 1
        }
    );
    assert_eq!(claimed.parents, [typed.last()]);
    assert!(claimed.lamport > typed.lamport);
    assert_eq!(
        claimed.kind,
        LockKind::Claim {
            holds: stretch(&ana, 3, 7)
        }
    );
    let primitives = typing(&ana, Some(10), "!");
    let next = make(&mut ana, HER, primitives);
    assert_eq!(
        next.id.counter,
        typed.last().counter + 1,
        "steps keep their counters without gaps"
    );
    assert!(
        next.lamport > claimed.lamport,
        "steps are stamped after the claims seen"
    );
    assert_eq!(
        ana.history().steps().len(),
        3,
        "the creating step and her typing: a claim is no step"
    );
}

#[test]
fn a_release_follows_its_claim_and_the_heads_of_its_branch() {
    let (mut ana, _, _) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let claimed = claim(&mut ana, HER, holds);
    let primitives = typing(&ana, Some(4), ",");
    let result = make(&mut ana, HER, primitives);
    let released = release(&mut ana, HER, claimed.id);
    assert_eq!(
        released.id,
        Dot {
            opening: ANA,
            counter: 2
        }
    );
    assert_eq!(released.kind, LockKind::Release { claim: claimed.id });
    assert_eq!(released.parents, [result.last()]);
    assert!(released.lamport > result.lamport);
    assert_eq!(ana.claims(&Branch::Main).len(), 0);
    assert_eq!(
        ana.release(HER, 0, claimed.id).map(|_| ()),
        Err(claudia_core::replication::MakeError::NotHeld)
    );
    assert_eq!(
        claudia_core::replication::MakeError::<std::convert::Infallible>::NotHeld.to_string(),
        "the claim is not held"
    );
}

#[test]
fn an_entry_waits_for_the_steps_it_follows_and_a_release_for_its_claim() {
    let (mut ana, _, _) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let claimed = claim(&mut ana, HER, holds);
    let primitives = typing(&ana, Some(4), ",");
    let result = make(&mut ana, HER, primitives);
    let released = release(&mut ana, HER, claimed.id);
    let mut carl = document::replica(CARL);
    assert_eq!(receive_lock(&mut carl, &released), Vec::<Dot>::new());
    assert_eq!(
        receive_lock(&mut carl, &claimed),
        Vec::<Dot>::new(),
        "the claim waits for the text it holds"
    );
    assert_eq!(carl.locks_buffered(), 2);
    receive(&mut carl, &ana.history().steps()[1]);
    assert_eq!(carl.locks_buffered(), 1, "the claim came with the step it follows");
    receive(&mut carl, &result);
    assert_eq!(carl.locks_buffered(), 0);
    assert_eq!(carl.lock_entries().len(), 2);
    assert_eq!(
        receive_lock(&mut carl, &claimed),
        Vec::<Dot>::new(),
        "a duplicate is ignored"
    );
}

#[test]
fn receiving_a_claim_stamps_the_next_step_after_it() {
    let (mut ana, mut ben, _) = hello_world();
    for _ in 0..5 {
        let primitives = typing(&ana, Some(0), "x");
        make(&mut ana, HER, primitives);
    }
    let holds = stretch(&ana, 0, 0);
    let claimed = claim(&mut ana, HER, holds);
    for step in ana.history().steps().to_vec() {
        receive(&mut ben, &step);
    }
    receive_lock(&mut ben, &claimed);
    let primitives = typing(&ben, Some(10), "!");
    let next = make(&mut ben, HIM, primitives);
    assert!(next.lamport > claimed.lamport);
}

#[test]
fn of_two_claims_at_once_the_smaller_stamp_wins_on_every_replica() {
    let (mut ana, mut ben, _) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    let holds = stretch(&ben, 6, 9);
    let his = claim(&mut ben, HIM, holds);
    assert_eq!(hers.lamport, his.lamport);
    receive_lock(&mut ana, &his);
    receive_lock(&mut ben, &hers);
    let winner: Vec<Dot> = ana.claims(&Branch::Main).iter().map(|claim| claim.id).collect();
    assert_eq!(winner, [hers.id], "the same timestamp: the smaller opening id wins");
    let elsewhere: Vec<Dot> = ben.claims(&Branch::Main).iter().map(|claim| claim.id).collect();
    assert_eq!(elsewhere, winner);
}

#[test]
fn claims_that_hold_nothing_in_common_both_hold() {
    let (mut ana, mut ben, _) = hello_world();
    let holds = stretch(&ana, 0, 2);
    let hers = claim(&mut ana, HER, holds);
    let holds = stretch(&ben, 6, 9);
    let his = claim(&mut ben, HIM, holds);
    receive_lock(&mut ana, &his);
    assert_eq!(ana.claims(&Branch::Main).len(), 2);
    assert_ne!(hers.id, his.id);
}

#[test]
fn a_claim_made_after_the_others_release_holds() {
    let (mut ana, mut ben, _) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    let released = release(&mut ana, HER, hers.id);
    receive_lock(&mut ben, &hers);
    receive_lock(&mut ben, &released);
    let holds = stretch(&ben, 3, 7);
    let his = claim(&mut ben, HIM, holds);
    receive_lock(&mut ana, &his);
    let holding: Vec<Dot> = ana.claims(&Branch::Main).iter().map(|claim| claim.id).collect();
    assert_eq!(holding, [his.id]);
}

#[test]
fn a_lock_handed_over_to_a_new_session_before_the_old_release_keeps_holding() {
    let (mut ana, _, _) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let old = claim(&mut ana, HER, holds);
    let holds = stretch(&ana, 3, 7);
    let new = claim(&mut ana, HER, holds);
    release(&mut ana, HER, old.id);
    let holding: Vec<Dot> = ana.claims(&Branch::Main).iter().map(|claim| claim.id).collect();
    assert_eq!(holding, [new.id], "a claimant's own claims never beat each other");
}

#[test]
fn a_claim_on_a_branch_not_started_yet_is_not_made() {
    let (mut ana, _, typed) = hello_world();
    let restored = Branch::From([typed.last()].into());
    let error = ana.claim(HER, 0, &restored, stretch(&ana, 3, 7)).map(|_| ());
    assert_eq!(error, Err(claudia_core::replication::MakeError::Unstarted));
    assert_eq!(ana.lock_entries().len(), 0);
    assert_eq!(
        claudia_core::replication::MakeError::<std::convert::Infallible>::Unstarted.to_string(),
        "the branch has not started here"
    );
}

#[test]
fn of_two_releases_of_one_claim_the_smaller_stamp_counts_on_every_replica() {
    let (mut ana, mut ben, _) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    let primitives = typing(&ben, Some(4), "X");
    let crossing = make(&mut ben, HIM, primitives);
    receive_lock(&mut ben, &hers);
    receive(&mut ana, &crossing);
    let mut hers_since = Vec::new();
    for _ in 0..3 {
        let primitives = typing(&ana, Some(0), "a");
        hers_since.push(make(&mut ana, HER, primitives));
    }
    // Ben, an owner, ends her lock while she does.
    let by_him = release(&mut ben, HIM, hers.id);
    let by_her = release(&mut ana, HER, hers.id);
    receive_lock(&mut ana, &by_him);
    for step in &hers_since {
        receive(&mut ben, step);
    }
    receive_lock(&mut ben, &by_her);
    assert!(by_him.lamport < by_her.lamport);
    assert_eq!(ana.main().pending(), ben.main().pending());
    assert_eq!(text(&ana), text(&ben));
}

/// Refuses every step on a branch.
struct RefuseBranches;

impl claudia_core::replication::Rights<Primitives> for RefuseBranches {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        step.branch == document::creating_step().id
    }

    fn allows_lock(&self, _entry: &claudia_core::replication::LockEntry) -> bool {
        true
    }
}

#[test]
fn a_claim_on_a_branch_whose_steps_were_all_refused_is_not_made() {
    let (_, mut ben, typed) = hello_world();
    let primitives = typing(&ben, Some(4), "X");
    let started = ben
        .make_on(
            HIM,
            0,
            &Branch::From([typed.last()].into()),
            primitives,
            &RefuseBranches,
        )
        .expect("nothing holds what it touches")
        .clone();
    let holds = stretch(&ben, 3, 7);
    let error = ben.claim(HIM, 0, &Branch::Id(started.id), holds).map(|_| ());
    assert_eq!(error, Err(claudia_core::replication::MakeError::Unstarted));
    assert_eq!(ben.claims(&Branch::Main).len(), 0, "main is not held");
}
