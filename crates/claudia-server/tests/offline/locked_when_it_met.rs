//! What a locked document can't tell as it comes, and is judged as somebody signs in, as of when it came (D3267).

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use claudia_core::replication::{AllowAll, AuthorId, Branch, LockKind, OpeningId, Primitives, Replica};
use claudia_core::storage::{SealedLock, SealedStep};
use claudia_server::host::{CatchUpPart, Have};

use crate::pair::{Pair, SOMEBODY, Who};

const DOG: &str = "The quick brown fox jumps over the lazy dog";

/// How many claims on `who`'s device nobody released.
fn unreleased(pair: &mut Pair, who: Who) -> usize {
    let (parts, _) = pair.side(who).host().lock_catch_up(&Have::default()).unwrap();
    let entries: Vec<_> = parts
        .iter()
        .flat_map(|part| &part.entries)
        .map(SealedLock::unseal)
        .collect();
    let is_claim = |kind: &LockKind| matches!(kind, LockKind::Claim { .. });
    let claims = entries
        .iter()
        .filter(|entry| is_claim(&entry.as_ref().unwrap().kind))
        .count();
    claims - (entries.len() - claims)
}

/// Must not break: E18.9. Ben was typing as the connection went, and the last place is removed while Ana's document is locked: his
/// claim is let go as she signs in, or she could not write there. One he makes once they met again is his.
#[test]
fn must_not_break_of_bens_claims_only_that_from_before_the_last_place_was_removed_is_let_go() {
    for meets_again in [false, true] {
        let mut pair = Pair::met(&format!("met-claims-{meets_again}"), &[DOG]);
        pair.link();
        pair.types_live(Who::Ben, "brown", " and");
        pair.locks(Who::Ana);
        pair.unlink();
        pair.no_place_left(Who::Ana);
        pair.start_again_locked(Who::Ana);
        assert_eq!(unreleased(&mut pair, Who::Ana), 1);
        if meets_again {
            pair.tick(3);
            pair.link();
            pair.types_live(Who::Ben, "lazy", " old");
        }
        pair.signs_in(Who::Ana);
        assert_eq!(unreleased(&mut pair, Who::Ana), usize::from(meets_again));
        let met = pair.ana.met();
        assert!(
            met.to_let_go.is_empty() && met.let_go_up_to.lasts().next().is_none(),
            "{met:?}"
        );
        if !meets_again {
            pair.types_after(Who::Ana, "quick", " very");
            assert_eq!(pair.text(Who::Ana), "The quick very brown fox jumps over the lazy dog");
        }
    }
}

/// Must not break: E18.9. Her document grew while it was locked, and claudia crashed: what is kept beside the file is older than
/// the file, which is no other copy of it for that, and Ben goes on typing.
#[test]
fn must_not_break_a_file_that_grew_before_a_crash_is_not_taken_for_a_copy() {
    let mut pair = Pair::met("met-crash", &[DOG]);
    pair.start_again_locked(Who::Ana);
    pair.link();
    pair.types_after(Who::Ben, "dog", "!");
    pair.types_live(Who::Ben, "brown", " and");
    pair.kill_and_start_again_locked(Who::Ana);
    assert!(!pair.ana.met().came_as_a_file, "{:?}", pair.ana.met());
    pair.signs_in(Who::Ana);
    assert_eq!(unreleased(&mut pair, Who::Ana), 1, "his claim stands");
}

/// Everything of the document on `who`'s device, as somebody else's has it.
fn a_third_device_with_all_of(pair: &mut Pair, who: Who) -> Replica {
    let key = pair.attach_to(who, SOMEBODY.device, Have::default());
    let CatchUpPart::LastSteps(steps) = pair.side(who).host().catch_up(key, &Have::default(), 0).unwrap() else {
        unreachable!("a few steps are one part");
    };
    pair.side(who).host().detach_connection(key);
    let mut third = Replica::new(OpeningId::from_random(77));
    for step in steps {
        third.receive(step.unseal().unwrap(), &AllowAll).unwrap();
    }
    third
}

/// She had no place left, and both wrote. Somebody merges what Ben wrote into main: were it so as they met, both texts are together;
/// if only since, he wrote apart, and it is said as it was, whether or not the document was locked.
#[test]
fn whether_both_texts_are_together_is_said_as_of_when_they_met() {
    for merged_before in [false, true] {
        for locked in [false, true] {
            let mut pair = Pair::met(&format!("met-merged-{merged_before}-{locked}"), &[DOG]);
            pair.no_place_left(Who::Ana);
            pair.types_after(Who::Ana, "brown", " red");
            pair.grace_over(Who::Ben);
            pair.types_after(Who::Ben, "dog", "!");
            let bens = pair.ben.place();
            if locked {
                pair.locks(Who::Ana);
            }
            pair.link_until_caught_up();
            let mut third = a_third_device_with_all_of(&mut pair, Who::Ana);
            let main = third.history().creating_step();
            let step = |step: &&claudia_core::replication::Step<Primitives>| Some(step.branch) != main;
            let branch = third
                .history()
                .steps()
                .iter()
                .find(step)
                .map(|step| step.branch)
                .unwrap();
            assert!(bens.apart.is_some());
            let merged = third.merge(
                AuthorId(5),
                0,
                &Branch::Main,
                &[Branch::Id(branch)],
                Primitives::default(),
                &AllowAll,
            );
            let merged = SealedStep::seal(merged.unwrap());
            let now = pair.time();
            if merged_before {
                pair.ana.host().receive(None, &merged, now).unwrap();
            }
            pair.caught_up_received(Who::Ana);
            if !merged_before {
                pair.ana.host().receive(None, &merged, now).unwrap();
            }
            if locked {
                pair.signs_in(Who::Ana);
            }
            let others = pair.ana.host().branches().others;
            let told: Vec<_> = others.iter().map(|other| (other.on_main, other.together)).collect();
            assert_eq!(told, [(merged_before, merged_before)], "{locked}: {others:?}");
        }
    }
}

/// Ben wrote in a copy of her file, and what he wrote came while her document was locked, its end in one meeting and its beginning
/// in the next. The first meeting is the one that says it, though more follow, as many as a laptop left alone has.
#[test]
fn what_came_in_the_first_meeting_is_told_after_any_number_of_later_ones() {
    let mut pair = Pair::new("met-often", &[DOG]);
    pair.ben_copies_anas_file();
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ben, "dog", "!");
    pair.types_after(Who::Ana, "brown", " red");
    pair.start_again_locked(Who::Ana);
    pair.link();
    pair.unlink();
    for _ in 0..40 {
        pair.types_after(Who::Ben, "quick", " and");
        pair.link();
        pair.unlink();
        let text = pair.text(Who::Ben);
        assert!(text.contains("quick and"));
        pair.removes_after(Who::Ben, "quick", " and");
    }
    assert_eq!(pair.ana.met().unjudged.len(), 32, "no more are kept");
    pair.start_again_locked(Who::Ana);
    pair.signs_in(Who::Ana);
    assert_eq!(pair.ana.host().branches().others.len(), 1);
    assert_eq!(pair.ana.met().unjudged, []);
}

/// What Ana was told is settled: who signs in after her on the same device is not told of it as if it were new.
#[test]
fn what_was_judged_is_not_judged_again_for_who_signs_in_next() {
    for restarts in [false, true] {
        let mut pair = Pair::new(&format!("met-next-{restarts}"), &[DOG]);
        pair.ben_copies_anas_file();
        pair.grace_over(Who::Ben);
        pair.types_after(Who::Ben, "dog", "!");
        pair.types_after(Who::Ana, "brown", " red");
        pair.locks(Who::Ana);
        pair.link();
        pair.signs_in(Who::Ana);
        assert_eq!(pair.ana.host().branches().others.len(), 1);
        pair.locks(Who::Ana);
        pair.types_after(Who::Ben, "quick", " and");
        if restarts {
            pair.unlink();
            pair.start_again_locked(Who::Ana);
        }
        pair.signs_in_as(Who::Ana, "Cleo");
        assert_eq!(pair.ana.host().branches().others, [], "{restarts}");
        assert_eq!(pair.ana.met().also_wrote, None);
    }
}

/// Were the step kept, it would be here at the next start, and nothing would say who brought it.
#[test]
fn a_step_whose_meeting_can_t_be_kept_is_not_kept_either() {
    for locked in [false, true] {
        let mut pair = Pair::new(&format!("met-not-kept-{locked}"), &[DOG]);
        pair.ben_copies_anas_file();
        pair.types_after(Who::Ben, "dog", "!");
        if locked {
            pair.locks(Who::Ana);
        }
        let before = pair.ana.host().have().steps;
        pair.ana.block_met();
        pair.link_until_caught_up();
        assert_eq!(
            pair.ana.host().store_failed(),
            locked,
            "signed in, the step is judged at once and need not wait"
        );
        assert_eq!(pair.ana.host().have().steps == before, locked);
    }
}
