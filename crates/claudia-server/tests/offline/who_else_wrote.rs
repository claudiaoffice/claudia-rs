//! How a device knows that others wrote while it was apart (D3207): it keeps the last step it had as it went apart, and what
//! came after it from another device was written meanwhile, over however many starts and connections it came.

use claudia_exchange::{PageMargins, PageOrientation, PageSetup};
use claudia_server::host::{OtherWrote, WindowEvent};
use claudia_server::program::{ApartBranch, AuthorPlace, PlaceBranch};

use crate::pair::{Pair, Side, Who};

const DOG: &str = "The quick brown fox jumps over the lazy dog";
const RED: &str = "The quick brown red fox jumps over the lazy dog";

/// Ana, Ben and Cleo, who all met before, each on a device of their own and apart. The test links Ana with one of them at a
/// time: Ben first; [`Three::next`] puts Cleo in his place.
struct Three {
    pair: Pair,
    cleo: Side,
}

impl Three {
    fn apart(test: &str) -> Self {
        let mut pair = Pair::met(test, &[DOG]);
        let cleo = Pair::new(&format!("{test}-cleo"), &[DOG]).ben;
        let mut three = Self { pair, cleo };
        three.next();
        pair = three.pair;
        pair.link();
        pair.unlink();
        for who in [Who::Ana, Who::Ben] {
            pair.grace_over(who);
        }
        let mut three = Self { pair, cleo: three.cleo };
        three.next();
        three.pair.grace_over(Who::Ben);
        three
    }

    /// The other of the two takes the end of the link.
    fn next(&mut self) {
        std::mem::swap(&mut self.pair.ben, &mut self.cleo);
    }

    /// Ana's claudia is started, meets who has the end of the link, and is stopped, and she never signs in.
    fn starts_meets_and_stops(&mut self) {
        self.pair.start_again_locked(Who::Ana);
        self.pair.link();
        self.pair.unlink();
        self.pair.start_again_locked(Who::Ana);
    }
}

/// The branches Ana's window is told that others wrote on.
fn told(pair: &mut Pair) -> Vec<OtherWrote> {
    pair.ana.host().branches().others
}

/// Must not break: E18.14. A device killed as it began to write apart, without the step it had last, would take what others
/// wrote for old, and merge both unasked. It is on the disk before the first step is made, and stays as it is when a kill
/// comes between that step and the note that the branch started.
#[test]
fn must_not_break_the_last_step_is_kept_before_the_first_one_made_apart() {
    let mut pair = Pair::met("after-kept", &[DOG]);
    let last = pair.ana.host().version_vector().clone();
    pair.grace_over(Who::Ana);
    pair.grace_over(Who::Ben);
    let (place, before_typing) = (pair.ana.place(), pair.ana.place_text());
    let Some(ApartBranch::FromMain {
        after, started: None, ..
    }) = place.apart
    else {
        unreachable!("{place:?}");
    };
    assert!(last.contains(after));
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    // As the kill leaves it: the step is in the file, and that it started the branch is not kept.
    pair.ana.write_place(&before_typing);
    pair.kill_and_start_again(Who::Ana);
    let place = pair.ana.place();
    assert!(
        matches!(place.apart, Some(ApartBranch::FromMain { after: kept, started: Some(_), .. }) if kept == after),
        "{place:?}"
    );
    pair.link();
    assert!(matches!(pair.ana.place().branch, PlaceBranch::Kept { .. }));
    assert_eq!((pair.text(Who::Ana).as_str(), told(&mut pair).len()), (RED, 1));
}

/// Ana wrote on her laptop and on her desktop while they were apart. What counts is the device, as before (D3180, D3182):
/// each stays on its branch, and the note names her.
#[test]
fn what_she_wrote_herself_on_another_device_counts_as_the_others() {
    let mut pair = Pair::met("after-herself", &[DOG]);
    pair.kill_and_start_again_as(Who::Ben, "Ana");
    pair.grace_over(Who::Ana);
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    assert_eq!(pair.text(Who::Ana), RED);
    assert_eq!(pair.text(Who::Ben), "The quick brown fox jumps over the lazy dog!");
    for who in [Who::Ana, Who::Ben] {
        let side = pair.side(who);
        assert!(matches!(side.place().branch, PlaceBranch::Kept { .. }));
        let others = side.host().branches().others;
        let named: Vec<_> = others.iter().map(|other| other.author_name.as_deref()).collect();
        assert_eq!(named, [Some("Ana")], "{who:?}");
    }
}

/// Ana starts and quits several times without signing in, and meets Ben, then Cleo, whichever of the two wrote.
#[test]
fn must_not_break_her_branch_is_kept_after_several_starts_and_two_devices() {
    for ben_wrote in [true, false] {
        let mut three = Three::apart(&format!("after-three-{ben_wrote}"));
        three.pair.types_after(Who::Ana, "brown", " red");
        if !ben_wrote {
            three.next();
        }
        three.pair.types_after(Who::Ben, "dog", "!");
        if !ben_wrote {
            three.next();
        }
        three.starts_meets_and_stops();
        three.starts_meets_and_stops();
        three.next();
        three.starts_meets_and_stops();
        three.pair.signs_in(Who::Ana);
        three.pair.link();
        let place = three.pair.ana.place();
        assert!(
            matches!(place.branch, PlaceBranch::Kept { .. }),
            "{ben_wrote}: {place:?}"
        );
        assert_eq!(three.pair.text(Who::Ana), RED);
        assert_eq!(told(&mut three.pair).len(), 1);
    }
}

/// Both wrote, each apart: Ana stays on her branch, and is told of one of them, the one whose step came first, as before.
#[test]
fn of_two_who_wrote_the_first_is_named() {
    let mut three = Three::apart("after-two-wrote");
    three.pair.types_after(Who::Ana, "brown", " red");
    three.pair.types_after(Who::Ben, "dog", "!");
    three.starts_meets_and_stops();
    let bens = match three.pair.ben.place().branch {
        PlaceBranch::Kept { branch } => branch,
        other => unreachable!("{other:?}"),
    };
    three.next();
    three.pair.types_after(Who::Ben, "lazy", " old");
    three.starts_meets_and_stops();
    three.pair.signs_in(Who::Ana);
    three.pair.link();
    assert_eq!(three.pair.text(Who::Ana), RED);
    let named: Vec<_> = told(&mut three.pair).into_iter().map(|other| other.branch).collect();
    assert_eq!(named, [bens]);
}

/// Ben and Cleo wrote, each apart, and Ana, who meets one after the other, only changed the page: what she finds is what she would
/// find had she done nothing. Ben's words are everybody's, and Cleo's stay on a branch.
#[test]
fn between_two_who_wrote_a_page_changes_nothing() {
    for without_her in [false, true] {
        let [with, without] = [true, false].map(|changes_page| {
            let mut three = Three::apart(&format!("after-page-{changes_page}-{without_her}"));
            if changes_page {
                let a5 = PageSetup::new(
                    419_528,
                    595_276,
                    PageOrientation::Portrait,
                    PageMargins::default(),
                    true,
                );
                three.pair.sets_page(Who::Ana, &a5.unwrap_or_default());
            }
            three.pair.types_after(Who::Ben, "dog", "!");
            three.next();
            three.pair.types_after(Who::Ben, "lazy", " old");
            three.next();
            for _ in 0..2 {
                if without_her {
                    three.starts_meets_and_stops();
                } else {
                    three.pair.link();
                    three.pair.unlink();
                    three.pair.grace_over(Who::Ana);
                }
                three.next();
            }
            if without_her {
                three.pair.signs_in(Who::Ana);
            }
            assert_eq!(three.pair.ben.place().branch, PlaceBranch::Main);
            let cleo = three.cleo.place().branch;
            assert!(matches!(cleo, PlaceBranch::Kept { .. }), "{cleo:?}");
            assert_eq!(three.pair.text(Who::Ana), format!("{DOG}!"));
            assert_eq!(three.pair.ana.place().branch, PlaceBranch::Main);
            told(&mut three.pair).len()
        });
        assert_eq!(with, without, "without her: {without_her}");
    }
}

/// Nobody else wrote: her branch goes into main, and nobody is told anything, also after several starts and two devices.
#[test]
fn what_she_alone_wrote_is_merged_without_a_note() {
    let mut three = Three::apart("after-alone");
    three.pair.types_after(Who::Ana, "brown", " red");
    three.starts_meets_and_stops();
    three.next();
    three.starts_meets_and_stops();
    three.pair.signs_in(Who::Ana);
    three.pair.link();
    assert_eq!(three.pair.ana.place(), AuthorPlace::default());
    for who in [Who::Ana, Who::Ben] {
        assert_eq!(three.pair.text(who), RED);
        let events = three.pair.side(who).take_told();
        let noted = events
            .iter()
            .any(|event| matches!(event, WindowEvent::OtherWroteApart(_)));
        assert!(!noted && three.pair.side(who).place().others.is_empty(), "{who:?}");
    }
}

/// Ana wrote only in the second before her device counted itself apart, so on main, and Ben wrote apart. When they meet, she is
/// told of his branch; when they met in a start in which she never signed in, she is not, as by then he has all she wrote. No
/// word is lost, and none is merged.
#[test]
fn what_she_wrote_just_before_she_was_apart_is_told_only_at_the_meeting_itself() {
    for met_without_her in [false, true] {
        let mut pair = Pair::met(&format!("after-grace-{met_without_her}"), &[DOG]);
        pair.types_after(Who::Ana, "brown", " red");
        pair.grace_over(Who::Ana);
        pair.grace_over(Who::Ben);
        pair.types_after(Who::Ben, "dog", "!");
        if met_without_her {
            pair.start_again_locked(Who::Ana);
            pair.link();
            pair.unlink();
            pair.start_again_locked(Who::Ana);
            pair.signs_in(Who::Ana);
        }
        pair.link();
        assert_eq!(pair.text(Who::Ana), RED);
        assert_eq!(pair.text(Who::Ben), "The quick brown fox jumps over the lazy dog!");
        assert_eq!(pair.ana.place().branch, PlaceBranch::Main);
        assert_eq!(told(&mut pair).len(), usize::from(!met_without_her));
    }
}

/// Each of two devices dials the other, and one of the two connections is closed again (D3161): what came over it before that must
/// not make the other look as if nobody else had written.
#[test]
fn must_not_break_that_both_wrote_is_told_also_when_the_first_connection_broke_after_the_steps_came() {
    for breaks in [false, true] {
        let mut pair = Pair::new("first-link-breaks", &["The brown dog"]);
        pair.ben_copies_anas_file();
        pair.grace_over(Who::Ben);
        pair.types_after(Who::Ana, "brown", " red");
        pair.types_after(Who::Ben, "dog", "!");
        if breaks {
            pair.link_until_caught_up();
            pair.unlink();
        }
        pair.link();
        for who in [Who::Ana, Who::Ben] {
            let others = pair.side(who).host().branches().others;
            assert_eq!(others.len(), 1, "{breaks} {who:?}: {others:?}");
        }
    }
}
