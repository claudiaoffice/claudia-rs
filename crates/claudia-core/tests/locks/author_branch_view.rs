//! A branch's text as one author sees it (Taiga #1117): their own pending steps shown, where they will stand after the
//! release, and marked; everyone else's hidden as on the branch (glossary: pending step; D3063, D3120).

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, LockEntry, Pending, Primitives, Replica, Sequence, Session, Step,
};

use super::{CARL, HER, HIM, REOPENED, body, hello_world, receive, receive_lock, text};

/// `author`'s session on "lo w" of "hello world", the cursor after "lo".
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn session(replica: &mut Replica, author: AuthorId) -> Session {
    replica
        .begin_session(author, 0, &Branch::Main, body(), 3..7, 2)
        .expect("it knows no other claim")
}

/// Ends `session`, returning its result and the lock entries made meanwhile: its release.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where an unmade result is the failure wanted"
)]
fn end(replica: &mut Replica, session: &mut Session) -> (Step<Primitives>, Vec<LockEntry>) {
    let mark = replica.lock_mark();
    let Ok(ended) = replica.end_session(session, 10, &AllowAll);
    let step = ended
        .and_then(|ended| ended.step)
        .expect("the session changed something");
    (step, replica.lock_entries_since(mark))
}

fn shown(replica: &mut Replica, author: AuthorId) -> String {
    replica
        .author_branch_view(&Branch::Main, author)
        .text(&body())
        .map_or_default(Sequence::text)
}

/// The dots a step inserted, one per character, from its id on.
fn dots_of(step: &Step<Primitives>, count: u64) -> Vec<Dot> {
    (0..count)
        .map(|offset| Dot {
            opening: step.id.opening,
            counter: step.id.counter + offset,
        })
        .collect()
}

/// Ana and Ben each claimed "lo w" of "hello world" at once; Ana's claim won (D3062: the smaller stamp). Ben's " red",
/// typed in his session, waits behind her claim; her " big" arrived at the same place, before her release reached Ben.
struct LostLock {
    ana: Replica,
    ben: Replica,
    red: Step<Primitives>,
    big: Step<Primitives>,
    /// Ana's claim.
    winner: Dot,
    /// Her release, not on Ben's replica yet.
    released: Vec<LockEntry>,
}

#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a session without a claim is the failure wanted"
)]
fn lost_lock() -> LostLock {
    let (mut ana, mut ben, _) = hello_world();
    let mut hers = session(&mut ana, HER);
    let mut his = session(&mut ben, HIM);
    pass_locks(&ana, &mut ben);
    pass_locks(&ben, &mut ana);
    his.type_text(" red", 1);
    let (red, _) = end(&mut ben, &mut his);
    let winner = hers.claim().expect("a session on main claims");
    hers.type_text(" big", 1);
    let (big, released) = end(&mut ana, &mut hers);
    receive(&mut ana, &red);
    receive(&mut ben, &big);
    LostLock {
        ana,
        ben,
        red,
        big,
        winner,
        released,
    }
}

/// Passes every lock entry of `from` to `to`.
fn pass_locks(from: &Replica, to: &mut Replica) {
    for entry in from.lock_entries().into_iter().cloned().collect::<Vec<_>>() {
        receive_lock(to, &entry);
    }
}

/// Ben's view places his waiting words where they stand once Ana lets go, on every replica that holds the same steps:
/// her release changes nothing in it.
#[test]
fn an_authors_hidden_words_stand_where_the_release_puts_them() {
    let LostLock {
        ana,
        mut ben,
        released,
        ..
    } = lost_lock();
    assert_eq!(text(&ben), "hello big world", "hidden from everyone on the branch");
    let before = shown(&mut ben, HIM);
    assert_eq!(before, "hello red big world");
    assert_eq!(
        text(&ana),
        before,
        "where her release is here already, the branch shows it where his view does"
    );
    let mut carl = crate::document::replica(CARL);
    for step in ben.history().steps().to_vec() {
        receive(&mut carl, &step);
    }
    pass_locks(&ben, &mut carl);
    assert_eq!(
        shown(&mut carl, HIM),
        before,
        "the same on every replica with the same steps"
    );
    for entry in &released {
        receive_lock(&mut ben, entry);
    }
    assert_eq!(text(&ben), before, "the release puts them where his view had them");
    assert_eq!(shown(&mut ben, HIM), before);
    assert!(
        ben.author_branch_view(&Branch::Main, HIM).hidden_steps().is_empty(),
        "released, nothing is hidden"
    );
}

/// Ben's view marks his hidden step and its characters, and only those.
#[test]
fn an_authors_view_marks_their_hidden_characters_by_step() {
    let LostLock {
        mut ben,
        red,
        big,
        winner,
        ..
    } = lost_lock();
    assert_eq!(
        ben.main().pending(),
        [(red.id, Pending::Hidden { claim: winner })].into(),
        "his claim lost: his result waits behind hers"
    );
    let view = ben.author_branch_view(&Branch::Main, HIM);
    assert_eq!(view.hidden_steps(), [(red.id, winner)].into());
    for dot in dots_of(&red, 4) {
        assert_eq!(view.hidden_step_of(dot), Some(red.id), "his words are marked");
    }
    for dot in dots_of(&big, 4).into_iter().chain(dots_of(&red, 5).last().copied()) {
        assert_eq!(view.hidden_step_of(dot), None, "hers and dots past his are not");
    }
}

/// Everyone else's view of the branch hides Ben's waiting words, as the branch does.
#[test]
fn another_authors_view_hides_the_step_as_the_branch_does() {
    let LostLock { mut ben, .. } = lost_lock();
    assert_eq!(shown(&mut ben, HER), "hello big world", "hidden from the others");
    assert!(ben.author_branch_view(&Branch::Main, HER).hidden_steps().is_empty());
}

/// Ana types on two devices. Her laptop's "X" lands inside the words her desktop's live session holds, so the
/// desktop's claim hides it: the claimant is an author on one device (D3063). Her laptop's view shows the "X" until the
/// desktop lets go. Her desktop's does not: the stretch is its live session's, whose locked text shows it.
#[test]
fn a_step_hidden_behind_this_replicas_own_claim_is_not_shown() {
    let (mut laptop, _, typed) = hello_world();
    let mut desktop = crate::document::replica(REOPENED);
    receive(&mut desktop, &typed);
    let mut held = session(&mut desktop, HER);
    let primitives = super::typing(&laptop, Some(4), "X");
    let x = super::make(&mut laptop, HER, primitives);
    receive(&mut desktop, &x);
    pass_locks(&desktop, &mut laptop);
    assert_eq!(text(&laptop), "hello world", "hidden behind her desktop's claim");
    assert_eq!(shown(&mut laptop, HER), "helloX world", "shown where she typed it");
    assert_eq!(
        shown(&mut desktop, HER),
        "hello world",
        "the live session shows the stretch there"
    );
    assert!(desktop.author_branch_view(&Branch::Main, HER).hidden_steps().is_empty());
    held.type_text("!", 1);
    let (bang, released) = end(&mut desktop, &mut held);
    receive(&mut laptop, &bang);
    for entry in &released {
        receive_lock(&mut laptop, entry);
    }
    assert_eq!(text(&laptop), shown(&mut desktop, HER));
    assert_eq!(
        shown(&mut laptop, HER),
        text(&laptop),
        "released: her view is the branch"
    );
}
