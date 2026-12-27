//! Judging the history again when somebody counts from now on, or no more (D3197): in place, and as on a replica that knew it
//! from the start.

use claudia_core::replication::{Pending, Rights};

use super::*;

/// Lets nobody but those named write.
struct Only(&'static [AuthorId]);

impl Rights<Primitives> for Only {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        step.author == AuthorId(0) || self.0.contains(&step.author)
    }

    fn allows_lock(&self, entry: &LockEntry) -> bool {
        self.0.contains(&entry.author)
    }
}

/// While Ben counts.
const WITH_HIM: Only = Only(&[HER, HIM]);
/// While he doesn't.
const WITHOUT_HIM: Only = Only(&[HER]);

/// A replica opened as Carl's that got what `from` has, judged by `rights` from the start.
fn opened(from: &Replica, rights: &Only) -> Replica {
    let mut carl = Replica::new(CARL);
    for step in from.history().steps() {
        let Ok(_) = carl.receive(step.clone(), rights);
    }
    for entry in from.lock_entries() {
        let Ok(_) = carl.receive_lock(entry.clone(), rights);
    }
    carl
}

#[test]
fn what_somebody_wrote_shows_once_they_count_and_goes_once_they_do_not() {
    let (mut ana, ben, _) = hello_world();
    let mut ben = ben;
    let typed = typing(&ben, Some(4), " red");
    let red = make(&mut ben, HIM, typed);
    let Ok(_) = ana.receive(red.clone(), &WITHOUT_HIM);
    assert_eq!(
        (text(&ana).as_str(), ana.history().is_refused(red.id)),
        ("hello world", true)
    );
    assert!(ana.judge_again(&WITH_HIM));
    assert_eq!(text(&ana), "hello red world");
    assert!(!ana.judge_again(&WITH_HIM), "nothing changed");
    assert!(ana.judge_again(&WITHOUT_HIM));
    assert_eq!(text(&ana), "hello world");
    assert_eq!(ana.history().steps().len(), 3, "it is still here, to be passed on");
}

/// Must not break: E18.14. The key risk when somebody is out again: Carol wrote right after Ben's words, in good faith, and
/// hers would go with his (D3197).
#[test]
fn must_not_break_what_others_wrote_beside_refused_words_stays() {
    let (mut ana, mut ben, _) = hello_world();
    let typed = typing(&ben, Some(4), " red");
    let red = make(&mut ben, HIM, typed);
    receive(&mut ana, &red);
    // Inside his words, and after them.
    let typed = typing(&ana, Some(6), "RE");
    make(&mut ana, HER, typed);
    let end = typing(&ana, Some(10), " and");
    make(&mut ana, HER, end);
    assert_eq!(text(&ana), "hello rREed and world");
    ana.judge_again(&WITHOUT_HIM);
    assert_eq!(text(&ana), "helloRE and world");
    assert_eq!(opened(&ana, &WITHOUT_HIM).content(), ana.content());
    // His undo and her next words find their places.
    let next = typing(&ana, Some(6), "!");
    make(&mut ana, HER, next);
    assert_eq!(text(&ana), "helloRE! and world");
}

/// A claim made on top of Ben's step had seen all he had: nobody else's earlier step is hidden behind it once he is out.
#[test]
fn a_claim_after_a_refused_step_had_seen_what_came_before_it() {
    let (mut ana, mut ben, hello) = hello_world();
    let typed = typing(&ben, Some(4), " red");
    let red = make(&mut ben, HIM, typed);
    let mut carl = opened(&ben, &WITH_HIM);
    let holds = stretch(&carl, 0, 4);
    let held = claim(&mut carl, AuthorId(3), holds);
    receive(&mut ana, &red);
    receive_lock(&mut ana, &held);
    ana.judge_again(&Only(&[HER, AuthorId(3)]));
    assert_eq!(ana.main().pending().get(&hello.id), None);
    assert_eq!(text(&ana), "hello world");
}

#[test]
fn a_claim_of_somebody_who_does_not_count_holds_nothing_and_their_release_lets_nothing_go() {
    let (mut ana, mut ben, _) = hello_world();
    let holds = stretch(&ben, 0, 4);
    let his = claim(&mut ben, HIM, holds);
    let Ok(_) = ana.receive_lock(his.clone(), &WITHOUT_HIM);
    assert_eq!(ana.claims(&Branch::Main), [] as [&LockEntry; 0]);
    let typed = typing(&ana, Some(0), "ey, h");
    let hers = make(&mut ana, HER, typed);
    assert_eq!(ana.main().pending(), [].into());
    // Counting, his claim hides what she wrote in his words without having seen it.
    assert!(ana.judge_again(&WITH_HIM));
    assert_eq!(
        ana.main().pending().get(&hers.id),
        Some(&Pending::Hidden { claim: his.id })
    );
    assert_eq!(ana.lock_entries().len(), 1, "it was here all the time, to be passed on");
    let released = release(&mut ben, HIM, his.id);
    let Ok(_) = ana.receive_lock(released.clone(), &Only(&[HIM]));
    assert_eq!(ana.claims(&Branch::Main), [] as [&LockEntry; 0]);

    // Somebody who may only look lets nobody's words go.
    let (mut ana, mut ben, _) = hello_world();
    let holds = stretch(&ana, 0, 4);
    let hers = claim(&mut ana, HER, holds);
    receive_lock(&mut ben, &hers);
    let released = release(&mut ben, HIM, hers.id);
    let Ok(_) = ana.receive_lock(released, &WITHOUT_HIM);
    assert_eq!(ana.claims(&Branch::Main), [&hers]);
}

/// Ben merged his offline words into main before he counted. What a merge touches is worked out anew with who counts.
#[test]
fn a_merge_brings_in_what_it_merged_once_its_author_counts() {
    let (mut ana, mut ben, _) = hello_world();
    let from = ben.main().heads().clone();
    let typed = typing(&ben, Some(4), " red");
    let Ok(red) = ben.make_on(HIM, 0, &Branch::From(from), typed, &AllowAll) else {
        unreachable!("nothing is held");
    };
    let branch = Branch::Id(red.id);
    let merged = ben.merge(HIM, 0, &Branch::Main, &[branch], Primitives::default(), &AllowAll);
    let merged = merged.map_or_else(|_| unreachable!("nothing is held"), |step| step.id);
    let holds = stretch(&ana, 0, 4);
    let hers = claim(&mut ana, HER, holds);
    for step in ben.history().steps() {
        let Ok(_) = ana.receive(step.clone(), &WITHOUT_HIM);
    }
    assert_eq!(text(&ana), "hello world");
    ana.judge_again(&WITH_HIM);
    let fresh = opened(&ana, &WITH_HIM);
    assert_eq!(ana.main().pending(), fresh.main().pending());
    assert_eq!(
        ana.main().pending().get(&merged),
        Some(&Pending::Hidden { claim: hers.id })
    );
    assert_eq!(ana.content(), fresh.content());
}

/// Undo is worked out from the steps of the branch: what Ana did before Ben counted, she can still undo after.
#[test]
fn undo_goes_on_over_judging_again() {
    let (mut ana, mut ben, _) = hello_world();
    let typed = typing(&ben, Some(4), " red");
    let red = make(&mut ben, HIM, typed);
    let Ok(_) = ana.receive(red, &WITHOUT_HIM);
    let typed = typing(&ana, Some(10), "!");
    make(&mut ana, HER, typed);
    ana.judge_again(&WITH_HIM);
    assert_eq!(text(&ana), "hello red world!");
    assert!(ana.undo(HER, 0, &Branch::Main, &WITH_HIM).is_ok());
    assert_eq!(text(&ana), "hello red world");
}

#[test]
fn a_claim_is_unreleased_until_somebody_who_may_releases_it() {
    let (mut ana, mut ben, _) = hello_world();
    assert_eq!(ana.unreleased_claims(), []);
    let holds = stretch(&ana, 0, 4);
    let hers = claim(&mut ana, HER, holds);
    receive_lock(&mut ben, &hers);
    let holds = stretch(&ben, 6, 10);
    let his = claim(&mut ben, HIM, holds);
    let released = release(&mut ben, HIM, hers.id);
    for entry in [&his, &released] {
        let Ok(_) = ana.receive_lock(entry.clone(), &WITHOUT_HIM);
    }
    assert_eq!(
        ana.unreleased_claims(),
        [hers.id],
        "neither his claim nor his release counts"
    );
    ana.judge_again(&WITH_HIM);
    assert_eq!(ana.unreleased_claims(), [his.id]);
}
