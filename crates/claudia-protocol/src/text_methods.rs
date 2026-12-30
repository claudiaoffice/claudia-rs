//! The methods of composes' text (protocol 4, part 3f): their parameters and answers.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[cfg(doc)]
use crate::composes::Done;
use crate::composes::{PageSetup, ParagraphSummary};
use crate::ids::{ProposalId, StyleId, Version};
use crate::later::TypedLater;
use crate::nullable::Nullable;
use crate::text::{CharId, CharRange, ParagraphId, TextParagraph};

/// `paragraphs`' answer: the whole text, and what its paragraphs refer to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Paragraphs {
    /// The state reached.
    pub version: Version,
    /// The style book, as in protocol 3.
    pub styles: TypedLater,
    /// The lists, as in protocol 3.
    pub lists: TypedLater,
    /// The numbering schemes, as in protocol 3.
    pub schemes: TypedLater,
    /// The paragraphs, in order.
    pub paragraphs: Vec<TextParagraph>,
}

/// `replace_text`: remove a character range (and its paragraph breaks), then put text after a character, or at the
/// head of the text (D3122). Its characters may be provisional ids of the window's lock session (D3120): one the core
/// cannot resolve is refused with `not_found`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReplaceText {
    /// The text goes right after this character; none: at the head of the text, before its first character (D3122).
    /// The start of a paragraph is after its paragraph break, never null.
    #[schemars(with = "Nullable<CharId>")]
    pub after: Option<CharId>,
    /// What to remove first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove: Option<CharRange>,
    /// What to put in; a line break makes a paragraph.
    pub text: String,
}

/// `replace_words`: replace an appearance of words in a paragraph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReplaceWords {
    /// The paragraph.
    pub paragraph: ParagraphId,
    /// The words.
    pub find: String,
    /// What they become.
    pub text: String,
    /// Which appearance, counted from 1; none: the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occurrence: Option<u32>,
}

/// What a command that writes text answers: [`Done`], and more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Written {
    /// The state reached.
    pub version: Version,
    /// Whether the step waits behind a lock (D3012).
    pub waiting: bool,
    /// The last character put in, or the one it went after; none when nothing was put in at the head of the text
    /// (D3122). Provisional while the window's lock session lives (D3120).
    #[schemars(with = "Nullable<CharId>")]
    pub cursor: Option<CharId>,
}

/// A paragraph, named by its id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OneParagraph {
    /// The paragraph.
    pub paragraph: ParagraphId,
}

/// What `add_paragraph_after` answers: [`Done`], and more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ParagraphAdded {
    /// The state reached.
    pub version: Version,
    /// Whether the step waits behind a lock (D3012).
    pub waiting: bool,
    /// The new paragraph.
    pub paragraph: ParagraphId,
}

/// `add_paragraphs`: paragraphs from text, one per line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddParagraphs {
    /// The paragraph they follow; none: at the start.
    #[schemars(with = "Nullable<ParagraphId>")]
    pub after: Option<ParagraphId>,
    /// Their text.
    pub text: String,
    /// Their style; none: the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<StyleId>,
}

/// What `add_paragraphs` answers: [`Done`], and more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ParagraphsAdded {
    /// The state reached.
    pub version: Version,
    /// Whether the step waits behind a lock (D3012).
    pub waiting: bool,
    /// The new paragraphs, in order.
    pub paragraphs: Vec<ParagraphId>,
}

/// `move_section`: a heading with the paragraphs under it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveSection {
    /// The heading.
    pub heading: ParagraphId,
    /// The paragraph it goes before; none: at the end.
    #[schemars(with = "Nullable<ParagraphId>")]
    pub before: Option<ParagraphId>,
}

/// `set_style`: a paragraph's style.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetStyle {
    /// The paragraph.
    pub paragraph: ParagraphId,
    /// Its new style.
    pub style: StyleId,
}

/// `set_paragraph_language`: the language of whole paragraphs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetParagraphLanguage {
    /// The paragraphs.
    pub paragraphs: Vec<ParagraphId>,
    /// Their language; none: the document's.
    #[schemars(with = "Nullable<String>")]
    pub language: Option<String>,
}

/// `set_words_language`: the language of words, a mark from character to character (P2P design, decision 17).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetWordsLanguage {
    /// The words.
    pub char_ranges: Vec<CharRange>,
    /// Their language; none: the paragraph's.
    #[schemars(with = "Nullable<String>")]
    pub language: Option<String>,
}

/// `propose`: a change of words, or a remark on them; the ai's only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Propose {
    /// The words.
    pub char_range: CharRange,
    /// Why.
    pub reason: String,
    /// What they would become; none: a remark.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement: Option<String>,
}

/// `propose_words`: as `propose`, for an appearance of words in a paragraph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposeWords {
    /// The paragraph.
    pub paragraph: ParagraphId,
    /// The words.
    pub find: String,
    /// Which appearance, counted from 1; none: the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occurrence: Option<u32>,
    /// Why.
    pub reason: String,
    /// What they would become; none: a remark.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement: Option<String>,
}

/// What `propose` and `propose_words` answer: [`Done`], and more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Proposed {
    /// The state reached.
    pub version: Version,
    /// Whether the step waits behind a lock (D3012).
    pub waiting: bool,
    /// The new proposal.
    pub proposal: ProposalId,
}

/// `accept_proposal` and `reject_proposal`: which one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OneProposal {
    /// The proposal.
    pub id: ProposalId,
}

/// `look` and `hold`: where the caret is, and how many words on each side the others see or the lock holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Look {
    /// The caret is after this character.
    pub at: CharId,
    /// Words on each side; none: 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<u32>,
}

/// `read_paragraphs`: a stretch of paragraphs, for the ai.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadParagraphs {
    /// The first; none: the first of the document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<ParagraphId>,
    /// How many.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    /// Only those that contain these words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub containing: Option<String>,
}

/// What `read_paragraphs` answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ParagraphsRead {
    /// The state reached.
    pub version: Version,
    /// How many paragraphs the document has.
    pub total: u32,
    /// The paragraphs read.
    pub paragraphs: Vec<ParagraphSummary>,
    /// The next to read; none: that was the last.
    #[schemars(with = "Nullable<ParagraphId>")]
    pub more: Option<ParagraphId>,
}

/// What `outline` answers: the headings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Outline {
    /// The state reached.
    pub version: Version,
    /// How many paragraphs the document has.
    pub total: u32,
    /// The headings, in order.
    pub headings: Vec<ParagraphSummary>,
}

/// A heading with the paragraphs under it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Section {
    /// The heading.
    pub heading: ParagraphId,
    /// Its level, from 1.
    pub level: u32,
    /// The last paragraph of the section.
    pub last: ParagraphId,
    /// How many paragraphs it has, for people (D3008).
    pub paragraphs: u32,
}

/// What `sections` answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Sections {
    /// The state reached.
    pub version: Version,
    /// The sections, in order.
    pub sections: Vec<Section>,
}

/// `set_page`: the page. Refused with `paper_size` or `no_room` when there can be no such page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPage {
    /// The new page.
    pub setup: PageSetup,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn typing_puts_text_after_a_character_and_removes_nothing() {
        let typing: ReplaceText = serde_json::from_value(json!({"after": ["r1", 4], "text": "a"})).unwrap();
        assert_eq!(typing.remove, None);
        assert!(serde_json::from_value::<ReplaceText>(json!({"paragraph": 0, "start": 4, "text": "a"})).is_err());
    }

    #[test]
    fn written_says_the_commands_answer_and_the_cursor_in_one_object() {
        let written = Written {
            version: Version("v2".to_owned()),
            waiting: false,
            cursor: Some(CharId("r1".to_owned(), 5)),
        };
        assert_eq!(
            serde_json::to_value(&written).unwrap(),
            json!({"version": "v2", "waiting": false, "cursor": ["r1", 5]})
        );
        let old = json!({"version": "v2", "waiting": false, "cursor": ["r1", 5], "offset": 5});
        assert!(
            serde_json::from_value::<Written>(old).is_err(),
            "no position travels back"
        );
    }

    #[test]
    fn typing_at_the_head_of_the_text_puts_it_after_null_and_may_answer_a_null_cursor() {
        let typing: ReplaceText = serde_json::from_value(json!({"after": null, "text": "\u{2029}"})).unwrap();
        assert_eq!(typing.after, None);
        assert_eq!(
            serde_json::to_value(&typing).unwrap(),
            json!({"after": null, "text": "\u{2029}"})
        );
        let written: Written =
            serde_json::from_value(json!({"version": "v2", "waiting": false, "cursor": null})).unwrap();
        assert_eq!(written.cursor, None);
    }

    #[test]
    fn marking_words_with_a_language_names_them_in_char_ranges_not_spans() {
        let range = json!({"from": ["a", 0], "to": ["a", 3]});
        let marking: SetWordsLanguage =
            serde_json::from_value(json!({"char_ranges": [range], "language": "fr"})).unwrap();
        assert_eq!(marking.char_ranges[0].from, CharId("a".to_owned(), 0));
        assert!(serde_json::from_value::<SetWordsLanguage>(json!({"spans": [range], "language": "fr"})).is_err());
    }

    #[test]
    fn a_proposal_names_its_words_in_char_range_not_span() {
        let range = json!({"from": ["a", 0], "to": ["a", 3]});
        let propose: Propose = serde_json::from_value(json!({"char_range": range, "reason": "a typo?"})).unwrap();
        assert_eq!(propose.char_range.to, CharId("a".to_owned(), 3));
        assert!(serde_json::from_value::<Propose>(json!({"span": range, "reason": "a typo?"})).is_err());
    }

    #[test]
    fn adding_paragraphs_at_the_start_says_so_with_null() {
        let add: AddParagraphs = serde_json::from_value(json!({"after": null, "text": "One\nTwo"})).unwrap();
        assert_eq!(add.after, None);
    }
}
