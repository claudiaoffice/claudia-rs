//! A text as plain values: made into a compose's creating step, and read back from a branch (D3241, D3248).

use claudia_composes::{EXCHANGE_TEXT_LIMIT, ExchangeText, TextTooLong, body_key};
use claudia_core::replication::{AllowAll, Branch, Primitive, Primitives, Replica, Sequence};
use claudia_exchange::{ExchangeParagraph, PageOrientation, PageSetup};
use claudia_page::page_of;
use proptest::prelude::*;

use crate::common::{ANA, FIRST, HER, body, compose, delete, event, insert, key, make, play, with_breaks};

fn text(paragraphs: &[&str]) -> ExchangeText {
    ExchangeText::new(paragraphs.iter().map(|words| ExchangeParagraph::new(words)).collect())
}

/// The words of each paragraph.
fn words(text: &ExchangeText) -> Vec<&str> {
    text.paragraphs().iter().map(ExchangeParagraph::text).collect()
}

/// The compose Ana imports `text` as.
#[expect(clippy::expect_used, reason = "a helper of the tests, whose texts are short")]
fn imported(text: &ExchangeText) -> Replica {
    let primitives = text.creating_step().expect("a short text");
    let mut ana = Replica::new(ANA);
    ana.create(HER, 0, primitives, &AllowAll)
        .expect("an empty replica creates a document");
    ana
}

#[test]
fn an_imported_text_is_one_insert_that_starts_each_paragraph_with_its_break() {
    assert_eq!(
        text(&["Hello", "", "world"]).creating_step().map(|step| step.0),
        Ok(vec![insert(None, "¶Hello¶¶world")])
    );
    assert_eq!(body_key(), key());
}

#[test]
fn a_text_without_paragraphs_is_the_one_empty_paragraph_of_a_new_compose() {
    let nothing = text(&[]);
    assert_eq!(nothing, text(&[""]));
    assert_eq!(nothing.creating_step().map(|step| step.0), Ok(vec![insert(None, "¶")]));
}

#[test]
fn a_text_is_created_with_its_page() {
    let margins = PageSetup::default().margins();
    let a5 = PageSetup::new(419_528, 595_276, PageOrientation::Landscape, margins, true).unwrap();
    let on_a5 = text(&["Hello"]).on_page(a5);
    assert_eq!(on_a5.page(), a5);
    assert_eq!(page_of(imported(&on_a5).content().registers()), a5);
    // A document without the register has the default page.
    assert_eq!(text(&["Hello"]).creating_step().map(|step| step.0.len()), Ok(1));
}

#[test]
fn pieces_of_a_text_follow_each_other_on_the_page_of_the_first() {
    let numbered = PageSetup::default().with_page_numbers(true);
    let joined = ExchangeText::joined(vec![text(&["a"]).on_page(numbered), text(&["b", "c"])]);
    assert_eq!(joined, text(&["a", "b", "c"]).on_page(numbered));
    assert_eq!(ExchangeText::joined(Vec::new()), text(&[]));
}

/// A break inside a paragraph is a line of it, so that it stays one paragraph (D3248).
#[test]
fn a_paragraph_break_inside_a_paragraph_makes_no_second_one() {
    let read = ExchangeText::of(&body(&imported(&text(&[&with_breaks("one¶line"), "two"]))));
    assert_eq!(words(&read), vec!["one\nline", "two"]);
}

#[test]
fn a_text_is_read_as_it_is_now_without_what_was_deleted() {
    let mut ana = imported(&text(&["Hello", "world"]));
    make(&mut ana, HER, vec![delete(ANA, 7, 7)]);
    make(&mut ana, HER, vec![insert(None, "> ")]);
    assert_eq!(words(&ExchangeText::of(&body(&ana))), vec!["> Helloworld"]);
}

#[test]
fn each_branch_reads_as_its_own_text() {
    let (mut ana, _) = compose();
    let created = ana.history().steps()[0].clone();
    make(&mut ana, HER, vec![insert(Some(FIRST), "main")]);
    let from = Branch::after(&created);
    let branch = ana
        .make_on(HER, 0, &from, Primitives(vec![insert(Some(FIRST), "other")]), &AllowAll)
        .unwrap()
        .branch;
    let read = |sequence: &Sequence<char>| words(&ExchangeText::of(sequence)).join("|");
    assert_eq!(read(&body(&ana)), "main");
    assert_eq!(
        read(ana.branch(&Branch::Id(branch)).content().text(&key()).unwrap()),
        "other"
    );
}

/// Must not break: E18.10. The key risk of a long import: a document is made that no other device can take, or words are
/// cut off without a sound.
#[test]
fn must_not_break_a_text_over_the_limit_is_refused_and_one_at_the_limit_is_whole() {
    let break_bytes = 3;
    let longest = "x".repeat(EXCHANGE_TEXT_LIMIT - break_bytes);
    let Ok(step) = text(&[&longest]).creating_step() else {
        panic!("a text at the limit is refused");
    };
    let Some(Primitive::Insert { text: made, .. }) = step.0.first() else {
        panic!("no insert");
    };
    assert_eq!(made.len(), EXCHANGE_TEXT_LIMIT);

    let refused = TextTooLong {
        bytes: EXCHANGE_TEXT_LIMIT + break_bytes,
    };
    assert_eq!(text(&[&longest, ""]).creating_step(), Err(refused));
    assert_eq!(
        refused.to_string(),
        "the text has 4128771 bytes, more than the 4128768 a document can be created with"
    );
}

proptest! {
    /// Must not break: E18.10. The key risk of import and export: a word or a paragraph is gone, or comes twice.
    #[test]
    fn must_not_break_what_an_import_made_reads_back_the_same(
        paragraphs in proptest::collection::vec(any::<String>(), 0..8)
    ) {
        let paragraphs: Vec<&str> = paragraphs.iter().map(String::as_str).collect();
        let made = text(&paragraphs);
        prop_assert_eq!(made.paragraphs().len(), paragraphs.len().max(1));
        prop_assert_eq!(ExchangeText::of(&body(&imported(&made))), made);
    }

    /// Whatever two people did to a text, what is read of it makes a document that reads the same.
    #[test]
    fn an_edited_text_exported_and_imported_again_reads_the_same(
        events in proptest::collection::vec(event(), 1..30)
    ) {
        let (mut ana, mut ben) = compose();
        for event in &events {
            play(&mut ana, &mut ben, event);
        }
        let read = ExchangeText::of(&body(&ana));
        prop_assert_eq!(words(&read).concat(), body(&ana).text().replace('\u{2029}', ""));
        prop_assert_eq!(ExchangeText::of(&body(&imported(&read))), read);
    }
}
