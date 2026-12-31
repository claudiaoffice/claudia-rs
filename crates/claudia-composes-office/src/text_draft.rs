//! A text while it is read from a file: its paragraphs so far, and what was lost on the way. Every format of texts puts its
//! text together with it.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use claudia_composes::{EXCHANGE_TEXT_LIMIT, ExchangeText, bytes_in_creating_step};
use claudia_exchange::ExchangeParagraph;
use claudia_office::{Loss, LossEffect, LossKind, LossReport, LossSpot, ReadError};

use crate::number_line::NumberLine;
use crate::pages_of_text::InMargin;

/// How many spots of a loss are kept, and how many details: as many as a [`Loss`] tells of.
const EXAMPLES: usize = 3;

/// A text while it is read. The text of a box or a note is a draft of its own, put into the one it belongs to.
#[derive(Debug, Default)]
pub(crate) struct TextDraft {
    paragraphs: Vec<ExchangeParagraph>,
    /// The bytes that `paragraphs` have in a creating step.
    bytes: usize,
    /// The words of the paragraph at hand, if there is one.
    open: Option<String>,
    /// Whether a page ended after the words in `open`. It ends a line only if more words follow in the paragraph.
    page_ended: bool,
    /// The text boxes of the paragraph at hand, which follow it.
    boxes: Vec<TextDraft>,
    /// How many bytes of words were added so far, whatever became of them.
    said: usize,
    /// Whether the last words were hidden in the file.
    was_hidden: bool,
    losses: BTreeMap<(LossEffect, LossKind), Tally>,
    /// What it reads as if it is a header or a footer.
    pub(crate) number_line: NumberLine,
}

/// How often something was lost, and where first.
#[derive(Debug, Default)]
struct Tally {
    count: u32,
    /// By the index of the paragraph.
    spots: BTreeSet<usize>,
    details: BTreeSet<String>,
}

impl Tally {
    fn take_in(&mut self, other: Self, paragraphs_before: usize) {
        self.count = self.count.saturating_add(other.count);
        self.spots
            .extend(other.spots.into_iter().map(|spot| spot + paragraphs_before));
        self.details.extend(other.details);
        keep_first(&mut self.spots);
        keep_first(&mut self.details);
    }
}

fn keep_first<T: Ord>(examples: &mut BTreeSet<T>) {
    while examples.len() > EXAMPLES {
        examples.pop_last();
    }
}

impl TextDraft {
    /// Adds `words` to the paragraph at hand, and begins one if there is none.
    pub(crate) fn say(&mut self, words: &str) {
        let line = self.open.get_or_insert_default();
        if std::mem::take(&mut self.page_ended) && !line.is_empty() {
            line.push('\n');
        }
        line.push_str(words);
        self.said += words.len();
    }

    /// Grows with all words that are added, but for those of boxes.
    pub(crate) fn said(&self) -> usize {
        self.said
    }

    /// A page or a column ends here.
    pub(crate) fn end_page(&mut self) {
        self.page_ended = true;
    }

    /// Ends the paragraph at hand, an empty one too, and puts its text boxes after it.
    pub(crate) fn end_paragraph(&mut self) -> Result<(), ReadError> {
        let words = self.open.take().unwrap_or_default();
        self.page_ended = false;
        let paragraph = ExchangeParagraph::new(&words);
        self.count_bytes(bytes_in_creating_step(&paragraph))?;
        self.paragraphs.push(paragraph);
        for text_box in std::mem::take(&mut self.boxes) {
            self.append(text_box)?;
        }
        Ok(())
    }

    /// Ends the paragraph at hand if there is anything in it. One that began and was left empty, as a tracked change took all
    /// of it out, leaves no line.
    pub(crate) fn end_open_paragraph(&mut self) -> Result<(), ReadError> {
        let has_words = self.open.as_deref().is_some_and(|words| !words.is_empty());
        if has_words || !self.boxes.is_empty() {
            return self.end_paragraph();
        }
        self.open = None;
        self.page_ended = false;
        Ok(())
    }

    /// Puts the text of a box after the paragraph at hand.
    pub(crate) fn add_box(&mut self, text_box: Self) {
        self.boxes.push(text_box);
    }

    /// Puts `other` after everything so far.
    pub(crate) fn append(&mut self, mut other: Self) -> Result<(), ReadError> {
        self.end_open_paragraph()?;
        other.end_open_paragraph()?;
        self.count_bytes(other.bytes)?;
        self.number_line.take_in(&other.number_line);
        let before = self.paragraphs.len();
        for (line, tally) in other.losses {
            self.losses.entry(line).or_default().take_in(tally, before);
        }
        self.paragraphs.append(&mut other.paragraphs);
        Ok(())
    }

    /// The index of the paragraph at hand, or of the next one.
    pub(crate) fn here(&self) -> usize {
        self.paragraphs.len()
    }

    /// Takes the paragraphs from the index `start` on away again if none has words, as those of an empty cell.
    pub(crate) fn drop_blank_since(&mut self, start: usize) {
        if self.paragraphs[start..]
            .iter()
            .all(|paragraph| paragraph.text().is_empty())
        {
            let dropped = self.paragraphs.drain(start..);
            self.bytes -= dropped
                .map(|paragraph| bytes_in_creating_step(&paragraph))
                .sum::<usize>();
        }
    }

    /// Something was lost in the paragraph at hand.
    pub(crate) fn lose(&mut self, kind: LossKind, effect: LossEffect) {
        self.lose_at(self.here(), kind, effect);
    }

    /// Something was lost in the paragraph with the index `paragraph`.
    pub(crate) fn lose_at(&mut self, paragraph: usize, kind: LossKind, effect: LossEffect) {
        let tally = self.losses.entry((effect, kind)).or_default();
        tally.count = tally.count.saturating_add(1);
        tally.spots.insert(paragraph);
        keep_first(&mut tally.spots);
    }

    /// Something was lost in the paragraph at hand; `detail` says which one.
    pub(crate) fn lose_named(&mut self, kind: LossKind, effect: LossEffect, detail: &str) {
        self.lose(kind, effect);
        let tally = self.losses.entry((effect, kind)).or_default();
        tally.details.insert(detail.to_owned());
        keep_first(&mut tally.details);
    }

    /// The words that were just added were hidden in the file, or not. Hidden ones that follow each other count once.
    pub(crate) fn tell_hidden(&mut self, is_hidden: bool) {
        if is_hidden && !self.was_hidden {
            self.lose(LossKind::HiddenText, LossEffect::Changed);
        }
        self.was_hidden = is_hidden;
    }

    /// Something was lost `count` times that stands beside the text, and so in no paragraph.
    pub(crate) fn lose_beside(&mut self, kind: LossKind, effect: LossEffect, count: u32) {
        if count > 0 {
            let tally = self.losses.entry((effect, kind)).or_default();
            tally.count = tally.count.saturating_add(count);
        }
    }

    /// Whether there is any word in it.
    pub(crate) fn has_words(&self) -> bool {
        let is_word = |words: &str| !words.trim().is_empty();
        self.paragraphs.iter().any(|paragraph| is_word(paragraph.text()))
            || self.open.as_deref().is_some_and(is_word)
            || self.boxes.iter().any(Self::has_words)
    }

    /// Whether something was lost that is a thing of its own, and not only how the rest looks.
    pub(crate) fn has_lost_a_thing(&self) -> bool {
        self.losses.keys().any(|(_, kind)| !is_all_one(*kind)) || self.boxes.iter().any(Self::has_lost_a_thing)
    }

    /// Whether something was lost that cannot stand around the number of a page: a picture, a line, something unknown.
    fn has_lost_more_than_a_number(&self) -> bool {
        self.losses.keys().any(|(_, kind)| !may_be_around_a_number(*kind))
            || self.boxes.iter().any(Self::has_lost_more_than_a_number)
    }

    /// What it is if it is a header or a footer. `looks_as_claudias` says whether a number looks as claudia writes it.
    pub(crate) fn in_margin(&self, looks_as_claudias: bool) -> InMargin {
        if self.number_line.is_only_a_number() && !self.has_lost_more_than_a_number() {
            if looks_as_claudias && self.number_line.reads_as_claudias() {
                InMargin::ClaudiasNumber
            } else {
                InMargin::OtherNumber
            }
        } else if self.has_words() || self.has_lost_a_thing() {
            InMargin::Something
        } else {
            InMargin::Nothing
        }
    }

    /// Whether something of `kind` was lost.
    pub(crate) fn has_lost_one(&self, kind: LossKind) -> bool {
        self.losses.keys().any(|(_, lost)| *lost == kind)
    }

    /// The text and the report.
    pub(crate) fn finish(mut self) -> Result<(ExchangeText, LossReport), ReadError> {
        self.end_open_paragraph()?;
        let text = ExchangeText::new(self.paragraphs);
        let last = text.paragraphs().len() - 1;
        let report = self
            .losses
            .into_iter()
            .map(|((effect, kind), tally)| {
                let count = if is_all_one(kind) { 1 } else { tally.count };
                let loss = Loss::new(kind, effect).times(NonZeroU32::new(count).unwrap_or(NonZeroU32::MIN));
                // What stood after the last paragraph is told at the last one.
                let loss = tally
                    .spots
                    .into_iter()
                    .map(|index| spot(index.min(last)))
                    .fold(loss, Loss::at);
                tally.details.iter().fold(loss, |loss, detail| loss.detailed(detail))
            })
            .collect();
        Ok((text, report))
    }

    fn count_bytes(&mut self, more: usize) -> Result<(), ReadError> {
        self.bytes += more;
        if self.bytes > EXCHANGE_TEXT_LIMIT {
            return Err(ReadError::TooLarge);
        }
        Ok(())
    }
}

fn spot(index: usize) -> LossSpot {
    let number = u32::try_from(index).unwrap_or(u32::MAX).saturating_add(1);
    LossSpot::Paragraph(NonZeroU32::new(number).unwrap_or(NonZeroU32::MIN))
}

/// Whether all losses of `kind` in a text are one to a person, however many places they are at: nobody counts bold words.
fn is_all_one(kind: LossKind) -> bool {
    match kind {
        LossKind::TextLook
        | LossKind::PageLayout
        | LossKind::VariousPages
        | LossKind::UnusablePage
        | LossKind::PageNumber => true,
        LossKind::Comment
        | LossKind::HeaderOrFooter
        | LossKind::Macro
        | LossKind::Picture
        | LossKind::Drawing
        | LossKind::Chart
        | LossKind::EmbeddedFile
        | LossKind::DigitalSignature
        | LossKind::EarlierVersion
        | LossKind::TrackedChange
        | LossKind::Table
        | LossKind::FormField
        | LossKind::TextBox
        | LossKind::Link
        | LossKind::UpdatingField
        | LossKind::Formula
        | LossKind::Symbol
        | LossKind::HiddenText
        | LossKind::Footnote
        | LossKind::SomethingUnknown => false,
    }
}

/// Whether a loss of `kind` in a header or a footer may be about the number of a page: how it looks, the table or the box it
/// stands in, that it is a field.
fn may_be_around_a_number(kind: LossKind) -> bool {
    is_all_one(kind)
        || kind == LossKind::UpdatingField
        || kind == LossKind::Table
        || kind == LossKind::TextBox
        || kind == LossKind::TrackedChange
}

#[cfg(test)]
mod tests;
