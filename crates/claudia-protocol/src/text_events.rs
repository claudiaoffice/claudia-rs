//! The events of composes' text (protocol 4, part 3g): id operations the core has placed (D3011). A client applies
//! them to the text chunks it holds and moves nothing else, since every anchor stays valid.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::nullable::Nullable;

use crate::composes::{PageSetup, Proposal};
use crate::ids::StyleId;
use crate::text::{CharId, CharRange, ParagraphId, TextChunk};

/// A change of the text, by anyone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum TextEvent {
    /// New characters right after a visible one.
    Insert {
        /// The character they follow.
        after: CharId,
        /// The characters.
        chunk: TextChunk,
    },
    /// A paragraph break: a paragraph begins.
    Paragraph {
        /// The character it follows.
        after: CharId,
        /// The paragraph break.
        paragraph: ParagraphId,
        /// The new paragraph's style.
        style: StyleId,
    },
    /// Characters gone; a paragraph break among them joins two paragraphs.
    Delete {
        /// What is gone.
        char_ranges: Vec<CharRange>,
    },
    /// Paragraphs moved, from one to another.
    Move {
        /// The first paragraph moved.
        first: ParagraphId,
        /// The last paragraph moved.
        last: ParagraphId,
        /// The paragraph they now stand before; none: at the end.
        #[schemars(with = "Nullable<ParagraphId>")]
        before: Option<ParagraphId>,
    },
    /// A paragraph's style changed.
    Style {
        /// The paragraph.
        paragraph: ParagraphId,
        /// Its new style.
        style: StyleId,
    },
    /// A paragraph's languages changed: its own, and the marks on its words.
    Languages {
        /// The paragraph.
        paragraph: ParagraphId,
        /// Its own language; none: the document's.
        #[schemars(with = "Nullable<String>")]
        language: Option<String>,
        /// The words with a language of their own.
        marks: Vec<LanguageMark>,
    },
}

/// Words with a language of their own (P2P design, decision 17).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LanguageMark {
    /// The words.
    pub char_range: CharRange,
    /// Their language; none: the paragraph's.
    #[schemars(with = "Nullable<String>")]
    pub language: Option<String>,
}

/// Proposals that are new or changed: replace what is held under their ids.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposalsEvent {
    /// The proposals.
    pub items: Vec<Proposal>,
}

/// The page changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PageEvent {
    /// The new page.
    pub setup: PageSetup,
}

/// The document's language changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LanguageEvent {
    /// The new language.
    pub language: String,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_text_event_says_its_operation_in_op() {
        let event: TextEvent = serde_json::from_value(json!({
            "op": "paragraph", "after": ["r1", 4], "paragraph": ["r2", 0], "style": "body"
        }))
        .unwrap();
        assert_eq!(
            event,
            TextEvent::Paragraph {
                after: CharId("r1".to_owned(), 4),
                paragraph: ParagraphId(CharId("r2".to_owned(), 0)),
                style: StyleId("body".to_owned()),
            }
        );
    }

    #[test]
    fn an_insert_carries_its_characters_as_a_text_chunk_in_chunk() {
        let event = TextEvent::Insert {
            after: CharId("r1".to_owned(), 4),
            chunk: TextChunk {
                series: "r2".to_owned(),
                start: 0,
                text: "Hi".to_owned(),
                author: None,
                via: None,
                language: None,
            },
        };
        let wire = json!({
            "op": "insert", "after": ["r1", 4],
            "chunk": {"series": "r2", "start": 0, "text": "Hi", "author": null, "via": null}
        });
        assert_eq!(serde_json::to_value(&event).unwrap(), wire);
        assert_eq!(serde_json::from_value::<TextEvent>(wire).unwrap(), event);
    }

    #[test]
    fn a_move_to_the_end_says_so_with_null() {
        let event = TextEvent::Move {
            first: ParagraphId(CharId("a".to_owned(), 0)),
            last: ParagraphId(CharId("b".to_owned(), 0)),
            before: None,
        };
        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            json!({"op": "move", "first": ["a", 0], "last": ["b", 0], "before": null})
        );
    }

    #[test]
    fn a_delete_names_what_is_gone_in_char_ranges_not_spans() {
        let range = json!({"from": ["a", 0], "to": ["a", 3]});
        let event = TextEvent::Delete {
            char_ranges: vec![CharRange {
                from: CharId("a".to_owned(), 0),
                to: CharId("a".to_owned(), 3),
            }],
        };
        let wire = json!({"op": "delete", "char_ranges": [range]});
        assert_eq!(serde_json::to_value(&event).unwrap(), wire);
        assert_eq!(serde_json::from_value::<TextEvent>(wire).unwrap(), event);
        assert!(serde_json::from_value::<TextEvent>(json!({"op": "delete", "spans": [range]})).is_err());
    }

    #[test]
    fn a_language_mark_names_its_words_in_char_range_not_span() {
        let range = json!({"from": ["a", 0], "to": ["a", 3]});
        let mark: LanguageMark = serde_json::from_value(json!({"char_range": range, "language": "de"})).unwrap();
        assert_eq!(mark.char_range.to, CharId("a".to_owned(), 3));
        assert!(serde_json::from_value::<LanguageMark>(json!({"span": range, "language": "de"})).is_err());
    }

    #[test]
    fn there_is_no_split_and_no_join() {
        assert!(serde_json::from_value::<TextEvent>(json!({"op": "split", "paragraph": ["a", 0]})).is_err());
        assert!(serde_json::from_value::<TextEvent>(json!({"op": "join", "paragraph": ["a", 0]})).is_err());
    }
}
