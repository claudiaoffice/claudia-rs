//! Devices that meet while nobody has signed in on one of them (D3188, D3207): after every start they are connected before
//! anybody could. Nothing is made there until then, and then the meeting ends as if she had been there.

use claudia_server::Error;
use claudia_server::host::{EditRefusal, Have, HostOutput, KnownBranches, RequestToken, TextEdit, WindowEvent};
use claudia_server::program::{AuthorPlace, PlaceBranch};

use crate::pair::{Pair, SOMEBODY, Who};

const DOG: &str = "The quick brown fox jumps over the lazy dog";

/// Ana and Ben, who met before, each apart.
fn apart(test: &str) -> Pair {
    let mut pair = Pair::met(test, &[DOG]);
    pair.grace_over(Who::Ana);
    pair.grace_over(Who::Ben);
    pair
}

/// The branches Ana's window lists as others', with who wrote on them.
fn listed(pair: &mut Pair) -> Vec<Option<String>> {
    let others = pair.ana.host().branches().others;
    others.into_iter().map(|other| other.author_name).collect()
}

/// Must not break: E18.14. The key risk of the locked state: both wrote while apart, the devices meet before Ana signs in,
/// and her words are mixed with Ben's unasked, or lost.
#[test]
fn must_not_break_both_wrote_apart_and_the_devices_met_before_ana_signed_in() {
    let mut pair = apart("locked-both");
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    pair.start_again_locked(Who::Ana);
    pair.link();
    assert!(matches!(pair.ben.place().branch, PlaceBranch::Kept { .. }));
    pair.signs_in(Who::Ana);
    assert!(matches!(pair.ana.place().branch, PlaceBranch::Kept { .. }));
    assert_eq!(pair.ana.place().apart, None);
    assert_eq!(pair.text(Who::Ana), "The quick brown red fox jumps over the lazy dog");
    assert_eq!(pair.text(Who::Ben), "The quick brown fox jumps over the lazy dog!");
    assert_eq!(listed(&mut pair).len(), 1, "she is told of Ben's");
}

/// The same when she quits without signing in, and the devices, which have everything of each other then, meet again.
#[test]
fn both_wrote_apart_and_the_devices_met_once_before_the_start_in_which_ana_signs_in() {
    let mut pair = apart("locked-twice");
    pair.types_after(Who::Ana, "brown", " red");
    pair.types_after(Who::Ben, "dog", "!");
    pair.start_again_locked(Who::Ana);
    pair.link();
    pair.unlink();
    pair.start_again_locked(Who::Ana);
    pair.link();
    pair.signs_in(Who::Ana);
    assert!(matches!(pair.ana.place().branch, PlaceBranch::Kept { .. }));
    assert_eq!(listed(&mut pair).len(), 1);
}

#[test]
fn what_only_ana_wrote_apart_is_merged_as_she_signs_in() {
    let mut pair = apart("locked-ana");
    pair.types_after(Who::Ana, "brown", " red");
    pair.start_again_locked(Who::Ana);
    pair.link();
    assert_eq!(pair.text(Who::Ben), DOG, "nobody merges for her");
    pair.signs_in(Who::Ana);
    assert_eq!(pair.ana.place(), AuthorPlace::default());
    for who in [Who::Ana, Who::Ben] {
        assert_eq!(pair.text(who), "The quick brown red fox jumps over the lazy dog");
    }
}

/// Ben alone wrote: Ana, who signs in with no device connected, reads it, and writes on it apart. That he wrote before she
/// did keeps nothing from being merged when they meet.
#[test]
fn what_ben_wrote_before_ana_signed_in_is_what_she_goes_on_from() {
    let mut pair = apart("locked-ben");
    pair.types_after(Who::Ben, "dog", "!");
    pair.start_again_locked(Who::Ana);
    pair.link();
    pair.unlink();
    pair.grace_over(Who::Ben);
    pair.signs_in(Who::Ana);
    assert_eq!(pair.text(Who::Ana), "The quick brown fox jumps over the lazy dog!");
    pair.types_after(Who::Ana, "brown", " red");
    pair.link();
    for who in [Who::Ana, Who::Ben] {
        assert_eq!(pair.text(who), "The quick brown red fox jumps over the lazy dog!");
    }
}

/// A locked document takes in and gives what it has, and says nothing of its own: nobody is in it, and it doesn't go apart.
#[test]
fn a_locked_document_passes_on_and_makes_nothing() {
    let mut pair = Pair::met("locked-nothing", &[DOG]);
    pair.start_again_locked(Who::Ana);
    assert!(!pair.ana.host().waits_to_go_apart());
    assert_eq!(pair.ana.host().deadline(), None);
    pair.link();
    let now = pair.time();
    let key = pair.ana.host().attach_connection(SOMEBODY, now).0;
    assert_eq!(pair.ana.host().subscribe_places(key, now), [], "no presence");
    assert_eq!(pair.ana.host().attach(now), None, "no window");
    pair.types_after(Who::Ben, "dog", "!");
    let (steps, bens) = (pair.ana.host().have().steps, pair.ben.host().have().steps);
    assert_eq!(steps, bens);
    // Those known are from the time they met before, hers among them, passed on by Ben.
    let hold_everything = |pair: &mut Pair| {
        let (_, all) = pair.ana.host().lock_catch_up(&Have::default()).unwrap();
        all.iter().filter(|one| one.steps == bens).count()
    };
    assert_eq!(hold_everything(&mut pair), 0);
    pair.signs_in(Who::Ana);
    assert_eq!(hold_everything(&mut pair), 1);
}

/// A window that was there before the document was locked, and asks all the same, gets nothing and changes nothing.
#[test]
fn a_locked_document_tells_a_window_nothing_and_takes_nothing_from_it() {
    let mut pair = Pair::met("locked-window", &[DOG]);
    pair.start_again_locked(Who::Ana);
    let (window, now) = (pair.ana.window, pair.time());
    let host = pair.ana.host();
    let steps = host.version_vector().clone();
    let edit = TextEdit {
        after: None,
        remove: None,
        text: "Oh ".to_owned(),
    };
    let edited = host.replace_text(window, RequestToken("1".to_owned()), edit, now);
    assert!(matches!(edited, (Err(EditRefusal::DocumentClosing), _)), "{edited:?}");
    assert_eq!(host.shown_text_now(window, now), (None, HostOutput::default()));
    let nothing = [
        host.look(window, None, now),
        host.undo(window, now),
        host.detach(window, now),
        host.device_apart(now),
    ];
    assert_eq!(nothing, [(); 4].map(|()| HostOutput::default()));
    assert_eq!(host.branches(), KnownBranches::default());
    assert_eq!(host.listed_people(), []);
    assert_eq!((host.version_vector(), host.is_apart()), (&steps, false));
}

/// Only a user of the document unlocks it.
#[test]
fn a_document_stays_locked_for_who_is_none_of_its_people() {
    let mut pair = Pair::met("locked-nobody", &[DOG]);
    pair.start_again_locked(Who::Ana);
    let now = pair.time();
    let (ben, anas) = (crate::signed_in::author_called("Ben"), crate::signed_in::only("Ana"));
    let refused = pair.ana.host().unlock(ben, anas, now);
    assert!(matches!(refused, Err(Error::WrongNameOrPassword)), "{refused:?}");
    assert_eq!(pair.ana.host().user(), None);
}

/// A device that met another and could not keep it would type on into main after a kill, and never go apart: the document
/// closes, as when its store fails (D3093).
#[test]
fn a_meeting_that_cannot_be_kept_closes_the_document() {
    let mut pair = Pair::new("locked-met-blocked", &[DOG]);
    pair.ana.block_met();
    pair.link();
    assert!(pair.ana.host().store_failed());
}

/// D3226, D3228: Ben's file is a copy made while somebody typed, and he meets Ana before he signs in. Once he does, also
/// after another start, the claim in the copy holds nobody up, and he is told that Ana wrote too.
#[test]
fn what_the_first_meeting_of_a_copy_leaves_to_do_waits_until_ben_signs_in() {
    for again in [false, true] {
        let mut pair = Pair::copied_while_someone_typed(&format!("locked-copy-{again}"), &[DOG], "brown", " red");
        pair.start_again_locked(Who::Ben);
        pair.link();
        let met = pair.ben.met();
        assert!(met.has_met && !met.came_as_a_file);
        assert_eq!(
            met.let_go_up_to.lasts().count(),
            1,
            "which are claims nobody released is not known: {met:?}"
        );
        if again {
            pair.unlink();
            pair.start_again_locked(Who::Ben);
        }
        pair.signs_in(Who::Ben);
        assert_eq!(pair.ben.met().to_let_go, []);
        // Were the claim still there, his typing in the words it holds would be refused.
        pair.types_after(Who::Ben, "brown", " big");
    }
}

/// Ana wrote on main and never met anybody; Ben wrote in a copy of her file. They meet while her document is locked.
#[test]
fn that_ben_wrote_in_a_copy_is_told_once_ana_signs_in() {
    let mut pair = Pair::new("locked-copy-both", &[DOG]);
    pair.ben_copies_anas_file();
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ben, "dog", "!");
    pair.types_after(Who::Ana, "brown", " red");
    pair.start_again_locked(Who::Ana);
    pair.link();
    pair.unlink();
    let met = pair.ana.met();
    assert_eq!(
        (met.also_wrote, met.unjudged.len()),
        (None, 1),
        "what came is not read yet"
    );
    pair.start_again_locked(Who::Ana);
    pair.signs_in(Who::Ana);
    assert_eq!(pair.ana.met().also_wrote, None);
    assert_eq!(listed(&mut pair).len(), 1);
    assert_eq!(pair.text(Who::Ana), "The quick brown red fox jumps over the lazy dog");
}

/// Ben signs in on Ana's device after her crash: her unfinished words are not his, and wait for her.
#[test]
fn must_not_break_unfinished_typing_waits_for_whose_it_is() {
    let mut pair = Pair::new("locked-whose", &[DOG]);
    pair.types_live(Who::Ana, "brown", " red");
    pair.kill_and_start_again_as(Who::Ana, "Ben");
    assert_eq!(pair.text(Who::Ana), DOG);
    let lines = pair.ana.host().history_lines(10);
    assert!(
        lines.iter().all(|line| line.author_name.as_deref() != Some("Ben")),
        "{lines:?}"
    );
    pair.kill_and_start_again_as(Who::Ana, "Ana");
    assert_eq!(pair.text(Who::Ana), "The quick brown red fox jumps over the lazy dog");
    let told = pair.ana.take_told();
    assert!(
        !told
            .iter()
            .any(|event| matches!(event, WindowEvent::OtherWroteApart(_)))
    );
}
