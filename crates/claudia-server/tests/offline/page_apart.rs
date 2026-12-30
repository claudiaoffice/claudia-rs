//! Who only changed the page while apart has not written (D3207, as amended on 2026-12-30): what the other wrote goes into the
//! text that both have, by itself. Whoever wrote too stays on a branch of their own, as without a page.
#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, Key, OpeningId, Primitive, Primitives, Registers, Replica, Step, Value,
};
use claudia_exchange::{PageMargins, PageOrientation, PageSetup};
use claudia_server::host::{Have, LineDescription, WindowEvent};
use claudia_server::program::{AuthorPlace, PlaceBranch};
use proptest::collection::vec;
use proptest::prelude::*;

use crate::pair::{MAIN, Pair, Who, document};

const TEXT: &str = "The quick brown fox jumps over the lazy dog";
const ANAS: &str = "The quick brown red fox jumps over the lazy dog";
const BENS: &str = "The quick brown fox jumps over the lazy old dog";
const BOTH: [Who; 2] = [Who::Ana, Who::Ben];

/// How the devices meet that were apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Meets {
    /// Both signed in.
    SignedIn,
    /// Both signed in, each killed and started again before.
    AfterAKill,
    /// In a start in which this one never signs in, who does so in the next one.
    Without(Who),
    /// As [`Meets::Without`], neither of the two.
    WithoutBoth,
    /// Over a connection that goes once the steps came, before it is caught up, and then over another.
    TheSecondTime,
}

const WAYS: [Meets; 6] = [
    Meets::SignedIn,
    Meets::AfterAKill,
    Meets::Without(Who::Ana),
    Meets::Without(Who::Ben),
    Meets::WithoutBoth,
    Meets::TheSecondTime,
];

/// The devices that were apart meet as `how` says, and both are signed in and connected then.
fn meet(pair: &mut Pair, how: Meets) {
    let absent = match how {
        Meets::Without(who) => vec![who],
        Meets::WithoutBoth => BOTH.to_vec(),
        Meets::AfterAKill => {
            for who in BOTH {
                pair.kill_and_start_again(who);
            }
            Vec::new()
        }
        Meets::TheSecondTime => {
            pair.link_until_caught_up();
            pair.unlink();
            Vec::new()
        }
        Meets::SignedIn => Vec::new(),
    };
    if !absent.is_empty() {
        for &who in &absent {
            pair.start_again_locked(who);
        }
        pair.link();
        pair.unlink();
        for &who in &absent {
            pair.start_again_locked(who);
            pair.signs_in(who);
        }
    }
    pair.link();
}

fn page(width: u32, height: u32) -> PageSetup {
    PageSetup::new(width, height, PageOrientation::Portrait, PageMargins::default(), false).unwrap()
}

fn a5() -> PageSetup {
    page(419_528, 595_276)
}

fn letter() -> PageSetup {
    page(612_000, 792_000)
}

fn other(who: Who) -> Who {
    match who {
        Who::Ana => Who::Ben,
        Who::Ben => Who::Ana,
    }
}

/// `who` types what is theirs.
fn types(pair: &mut Pair, who: Who) {
    match who {
        Who::Ana => pair.types_after(who, "brown", " red"),
        Who::Ben => pair.types_after(who, "lazy", " old"),
    }
}

/// The document with what only `who` typed.
fn typed_by(who: Who) -> &'static str {
    match who {
        Who::Ana => ANAS,
        Who::Ben => BENS,
    }
}

fn both_go_apart(pair: &mut Pair) {
    for who in BOTH {
        pair.grace_over(who);
    }
}

/// Both devices met before, and are apart.
fn apart(test: &str) -> Pair {
    let mut pair = Pair::met(test, &[TEXT]);
    both_go_apart(&mut pair);
    pair
}

/// The branches of others that `who`'s window lists, and whether it was told of one.
fn told_of_others(pair: &mut Pair, who: Who) -> (usize, bool) {
    let side = pair.side(who);
    let told = side.take_told();
    let told = told
        .iter()
        .any(|event| matches!(event, WindowEvent::OtherWroteApart(_)));
    (side.host().branches().others.len(), told)
}

/// Both have `text` and `page` on main, and no branch is left over nor anybody told of one.
fn assert_one_text(pair: &mut Pair, text: &str, page: &PageSetup, case: &str) {
    for who in BOTH {
        assert_eq!(pair.text(who), text, "{case}, {who:?}");
        assert_eq!(pair.side(who).host().page(), *page, "{case}, {who:?}");
        assert_eq!(pair.side(who).place(), AuthorPlace::default(), "{case}, {who:?}");
        assert_eq!(told_of_others(pair, who), (0, false), "{case}, {who:?}");
    }
}

/// Each stays on their branch with their own text, and has the other's in the list.
fn assert_texts_apart(pair: &mut Pair, page: &PageSetup, case: &str) {
    for who in BOTH {
        assert_eq!(pair.text(who), typed_by(who), "{case}, {who:?}");
        assert_eq!(pair.side(who).host().page(), *page, "{case}, {who:?}");
        let branch = pair.side(who).place().branch;
        assert!(
            matches!(branch, PlaceBranch::Kept { .. }),
            "{case}, {who:?}: {branch:?}"
        );
        assert_eq!(told_of_others(pair, who).0, 1, "{case}, {who:?}");
    }
}

/// The histories of both say that each of `names` changed the page, once.
fn assert_history_says(pair: &mut Pair, names: &[&str], case: &str) {
    for who in BOTH {
        let lines = pair.side(who).host().history_lines(100).into_iter();
        let pages = lines.filter(|line| line.description == LineDescription::ChangedPage);
        let mut who_changed_it: Vec<String> = pages.filter_map(|line| line.author_name).collect();
        who_changed_it.sort();
        assert_eq!(who_changed_it, names, "{case}, {who:?}");
    }
}

fn name(who: Who) -> &'static str {
    match who {
        Who::Ana => "Ana",
        Who::Ben => "Ben",
    }
}

/// Must not break: E18.10. Changing the paper while apart would keep the other's words on a branch of their own, which nobody
/// can merge yet, though nobody else wrote a word.
#[test]
fn must_not_break_who_only_changed_the_page_apart_gets_the_words_of_the_other() {
    for pages in BOTH {
        for how in WAYS {
            for page_first in [true, false] {
                let case = format!("page-only-{pages:?}-{how:?}-{page_first}");
                let mut pair = apart(&case);
                if page_first {
                    pair.sets_page(pages, &a5());
                }
                types(&mut pair, other(pages));
                if !page_first {
                    pair.sets_page(pages, &a5());
                }
                meet(&mut pair, how);
                assert_one_text(&mut pair, typed_by(other(pages)), &a5(), &case);
                assert_history_says(&mut pair, &[name(pages)], &case);
            }
        }
    }
}

/// Must not break: E18.10. Who changed the page and typed has written: if the page hid that, two texts would be merged unasked.
#[test]
fn must_not_break_who_changed_the_page_and_typed_has_written() {
    for pages in BOTH {
        for how in WAYS {
            for page_first in [true, false] {
                let case = format!("page-and-words-{pages:?}-{how:?}-{page_first}");
                let mut pair = apart(&case);
                if page_first {
                    pair.sets_page(pages, &a5());
                }
                types(&mut pair, pages);
                if !page_first {
                    pair.sets_page(pages, &a5());
                }
                types(&mut pair, other(pages));
                meet(&mut pair, how);
                assert_texts_apart(&mut pair, &a5(), &case);
                assert_history_says(&mut pair, &[name(pages)], &case);
            }
        }
    }
}

#[test]
fn when_both_only_changed_the_page_one_page_is_everybodys_and_no_branch_is_left() {
    for later in BOTH {
        for how in WAYS {
            let case = format!("two-pages-{later:?}-{how:?}");
            let mut pair = apart(&case);
            pair.sets_page(other(later), &letter());
            pair.sets_page(later, &a5());
            meet(&mut pair, how);
            let page = pair.ana.host().page();
            assert!([a5(), letter()].contains(&page), "{case}: {page:?}");
            assert_one_text(&mut pair, TEXT, &page, &case);
            assert_history_says(&mut pair, &["Ana", "Ben"], &case);
        }
    }
}

/// Ana typed in the second before her device counted itself apart, so on main, and changed the page after that. Ben wrote apart:
/// she wrote too, so his branch stays and she is told of it, also when the first connection went before it was caught up.
#[test]
fn must_not_break_words_typed_before_the_page_still_count() {
    for how in [Meets::SignedIn, Meets::AfterAKill, Meets::TheSecondTime] {
        let case = format!("words-then-page-{how:?}");
        let mut pair = Pair::met(&case, &[TEXT]);
        types(&mut pair, Who::Ana);
        pair.sets_page(Who::Ana, &a5());
        both_go_apart(&mut pair);
        types(&mut pair, Who::Ben);
        meet(&mut pair, how);
        for who in BOTH {
            assert_eq!(pair.text(who), typed_by(who), "{case}");
            assert_eq!(told_of_others(&mut pair, who).0, 1, "{case}, {who:?}");
        }
    }
}

/// Only the page was changed in the second before the device counted itself apart, when what is done is on main too.
#[test]
fn a_page_changed_just_before_going_apart_is_not_writing_either() {
    for pages in BOTH {
        for how in WAYS {
            let case = format!("page-in-the-grace-{pages:?}-{how:?}");
            let mut pair = Pair::met(&case, &[TEXT]);
            pair.sets_page(pages, &a5());
            both_go_apart(&mut pair);
            types(&mut pair, other(pages));
            meet(&mut pair, how);
            assert_one_text(&mut pair, typed_by(other(pages)), &a5(), &case);
        }
    }
}

/// Ben opens a copy of Ana's file, and before the two devices ever meet one of them only changes the page while the other writes
/// (D3226).
#[test]
fn a_page_changed_in_a_copy_of_the_file_is_not_writing() {
    for pages in BOTH {
        for how in WAYS {
            let case = format!("page-in-a-copy-{pages:?}-{how:?}");
            let mut pair = Pair::new(&case, &[TEXT]);
            pair.ben_copies_anas_file();
            pair.grace_over(Who::Ben);
            pair.sets_page(pages, &a5());
            types(&mut pair, other(pages));
            meet(&mut pair, how);
            assert_one_text(&mut pair, typed_by(other(pages)), &a5(), &case);
            assert_history_says(&mut pair, &[name(pages)], &case);
        }
    }
}

/// Ana removed the last place that has the document (D3218), and went on alone. If one of the two only changed the page, nobody
/// is told that both texts are together, as there is only one.
#[test]
fn a_page_changed_while_no_place_was_left_is_not_writing() {
    for pages in BOTH {
        for how in WAYS {
            let case = format!("page-alone-{pages:?}-{how:?}");
            let mut pair = apart(&case);
            pair.no_place_left(Who::Ana);
            pair.sets_page(pages, &a5());
            types(&mut pair, other(pages));
            meet(&mut pair, how);
            assert_one_text(&mut pair, typed_by(other(pages)), &a5(), &case);
        }
    }
}

/// The page came from Ben while Ana was apart, over a connection that went, and she removes the last place then: nobody else wrote.
#[test]
fn a_page_that_came_before_the_last_place_was_removed_is_no_text_of_somebody_else() {
    let mut pair = apart("page-before-alone");
    types(&mut pair, Who::Ana);
    pair.sets_page(Who::Ben, &a5());
    pair.link_until_caught_up();
    pair.unlink();
    pair.no_place_left(Who::Ana);
    assert_eq!(pair.text(Who::Ana), ANAS);
    assert_eq!(told_of_others(&mut pair, Who::Ana), (0, false));
}

/// A step of somebody who may write, on a third device, that does what `lower` says: on main, or on a branch of its own.
fn made_elsewhere(on_main: bool, lower: impl FnOnce(&Registers) -> Vec<Primitive>) -> Step<Primitives> {
    let mut third = Replica::new(OpeningId::from_random(0x3a11));
    for step in document(&[TEXT]).history().steps() {
        third.receive(step.clone(), &AllowAll).unwrap();
    }
    let primitives = Primitives(lower(third.content().registers()));
    let branch = if on_main {
        Branch::Main
    } else {
        Branch::From(third.branch(&Branch::Main).heads().clone())
    };
    let step = third.make_on(AuthorId(5), 100, &branch, primitives, &AllowAll);
    step.unwrap().clone()
}

/// What sets the page to something that is none, as only a changed claudia does (D3288).
fn no_page(registers: &Registers) -> Primitive {
    registers.setting(Key::of_document("page"), Some(Value::Integer(-1)))
}

fn words() -> Primitive {
    Primitive::Insert {
        sequence: Key::of_document("body"),
        after: Some(MAIN),
        text: "Oh. ".to_owned(),
    }
}

/// What came to Ben from a changed claudia while Ana wrote apart. What is no page is as little writing as a page is, wherever it
/// is. Whatever holds words is writing, also with a page in the same step.
#[test]
fn must_not_break_a_step_is_writing_unless_it_only_sets_the_page() {
    let named = |registers: &Registers| registers.setting(Key::of_document("name"), Some(Value::Integer(1)));
    let steps = [
        (
            "bad-page",
            made_elsewhere(true, |registers| vec![no_page(registers)]),
            false,
        ),
        (
            "bad-page-beside-main",
            made_elsewhere(false, |registers| vec![no_page(registers)]),
            false,
        ),
        ("words", made_elsewhere(true, |_| vec![words()]), true),
        (
            "page-and-words",
            made_elsewhere(true, |registers| vec![no_page(registers), words()]),
            true,
        ),
        (
            "another-value",
            made_elsewhere(true, |registers| vec![named(registers)]),
            true,
        ),
    ];
    for (what, step, is_writing) in steps {
        for how in WAYS {
            let case = format!("came-{what}-{how:?}");
            let mut pair = apart(&case);
            types(&mut pair, Who::Ana);
            pair.comes_to(Who::Ben, &step);
            meet(&mut pair, how);
            let place = pair.ana.place();
            let is_kept = matches!(place.branch, PlaceBranch::Kept { .. });
            assert_eq!(
                (is_kept, place.others.len()),
                (is_writing, usize::from(is_writing)),
                "{case}"
            );
            assert_eq!(pair.text(Who::Ana), ANAS, "{case}");
            assert_eq!(pair.ana.host().page(), PageSetup::default(), "{case}");
            assert_eq!(pair.text(Who::Ben).contains("red"), !is_writing, "{case}");
        }
    }
}

/// Ana typed in the second before she was apart, and what came to Ben beside that is no page and on a branch of its own: there
/// are no words on it that she could be told of, also when the connection goes before it is caught up.
#[test]
fn a_branch_with_nothing_but_a_page_is_none_that_somebody_wrote_on() {
    let mut pair = Pair::met("page-branch", &[TEXT]);
    types(&mut pair, Who::Ana);
    both_go_apart(&mut pair);
    pair.comes_to(Who::Ben, &made_elsewhere(false, |registers| vec![no_page(registers)]));
    meet(&mut pair, Meets::TheSecondTime);
    assert_eq!(told_of_others(&mut pair, Who::Ana), (0, false));
    assert_eq!(pair.text(Who::Ben), ANAS);
}

/// A changed claudia that says it has more of every opening than there can be brings no document down.
#[test]
fn a_device_that_says_it_has_everything_harms_nobody_who_changed_the_page() {
    let mut pair = apart("page-has-everything");
    pair.sets_page(Who::Ana, &a5());
    let hers = pair.ana.host().have().steps;
    let everything = hers.lasts().map(|last| Dot {
        counter: u64::MAX,
        ..last
    });
    let theirs = Have {
        steps: everything.collect(),
        ..Have::default()
    };
    let connection = pair.attach_another(Who::Ana, theirs);
    pair.caught_up_on(Who::Ana, connection);
    assert_eq!(pair.ana.place(), AuthorPlace::default());
    assert_eq!(pair.ana.host().page(), a5());
}

/// What happens to the two devices, one after the other.
#[derive(Debug, Clone, Copy)]
enum Happens {
    Types(Who),
    SetsPage(Who),
    GraceOver(Who),
    Links,
    /// A connection brings everything and goes before it is caught up.
    LinksForAMoment,
    Unlinks,
    /// Killed and started again, by who was signed in.
    IsKilled(Who),
    /// Started again, and nobody signs in yet.
    StartsLocked(Who),
    SignsIn(Who),
    NoPlaceLeft(Who),
}

fn happens() -> impl Strategy<Value = Happens> {
    let who = || prop_oneof![Just(Who::Ana), Just(Who::Ben)];
    prop_oneof![
        3 => who().prop_map(Happens::Types),
        4 => who().prop_map(Happens::SetsPage),
        3 => who().prop_map(Happens::GraceOver),
        3 => Just(Happens::Links),
        1 => Just(Happens::LinksForAMoment),
        3 => Just(Happens::Unlinks),
        1 => who().prop_map(Happens::IsKilled),
        1 => who().prop_map(Happens::StartsLocked),
        2 => who().prop_map(Happens::SignsIn),
        1 => who().prop_map(Happens::NoPlaceLeft),
    ]
}

/// What each has once all of `course` happened, both are signed in and connected: their text, whether they are on main or on a
/// branch of their own, and the names of those who wrote on another one. With `pages`, or as if nobody had changed the page.
fn after_all(case: &str, a_copy: bool, course: &[Happens], pages: bool) -> [Outcome; 2] {
    let mut pair = if a_copy {
        let mut pair = Pair::new(case, &[TEXT]);
        pair.ben_copies_anas_file();
        pair
    } else {
        Pair::met(case, &[TEXT])
    };
    let mut page = 0;
    for &happens in course {
        let is_in = |pair: &mut Pair, who: Who| pair.side(who).host().user().is_some();
        match happens {
            Happens::Types(who) if is_in(&mut pair, who) => types(&mut pair, who),
            Happens::SetsPage(who) if pages && is_in(&mut pair, who) => {
                page = 1 - page;
                pair.sets_page(who, &[a5(), letter()][page]);
            }
            Happens::GraceOver(who) => pair.grace_over(who),
            Happens::Links if !pair.is_linked() => pair.link(),
            Happens::LinksForAMoment if !pair.is_linked() => {
                pair.link_until_caught_up();
                pair.unlink();
            }
            Happens::Unlinks => pair.unlink(),
            Happens::IsKilled(who) if is_in(&mut pair, who) => {
                pair.unlink();
                pair.kill_and_start_again(who);
            }
            Happens::StartsLocked(who) => {
                pair.unlink();
                pair.start_again_locked(who);
            }
            Happens::SignsIn(who) if !is_in(&mut pair, who) => pair.signs_in(who),
            Happens::NoPlaceLeft(who) if !pair.is_linked() => pair.no_place_left(who),
            _ => {}
        }
    }
    for who in BOTH {
        if pair.side(who).host().user().is_none() {
            pair.signs_in(who);
        }
    }
    if !pair.is_linked() {
        pair.link();
    }
    BOTH.map(|who| {
        let kind = PlaceBranchKind::of(&pair.side(who).place());
        let others = pair.side(who).host().branches().others.into_iter();
        (pair.text(who), kind, others.map(|other| other.author_name).collect())
    })
}

/// The text of one of the two, where they work, and who wrote on another branch as they are told.
type Outcome = (String, PlaceBranchKind, Vec<Option<String>>);

/// Where somebody works, without which branch it is: that is another one in each run.
#[derive(Debug, PartialEq, Eq)]
enum PlaceBranchKind {
    Main,
    Merging,
    Kept,
}

impl PlaceBranchKind {
    fn of(place: &AuthorPlace) -> Self {
        match place.branch {
            PlaceBranch::Main => Self::Main,
            PlaceBranch::Merging { .. } => Self::Merging,
            PlaceBranch::Kept { .. } => Self::Kept,
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: ProptestConfig::default().cases / 4, ..ProptestConfig::default() })]

    /// Must not break: E18.10. Whatever happens to two devices, each has the same words, is on main or on a branch as they would
    /// be, and is told of the same people, as if nobody had changed the page: a page neither keeps texts apart nor hides one.
    #[test]
    fn must_not_break_pages_change_nothing_of_who_wrote(a_copy: bool, course in vec(happens(), 1..16)) {
        let with = after_all("course-with", a_copy, &course, true);
        prop_assert_eq!(with, after_all("course-without", a_copy, &course, false));
    }
}
