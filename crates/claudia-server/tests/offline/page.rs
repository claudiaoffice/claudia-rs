//! The page on two devices (E18.10): connected, apart, and when somebody sends what is no page. It is main's wherever its
//! user works, so that everybody prints the same pages (D3287).
#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use claudia_core::replication::{
    AllowAll, AuthorId, Key, OpeningId, Primitive, Primitives, Registers, Replica, Step, Value,
};
use claudia_exchange::{PageMargins, PageOrientation, PageSetup};
use claudia_server::host::{LineDescription, WindowEvent};
use claudia_server::program::PlaceBranch;

use crate::pair::{MAIN, Pair, Who, document};

const BOTH: [Who; 2] = [Who::Ana, Who::Ben];

fn page(width: u32, height: u32) -> PageSetup {
    PageSetup::new(width, height, PageOrientation::Portrait, PageMargins::default(), false).unwrap()
}

fn a5() -> PageSetup {
    page(419_528, 595_276)
}

fn letter() -> PageSetup {
    page(612_000, 792_000)
}

/// Both devices met, the link gone, and both apart.
fn apart(test: &str) -> Pair {
    let mut pair = Pair::met(test, &["Dear Ben"]);
    pair.grace_over(Who::Ana);
    pair.grace_over(Who::Ben);
    pair.ana.take_told();
    pair.ben.take_told();
    pair
}

fn pages(pair: &mut Pair) -> [PageSetup; 2] {
    BOTH.map(|who| pair.side(who).host().page())
}

/// Who changed the page, as the history of `who` says.
fn page_lines(pair: &mut Pair, who: Who) -> Vec<Option<String>> {
    let lines = pair.side(who).host().history_lines(100).into_iter();
    let page = lines.filter(|line| line.description == LineDescription::ChangedPage);
    page.map(|line| line.author_name).collect()
}

/// The pages the window of `who` was told since it was last asked.
fn pages_told(pair: &mut Pair, who: Who) -> Vec<PageSetup> {
    let told = pair.side(who).take_told().into_iter();
    told.filter_map(|event| match event {
        WindowEvent::Page(page) => Some(page),
        _ => None,
    })
    .collect()
}

#[test]
fn a_page_chosen_on_one_device_is_the_page_on_the_other_at_once_and_its_history_says_who() {
    let mut pair = Pair::new("page-connected", &["Dear Ben"]);
    pair.link();
    pair.sets_page(Who::Ana, &a5());
    assert_eq!(pages(&mut pair), [a5(), a5()]);
    for who in BOTH {
        assert_eq!(pages_told(&mut pair, who), [a5()], "{who:?}");
        assert_eq!(page_lines(&mut pair, who), [Some("Ana".to_owned())], "{who:?}");
    }
}

/// Must not break: E18.10. The key risk of a page for everybody: Ana and Ben choose one apart, and go on printing different
/// pages when they are together again.
#[test]
fn must_not_break_two_pages_chosen_apart_end_as_one_on_both_devices() {
    let mut pair = apart("page-both");
    pair.sets_page(Who::Ana, &a5());
    pair.sets_page(Who::Ben, &letter());
    assert_eq!(pages(&mut pair), [a5(), letter()], "each has their own until they meet");
    pair.link();
    let [anas, bens] = pages(&mut pair);
    assert_eq!(anas, bens);
    assert!([a5(), letter()].contains(&anas));
    for who in BOTH {
        let mut lines = page_lines(&mut pair, who);
        lines.sort();
        assert_eq!(lines, [Some("Ana".to_owned()), Some("Ben".to_owned())], "{who:?}");
        let side = pair.side(who);
        assert_eq!(side.place().branch, PlaceBranch::Main, "nobody's text is kept apart");
        let told = side.take_told();
        assert!(
            !told
                .iter()
                .any(|event| matches!(event, WindowEvent::OtherWroteApart(_))),
            "{told:?}"
        );
    }
}

/// A page chosen apart is on main, and the first letter typed apart still starts the offline branch.
#[test]
fn a_page_chosen_apart_does_not_keep_what_is_typed_apart_from_being_merged() {
    let mut pair = apart("page-then-words");
    pair.sets_page(Who::Ana, &a5());
    assert_eq!(page_lines(&mut pair, Who::Ana), [Some("Ana".to_owned())]);
    pair.types_after(Who::Ana, "Dear", " old");
    pair.kill_and_start_again(Who::Ana);
    pair.types_after(Who::Ana, "old", " friend");
    pair.link();
    assert_eq!(pages(&mut pair), [a5(), a5()]);
    for who in BOTH {
        assert_eq!(pair.text(who), "Dear old friend Ben", "{who:?}");
        assert_eq!(page_lines(&mut pair, who), [Some("Ana".to_owned())], "{who:?}");
    }
}

/// Both wrote apart, so that each stays on a branch of their own, where neither sees the other's words: the page and its
/// line reach both all the same.
#[test]
fn people_on_branches_of_their_own_share_the_page() {
    let mut pair = apart("page-kept");
    pair.types_after(Who::Ana, "Dear", " old");
    pair.types_after(Who::Ben, "Ben", "!");
    pair.link();
    assert!(
        BOTH.iter()
            .all(|&who| pair.side(who).place().branch != PlaceBranch::Main)
    );
    pair.sets_page(Who::Ana, &a5());
    assert_eq!(pages(&mut pair), [a5(), a5()]);
    pair.sets_page(Who::Ben, &letter());
    assert_eq!(pages(&mut pair), [letter(), letter()]);
    let who_changed_it = [Some("Ana".to_owned()), Some("Ben".to_owned())];
    for who in BOTH {
        assert_eq!(page_lines(&mut pair, who), who_changed_it, "{who:?}");
    }
    pair.kill_and_start_again(Who::Ana);
    assert_eq!(page_lines(&mut pair, Who::Ana), who_changed_it, "after a restart too");
    assert_eq!(pair.text(Who::Ana), "Dear old Ben");
    assert_eq!(pair.text(Who::Ben), "Dear Ben!");
}

/// As D3207 has it, any step counts as having written, a page too. It loses nothing, but keeps words apart that could be
/// merged: `doc/open-points.md`, "A page changed apart".
#[test]
fn a_page_changed_apart_counts_as_having_written_there() {
    let mut pair = apart("page-counts");
    pair.sets_page(Who::Ana, &a5());
    pair.types_after(Who::Ben, "Ben", "!");
    pair.link();
    assert_eq!(pages(&mut pair), [a5(), a5()]);
    assert!(matches!(pair.ben.place().branch, PlaceBranch::Kept { .. }));
    assert_eq!(pair.text(Who::Ben), "Dear Ben!");
    assert_eq!(pair.text(Who::Ana), "Dear Ben");
}

/// Only the page goes past the branches: what somebody types on main has no line for those who don't see it.
#[test]
fn words_on_main_have_no_line_on_a_branch_that_lacks_them() {
    let mut pair = apart("page-only");
    pair.types_after(Who::Ana, "Dear", " old");
    pair.types_after(Who::Ben, "Ben", "!");
    pair.link();
    let before = pair.ana.host().history_lines(100).len();
    let typed = Primitive::Insert {
        sequence: Key::of_document("body"),
        after: Some(MAIN),
        text: "Oh. ".to_owned(),
    };
    pair.comes_to_both(&on_main(|_| typed));
    assert_eq!(pair.text(Who::Ana), "Dear old Ben");
    assert_eq!(pair.ana.host().history_lines(100).len(), before);
}

/// A step on main of somebody who may write, on a third device, that does what `lower` says.
fn on_main(lower: impl FnOnce(&Registers) -> Primitive) -> Step<Primitives> {
    let mut third = Replica::new(OpeningId::from_random(0x3a11));
    for step in document(&["Dear Ben"]).history().steps() {
        third.receive(step.clone(), &AllowAll).unwrap();
    }
    let primitives = Primitives(vec![lower(third.content().registers())]);
    let step = third.make(AuthorId(5), 100, primitives, &AllowAll);
    step.unwrap().clone()
}

/// A step of a changed claudia that sets the page to `value`.
fn no_page(value: Value) -> Step<Primitives> {
    on_main(|registers| registers.setting(Key::of_document("page"), Some(value)))
}

#[test]
fn what_is_no_page_harms_neither_device_and_the_next_page_replaces_it() {
    let tiny = r#"{"short_side":1,"long_side":1,"orientation":"portrait","margins":{"top":0,"right":0,"bottom":0,"left":0},"page_numbers":false}"#;
    for (number, value) in [Value::Bytes(tiny.as_bytes().to_vec()), Value::Integer(-1)]
        .into_iter()
        .enumerate()
    {
        let mut pair = Pair::new(&format!("no-page-{number}"), &["Dear Ben"]);
        pair.link();
        pair.comes_to_both(&no_page(value));
        assert_eq!(pages(&mut pair), [PageSetup::default(); 2]);
        assert_eq!(pages_told(&mut pair, Who::Ana), [], "it reads as before");
        pair.types_after(Who::Ana, "Dear", " old");
        pair.sets_page(Who::Ben, &a5());
        assert_eq!(pages(&mut pair), [a5(), a5()]);
        assert_eq!(pair.text(Who::Ben), "Dear old Ben");
    }
}

/// While a document is locked nobody is told its page, and who signs in next finds what came meanwhile.
#[test]
fn a_page_that_came_while_the_document_was_locked_is_there_after_signing_in() {
    let mut pair = Pair::new("page-locked", &["Dear Ben"]);
    pair.link();
    pair.locks(Who::Ben);
    pair.sets_page(Who::Ana, &a5());
    assert_eq!(pair.ben.host().page(), PageSetup::default());
    pair.signs_in(Who::Ben);
    assert_eq!(pages(&mut pair), [a5(), a5()]);
    assert_eq!(pages_told(&mut pair, Who::Ben), []);
}
