//! What somebody who may only look gets of a compose (D3198, D3269): the text as it is now, and nothing that was deleted.

use std::collections::{BTreeMap, BTreeSet};

use claudia_composes::{
    COMPOSE_VIEW_FORMAT, ComposeView, ComposeViewError, Paragraph, TextChunk, ViewParagraph, paragraphs,
};
use claudia_core::replication::{Branch, Dot, OpeningId, Replica, VersionVector};
use claudia_core::storage::PeopleRecordId;
use claudia_exchange::{PageMargins, PageOrientation, PageSetup};
use claudia_page::{page_to_bytes, set_page};
use proptest::prelude::*;

use crate::common::{ANA, BEN, FIRST, HER, body, compose, delete, dot, event, insert, make, play, with_breaks};

fn view(replica: &Replica) -> ComposeView {
    ComposeView::of(replica, BTreeSet::new())
}

fn text(view: &ComposeView) -> String {
    view.characters().map(|(_, character)| character).collect()
}

fn text_chunk(first: Dot, text: &str) -> TextChunk {
    TextChunk {
        first,
        text: text.to_owned(),
    }
}

/// Must not break: E18.9. The key risk of a view: what Ana deleted reaches somebody who may only look.
#[test]
fn must_not_break_a_view_holds_no_deleted_word() {
    let (mut ana, _) = compose();
    make(
        &mut ana,
        HER,
        vec![insert(Some(FIRST), "Hello Ben is late again world")],
    );
    make(&mut ana, HER, vec![delete(ANA, 8, 24)]);
    let bytes = view(&ana).to_bytes();
    let holds = |word: &str| bytes.windows(word.len()).any(|at| at == word.as_bytes());
    assert_eq!(text(&view(&ana)), with_breaks("¶Hello  world"));
    assert!(holds("Hello") && holds("world"), "the words are not encoded otherwise");
    for deleted in ["Ben", "late", "again"] {
        assert!(!holds(deleted), "{deleted} is in the bytes");
    }
    // Nor are any in what a log would say of it.
    let logged = format!("{:?}", view(&ana));
    assert!(logged.starts_with("ComposeView") && !logged.contains("Hello"));
}

#[test]
fn a_view_reads_as_paragraphs_with_the_ids_of_the_document() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "ab¶¶cd")]);
    make(&mut ana, HER, vec![insert(None, "x")]);
    let paragraph = |id, chunks| ViewParagraph { id: Some(id), chunks };
    assert_eq!(
        view(&ana).paragraphs(),
        [
            paragraph(FIRST, vec![text_chunk(dot(ANA, 8), "x"), text_chunk(dot(ANA, 2), "ab")]),
            paragraph(dot(ANA, 4), vec![]),
            paragraph(dot(ANA, 5), vec![text_chunk(dot(ANA, 6), "cd")]),
        ]
    );
}

/// The document names its one paragraph by the deleted break (D3073). A view doesn't, nor does it tell that there was one.
#[test]
fn without_a_visible_break_the_paragraph_has_no_id() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "ab")]);
    make(&mut ana, HER, vec![delete(ANA, 1, 1)]);
    let chunks = vec![text_chunk(dot(ANA, 2), "ab")];
    assert_eq!(view(&ana).paragraphs(), [ViewParagraph { id: None, chunks }]);
    assert_eq!(
        view(&Replica::new(BEN)).paragraphs(),
        [ViewParagraph {
            id: None,
            chunks: vec![]
        }]
    );
}

/// Carla's caret is after the "o" of "Hello". The next view has it under the same id.
#[test]
fn a_character_keeps_its_id_from_one_view_to_the_next() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "Hello")]);
    let before = view(&ana);
    make(&mut ana, HER, vec![insert(Some(FIRST), "Oh, ")]);
    make(&mut ana, HER, vec![delete(ANA, 2, 2)]);
    let after: BTreeMap<Dot, char> = view(&ana).characters().collect();
    for (id, character) in before.characters() {
        let expected = (id != dot(ANA, 2)).then_some(&character);
        assert_eq!(after.get(&id), expected);
    }
}

/// A view made from `steps` of Ana's and `locks` of Ben's, by a device that knew `people` people records.
fn made_from(steps: u64, locks: u64, people: u8) -> ComposeView {
    let vector = |opening: OpeningId, last: u64| BTreeMap::from([(opening, last)]);
    let people: BTreeSet<PeopleRecordId> = (0..people).map(|number| PeopleRecordId([number; 32])).collect();
    let source = (vector(ANA, steps), vector(BEN, locks), people);
    let no_text: Vec<(Dot, String)> = Vec::new();
    read(&(source, no_text)).unwrap_or_else(|error| unreachable!("an empty view is one: {error}"))
}

/// The view that `encoded`, its source and its text, make with the default page.
fn read(encoded: &impl serde::Serialize) -> Result<ComposeView, ComposeViewError> {
    read_with(encoded, &page_to_bytes(&PageSetup::default()))
}

fn read_with(encoded: &impl serde::Serialize, page: &[u8]) -> Result<ComposeView, ComposeViewError> {
    // One after the other is how the three are encoded together.
    let [encoded, page] = [postcard::to_allocvec(encoded), postcard::to_allocvec(page)].map(Result::unwrap_or_default);
    ComposeView::from_bytes(&[&[COMPOSE_VIEW_FORMAT], encoded.as_slice(), page.as_slice()].concat())
}

/// Dora's view has more steps, Ben's last words among them; Ana's is made knowing that Ben is out.
#[test]
fn a_view_made_knowing_of_a_removal_counts_before_one_with_more_steps() {
    let (doras, anas) = (made_from(30, 5, 3), made_from(9, 0, 4));
    assert!(anas.counts_before(&2, &doras, &1));
    assert!(!doras.counts_before(&1, &anas, &2));
}

#[test]
fn of_two_views_the_one_made_from_more_counts_then_the_one_with_the_lower_id() {
    let view = made_from(5, 5, 1);
    for more in [made_from(6, 5, 1), made_from(5, 6, 1), made_from(3, 8, 1)] {
        assert!(more.counts_before(&2, &view, &1));
        assert!(!view.counts_before(&1, &more, &2));
    }
    let same = made_from(4, 6, 1);
    assert!(view.counts_before(&1, &same, &2));
    assert!(!same.counts_before(&2, &view, &1));
    assert!(!view.counts_before(&1, &view, &1), "a view doesn't replace itself");
}

/// Counters as large as they get don't overflow.
#[test]
fn the_largest_counters_count_as_more() {
    let largest = made_from(u64::MAX, u64::MAX, 0);
    assert!(largest.counts_before(&2, &made_from(u64::MAX, 1, 0), &1));
}

#[test]
fn a_view_names_what_it_was_made_from() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "ab")]);
    let holds = vec![claudia_core::replication::DotRange::of(FIRST)];
    assert!(ana.claim(HER, 0, &Branch::Main, holds).is_ok());
    let people = BTreeSet::from([PeopleRecordId([7; 32])]);
    let view = ComposeView::of(&ana, people.clone());
    assert_eq!(&view.source().steps, ana.history().version_vector());
    assert_eq!(view.source().locks, ana.acknowledged().locks);
    assert_ne!(view.source().locks, VersionVector::default());
    assert_eq!(view.source().people, people);
}

/// Whoever may only look prints the same pages as everybody else.
#[test]
fn a_view_has_the_page_of_the_document() {
    let (mut ana, _) = compose();
    assert_eq!(view(&ana).page(), &PageSetup::default());
    let page = PageSetup::new(
        419_528,
        595_276,
        PageOrientation::Landscape,
        PageMargins::default(),
        true,
    );
    let Ok(page) = page else {
        unreachable!("A5 is a page");
    };
    let change = set_page(ana.content().registers(), &page);
    make(&mut ana, HER, change.0);
    let made = view(&ana);
    assert_eq!(made.page(), &page);
    assert_eq!(ComposeView::from_bytes(&made.to_bytes()), Ok(made));
}

#[test]
fn a_view_with_no_sound_page_is_none() {
    let nobody = BTreeSet::<PeopleRecordId>::new();
    let source = (
        BTreeMap::from([(ANA, 3_u64)]),
        BTreeMap::<OpeningId, u64>::new(),
        nobody,
    );
    let encoded = (source, vec![(FIRST, "ab".to_owned())]);
    let sound = read(&encoded);
    assert_eq!(sound.as_ref().map(ComposeView::page), Ok(&PageSetup::default()));
    let page = page_to_bytes(&PageSetup::default());
    let too_small = String::from_utf8_lossy(&page).replace("595276", "5").into_bytes();
    for bad in [too_small, Vec::new()] {
        assert_eq!(read_with(&encoded, &bad), Err(ComposeViewError::Malformed));
    }
}

#[test]
fn bytes_that_are_no_view_are_refused() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "ab")]);
    let bytes = view(&ana).to_bytes();
    assert_eq!(bytes[0], COMPOSE_VIEW_FORMAT);
    let malformed = Err(ComposeViewError::Malformed);
    for length in 0..bytes.len() {
        assert_eq!(ComposeView::from_bytes(&bytes[..length]), malformed);
    }
    let mut changed = bytes.clone();
    changed.push(0);
    assert_eq!(ComposeView::from_bytes(&changed), malformed);
    let mut changed = bytes;
    for older in 0..COMPOSE_VIEW_FORMAT {
        changed[0] = older;
        assert_eq!(ComposeView::from_bytes(&changed), malformed);
    }
    changed[0] = COMPOSE_VIEW_FORMAT + 1;
    let newer = ComposeViewError::NewerFormat { found: 4 };
    assert_eq!(ComposeView::from_bytes(&changed), Err(newer));
    assert_eq!(
        newer.to_string(),
        "the view is in format 4, newer than format 3 that this version reads"
    );
    assert_eq!(ComposeViewError::Malformed.to_string(), "the bytes are not a view");
}

#[test]
fn a_view_that_names_characters_that_cannot_be_is_refused() {
    let no_vector = BTreeMap::<OpeningId, u64>::new();
    let steps = BTreeMap::from([(ANA, 5_u64), (BEN, u64::MAX)]);
    let with = |chunks: &[(Dot, &str)]| {
        let people = BTreeSet::<PeopleRecordId>::new();
        read(&((&steps, &no_vector, people), chunks)).map(|view| text(&view))
    };
    assert_eq!(
        with(&[(dot(ANA, 4), "de"), (dot(ANA, 1), "abc")]),
        Ok("deabc".to_owned())
    );
    assert_eq!(with(&[(dot(BEN, u64::MAX - 1), "a")]), Ok("a".to_owned()));
    for (chunks, why) in [
        (vec![(dot(ANA, 1), "")], "an empty chunk"),
        (vec![(dot(ANA, 0), "a")], "a counter before the first"),
        (vec![(dot(ANA, 5), "ab")], "a character past the last step"),
        (vec![(dot(OpeningId::from_random(1), 1), "a")], "an opening unknown"),
        (vec![(dot(BEN, u64::MAX), "ab")], "more counters than there are"),
        (vec![(dot(ANA, 3), "a"), (dot(ANA, 1), "abc")], "a character twice"),
    ] {
        assert_eq!(with(&chunks), Err(ComposeViewError::Malformed), "{why}");
    }
}

/// The document's paragraphs as the view has them: a paragraph named by a deleted break has no id.
fn as_viewed(replica: &Replica) -> Vec<ViewParagraph> {
    let text = body(replica);
    let visible = |id: Dot| text.elements().any(|element| element.dot == id && element.is_visible());
    let viewed = |paragraph: Paragraph| ViewParagraph {
        id: Some(paragraph.id).filter(|&id| visible(id)),
        chunks: paragraph.chunks,
    };
    paragraphs(&text).into_iter().map(viewed).collect()
}

proptest! {
    /// Whatever two people typed, deleted and undid: the view reads as the document does, survives its bytes, and names no
    /// deleted character.
    #[test]
    fn a_view_is_the_visible_text_and_names_nothing_deleted(events in prop::collection::vec(event(), 0..30)) {
        let (mut ana, mut ben) = compose();
        for event in &events {
            play(&mut ana, &mut ben, event);
        }
        let made = view(&ana);
        let shown = body(&ana);
        prop_assert_eq!(text(&made), shown.text());
        prop_assert_eq!(made.paragraphs(), as_viewed(&ana));
        let read = ComposeView::from_bytes(&made.to_bytes());
        prop_assert_eq!(read.as_ref(), Ok(&made));
        let named: BTreeSet<Dot> = made.characters().map(|(id, _)| id).collect();
        let visible: BTreeSet<Dot> = (0..shown.len()).filter_map(|at| shown.id_at(at)).collect();
        prop_assert_eq!(named, visible);
    }

    /// The rule puts any views in one order, and one that includes another always counts before it: devices that get them in
    /// any order keep the same one.
    #[test]
    fn views_have_one_order(sources in prop::collection::vec((0..4_u64, 0..4_u64, 0..3_u8), 3)) {
        let views: Vec<ComposeView> = sources.iter().map(|&(steps, locks, people)| made_from(steps, locks, people)).collect();
        let before = |one: usize, other: usize| views[one].counts_before(&one, &views[other], &other);
        for (one, other) in [(0, 1), (1, 2), (0, 2)] {
            prop_assert_ne!(before(one, other), before(other, one));
            let (a, b) = (sources[one], sources[other]);
            if a != b && a.0 >= b.0 && a.1 >= b.1 && a.2 >= b.2 {
                prop_assert!(before(one, other));
            }
        }
        prop_assert!(!(before(0, 1) && before(1, 2) && before(2, 0)));
        prop_assert!(!(before(1, 0) && before(2, 1) && before(0, 2)));
    }
}
