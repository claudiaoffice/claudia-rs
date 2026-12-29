//! A copy of the document's file made while someone was typing (Taiga #1211, D3228): the claim that came in the copy is let go
//! once the device met another, unless who typed is there, so that what its author wrote in those words shows everywhere.

use claudia_server::host::{EditRefusal, RequestToken, TextEdit, WindowEvent};

use crate::pair::{Pair, Who};

const TEXT: &str = "The quick brown fox jumps over the lazy dog";

/// The words Ben writes where someone was typing, and what the text reads then.
const BENS: &str = "The quick brown red fox jumps over the lazy dog";

/// Must not break: E18.13. The key risk of a copy: words someone held when it was made stay theirs for good, and what Ben
/// writes there is hidden, at once or as he meets another device.
#[test]
fn must_not_break_what_ben_writes_where_someone_was_typing_in_his_copy_shows_on_every_device() {
    // Soon after the copy the claim refuses the merge; later it only hides it (D3065).
    for (test, later) in [("copied-soon", 0), ("copied-later", 1000)] {
        let mut pair = Pair::copied_while_someone_typed(test, &[TEXT], "quick", " and very");
        pair.now += later;
        assert_eq!(pair.text(Who::Ben), TEXT, "the words not finished are not in the copy");
        pair.grace_over(Who::Ben);
        pair.types_after(Who::Ben, "brown", " red");
        assert_eq!(pair.text(Who::Ben), BENS);
        pair.kill_and_start_again(Who::Ben);
        assert_eq!(pair.text(Who::Ben), BENS, "also after he opens it again");
        pair.link();
        assert_eq!(pair.text(Who::Ben), BENS, "after he met Ana, {later} s later");
        assert_eq!(pair.text(Who::Ana), BENS);
        assert_eq!(pair.ana.host().main_fingerprint().unwrap().pending.len(), 0);
        assert_eq!(
            pair.ana.host().main_fingerprint().unwrap(),
            pair.ben.host().main_fingerprint().unwrap()
        );
        // And nothing is held any more.
        pair.types_after(Who::Ana, "quick", " slow");
        assert!(pair.text(Who::Ben).starts_with("The quick slow brown red"));
    }
}

/// The claim of someone who is there, typing, holds as in any document (D3065).
#[test]
fn words_someone_present_is_typing_in_stay_theirs_as_the_devices_meet() {
    let mut pair = Pair::new("copied-present", &[TEXT]);
    pair.types_live(Who::Ana, "brown", " red");
    pair.ben_copies_anas_file();
    pair.link_until_caught_up();
    pair.share_presence();
    pair.caught_up_received(Who::Ben);
    pair.caught_up_received(Who::Ana);
    assert!(matches!(
        tries_after(&mut pair, "quick"),
        Err(EditRefusal::Locked { .. })
    ));
    // Her session goes on, and its words come when it ends.
    pair.tick(3);
    assert_eq!(pair.text(Who::Ben), BENS);
    assert!(tries_after(&mut pair, "quick").is_ok());
}

/// Only claims the copy came with are let go: one the first meeting brings may be of someone who types on, on a device not
/// connected yet. After the first meeting, a claim is let go by who made it, as in any document.
#[test]
fn a_claim_that_came_from_another_device_is_not_let_go() {
    let mut pair = Pair::new("copied-brought", &[TEXT]);
    pair.ben_copies_anas_file();
    pair.types_live(Who::Ana, "brown", " red");
    // Ana's presence does not come: to Ben, her claim is one of somebody not there.
    pair.link();
    assert!(matches!(
        tries_after(&mut pair, "quick"),
        Err(EditRefusal::Locked { .. })
    ));
    pair.unlink();
    pair.link();
    assert!(matches!(
        tries_after(&mut pair, "quick"),
        Err(EditRefusal::Locked { .. })
    ));
}

/// Nor by a second connection, which attaches once the first has brought that claim, and is caught up first (Taiga #1247).
#[test]
fn a_claim_the_first_of_two_connections_brought_is_not_let_go() {
    let mut pair = Pair::new("copied-brought-first", &[TEXT]);
    pair.ben_copies_anas_file();
    pair.types_live(Who::Ana, "brown", " red");
    pair.link_until_caught_up();
    let anas = pair.ana.host().have();
    let second = pair.attach_another(Who::Ben, anas);
    pair.caught_up_on(Who::Ben, second);
    pair.caught_up_received(Who::Ben);
    assert!(matches!(
        tries_after(&mut pair, "quick"),
        Err(EditRefusal::Locked { .. })
    ));
}

/// In a document that did not come as a file, a claim of somebody who is not there holds as the devices meet: they may type on.
#[test]
fn a_claim_in_a_document_that_did_not_come_as_a_file_is_not_let_go() {
    let mut pair = Pair::copied_while_someone_typed("copied-not", &[TEXT], "quick", " and very");
    pair.ben
        .write_met("format = 1\nhas_met = true\ncame_as_a_file = false\n");
    pair.kill_and_start_again(Who::Ben);
    assert!(!pair.ben.met().came_as_a_file);
    pair.link();
    let tried = tries_after(&mut pair, "quick");
    assert!(matches!(tried, Err(EditRefusal::Locked { .. })), "{tried:?}");
}

/// Nor when the connection that brought it broke before it was caught up, or was closed as the second of two (D3161): in a copy,
/// and where the author's own backup was put back in a document that had met nobody, which stays one that met nobody (D3228).
#[test]
fn a_claim_that_a_broken_connection_brought_is_not_let_go() {
    for (test, has_met) in [("copied-broken", true), ("copied-broken-backup", false)] {
        let mut pair = Pair::new(test, &[TEXT]);
        pair.ben_copies_anas_file();
        pair.ben
            .write_met(&format!("format = 1\nhas_met = {has_met}\ncame_as_a_file = true\n"));
        pair.kill_and_start_again(Who::Ben);
        pair.types_live(Who::Ana, "brown", " red");
        pair.link_until_caught_up();
        pair.unlink();
        pair.link();
        assert!(!pair.ben.met().came_as_a_file);
        let tried = tries_after(&mut pair, "quick");
        assert!(matches!(tried, Err(EditRefusal::Locked { .. })), "{test}: {tried:?}");
    }
}

/// Someone whose claim was let go while they typed loses no word: their session ends, and they type on in a new one.
#[test]
fn who_typed_on_elsewhere_loses_no_word_when_their_claim_is_let_go() {
    let mut pair = Pair::new("copied-typed-on", &[TEXT]);
    pair.types_live(Who::Ana, "brown", " red");
    pair.ben_copies_anas_file();
    // As if Ana's device were reached only through another that did not pass her presence on yet.
    pair.link();
    assert_eq!(pair.text(Who::Ana), BENS);
    assert_eq!(pair.text(Who::Ben), BENS);
    pair.types_after(Who::Ana, "red", " or grey");
    assert_eq!(
        pair.text(Who::Ben),
        "The quick brown red or grey fox jumps over the lazy dog"
    );
}

/// Ana, whose document met no device before, is told as Ben is when both wrote in their copies: she was never apart, and
/// would not learn of his work otherwise.
#[test]
fn both_are_told_when_both_wrote_in_their_copies_also_who_never_met_another() {
    let mut pair = Pair::new("copied-both", &[TEXT]);
    pair.ben_copies_anas_file();
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ben, "brown", " red");
    pair.types_after(Who::Ana, "lazy", " old");
    pair.ana.take_told();
    pair.ben.take_told();
    pair.link();
    for who in [Who::Ana, Who::Ben] {
        let told = pair.side(who).take_told();
        let notes = told
            .iter()
            .filter(|event| matches!(event, WindowEvent::OtherWroteApart(_)));
        assert_eq!(notes.count(), 1, "{who:?} was told {told:?}");
    }
    let anas = "The quick brown fox jumps over the lazy old dog";
    assert_eq!(
        (pair.text(Who::Ana), pair.text(Who::Ben)),
        (anas.to_owned(), BENS.to_owned())
    );
    // Told once: at the next meeting she knows.
    pair.unlink();
    pair.link();
    assert_eq!(pair.ana.place().others.len(), 1);
}

/// Only Ben wrote, in his copy: his words arrive at Ana's, whose document met no device before, and neither is told of a
/// branch.
#[test]
fn neither_is_told_when_only_ben_wrote_in_his_copy() {
    let mut pair = Pair::new("copied-one", &[TEXT]);
    pair.ben_copies_anas_file();
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ben, "brown", " red");
    pair.link();
    for who in [Who::Ana, Who::Ben] {
        assert_eq!(pair.side(who).place().others, []);
        assert_eq!(pair.text(who), BENS);
    }
}

/// Ben types in his copy at once, on main, and another device connects before his counts itself apart: his own claim is none
/// of those that came with the file, and his typing goes on.
#[test]
fn ben_types_on_as_the_devices_meet() {
    let mut pair = Pair::new("copied-own", &[TEXT]);
    pair.ben_copies_anas_file();
    pair.types_live(Who::Ben, "brown", " red");
    pair.link();
    assert!(
        !pair
            .ben
            .told
            .iter()
            .any(|event| matches!(event, WindowEvent::Named { .. }))
    );
    pair.tick(3);
    assert!(
        pair.ben
            .told
            .iter()
            .any(|event| matches!(event, WindowEvent::Named { .. }))
    );
    assert_eq!(pair.text(Who::Ana), BENS);
}

/// Ben types a letter right after `words`: whether his device takes it.
fn tries_after(pair: &mut Pair, words: &str) -> Result<(), EditRefusal> {
    let now = pair.time();
    let after = pair.ben.after(words, now);
    let window = pair.ben.window;
    let edit = TextEdit {
        after: Some(after),
        remove: None,
        text: "!".to_owned(),
    };
    let (done, _) = pair
        .ben
        .host()
        .replace_text(window, RequestToken("2".to_owned()), edit, now);
    done.map(|_| ())
}
