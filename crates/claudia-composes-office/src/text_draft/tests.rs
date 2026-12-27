use super::*;

const TABLE: LossKind = LossKind::Table;

fn lines(draft: TextDraft) -> Vec<String> {
    let (text, _) = draft.finish().unwrap();
    let words = text.paragraphs().iter().map(|paragraph| paragraph.text().to_owned());
    words.collect()
}

fn said(words: &str) -> TextDraft {
    let mut draft = TextDraft::default();
    draft.say(words);
    draft
}

fn spots_of(draft: TextDraft) -> Vec<u32> {
    let (_, report) = draft.finish().unwrap();
    let spots = report.losses().flat_map(Loss::spots);
    spots.map(|LossSpot::Paragraph(number)| number.get()).collect()
}

#[test]
fn boxes_and_notes_bring_their_losses_with_them_to_their_new_place() {
    let mut text_box = said("box");
    text_box.end_paragraph().unwrap();
    text_box.say("second");
    text_box.lose(TABLE, LossEffect::Changed);
    let mut draft = said("one");
    draft.end_paragraph().unwrap();
    draft.say("two");
    draft.add_box(text_box);
    draft.append(said("note")).unwrap();
    let copy = |draft: &TextDraft| draft.paragraphs.iter().map(|p| p.text().to_owned()).collect::<Vec<_>>();
    assert_eq!(copy(&draft), ["one", "two", "box", "second", "note"]);
    assert_eq!(spots_of(draft), [4]);
}

#[test]
fn a_loss_tells_of_its_first_three_spots_and_details_and_counts_all() {
    let mut draft = TextDraft::default();
    let mut other = TextDraft::default();
    for (number, detail) in ["e", "d", "c", "b", "a"].into_iter().enumerate() {
        let into = if number < 2 { &mut other } else { &mut draft };
        into.lose_named(TABLE, LossEffect::Changed, detail);
        into.end_paragraph().unwrap();
    }
    draft.append(other).unwrap();
    for tally in draft.losses.values() {
        assert_eq!(
            (tally.spots.len(), tally.details.len()),
            (3, 3),
            "a file with millions fills no memory"
        );
    }
    let (_, report) = draft.finish().unwrap();
    let loss = report.losses().next().unwrap();
    assert_eq!(loss.count().get(), 5);
    assert_eq!(loss.details().collect::<Vec<_>>(), ["a", "b", "c"]);
    assert_eq!(loss.spots().count(), 3);
}

#[test]
fn what_stands_beside_the_text_has_no_spot() {
    let mut draft = said("a");
    draft.lose_beside(LossKind::Comment, LossEffect::Gone, 0);
    assert!(!draft.has_lost_a_thing());
    draft.lose_beside(LossKind::Comment, LossEffect::Gone, 3);
    draft.lose_beside(LossKind::Comment, LossEffect::Gone, 2);
    assert!(draft.has_lost_a_thing());
    let (_, report) = draft.finish().unwrap();
    let loss = report.losses().next().unwrap();
    assert_eq!((loss.count().get(), loss.spots().count()), (5, 0));
}

#[test]
fn a_loss_after_the_last_paragraph_is_told_at_the_last() {
    let mut draft = said("a");
    draft.end_paragraph().unwrap();
    draft.lose(TABLE, LossEffect::Changed);
    assert_eq!(spots_of(draft), [1]);
}

#[test]
fn blank_paragraphs_are_dropped_only_if_all_are_blank() {
    let mut draft = said("a");
    draft.end_paragraph().unwrap();
    let start = draft.here();
    draft.end_paragraph().unwrap();
    draft.end_paragraph().unwrap();
    draft.drop_blank_since(start);
    assert_eq!(draft.here(), 1);
    assert_eq!(draft.bytes, bytes_in_creating_step(&ExchangeParagraph::new("a")));
    draft.end_paragraph().unwrap();
    draft.say("b");
    draft.end_paragraph().unwrap();
    draft.drop_blank_since(start);
    assert_eq!(lines(draft), ["a", "", "b"]);
}

#[test]
fn a_page_end_is_forgotten_with_its_paragraph() {
    let mut draft = said("a");
    draft.end_page();
    draft.end_paragraph().unwrap();
    draft.say("b");
    draft.say("c");
    assert_eq!(lines(draft), ["a", "bc"]);
}

#[test]
fn it_has_words_wherever_they_are_and_blanks_are_none() {
    assert!(!said(" \n").has_words());
    assert!(said("a").has_words());
    let mut ended = said("a");
    ended.end_paragraph().unwrap();
    assert!(ended.has_words());
    let mut around = TextDraft::default();
    around.add_box(said("a"));
    assert!(around.has_words());
    let mut lost = TextDraft::default();
    lost.lose(LossKind::TextLook, LossEffect::Changed);
    assert!(!lost.has_lost_a_thing(), "a look is no thing");
    lost.lose(TABLE, LossEffect::Changed);
    assert!(lost.has_lost_a_thing());
    around.add_box(lost);
    assert!(around.has_lost_a_thing());
}

/// Must not break: E18.10. The key risk of a very long text: it is imported, and then no document can be made of it.
#[test]
fn must_not_break_a_text_is_too_large_exactly_when_no_document_can_be_made_of_it() {
    let short = bytes_in_creating_step(&ExchangeParagraph::new("y"));
    let longest = "x".repeat(EXCHANGE_TEXT_LIMIT - 2 * short + 1);
    let mut fits = said(&longest);
    fits.append(said("y")).unwrap();
    let (text, _) = fits.finish().unwrap();
    assert!(text.creating_step().is_ok());

    let mut too_long = said(&longest);
    assert_eq!(too_long.append(said("yz")), Err(ReadError::TooLarge));
    let paragraphs = [longest.as_str(), "yz"].map(ExchangeParagraph::new);
    assert!(ExchangeText::new(paragraphs.to_vec()).creating_step().is_err());
    assert_eq!(
        said(&"x".repeat(EXCHANGE_TEXT_LIMIT)).end_paragraph(),
        Err(ReadError::TooLarge)
    );
}
