//! Devices that met before, were apart and meet again over two connections (Taiga #1248): what they decide does not depend on which
//! of the two is caught up first, nor on one of them going (D3182, D3207).

use claudia_server::host::{ConnectionKey, WindowEvent};
use claudia_server::program::{ApartBranch, AuthorPlace, PlaceBranch};

use crate::pair::{Pair, Side, Who};

const TEXT: &str = "The quick brown fox jumps over the lazy dog";
const ANAS: &str = "The quick brown fox jumps over the lazy old dog";
const BENS: &str = "The quick brown red fox jumps over the lazy dog";
const BOTH: &str = "The quick brown red fox jumps over the lazy old dog";

/// What each wrote before the devices meet again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wrote {
    /// Ben, apart.
    OnlyBen,
    /// Ben apart, and Ana in the second before her device counted itself apart, so on main.
    AnaInTheGrace,
    /// Both, apart.
    BothApart,
}

/// Ana's and Ben's devices, which met before, both apart now.
fn apart(test: &str, wrote: Wrote) -> Pair {
    let mut pair = Pair::met(test, &[TEXT]);
    if wrote == Wrote::AnaInTheGrace {
        pair.types_after(Who::Ana, "lazy", " old");
    }
    pair.grace_over(Who::Ana);
    pair.grace_over(Who::Ben);
    if wrote == Wrote::BothApart {
        pair.types_after(Who::Ana, "lazy", " old");
    }
    pair.types_after(Who::Ben, "brown", " red");
    pair.ana.take_told();
    pair.ben.take_told();
    pair
}

/// Both ends of one more connection attach now, each told what the other device has now.
fn one_more_connection(pair: &mut Pair) -> [(Who, ConnectionKey); 2] {
    let (anas, bens) = (pair.ana.host().have(), pair.ben.host().have());
    [
        (Who::Ana, pair.attach_another(Who::Ana, bens)),
        (Who::Ben, pair.attach_another(Who::Ben, anas)),
    ]
}

/// Both connections are caught up at both ends, `other` before the link or after it.
fn catch_up(pair: &mut Pair, other: [(Who, ConnectionKey); 2], other_first: bool) {
    for (who, key) in other {
        if other_first {
            pair.caught_up_on(who, key);
        }
        pair.caught_up_received(who);
        if !other_first {
            pair.caught_up_on(who, key);
        }
    }
}

/// Both ends of a connection that is not the link go.
fn close(pair: &mut Pair, connection: [(Who, ConnectionKey); 2]) {
    for (who, key) in connection {
        pair.side(who).host().detach_connection(key);
    }
}

/// How often `who`'s window was told since last asked that the other wrote too, and how many branches of others it lists.
fn told(pair: &mut Pair, who: Who) -> (usize, usize) {
    let side = pair.side(who);
    let times = side.take_told();
    let times = times
        .iter()
        .filter(|event| matches!(event, WindowEvent::OtherWroteApart(_)));
    (times.count(), side.host().branches().others.len())
}

/// Each has their own text, and was told of the other's once.
fn assert_both_are_told(pair: &mut Pair, case: &str) {
    for (who, text) in [(Who::Ana, ANAS), (Who::Ben, BENS)] {
        assert_eq!(told(pair, who), (1, 1), "{who:?}, {case}");
        assert_eq!(pair.text(who), text, "{case}");
    }
}

/// Everything is on main at both ends, and nobody was told of anybody.
fn assert_all_is_merged(pair: &mut Pair, case: &str) {
    for who in [Who::Ana, Who::Ben] {
        assert_eq!(told(pair, who), (0, 0), "{who:?}, {case}");
        assert_eq!(pair.side(who).place(), AuthorPlace::default(), "{who:?}, {case}");
        assert_eq!(pair.text(who), BOTH, "{case}");
    }
}

/// Must not break: E18.13. The key risk of two connections: the one caught up first attached last, and by its first haves nobody
/// lacks anything, so that who wrote beside the other never learns of it.
#[test]
fn must_not_break_both_are_told_whichever_of_two_connections_catches_up_first() {
    for wrote in [Wrote::AnaInTheGrace, Wrote::BothApart] {
        for later_first in [true, false] {
            let case = format!("two-apart-{wrote:?}-{later_first}");
            let mut pair = apart(&case, wrote);
            pair.link_until_caught_up();
            let later = one_more_connection(&mut pair);
            catch_up(&mut pair, later, later_first);
            assert_both_are_told(&mut pair, &case);
            let is_kept = |pair: &Pair| matches!(pair.ana.place().branch, PlaceBranch::Kept { .. });
            assert_eq!(is_kept(&pair), wrote == Wrote::BothApart, "{case}");
        }
    }
}

/// Only Ben wrote apart. What Ana types once the first connection is there does not count, at neither end, whichever is caught
/// up first.
#[test]
fn what_is_typed_between_the_two_connections_is_merged() {
    for later_first in [true, false] {
        let case = format!("two-apart-between-{later_first}");
        let mut pair = apart(&case, Wrote::OnlyBen);
        let earlier = one_more_connection(&mut pair);
        pair.types_after(Who::Ana, "lazy", " old");
        pair.link_until_caught_up();
        catch_up(&mut pair, earlier, !later_first);
        assert_all_is_merged(&mut pair, &case);
    }
}

/// The later connection is kept in place of the first (D3161), whose end may reach the document before or after it attaches: what
/// Ana types between them does not count all the same.
#[test]
fn a_connection_that_replaces_the_first_goes_on_with_its_meeting() {
    for gone_before in [true, false] {
        let case = format!("two-apart-replaced-{gone_before}");
        let mut pair = apart(&case, Wrote::OnlyBen);
        let earlier = one_more_connection(&mut pair);
        pair.types_after(Who::Ana, "lazy", " old");
        if gone_before {
            close(&mut pair, earlier);
        }
        pair.link_replaces_one = true;
        pair.link_until_caught_up();
        if !gone_before {
            close(&mut pair, earlier);
        }
        pair.caught_up_received(Who::Ana);
        pair.caught_up_received(Who::Ben);
        assert_all_is_merged(&mut pair, &case);
    }
}

/// The first connection broke, and nothing replaced it: what Ana typed since was typed apart, and is not mixed with Ben's words
/// unasked.
#[test]
fn what_is_typed_after_a_connection_broke_counts_as_written_apart() {
    let mut pair = apart("two-apart-broke", Wrote::OnlyBen);
    let earlier = one_more_connection(&mut pair);
    close(&mut pair, earlier);
    pair.types_after(Who::Ana, "lazy", " old");
    pair.link();
    assert_both_are_told(&mut pair, "broke");
}

/// The first connection goes once it took Ana's words to Ben, before his came or after: by the next one's first haves he lacks
/// nothing of hers.
#[test]
fn a_connection_that_goes_before_it_was_caught_up_hides_nobody() {
    for wrote in [Wrote::AnaInTheGrace, Wrote::BothApart] {
        for bens_came in [true, false] {
            let case = format!("two-apart-gone-{wrote:?}-{bens_came}");
            let mut pair = apart(&case, wrote);
            let haves = pair.attach_link();
            if bens_came {
                pair.catch_up_both(&haves);
            } else {
                pair.catch_up_ben(&haves.1);
            }
            assert_eq!(told(&mut pair, Who::Ana), (0, 0), "not before they have met, {case}");
            pair.unlink();
            pair.link();
            assert_both_are_told(&mut pair, &case);
        }
    }
}

/// The first connection brought everything, and claudia was killed before it was caught up. What Ana types then, before the next
/// one, is hers alone too.
#[test]
fn a_restart_between_the_two_connections_hides_nobody() {
    for wrote in [Wrote::AnaInTheGrace, Wrote::BothApart] {
        for restarts in [Who::Ana, Who::Ben] {
            let case = format!("two-apart-restart-{wrote:?}-{restarts:?}");
            let mut pair = apart(&case, wrote);
            pair.link_until_caught_up();
            pair.kill_and_start_again(restarts);
            pair.unlink();
            pair.link();
            assert_both_are_told(&mut pair, &case);
        }
    }
    let mut pair = apart("two-apart-restart-typed", Wrote::AnaInTheGrace);
    pair.link_until_caught_up();
    pair.kill_and_start_again(Who::Ana);
    pair.unlink();
    pair.types_after(Who::Ana, "quick", " and");
    pair.link();
    assert!(matches!(pair.ana.place().branch, PlaceBranch::Kept { .. }));
    assert_eq!(told(&mut pair, Who::Ana), (1, 1));
    assert_eq!(
        pair.text(Who::Ana),
        "The quick and brown fox jumps over the lazy old dog"
    );
}

/// Both wrote only in the second before their devices counted themselves apart, so on main. Ben's words came before claudia
/// restarted, so Ana finds them in her text and writes on from there: her branch goes into main, and nobody is told.
#[test]
fn words_on_main_that_she_finds_after_a_restart_keep_no_branch() {
    let mut pair = Pair::met("two-apart-main", &[TEXT]);
    pair.types_after(Who::Ana, "lazy", " old");
    pair.types_after(Who::Ben, "brown", " red");
    pair.grace_over(Who::Ana);
    pair.grace_over(Who::Ben);
    pair.link_until_caught_up();
    pair.kill_and_start_again(Who::Ana);
    pair.unlink();
    assert_eq!(pair.text(Who::Ana), BOTH);
    pair.types_after(Who::Ana, "quick", " and");
    pair.link();
    for who in [Who::Ana, Who::Ben] {
        assert_eq!(told(&mut pair, who), (0, 0), "{who:?}");
        assert_eq!(pair.side(who).place(), AuthorPlace::default(), "{who:?}");
        assert_eq!(
            pair.text(who),
            "The quick and brown red fox jumps over the lazy old dog"
        );
    }
}

/// The devices meet while Ana's document is locked, and she signs in with both connections there, or once the first is gone.
#[test]
fn who_signs_in_after_the_meeting_is_told_in_either_order() {
    for wrote in [Wrote::AnaInTheGrace, Wrote::BothApart] {
        for (only_later, replaced) in [(true, false), (false, false), (true, true)] {
            let case = format!("two-apart-locked-{wrote:?}-{only_later}-{replaced}");
            let mut pair = apart(&case, wrote);
            pair.start_again_locked(Who::Ana);
            let haves = pair.attach_link();
            pair.catch_up_both(&haves);
            let later = one_more_connection(&mut pair);
            if !only_later {
                pair.caught_up_received(Who::Ana);
            }
            if replaced {
                pair.unlink();
            }
            pair.caught_up_on(Who::Ana, later[0].1);
            pair.signs_in(Who::Ana);
            assert_eq!(told(&mut pair, Who::Ana).1, 1, "{case}");
            assert_eq!(pair.text(Who::Ana), ANAS, "{case}");
        }
    }
}

/// The last row of D3207's table stands: Ana's words in the grace were taken to Ben in a start in which she never signed in.
#[test]
fn what_met_in_a_start_without_her_is_not_told() {
    let mut pair = apart("two-apart-without-her", Wrote::AnaInTheGrace);
    pair.start_again_locked(Who::Ana);
    pair.link_until_caught_up();
    let later = one_more_connection(&mut pair);
    pair.caught_up_on(Who::Ana, later[0].1);
    assert!(
        matches!(
            pair.ana.place().apart,
            Some(ApartBranch::FromMain { also_wrote: None, .. })
        ),
        "nothing is kept while nobody is signed in"
    );
    pair.start_again_locked(Who::Ana);
    pair.signs_in(Who::Ana);
    pair.unlink();
    pair.link();
    assert_eq!(told(&mut pair, Who::Ana), (0, 0));
    assert_eq!(pair.text(Who::Ana), ANAS);
}

/// A device of Cleo's, whose replica is as Ana's and Ben's was when they parted.
fn cleos(test: &str) -> Side {
    Pair::new(&format!("{test}-cleo"), &[TEXT]).ben
}

/// The first connection is to Cleo, who has nothing new: she is another device, and what both wrote apart counts.
#[test]
fn a_first_connection_to_a_third_device_hides_nobody() {
    for wrote in [Wrote::AnaInTheGrace, Wrote::BothApart] {
        let case = format!("two-apart-third-{wrote:?}");
        let mut pair = apart(&case, wrote);
        let mut cleo = cleos(&case);
        let theirs = cleo.host().have();
        for who in [Who::Ana, Who::Ben] {
            pair.attach_to(who, cleo.device, theirs.clone());
        }
        pair.link_until_caught_up();
        let later = one_more_connection(&mut pair);
        catch_up(&mut pair, later, true);
        assert_both_are_told(&mut pair, &case);
    }
}

/// Cleo and Ben are both caught up as Ana signs in, and only Ben wrote: her branch is kept, whoever of the two came first.
#[test]
fn of_two_devices_met_before_she_signed_in_neither_hides_the_other() {
    for cleo_first in [true, false] {
        let case = format!("two-apart-locked-third-{cleo_first}");
        let mut pair = apart(&case, Wrote::BothApart);
        pair.start_again_locked(Who::Ana);
        let mut cleo = cleos(&case);
        let theirs = cleo.host().have();
        let cleos = |pair: &mut Pair| {
            let key = pair.attach_to(Who::Ana, cleo.device, theirs.clone());
            pair.caught_up_on(Who::Ana, key);
        };
        if cleo_first {
            cleos(&mut pair);
        }
        pair.link_until_caught_up();
        pair.caught_up_received(Who::Ana);
        if !cleo_first {
            cleos(&mut pair);
        }
        pair.signs_in(Who::Ana);
        assert_eq!(told(&mut pair, Who::Ana).1, 1, "{case}");
        assert_eq!(pair.text(Who::Ana), ANAS, "{case}");
    }
}

/// Once the devices have met, the next absence is judged by its own connections, not by those of the last one, also when one of
/// them is still there and was never caught up.
#[test]
fn the_next_absence_is_judged_anew() {
    for one_stays in [true, false] {
        let case = format!("two-apart-anew-{one_stays}");
        let mut pair = apart(&case, Wrote::OnlyBen);
        pair.link_until_caught_up();
        let later = one_more_connection(&mut pair);
        for who in [Who::Ana, Who::Ben] {
            pair.caught_up_received(who);
        }
        if !one_stays {
            close(&mut pair, later);
        }
        pair.unlink();
        for (who, words, text) in [(Who::Ana, "lazy", " old"), (Who::Ben, "over", " to")] {
            pair.grace_over(who);
            pair.types_after(who, words, text);
        }
        pair.link();
        for who in [Who::Ana, Who::Ben] {
            assert_eq!(told(&mut pair, who), (1, 1), "{who:?}, {case}");
        }
    }
}

/// Ben's words came, and before the devices had met Ana put a backup back that lacks them: what was kept of his branch goes, and
/// nothing else.
#[test]
fn a_branch_the_file_lost_again_is_forgotten() {
    let mut pair = apart("two-apart-backup", Wrote::AnaInTheGrace);
    let backup = pair.ana.backup();
    pair.link_until_caught_up();
    let kept = |pair: &Pair| match pair.ana.place().apart {
        Some(ApartBranch::FromMain { also_wrote, .. }) => also_wrote.is_some(),
        other => unreachable!("{other:?}"),
    };
    assert!(kept(&pair));
    pair.unlink();
    pair.ana.put_back(&backup);
    pair.kill_and_start_again(Who::Ana);
    assert!(!kept(&pair));
}

/// What came is kept beside her branch only when who wrote it had not seen her words on main: words on her own branch say already
/// that she wrote.
#[test]
fn only_her_words_on_main_are_what_another_had_not_seen() {
    for (wrote, kept) in [(Wrote::AnaInTheGrace, true), (Wrote::BothApart, false)] {
        let mut pair = apart(&format!("apart-unseen-{wrote:?}"), wrote);
        pair.link_until_caught_up();
        assert_eq!(pair.text(Who::Ben), BENS, "{wrote:?}");
        assert!(
            matches!(pair.ana.place().apart, Some(ApartBranch::FromMain { also_wrote, .. }) if also_wrote.is_some() == kept),
            "{wrote:?}"
        );
    }
}
