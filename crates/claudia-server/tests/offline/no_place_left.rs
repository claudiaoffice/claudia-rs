//! The last place that has the document was removed (D3218): the device waits for nobody, what its author wrote apart is on main,
//! and they write on there. If the document meets another device again, both are told when both wrote, as D3207 says.

use claudia_server::host::{OtherWrote, WindowEvent};
use claudia_server::program::PlaceBranch;

use crate::pair::{MAIN, Pair, Who};

const DOG: &str = "The quick brown fox jumps over the lazy dog";
const RED: &str = "The quick brown red fox jumps over the lazy dog";
const HERS: &str = "The quick brown red fox jumps over the lazy old dog";
const HIS: &str = "The quick brown fox jumps over the lazy dog!";

const WAITS_FOR_NOBODY: WindowEvent = WindowEvent::Connected {
    connected: false,
    apart: false,
};

/// Both met, and the link is gone for so long that both are apart. Ana wrote.
fn ana_wrote_apart(test: &str) -> Pair {
    let mut pair = Pair::met(&format!("alone-{test}"), &[DOG]);
    for who in [Who::Ana, Who::Ben] {
        pair.grace_over(who);
    }
    pair.types_after(Who::Ana, "brown", " red");
    pair.ana.take_told();
    pair.ben.take_told();
    pair
}

/// The branches `who` is told that others wrote on: whose, and whether that is main.
fn told(pair: &mut Pair, who: Who) -> Vec<(Option<String>, bool)> {
    let others = pair.side(who).host().branches().others;
    let named = |other: OtherWrote| {
        assert_eq!(other.on_main, other.branch == MAIN);
        (other.author_name, other.on_main)
    };
    others.into_iter().map(named).collect()
}

fn by(name: &str, on_main: bool) -> Vec<(Option<String>, bool)> {
    vec![(Some(name.to_owned()), on_main)]
}

/// Whether both devices have the same steps.
fn same_steps(pair: &mut Pair) -> bool {
    let anas = pair.ana.host().version_vector().clone();
    anas == *pair.ben.host().version_vector()
}

#[test]
fn what_she_wrote_apart_is_in_her_document_and_she_writes_on_in_it() {
    let mut pair = ana_wrote_apart("goes-on");
    pair.no_place_left(Who::Ana);
    assert!(pair.ana.take_told().contains(&WAITS_FOR_NOBODY));
    assert_eq!(pair.text(Who::Ana), RED);
    assert!(!pair.ana.host().waits_to_go_apart());
    pair.types_after(Who::Ana, "lazy", " old");
    let place = pair.ana.place();
    assert_eq!((place.branch, place.apart), (PlaceBranch::Main, None));
    assert!(!pair.ana.met().has_met);
    // A copy of the file, opened elsewhere, has all of it.
    pair.ben_copies_anas_file();
    assert_eq!(pair.text(Who::Ben), HERS);
}

/// What she types is not finished as the place goes, and she types on.
#[test]
fn she_is_typing_as_the_place_is_removed() {
    for apart in [false, true] {
        let mut pair = Pair::met(&format!("alone-typing-{apart}"), &[DOG]);
        if apart {
            pair.grace_over(Who::Ana);
        }
        pair.types_live(Who::Ana, "brown", " red");
        pair.no_place_left(Who::Ana);
        pair.grace_over(Who::Ana);
        pair.types_after(Who::Ana, "lazy", " old");
        assert_eq!(pair.text(Who::Ana), HERS, "{apart}");
        assert_eq!(pair.ana.place().branch, PlaceBranch::Main);
    }
}

/// Must not break: E18.14. The main risk of removing the last place: both wrote since, the two meet again, and their texts are
/// mixed unasked, or words are lost, or one doesn't know of the other's.
#[test]
fn must_not_break_when_they_meet_again_and_both_wrote_each_keeps_their_text_and_is_told() {
    for restarts in [false, true] {
        let mut pair = ana_wrote_apart(&format!("both-{restarts}"));
        pair.no_place_left(Who::Ana);
        pair.types_after(Who::Ana, "lazy", " old");
        pair.types_after(Who::Ben, "dog", "!");
        if restarts {
            pair.kill_and_start_again(Who::Ana);
        }
        pair.link();
        assert_eq!(
            (pair.text(Who::Ana).as_str(), pair.text(Who::Ben).as_str()),
            (HERS, HIS)
        );
        assert_eq!(told(&mut pair, Who::Ana), by("Ben", false));
        assert_eq!(told(&mut pair, Who::Ben), by("Ana", true), "main has all she wrote");
        assert!(same_steps(&mut pair));
        assert_eq!(pair.ana.place().branch, PlaceBranch::Main);
        // Ana's device is one of two again.
        pair.unlink();
        assert!(pair.ana.host().waits_to_go_apart());
        assert!(!pair.ana.met().alone);
    }
}

/// Must not break: E18.14. They meet in the middle of her typing: her words are in no step yet, and by what her device says it has
/// she would have written nothing, so that Ben's would mix his text into hers.
#[test]
fn must_not_break_what_she_is_typing_as_they_meet_again_counts_as_written() {
    let mut pair = Pair::met("alone-live", &[DOG]);
    pair.no_place_left(Who::Ana);
    pair.grace_over(Who::Ben);
    pair.types_live(Who::Ana, "brown", " red");
    pair.types_live(Who::Ben, "dog", "!");
    pair.link();
    assert_eq!((pair.text(Who::Ana).as_str(), pair.text(Who::Ben).as_str()), (RED, HIS));
    assert_eq!(told(&mut pair, Who::Ana), by("Ben", false));
    assert_eq!(told(&mut pair, Who::Ben), by("Ana", true));
}

#[test]
fn when_only_one_wrote_since_it_is_in_both_documents_and_nobody_is_told() {
    for (writes, words, typed, text) in [(Who::Ana, "brown", " red", RED), (Who::Ben, "dog", "!", HIS)] {
        let mut pair = Pair::met(&format!("alone-one-{writes:?}"), &[DOG]);
        pair.no_place_left(Who::Ana);
        pair.grace_over(Who::Ben);
        pair.types_after(writes, words, typed);
        pair.link();
        for who in [Who::Ana, Who::Ben] {
            assert_eq!(pair.text(who), text, "{writes:?} {who:?}");
            assert_eq!(told(&mut pair, who), [], "{writes:?} {who:?}");
        }
    }
}

/// Must not break: E18.14. The first connection breaks after the steps came, and claudia is killed: both have everything then, and
/// by that alone nobody would seem to have written.
#[test]
fn must_not_break_she_is_told_also_when_the_first_connection_broke_and_claudia_was_killed() {
    for wrote_after in [false, true] {
        let mut pair = ana_wrote_apart(&format!("breaks-{wrote_after}"));
        pair.no_place_left(Who::Ana);
        if wrote_after {
            pair.types_after(Who::Ana, "lazy", " old");
        }
        pair.types_after(Who::Ben, "dog", "!");
        pair.link_until_caught_up();
        pair.unlink();
        pair.kill_and_start_again(Who::Ana);
        pair.link();
        assert_eq!(told(&mut pair, Who::Ana), by("Ben", false));
        assert_eq!(told(&mut pair, Who::Ben), by("Ana", true));
        assert_eq!(pair.text(Who::Ben), HIS);
    }
}

/// Nobody is signed in as the last place is removed, or claudia is killed right after: she goes on on main as she signs in.
#[test]
fn a_locked_document_waits_for_nobody_once_she_signs_in() {
    for killed in [false, true] {
        let mut pair = ana_wrote_apart(&format!("locked-{killed}"));
        pair.start_again_locked(Who::Ana);
        pair.no_place_left(Who::Ana);
        if killed {
            pair.start_again_locked(Who::Ana);
        }
        assert!(!pair.ana.host().waits_to_go_apart());
        pair.signs_in(Who::Ana);
        assert_eq!(pair.text(Who::Ana), RED);
        assert_eq!(pair.ana.place().branch, PlaceBranch::Main);
        assert!(!pair.ana.host().waits_to_go_apart());
        // The two meet again while it is locked, and Ben wrote.
        pair.types_after(Who::Ben, "dog", "!");
        pair.start_again_locked(Who::Ana);
        pair.link();
        pair.signs_in(Who::Ana);
        assert_eq!((pair.text(Who::Ana).as_str(), pair.text(Who::Ben).as_str()), (RED, HIS));
        assert_eq!(told(&mut pair, Who::Ana), by("Ben", false));
    }
}

/// She never signed in between the removal and the next meeting: her branch waits, and it is decided as for one apart.
#[test]
fn must_not_break_what_she_wrote_apart_is_kept_when_they_meet_before_she_signs_in() {
    for ben_wrote in [false, true] {
        let mut pair = ana_wrote_apart(&format!("never-in-{ben_wrote}"));
        pair.start_again_locked(Who::Ana);
        pair.no_place_left(Who::Ana);
        if ben_wrote {
            pair.types_after(Who::Ben, "dog", "!");
        }
        pair.link();
        pair.signs_in(Who::Ana);
        assert_eq!(pair.text(Who::Ana), RED, "{ben_wrote}");
        assert_eq!(pair.text(Who::Ben), if ben_wrote { HIS } else { RED });
        let expected = if ben_wrote { by("Ben", false) } else { Vec::new() };
        assert_eq!(told(&mut pair, Who::Ana), expected);
        assert!(same_steps(&mut pair));
    }
}

/// Ben was typing as the connection went: his claim on main is let go, as nobody else will, or she could not write there, nor
/// would what she wrote apart show.
#[test]
fn must_not_break_she_writes_where_ben_was_typing_as_he_was_removed() {
    for apart in [false, true] {
        let mut pair = Pair::met(&format!("alone-claim-{apart}"), &[DOG]);
        pair.link();
        pair.types_live(Who::Ben, "brown", " and");
        pair.unlink();
        pair.grace_over(Who::Ben);
        if apart {
            pair.grace_over(Who::Ana);
            pair.types_after(Who::Ana, "quick", " very");
        }
        pair.no_place_left(Who::Ana);
        assert_eq!(pair.ana.met().to_let_go, []);
        if !apart {
            pair.types_after(Who::Ana, "quick", " very");
        }
        let hers = "The quick very brown fox jumps over the lazy dog";
        assert_eq!(pair.text(Who::Ana), hers, "{apart}");
        pair.tick(100);
        pair.kill_and_start_again(Who::Ana);
        assert_eq!(pair.text(Who::Ana), hers, "{apart}");
        // He loses no word either.
        pair.link();
        assert_eq!(pair.text(Who::Ben), "The quick brown and fox jumps over the lazy dog");
        assert_eq!(pair.text(Who::Ana), hers);
        assert!(same_steps(&mut pair));
    }
}

/// Both wrote before, and she is on the branch that was kept then: she stays on it, as to merge it was never offered.
#[test]
fn on_a_kept_branch_she_stays_on_it_and_waits_for_nobody() {
    for apart in [false, true] {
        let mut pair = ana_wrote_apart(&format!("kept-{apart}"));
        pair.types_after(Who::Ben, "dog", "!");
        pair.link();
        pair.unlink();
        if apart {
            pair.grace_over(Who::Ana);
        }
        pair.no_place_left(Who::Ana);
        pair.types_after(Who::Ana, "lazy", " old");
        let place = pair.ana.place();
        assert!(matches!(place.branch, PlaceBranch::Kept { .. }), "{place:?}");
        assert_eq!(place.apart, None);
        assert_eq!(pair.text(Who::Ana), HERS);
        assert!(!pair.ana.host().waits_to_go_apart());
        pair.link();
        assert_eq!(
            (pair.text(Who::Ana).as_str(), pair.text(Who::Ben).as_str()),
            (HERS, HIS)
        );
    }
}

/// While a connection is attached, it may still say caught up, after which the document has met another device: asked again later.
#[test]
fn it_is_not_done_while_a_connection_is_attached() {
    let mut pair = Pair::met("alone-attached", &[DOG]);
    pair.link();
    assert!(!pair.asks_no_place_left(Who::Ana));
    assert!(pair.ana.met().has_met);
    pair.unlink();
    assert!(pair.asks_no_place_left(Who::Ana));
    assert!(pair.asks_no_place_left(Who::Ana), "once more changes nothing");
    assert!(!pair.ana.met().has_met);
}

/// A device that could not keep it would wait again after a restart.
#[test]
fn what_cannot_be_kept_closes_the_document() {
    let mut pair = ana_wrote_apart("blocked");
    pair.ana.block_met();
    pair.asks_no_place_left(Who::Ana);
    assert!(pair.ana.host().store_failed() && pair.ana.host().is_apart());
}

/// Who else wrote on main while `who` had no place left: they are told that both texts are together.
fn told_together(pair: &mut Pair, who: Who) -> Vec<Option<String>> {
    let others = pair.side(who).host().branches().others;
    let together = others.into_iter().filter(|other| other.together);
    together
        .map(|other| {
            assert_eq!(other.branch, MAIN);
            other.author_name
        })
        .collect()
}

const BOTH: &str = "The quick brown red fox jumps over the lazy dog!";

/// Must not break: E18.14. Ben removed Ana's device too, so neither was apart: both wrote on main, no word is lost, and both are
/// told, as both removed the last place.
#[test]
fn must_not_break_when_both_removed_the_other_both_texts_come_together_and_both_are_told() {
    let mut pair = Pair::met("alone-both", &[DOG]);
    for who in [Who::Ana, Who::Ben] {
        pair.no_place_left(who);
    }
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    pair.ana.take_told();
    pair.link();
    assert_eq!(
        (pair.text(Who::Ana).as_str(), pair.text(Who::Ben).as_str()),
        (BOTH, BOTH)
    );
    assert!(same_steps(&mut pair));
    assert_eq!(told_together(&mut pair, Who::Ana), [Some("Ben".to_owned())]);
    assert_eq!(told_together(&mut pair, Who::Ben), [Some("Ana".to_owned())]);
    let events = pair.ana.take_told();
    let notes = events
        .iter()
        .filter(|event| matches!(event, WindowEvent::OtherWroteApart(_)));
    assert_eq!(notes.count(), 1);
    // The note is there after a restart, and the next meeting makes no second one.
    pair.kill_and_start_again(Who::Ana);
    pair.link();
    assert_eq!(told_together(&mut pair, Who::Ana).len(), 1);
}

/// Ben didn't remove hers and yet was not apart, as when he goes on with a third device: she alone is told.
#[test]
fn only_who_removed_the_last_place_is_told_that_both_texts_came_together() {
    let mut pair = Pair::met("alone-only-ana", &[DOG]);
    pair.no_place_left(Who::Ana);
    pair.types_after(Who::Ana, "brown", " red");
    // His grace is not over.
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    assert_eq!(
        (pair.text(Who::Ana).as_str(), pair.text(Who::Ben).as_str()),
        (BOTH, BOTH)
    );
    assert_eq!(told_together(&mut pair, Who::Ana), [Some("Ben".to_owned())]);
    assert_eq!(told(&mut pair, Who::Ben), []);
}

/// The texts come together while the document is locked: she is told as she signs in, also after another start.
#[test]
fn that_both_texts_came_together_while_the_document_was_locked_is_told_as_she_signs_in() {
    let mut pair = Pair::met("alone-together-locked", &[DOG]);
    pair.no_place_left(Who::Ana);
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    pair.start_again_locked(Who::Ana);
    pair.link();
    pair.unlink();
    pair.start_again_locked(Who::Ana);
    pair.signs_in(Who::Ana);
    assert_eq!(told_together(&mut pair, Who::Ana), [Some("Ben".to_owned())]);
    assert_eq!(pair.ana.met().came_together, None);
}

/// She works on a branch kept from before, and Ben wrote on main: his text is apart from hers, and the note says so.
#[test]
fn on_a_kept_branch_nothing_came_together() {
    let mut pair = ana_wrote_apart("kept-together");
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    pair.unlink();
    pair.no_place_left(Who::Ana);
    pair.types_after(Who::Ana, "lazy", " old");
    // As somebody new, he works on main.
    pair.kill_and_start_again_as(Who::Ben, "Cleo");
    pair.types_after(Who::Ben, "quick", " and");
    pair.link();
    assert_eq!(pair.text(Who::Ana), HERS);
    assert_eq!(told_together(&mut pair, Who::Ana), Vec::<Option<String>>::new());
    let told = told(&mut pair, Who::Ana);
    assert_eq!(told, [by("Ben", false), by("Cleo", true)].concat());
}

/// Must not break: E18.14. A crash left her typing unfinished, and the two meet before she signs in: Ben's device can't know that she
/// wrote, and merges what he wrote. No word is lost, and she is told that both texts are together.
#[test]
fn must_not_break_she_is_told_when_they_meet_before_what_a_crash_left_is_recovered() {
    for signs_in_before_caught_up in [false, true] {
        let mut pair = Pair::met(&format!("alone-crash-{signs_in_before_caught_up}"), &[DOG]);
        pair.no_place_left(Who::Ana);
        pair.grace_over(Who::Ben);
        pair.types_after(Who::Ben, "dog", "!");
        pair.types_live(Who::Ana, "brown", " red");
        pair.kill_and_start_again_locked(Who::Ana);
        pair.link_until_caught_up();
        if signs_in_before_caught_up {
            pair.signs_in(Who::Ana);
        }
        pair.caught_up_received(Who::Ana);
        pair.caught_up_received(Who::Ben);
        if !signs_in_before_caught_up {
            pair.signs_in(Who::Ana);
        }
        assert_eq!(
            (pair.text(Who::Ana).as_str(), pair.text(Who::Ben).as_str()),
            (BOTH, BOTH)
        );
        assert_eq!(told_together(&mut pair, Who::Ana), [Some("Ben".to_owned())]);
    }
}

/// The document is locked as they meet, and she wrote nothing: there is nothing to tell her.
#[test]
fn she_is_told_nothing_when_she_wrote_nothing_and_they_meet_before_she_signs_in() {
    let mut pair = Pair::met("alone-locked-nothing", &[DOG]);
    pair.no_place_left(Who::Ana);
    pair.types_after(Who::Ben, "dog", "!");
    pair.start_again_locked(Who::Ana);
    pair.link();
    pair.signs_in(Who::Ana);
    assert_eq!(pair.text(Who::Ana), HIS);
    assert_eq!(told(&mut pair, Who::Ana), []);
}

/// A connection breaks before the two met, and she writes only afterwards: what she had as it attached says nothing of that.
#[test]
fn she_is_told_when_she_wrote_after_a_connection_that_broke() {
    let mut pair = Pair::met("alone-breaks-first", &[DOG]);
    pair.no_place_left(Who::Ana);
    pair.grace_over(Who::Ben);
    pair.link_until_caught_up();
    pair.unlink();
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    assert_eq!((pair.text(Who::Ana).as_str(), pair.text(Who::Ben).as_str()), (RED, HIS));
    assert_eq!(told(&mut pair, Who::Ana), by("Ben", false));
    assert_eq!(told(&mut pair, Who::Ben), by("Ana", true));
}

/// What Ben wrote apart came over a connection that broke, and then the last place was removed: no meeting may ever tell of it, so
/// she is told as she goes on.
#[test]
fn what_came_before_the_last_place_was_removed_is_told_too() {
    for locked in [false, true] {
        let mut pair = ana_wrote_apart(&format!("came-before-{locked}"));
        pair.types_after(Who::Ben, "dog", "!");
        if locked {
            pair.start_again_locked(Who::Ana);
        }
        pair.link_until_caught_up();
        pair.unlink();
        pair.no_place_left(Who::Ana);
        if locked {
            pair.signs_in(Who::Ana);
        }
        assert_eq!(told(&mut pair, Who::Ana), by("Ben", false), "{locked}");
        assert_eq!(
            (pair.text(Who::Ana).as_str(), pair.ana.place().branch),
            (RED, PlaceBranch::Main)
        );
        // Nor twice, once they meet.
        pair.link();
        assert_eq!(told(&mut pair, Who::Ana), by("Ben", false), "{locked}");
    }
}

/// What a meeting left to tell her waits until she signs in, also over another removal and another meeting.
#[test]
fn what_is_still_to_be_told_outlasts_another_meeting() {
    let mut pair = Pair::met("alone-still-to-tell", &[DOG]);
    pair.no_place_left(Who::Ana);
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    pair.start_again_locked(Who::Ana);
    for _ in 0..2 {
        pair.link();
        pair.unlink();
        pair.no_place_left(Who::Ana);
    }
    pair.signs_in(Who::Ana);
    assert_eq!(told(&mut pair, Who::Ana), by("Ben", false));
}

/// Two devices that dial each other have two connections, and the first may close for the second before it was caught up. Whoever
/// removed the last place is told all the same, whichever is caught up first, and also when claudia was killed in between.
#[test]
fn she_is_told_whichever_of_two_connections_catches_up_first() {
    for (case, second_first, breaks, killed) in [
        ("second", true, false, false),
        ("first", false, false, false),
        ("breaks", false, true, false),
        ("killed", false, true, true),
    ] {
        for apart in [false, true] {
            let mut pair = Pair::met(&format!("alone-two-{case}-{apart}"), &[DOG]);
            pair.no_place_left(Who::Ana);
            if apart {
                pair.grace_over(Who::Ben);
            }
            pair.types_after(Who::Ana, "brown", " red");
            pair.types_after(Who::Ben, "dog", "!");
            pair.link_until_caught_up();
            if breaks {
                pair.unlink();
                if killed {
                    pair.kill_and_start_again(Who::Ana);
                }
                pair.link();
            } else {
                let bens = pair.ben.host().have();
                let second = pair.attach_another(Who::Ana, bens);
                if second_first {
                    pair.caught_up_on(Who::Ana, second);
                }
                pair.caught_up_received(Who::Ana);
                pair.caught_up_received(Who::Ben);
            }
            let hers = if apart { RED } else { BOTH };
            assert_eq!(pair.text(Who::Ana), hers, "{case}");
            assert_eq!(told(&mut pair, Who::Ana), by("Ben", !apart), "{case}");
            assert_eq!(told_together(&mut pair, Who::Ana).len(), usize::from(!apart), "{case}");
        }
    }
}

/// A third device, which wrote nothing, is caught up before Ben's words come: she is told of him all the same.
#[test]
fn a_device_that_wrote_nothing_and_catches_up_first_hides_nobody() {
    let mut pair = Pair::met("alone-third", &[DOG]);
    let nothing_new = pair.ana.host().have();
    pair.no_place_left(Who::Ana);
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    let third = pair.attach_another(Who::Ana, nothing_new);
    let haves = pair.attach_link();
    pair.caught_up_on(Who::Ana, third);
    assert_eq!(told(&mut pair, Who::Ana), []);
    pair.catch_up_both(&haves);
    pair.caught_up_received(Who::Ana);
    assert_eq!(pair.text(Who::Ana), BOTH);
    assert_eq!(told_together(&mut pair, Who::Ana), [Some("Ben".to_owned())]);
}

/// She works on a branch kept from before and wrote nothing since: that Ben wrote is no news to her branch, as for a device that was
/// apart there (D3180).
#[test]
fn on_a_kept_branch_she_is_told_nothing_when_only_he_wrote() {
    for locked in [false, true] {
        let mut pair = ana_wrote_apart(&format!("kept-silent-{locked}"));
        pair.types_after(Who::Ben, "dog", "!");
        pair.link();
        pair.unlink();
        pair.no_place_left(Who::Ana);
        // As somebody new, he works on main.
        pair.kill_and_start_again_as(Who::Ben, "Cleo");
        pair.types_after(Who::Ben, "quick", " and");
        if locked {
            pair.start_again_locked(Who::Ana);
        }
        pair.link();
        if locked {
            pair.signs_in(Who::Ana);
        }
        assert_eq!(told(&mut pair, Who::Ana), by("Ben", false), "{locked}");
    }
}

/// Both texts came together, and the last place is removed once more: when the two meet again and both wrote, the note is there
/// already, and she is not told a second time.
#[test]
fn that_both_texts_came_together_is_told_once_also_over_two_meetings() {
    let mut pair = Pair::met("alone-together-twice", &[DOG]);
    for (hers, his) in [(" red", "!"), (" and", "?")] {
        for who in [Who::Ana, Who::Ben] {
            pair.no_place_left(who);
        }
        pair.types_after(Who::Ana, "brown", hers);
        pair.types_after(Who::Ben, "dog", his);
        pair.ana.take_told();
        pair.link();
        assert!(same_steps(&mut pair));
        assert_eq!(told_together(&mut pair, Who::Ana), [Some("Ben".to_owned())]);
        let events = pair.ana.take_told();
        let notes = events
            .iter()
            .filter(|event| matches!(event, WindowEvent::OtherWroteApart(_)));
        assert_eq!(notes.count(), usize::from(hers == " red"));
        pair.unlink();
    }
}

/// She was told that Ben wrote on main while she was apart, and then her file is put back from a backup, which knows nothing of her
/// branch: she is on main again. That both texts came together there is told all the same, and stays after a restart.
#[test]
fn that_both_texts_came_together_is_told_though_a_note_named_main_before() {
    let mut pair = Pair::met("alone-named-before", &[DOG]);
    let backup = pair.ana.backup();
    pair.grace_over(Who::Ana);
    pair.types_after(Who::Ana, "brown", " red");
    // His grace is not over, so he wrote on main.
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    pair.unlink();
    assert_eq!(told(&mut pair, Who::Ana), by("Ben", true));
    pair.ana.put_back(&backup);
    pair.kill_and_start_again(Who::Ana);
    pair.no_place_left(Who::Ana);
    assert_eq!(pair.ana.place().branch, PlaceBranch::Main);
    pair.types_after(Who::Ana, "lazy", " old");
    pair.types_after(Who::Ben, "quick", " and");
    pair.ana.take_told();
    pair.link();
    let events = pair.ana.take_told();
    let is_together = |event: &WindowEvent| matches!(event, WindowEvent::OtherWroteApart(other) if other.together);
    assert!(events.iter().any(is_together), "{events:?}");
    pair.kill_and_start_again(Who::Ana);
    assert_eq!(told_together(&mut pair, Who::Ana), [Some("Ben".to_owned())]);
}

/// She works on a kept branch and was told that Ben wrote on main. Once Cleo wrote there too, the note still names Ben, the first
/// who did (D3207).
#[test]
fn on_a_kept_branch_the_note_goes_on_naming_the_first_who_wrote_on_main() {
    let mut pair = Pair::met("alone-first-named", &[DOG]);
    pair.grace_over(Who::Ana);
    pair.types_after(Who::Ana, "brown", " red");
    // His grace is not over, so he wrote on main.
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    pair.unlink();
    assert_eq!(told(&mut pair, Who::Ana), by("Ben", true));
    pair.no_place_left(Who::Ana);
    pair.types_after(Who::Ana, "lazy", " old");
    pair.kill_and_start_again_as(Who::Ben, "Cleo");
    pair.types_after(Who::Ben, "quick", " and");
    pair.link();
    assert_eq!(pair.text(Who::Ana), HERS);
    assert_eq!(told(&mut pair, Who::Ana), by("Ben", true));
}
