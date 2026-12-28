//! Devices that both dial have two connections, and either may be the first that is caught up (Taiga #1247): the second may
//! attach once the first has brought everything, and by its first haves neither end lacks anything.

use claudia_server::host::{ConnectionKey, WindowEvent};
use claudia_server::program::AuthorPlace;

use crate::pair::{Pair, Side, Who};

const TEXT: &str = "The quick brown fox jumps over the lazy dog";
const ANAS: &str = "The quick brown fox jumps over the lazy old dog";
const BENS: &str = "The quick brown red fox jumps over the lazy dog";

/// Ben wrote in a copy of Ana's file, on a branch of his own, and Ana in hers, on main. Neither has met another device.
fn both_wrote_in_their_copies(test: &str) -> Pair {
    let mut pair = Pair::new(test, &[TEXT]);
    pair.ben_copies_anas_file();
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ben, "brown", " red");
    pair.types_after(Who::Ana, "lazy", " old");
    pair.ana.take_told();
    pair.ben.take_told();
    pair
}

/// One more connection of both, which attaches now, and what each device has now.
fn second_connection(pair: &mut Pair) -> [(Who, ConnectionKey); 2] {
    let (anas, bens) = (pair.ana.host().have(), pair.ben.host().have());
    [
        (Who::Ana, pair.attach_another(Who::Ana, bens)),
        (Who::Ben, pair.attach_another(Who::Ben, anas)),
    ]
}

/// How often `who`'s window was told since last asked that the other wrote too.
fn times_told(pair: &mut Pair, who: Who) -> usize {
    let told = pair.side(who).take_told();
    told.iter()
        .filter(|event| matches!(event, WindowEvent::OtherWroteApart(_)))
        .count()
}

/// How many branches of others `who`'s window lists.
fn listed(pair: &mut Pair, who: Who) -> usize {
    pair.side(who).host().branches().others.len()
}

/// Must not break: E18.13. The key risk of a copy both wrote in: one of them never learns that the other's words are there, on a
/// branch of their own, as nothing in the window says so.
#[test]
fn must_not_break_each_is_told_once_whichever_of_two_connections_catches_up_first() {
    for second_first in [true, false] {
        let mut pair = both_wrote_in_their_copies(&format!("two-order-{second_first}"));
        pair.link_until_caught_up();
        let second = second_connection(&mut pair);
        for (who, key) in second {
            if second_first {
                pair.caught_up_on(who, key);
                pair.caught_up_received(who);
            } else {
                pair.caught_up_received(who);
                pair.caught_up_on(who, key);
            }
        }
        for (who, text) in [(Who::Ana, ANAS), (Who::Ben, BENS)] {
            assert_eq!(times_told(&mut pair, who), 1, "{who:?}, second first: {second_first}");
            assert_eq!(listed(&mut pair, who), 1);
            assert_eq!(pair.text(who), text);
        }
        // Nor again once the devices meet anew.
        pair.unlink();
        pair.link();
        assert_eq!(
            (times_told(&mut pair, Who::Ana), times_told(&mut pair, Who::Ben)),
            (0, 0)
        );
        assert_eq!((listed(&mut pair, Who::Ana), listed(&mut pair, Who::Ben)), (1, 1));
    }
}

/// Both connections attach before a step came, as when the devices dial at the same moment, and the later one catches up first.
#[test]
fn each_is_told_once_when_both_connections_attached_before_a_step_came() {
    let mut pair = both_wrote_in_their_copies("two-at-once");
    let haves = pair.attach_link();
    let second = second_connection(&mut pair);
    pair.catch_up_both(&haves);
    for (who, key) in second {
        pair.caught_up_on(who, key);
        pair.caught_up_received(who);
        assert_eq!((times_told(&mut pair, who), listed(&mut pair, who)), (1, 1), "{who:?}");
    }
}

/// The devices meet while nobody is signed in on one of them, which is started once more in between or not.
#[test]
fn who_signs_in_after_the_meeting_is_told_in_either_order() {
    for who in [Who::Ana, Who::Ben] {
        for second_first in [true, false] {
            for again in [true, false] {
                let case = format!("two-locked-{who:?}-{second_first}-{again}");
                let mut pair = both_wrote_in_their_copies(&case);
                pair.start_again_locked(who);
                pair.link_until_caught_up();
                for (end, key) in second_connection(&mut pair) {
                    if second_first {
                        pair.caught_up_on(end, key);
                    }
                    pair.caught_up_received(end);
                }
                if again {
                    pair.unlink();
                    pair.start_again_locked(who);
                }
                pair.signs_in(who);
                pair.unlink();
                pair.link();
                assert_eq!(listed(&mut pair, who), 1, "{case}");
                assert_eq!(
                    times_told(&mut pair, who),
                    usize::from(again && who == Who::Ben),
                    "{case}"
                );
            }
        }
    }
}

/// The first connection brought everything, and claudia was killed or stopped before it was caught up: by the next one's first
/// haves neither end lacks anything.
#[test]
fn a_restart_between_the_two_connections_changes_nothing() {
    for who in [Who::Ana, Who::Ben] {
        for locked in [true, false] {
            let case = format!("two-restart-{who:?}-{locked}");
            let mut pair = both_wrote_in_their_copies(&case);
            pair.link_until_caught_up();
            if locked {
                pair.start_again_locked(who);
            } else {
                pair.kill_and_start_again(who);
            }
            pair.unlink();
            pair.link();
            if locked {
                pair.signs_in(who);
            }
            assert_eq!(listed(&mut pair, who), 1, "{case}");
            assert_eq!(pair.side(who).place().others.len(), 1, "{case}");
        }
    }
}

/// Only Ben had written as the devices met. What Ana types while they catch up is no news to the second connection, though its
/// other end lacks it: nobody is told, and Ben's words come.
#[test]
fn what_is_typed_between_the_two_connections_does_not_count() {
    let mut pair = Pair::new("two-between", &[TEXT]);
    pair.ben_copies_anas_file();
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ben, "brown", " red");
    let bens = pair.ben.host().have();
    let first = pair.attach_another(Who::Ana, bens);
    pair.types_after(Who::Ana, "lazy", " old");
    pair.link_until_caught_up();
    pair.caught_up_received(Who::Ana);
    pair.caught_up_on(Who::Ana, first);
    assert_eq!(pair.ana.met().also_wrote, None);
    assert_eq!((times_told(&mut pair, Who::Ana), listed(&mut pair, Who::Ana)), (0, 0));
}

/// Nor does what both type once they met.
#[test]
fn what_both_type_after_the_meeting_is_told_nobody() {
    let mut pair = Pair::new("two-after", &[TEXT]);
    pair.ben_copies_anas_file();
    pair.grace_over(Who::Ben);
    pair.link_until_caught_up();
    for (who, key) in second_connection(&mut pair) {
        pair.caught_up_on(who, key);
        pair.caught_up_received(who);
    }
    pair.types_after(Who::Ben, "brown", " red");
    pair.types_after(Who::Ana, "lazy", " old");
    for who in [Who::Ana, Who::Ben] {
        assert_eq!(times_told(&mut pair, who), 0);
        assert_eq!(pair.side(who).place(), AuthorPlace::default());
        assert_eq!(pair.side(who).met().also_wrote, None);
        assert_eq!(pair.text(who), "The quick brown red fox jumps over the lazy old dog");
    }
}

/// A third device, which wrote nothing, is caught up before Ben's steps come: Ana is told of Ben all the same.
#[test]
fn a_device_that_wrote_nothing_and_catches_up_first_hides_nobody() {
    let mut pair = Pair::new("two-third", &[TEXT]);
    let nothing_new = pair.ana.host().have();
    pair.ben_copies_anas_file();
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ben, "brown", " red");
    pair.types_after(Who::Ana, "lazy", " old");
    let third = pair.attach_another(Who::Ana, nothing_new);
    let haves = pair.attach_link();
    pair.caught_up_on(Who::Ana, third);
    assert_eq!(times_told(&mut pair, Who::Ana), 0);
    pair.catch_up_both(&haves);
    pair.caught_up_received(Who::Ana);
    assert_eq!((times_told(&mut pair, Who::Ana), listed(&mut pair, Who::Ana)), (1, 1));
}

/// Ben wrote on main in the second before his device counted itself apart, then on his own branch, twice: Ana is told of the branch,
/// which she does not see, not of main.
#[test]
fn ana_is_told_of_the_branch_and_not_of_main() {
    let mut pair = Pair::new("two-main", &[TEXT]);
    pair.ben_copies_anas_file();
    pair.types_after(Who::Ben, "brown", " red");
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ben, "red", " or grey");
    pair.types_after(Who::Ben, "over", " to");
    pair.types_after(Who::Ana, "lazy", " old");
    pair.link_until_caught_up();
    for (who, key) in second_connection(&mut pair) {
        pair.caught_up_on(who, key);
    }
    let others = pair.ana.host().branches().others;
    assert_eq!(others.iter().map(|other| other.on_main).collect::<Vec<_>>(), [false]);
    assert_eq!(Some(others[0].branch), pair.ben.host().branches().own);
}

/// The first connection takes Ana's steps to Ben and goes before his come, as one does that closes for another between the two
/// devices: by the next one's first haves Ben lacks nothing of hers. She is told, also when claudia restarts in between.
#[test]
fn a_connection_that_goes_before_bens_steps_came_changes_nothing() {
    for restarts in [false, true] {
        let mut pair = both_wrote_in_their_copies(&format!("two-gone-{restarts}"));
        let (_, bens) = pair.attach_link();
        pair.catch_up_ben(&bens);
        pair.unlink();
        if restarts {
            pair.kill_and_start_again(Who::Ana);
        }
        pair.link();
        for who in [Who::Ana, Who::Ben] {
            assert_eq!(
                (times_told(&mut pair, who), listed(&mut pair, who)),
                (1, 1),
                "{who:?}, {restarts}"
            );
        }
    }
}

/// Ben copied the file once Ana had written, and went on from her words: nobody wrote beside the other.
#[test]
fn who_went_on_from_the_words_of_the_other_is_told_of_nobody() {
    let mut pair = Pair::new("two-on", &[TEXT]);
    pair.types_after(Who::Ana, "lazy", " old");
    pair.ben_copies_anas_file();
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ben, "brown", " red");
    pair.link();
    for who in [Who::Ana, Who::Ben] {
        assert_eq!((times_told(&mut pair, who), listed(&mut pair, who)), (0, 0), "{who:?}");
        assert_eq!(pair.text(who), "The quick brown red fox jumps over the lazy old dog");
    }
}

/// Ana wrote nothing. Cleo's steps, which Ben lacks, are here as he attaches: they are not hers, and she is told of nobody.
#[test]
fn what_a_third_device_wrote_does_not_count_as_written_here() {
    let mut pair = Pair::new("two-others", &[TEXT]);
    let mut cleos = both_wrote_in_their_copies("two-others-cleo");
    pair.ben_copies_anas_file();
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ben, "brown", " red");
    std::mem::swap(&mut pair.ben, &mut cleos.ben);
    pair.link_until_caught_up();
    std::mem::swap(&mut pair.ben, &mut cleos.ben);
    pair.link_until_caught_up();
    pair.caught_up_received(Who::Ana);
    assert_eq!((times_told(&mut pair, Who::Ana), listed(&mut pair, Who::Ana)), (0, 0));
}

/// Ben's steps came, and before a connection was caught up Ana put a backup back that lacks them: she is told of no branch that
/// is not there.
#[test]
fn a_branch_the_file_lost_again_is_not_told() {
    let mut pair = both_wrote_in_their_copies("two-backup");
    let backup = pair.ana.backup();
    pair.link_until_caught_up();
    assert!(pair.ana.met().also_wrote.is_some());
    pair.unlink();
    pair.ana.put_back(&backup);
    pair.kill_and_start_again(Who::Ana);
    assert_eq!(pair.ana.met().also_wrote, None);
    assert_eq!(listed(&mut pair, Who::Ana), 0);
}

/// Ana, Ben and Cleo, who each wrote in their own copy and met nobody: Ana and Cleo have the ends of the link, and the device
/// returned is Ben's.
fn all_three_wrote(test: &str) -> (Pair, Side) {
    let mut pair = both_wrote_in_their_copies(test);
    let cleo = both_wrote_in_their_copies(&format!("{test}-cleo")).ben;
    let ben = std::mem::replace(&mut pair.ben, cleo);
    (pair, ben)
}

/// The steps of two who wrote come before anybody is caught up: Ana is told of the one whose step came first (D3207).
#[test]
fn of_two_who_wrote_in_copies_the_first_is_named() {
    let (mut pair, ben) = all_three_wrote("two-first");
    pair.link_until_caught_up();
    let cleos = pair.ben.host().branches().own;
    pair.ben = ben;
    pair.link_until_caught_up();
    pair.caught_up_received(Who::Ana);
    let others = pair.ana.host().branches().others;
    assert_eq!(
        others.iter().map(|other| Some(other.branch)).collect::<Vec<_>>(),
        [cleos]
    );
}

/// Ben's connection attaches before the document met anybody, and his steps come once Ana was told of Cleo: she is told of him too.
#[test]
fn who_comes_later_in_the_first_meeting_is_told_of_too() {
    let (mut pair, mut ben) = all_three_wrote("two-later");
    let bens = ben.host().have();
    pair.attach_another(Who::Ana, bens);
    pair.link_until_caught_up();
    pair.caught_up_received(Who::Ana);
    assert_eq!((times_told(&mut pair, Who::Ana), listed(&mut pair, Who::Ana)), (1, 1));
    pair.ben = ben;
    pair.link_until_caught_up();
    pair.caught_up_received(Who::Ana);
    assert_eq!((times_told(&mut pair, Who::Ana), listed(&mut pair, Who::Ana)), (1, 2));
}

/// Devices that met before and were apart: Ana wrote only in the second before hers counted itself apart, so on main, and Ben
/// wrote apart. She is told of his branch, whichever of the two connections catches up first (D3207).
#[test]
fn who_wrote_just_before_being_apart_is_told_in_either_order() {
    for second_first in [true, false] {
        let mut pair = Pair::met(&format!("two-grace-{second_first}"), &[TEXT]);
        pair.types_after(Who::Ana, "lazy", " old");
        pair.grace_over(Who::Ana);
        pair.grace_over(Who::Ben);
        pair.types_after(Who::Ben, "brown", " red");
        pair.link_until_caught_up();
        for (who, key) in second_connection(&mut pair) {
            if second_first {
                pair.caught_up_on(who, key);
            }
            pair.caught_up_received(who);
        }
        assert_eq!(listed(&mut pair, Who::Ana), 1, "second first: {second_first}");
        assert_eq!(pair.text(Who::Ana), ANAS);
        assert_eq!(pair.text(Who::Ben), BENS);
    }
}

/// Only Ben wrote apart. What Ana types once the first connection is there does not count, whichever catches up first: both
/// texts are merged, and nobody is told (D3207).
#[test]
fn what_is_typed_between_the_two_connections_is_merged_after_being_apart() {
    for later_first in [true, false] {
        let mut pair = Pair::met(&format!("two-apart-between-{later_first}"), &[TEXT]);
        pair.grace_over(Who::Ana);
        pair.grace_over(Who::Ben);
        pair.types_after(Who::Ben, "brown", " red");
        let earlier = second_connection(&mut pair);
        pair.types_after(Who::Ana, "lazy", " old");
        pair.link_until_caught_up();
        for (who, key) in earlier {
            if !later_first {
                pair.caught_up_on(who, key);
            }
            pair.caught_up_received(who);
        }
        for who in [Who::Ana, Who::Ben] {
            let place = pair.side(who).place();
            assert_eq!(place, AuthorPlace::default(), "{who:?}, later first: {later_first}");
        }
    }
}

/// Ben's end alone: the later connection, whose other end has what Ana typed between, is caught up first.
#[test]
fn what_ana_types_between_the_two_connections_keeps_no_branch_of_bens() {
    let mut pair = Pair::met("two-bens-end", &[TEXT]);
    pair.grace_over(Who::Ana);
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ben, "brown", " red");
    let anas = pair.ana.host().have();
    pair.attach_another(Who::Ben, anas);
    pair.types_after(Who::Ana, "lazy", " old");
    pair.link_until_caught_up();
    pair.caught_up_received(Who::Ben);
    assert_eq!(pair.ben.place(), AuthorPlace::default());
}

/// The same facts at Ben's end, but the first connection is to Cleo, who has nothing new, and Ana wrote apart: his is kept.
#[test]
fn a_first_connection_to_a_third_device_hides_nobody_after_being_apart() {
    let mut pair = Pair::met("two-apart-third", &[TEXT]);
    let cleos = pair.ana.host().have();
    pair.grace_over(Who::Ana);
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ben, "brown", " red");
    pair.types_after(Who::Ana, "lazy", " old");
    pair.attach_another(Who::Ben, cleos);
    pair.link_until_caught_up();
    pair.caught_up_received(Who::Ben);
    assert_ne!(pair.ben.place(), AuthorPlace::default());
}
