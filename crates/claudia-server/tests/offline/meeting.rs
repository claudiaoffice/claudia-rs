//! What two devices decide when they meet again (the design skeleton's Q3 and §2.6, the owner, 2026-12-18; #1099,
//! 2026-12-17): on the two first haves of the link, both wrote when each holds a step the other lacks. Then each stays
//! on its branch, unmerged, and is told of the other's; otherwise each merges its own offline branch into main.

use claudia_composes::StepDescription;
use claudia_server::host::{KnownBranches, OtherWrote, WindowEvent};
use claudia_server::program::{ApartBranch, PlaceBranch};

use crate::pair::{Pair, Who};

const DOG: &str = "The quick brown fox jumps over the lazy dog";

/// Both devices met, the link gone, and both apart.
fn apart(test: &str) -> Pair {
    let mut pair = Pair::met(test, &[DOG]);
    pair.unlink();
    pair.grace_over(Who::Ana);
    pair.grace_over(Who::Ben);
    pair.ana.take_told();
    pair.ben.take_told();
    pair
}

fn wrote_apart(told: &[WindowEvent]) -> Vec<&WindowEvent> {
    told.iter()
        .filter(|event| matches!(event, WindowEvent::OtherWroteApart(_)))
        .collect()
}

/// "Only Ben wrote while apart": his words arrive for both, and neither is told that the other also wrote.
#[test]
fn when_only_ben_wrote_his_words_arrive_and_neither_is_told() {
    let mut pair = apart("only-ben");
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    let dog = "The quick brown fox jumps over the lazy dog!";
    assert_eq!(pair.text(Who::Ana), dog);
    assert_eq!(pair.text(Who::Ben), dog);
    for who in [Who::Ana, Who::Ben] {
        let side = pair.side(who);
        let told = side.take_told();
        assert_eq!(wrote_apart(&told), Vec::<&WindowEvent>::new(), "{who:?}");
        assert!(told.contains(&WindowEvent::Connected {
            connected: true,
            apart: false
        }));
        assert_eq!(side.place().apart, None);
        assert_eq!(side.place().branch, PlaceBranch::Main);
    }
}

/// Must not break: E18.9. The key risk of the meeting: merging by itself when both wrote turns a deleted sentence with
/// a word typed into it into the word alone, which the owner rejected (#1099, Q17). Each keeps their own text.
#[test]
fn must_not_break_when_both_wrote_each_keeps_their_own_text_and_is_told() {
    let mut pair = apart("both");
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    assert_eq!(pair.text(Who::Ana), "The quick brown red fox jumps over the lazy dog");
    assert_eq!(pair.text(Who::Ben), "The quick brown fox jumps over the lazy dog!");
    let ana_branch = kept(&pair.ana.place().branch);
    let ben_branch = kept(&pair.ben.place().branch);
    assert_eq!(
        wrote_apart(&pair.ana.take_told()),
        [&WindowEvent::OtherWroteApart(OtherWrote {
            branch: ben_branch,
            author_name: None,
            on_main: false,
        })]
    );
    assert_eq!(
        wrote_apart(&pair.ben.take_told()),
        [&WindowEvent::OtherWroteApart(OtherWrote {
            branch: ana_branch,
            author_name: None,
            on_main: false,
        })]
    );
    assert_eq!(pair.ana.place().apart, None);
    // Connected again, each on their own branch: Ana's typing claims again, and goes on her branch.
    pair.types_after(Who::Ana, "lazy", " old");
    assert_eq!(
        pair.text(Who::Ana),
        "The quick brown red fox jumps over the lazy old dog"
    );
    assert_eq!(pair.text(Who::Ben), "The quick brown fox jumps over the lazy dog!");
}

/// Must not break: E18.9. Both type and the connection is back before either session ends at the idle time, as the
/// browser scenario has it: a session's words are in no step until it ends, so a first have taken before would miss
/// them, both would count as not having written, and each one's words would be merged into main.
#[test]
fn must_not_break_words_of_live_sessions_count_as_written_apart() {
    let mut pair = apart("both-live");
    pair.types_live(Who::Ana, "brown", " red");
    pair.types_live(Who::Ben, "dog", "!");
    pair.link();
    assert_eq!(pair.text(Who::Ana), "The quick brown red fox jumps over the lazy dog");
    assert_eq!(pair.text(Who::Ben), "The quick brown fox jumps over the lazy dog!");
    kept(&pair.ana.place().branch);
    kept(&pair.ben.place().branch);
    assert_eq!(wrote_apart(&pair.ana.take_told()).len(), 1);
    assert_eq!(wrote_apart(&pair.ben.take_told()).len(), 1);
}

/// The live session ends as the connection attaches, and its branch is kept at once: a device killed before the
/// meeting starts again on it.
#[test]
fn the_branch_of_a_session_ended_as_a_connection_attaches_is_kept_at_once() {
    let mut pair = apart("live-kept");
    pair.types_live(Who::Ana, "brown", " red");
    pair.link_until_caught_up();
    let Some(ApartBranch::FromMain { started, .. }) = pair.ana.place().apart else {
        panic!("{:?}", pair.ana.place());
    };
    assert!(started.is_some(), "{:?}", pair.ana.place());
}

#[expect(clippy::panic, reason = "a helper of the tests, where a panic is the failure wanted")]
fn kept(branch: &PlaceBranch) -> claudia_core::replication::Dot {
    match branch {
        PlaceBranch::Kept { branch } => *branch,
        other => panic!("kept: {other:?}"),
    }
}

/// "Ana types at once when the connection is back": typed after her first have went out, while she is still apart, it
/// is on her offline branch, and merged with it, as Ben's first have lacks nothing Ana's has.
#[test]
fn what_is_typed_between_the_link_and_caught_up_is_merged_when_only_one_wrote_before() {
    let mut pair = apart("at-once");
    pair.types_after(Who::Ben, "dog", "!");
    pair.link_until_caught_up();
    pair.types_after(Who::Ana, "brown", " red");
    pair.caught_up_received(Who::Ana);
    pair.caught_up_received(Who::Ben);
    let both = "The quick brown red fox jumps over the lazy dog!";
    assert_eq!(pair.text(Who::Ana), both);
    assert_eq!(pair.text(Who::Ben), both);
    assert_eq!(wrote_apart(&pair.ana.take_told()), Vec::<&WindowEvent>::new());
    assert_eq!(wrote_apart(&pair.ben.take_told()), Vec::<&WindowEvent>::new());
}

/// Whichever caught up comes first, both decide alike, on the same two first haves.
#[test]
fn both_decide_alike_whichever_caught_up_comes_first() {
    let mut pair = apart("order");
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    pair.link_until_caught_up();
    pair.caught_up_received(Who::Ben);
    pair.caught_up_received(Who::Ana);
    assert_eq!(wrote_apart(&pair.ana.take_told()).len(), 1);
    assert_eq!(wrote_apart(&pair.ben.take_told()).len(), 1);
}

/// A device on a kept branch that goes apart again stays on it, its sessions claiming nothing, and decides nothing at
/// the next meeting (Q5).
#[test]
fn a_kept_branch_apart_again_stays_kept_and_the_next_meeting_decides_nothing() {
    let mut pair = apart("kept-again");
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    let ana_branch = kept(&pair.ana.place().branch);
    pair.unlink();
    pair.grace_over(Who::Ana);
    assert_eq!(pair.ana.place().apart, Some(ApartBranch::OnKept));
    pair.types_after(Who::Ana, "lazy", " old");
    pair.ana.take_told();
    pair.link();
    assert_eq!(wrote_apart(&pair.ana.take_told()), Vec::<&WindowEvent>::new());
    assert_eq!(pair.ana.place().branch, PlaceBranch::Kept { branch: ana_branch });
    assert_eq!(pair.ana.place().apart, None);
    assert_eq!(
        pair.text(Who::Ana),
        "The quick brown red fox jumps over the lazy old dog"
    );
}

/// The kept branch survives a restart: the device types on it again.
#[test]
fn a_kept_branch_is_where_the_author_types_after_a_restart() {
    let mut pair = apart("kept-restart");
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    pair.kill_and_start_again(Who::Ana);
    assert_eq!(pair.text(Who::Ana), "The quick brown red fox jumps over the lazy dog");
}

/// "Ana killed; Ben types in her words": her words are on main when she starts again, before she connects, while Ben
/// typed apart. Both wrote: Ana stays on main, with no branch of her own, Ben on his; both are told.
#[test]
fn when_one_wrote_on_main_and_the_other_apart_both_are_told_and_nobody_merges() {
    let mut pair = Pair::met("killed-on-main", &[DOG]);
    pair.types_live(Who::Ana, "brown", " red");
    pair.unlink();
    pair.kill_and_start_again(Who::Ana);
    pair.grace_over(Who::Ana);
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ben, "dog", "!");
    pair.ana.take_told();
    pair.ben.take_told();
    pair.link();
    assert_eq!(pair.text(Who::Ana), "The quick brown red fox jumps over the lazy dog");
    assert_eq!(pair.text(Who::Ben), "The quick brown fox jumps over the lazy dog!");
    assert_eq!(pair.ana.place().branch, PlaceBranch::Main);
    assert_eq!(wrote_apart(&pair.ana.take_told()).len(), 1);
    let told = pair.ben.take_told();
    let [WindowEvent::OtherWroteApart(anas)] = wrote_apart(&told)[..] else {
        panic!("{told:?}");
    };
    assert_eq!(anas.branch, crate::pair::MAIN, "Ana's words are on main");
    assert!(anas.on_main, "a note of kind main");
}

/// A branch noted once is not noted twice: Ana, on main after both wrote, writes apart again while Ben goes on on his
/// branch, and the next meeting notes his branch again.
#[test]
fn a_branch_noted_again_is_kept_once() {
    let mut pair = Pair::met("noted-again", &[DOG]);
    pair.types_live(Who::Ana, "brown", " red");
    pair.unlink();
    pair.kill_and_start_again(Who::Ana);
    pair.grace_over(Who::Ana);
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    assert_eq!(pair.ana.place().others.len(), 1, "{:?}", pair.ana.place());
    pair.unlink();
    pair.grace_over(Who::Ana);
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ana, "lazy", " old");
    pair.types_after(Who::Ben, "quick", " very");
    pair.link();
    let place = pair.ana.place();
    kept(&place.branch);
    assert_eq!(place.others.len(), 1, "{place:?}");
}

/// The note names the other person once their presence comes, which is after the meeting: told again with the name,
/// and kept with it, so that `branches` names them after a restart too (D3162, Taiga #1063).
#[test]
fn the_note_names_the_other_once_their_presence_comes() {
    let mut pair = apart("named");
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    let unnamed = pair.ana.take_told();
    let [WindowEvent::OtherWroteApart(first)] = wrote_apart(&unnamed)[..] else {
        panic!("{unnamed:?}");
    };
    assert_eq!(first.author_name, None, "no presence yet");
    pair.share_presence();
    let named = pair.ana.take_told();
    let [WindowEvent::OtherWroteApart(again)] = wrote_apart(&named)[..] else {
        panic!("{named:?}");
    };
    assert_eq!(again.branch, first.branch);
    assert_eq!(again.author_name.as_deref(), Some("Ben"));
    pair.kill_and_start_again(Who::Ana);
    let listed = pair.ana.host().branches();
    assert_eq!(listed.others[0].author_name.as_deref(), Some("Ben"));
}

/// The merge waits while a claim on main touches what it brings in (D3065), and is made at the claim's release.
#[test]
fn the_merge_waits_for_a_claim_on_main_and_is_made_at_its_release() {
    let mut pair = apart("merge-waits");
    pair.types_after(Who::Ana, "brown", " red");
    pair.link_until_caught_up();
    // Ben meets first, with nothing of his own to merge, and types at once next to Ana's words, claiming them on main.
    pair.caught_up_received(Who::Ben);
    pair.types_live(Who::Ben, "quick", " very");
    pair.caught_up_received(Who::Ana);
    assert!(
        matches!(pair.ana.place().branch, PlaceBranch::Merging { .. }),
        "{:?}",
        pair.ana.place()
    );
    // Ben's session ends at the idle time: the merge is made at the release.
    pair.tick(3);
    assert_eq!(pair.ana.place().branch, PlaceBranch::Main);
    let both = "The quick very brown red fox jumps over the lazy dog";
    assert_eq!(pair.text(Who::Ana), both);
    assert_eq!(pair.text(Who::Ben), both);
}

/// Must not break: E18.9. The key risk of the note: told once, as the devices meet, it would be lost at a reload or a
/// restart, and the person never learn of the other's work (the owner, 2026-12-20). `branches` lists it, from the place.
#[test]
fn must_not_break_the_others_branch_is_listed_after_a_restart() {
    let mut pair = apart("listed");
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    let ana_branch = kept(&pair.ana.place().branch);
    let ben_branch = kept(&pair.ben.place().branch);
    pair.kill_and_start_again(Who::Ana);
    assert_eq!(
        pair.ana.host().branches(),
        KnownBranches {
            own: Some(ana_branch),
            others: vec![OtherWrote {
                branch: ben_branch,
                author_name: None,
                on_main: false,
            }],
        }
    );
}

/// On main, with nobody else's work apart, `branches` lists main alone.
#[test]
fn on_main_branches_list_nothing_else() {
    let mut pair = apart("main-only");
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    for who in [Who::Ana, Who::Ben] {
        assert_eq!(
            pair.side(who).host().branches(),
            KnownBranches {
                own: None,
                others: Vec::new()
            }
        );
    }
}

/// A device whose merge still waits goes apart again: its new offline branch starts from the one waiting, so that the
/// merge at the next meeting brings both in, and nothing typed apart is left out of main.
#[test]
fn a_merge_still_waiting_when_the_device_goes_apart_again_is_not_lost() {
    let mut pair = apart("merge-apart-again");
    pair.types_after(Who::Ana, "brown", " red");
    pair.link_until_caught_up();
    pair.caught_up_received(Who::Ben);
    pair.types_live(Who::Ben, "quick", " very");
    pair.caught_up_received(Who::Ana);
    assert!(matches!(pair.ana.place().branch, PlaceBranch::Merging { .. }));
    pair.unlink();
    pair.grace_over(Who::Ana);
    assert_eq!(
        pair.text(Who::Ana),
        "The quick brown red fox jumps over the lazy dog",
        "her words stay shown"
    );
    // Typed in a session still live at the meeting, while Ben's still holds his words: only Ana wrote apart.
    pair.types_live(Who::Ana, "lazy", " old");
    pair.link();
    pair.tick(3);
    let all = "The quick very brown red fox jumps over the lazy old dog";
    assert_eq!(pair.text(Who::Ana), all);
    assert_eq!(pair.text(Who::Ben), all);
    assert_eq!(pair.ana.place().branch, PlaceBranch::Main);
}

/// Both wrote, but the other's work is on main, where this device's author still is, with no branch of their own: there
/// is nothing apart to note, and both mains converge.
#[test]
fn work_on_main_is_not_noted_to_an_author_on_main() {
    let mut pair = Pair::met("main-on-main", &[DOG]);
    pair.types_live(Who::Ana, "brown", " red");
    pair.unlink();
    pair.kill_and_start_again(Who::Ana);
    pair.grace_over(Who::Ana);
    // Ben's grace is not over: he types on main.
    pair.types_after(Who::Ben, "dog", "!");
    pair.ana.take_told();
    pair.link();
    assert_eq!(wrote_apart(&pair.ana.take_told()), Vec::<&WindowEvent>::new());
    let both = "The quick brown red fox jumps over the lazy dog!";
    assert_eq!(pair.text(Who::Ana), both);
    assert_eq!(pair.text(Who::Ben), both);
    assert_eq!(pair.ana.host().branches().others, []);
}

/// A second meeting after a first where only Ana wrote: her merged offline branch is on both devices, and the note of
/// the second, where both wrote, names Ben's new branch, never hers from before.
#[test]
fn the_note_names_the_branch_written_in_this_absence_not_one_both_had() {
    let mut pair = apart("second-meeting");
    pair.types_after(Who::Ana, "brown", " red");
    pair.link();
    assert_eq!(pair.ana.place().branch, PlaceBranch::Main, "merged");
    pair.unlink();
    pair.grace_over(Who::Ana);
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ana, "lazy", " old");
    pair.types_after(Who::Ben, "dog", "!");
    pair.ana.take_told();
    pair.link();
    let ben_branch = kept(&pair.ben.place().branch);
    assert_eq!(
        wrote_apart(&pair.ana.take_told()),
        [&WindowEvent::OtherWroteApart(OtherWrote {
            branch: ben_branch,
            author_name: None,
            on_main: false,
        })]
    );
}

/// Ana's words recovered on main after a kill, then more typed apart on her offline branch: Ben's note names her
/// offline branch, where she works, not main.
#[test]
fn the_note_names_the_others_offline_branch_before_main() {
    let mut pair = Pair::met("offline-before-main", &[DOG]);
    pair.types_live(Who::Ana, "brown", " red");
    pair.unlink();
    pair.kill_and_start_again(Who::Ana);
    pair.grace_over(Who::Ana);
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ana, "lazy", " old");
    pair.types_after(Who::Ben, "dog", "!");
    pair.ben.take_told();
    pair.link();
    let ana_branch = kept(&pair.ana.place().branch);
    let told = pair.ben.take_told();
    let [WindowEvent::OtherWroteApart(anas)] = wrote_apart(&told)[..] else {
        panic!("{told:?}");
    };
    assert_eq!(anas.branch, ana_branch);
    assert!(!anas.on_main);
}

/// A place that cannot be stored at the meeting closes the document: the device decides nothing it could forget.
#[test]
fn a_place_that_cannot_be_stored_at_the_meeting_closes_the_document() {
    let mut pair = apart("blocked-meeting");
    pair.types_after(Who::Ana, "brown", " red");
    pair.ana.block_place();
    pair.link();
    assert!(pair.ana.host().store_failed());
    assert!(pair.ana.host().is_apart());
}

/// What the history of `who` says was typed, and by whom, but the document's first two lines.
fn typed_lines(pair: &mut Pair, who: Who) -> Vec<(String, Option<String>)> {
    let lines = pair.side(who).host().history_lines(100);
    let typed = lines.into_iter().skip(2).filter_map(|line| match line.description {
        StepDescription::Typed(words) => Some((words.text, line.author_name)),
        _ => None,
    });
    typed.collect()
}

/// The history says what the text shows (D3119): the other's words, on a branch the author is not on, have no line;
/// merged, they have one, under the other's name once their presence came.
#[test]
fn the_history_has_the_others_words_once_their_branch_is_merged_and_not_before() {
    let ben = |name: Option<&str>| ("!".to_owned(), name.map(str::to_owned));
    let mut pair = apart("history-both");
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    let ana = (" red".to_owned(), Some("Ana".to_owned()));
    assert_eq!(typed_lines(&mut pair, Who::Ana), [ana], "Ben's branch is not hers");

    let mut pair = apart("history-only-ben");
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    assert_eq!(typed_lines(&mut pair, Who::Ana), [ben(None)]);
    pair.share_presence();
    assert_eq!(typed_lines(&mut pair, Who::Ana), [ben(Some("Ben"))]);
    assert_eq!(typed_lines(&mut pair, Who::Ben), [ben(Some("Ben"))]);
}

/// The name noted as someone wrote apart stays in their lines after a restart, before their presence comes again.
#[test]
fn the_history_names_someone_who_wrote_apart_after_a_restart() {
    let mut pair = Pair::met("history-noted", &["The brown dog"]);
    pair.types_after(Who::Ben, "The", " big");
    pair.unlink();
    pair.grace_over(Who::Ana);
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    pair.link();
    pair.share_presence();
    pair.kill_and_start_again(Who::Ana);
    let named = |text: &str, name: &str| (text.to_owned(), Some(name.to_owned()));
    assert_eq!(
        typed_lines(&mut pair, Who::Ana),
        [named(" big", "Ben"), named(" red", "Ana")]
    );
}
