//! The events of composes' text (protocol 4, part 3g): id operations the core has placed (D3011). A client applies
//! them to the text chunks it holds and moves nothing else, since every anchor stays valid; a provisional id is
//! renamed once, by `named` (D3120). One `text` event carries every operation of one change, in order, so that a
//! client applies them at once; a change a request of this connection caused carries the request's id as `cause`, so
//! that the window recognises its own edits (D3011, D3127).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::nullable::Nullable;

use crate::command_event::RequestId;
use crate::composes::{PageSetup, Proposal};
use crate::ids::StyleId;
use crate::text::{CharId, CharRange, ParagraphId, TextChunk};

/// The `text` event (D3127): one change of the text, by anyone, as the operations that make it, in order. Its
/// operations are applied together: a replacement's delete and insert never show apart. It carries no version: the
/// version a client has reached changes with the next `command` event or answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextEventBatch {
    /// The request of this connection that caused it (D3011); left out for anyone else's change, and for one no
    /// request caused, such as a session's release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<RequestId>,
    /// The operations, in the order they apply.
    pub operations: Vec<TextEvent>,
}

/// One operation of a change of the text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum TextEvent {
    /// New characters right after a visible one, or at the head of the text (D3122).
    Insert {
        /// The character they follow; none: the head of the text.
        #[schemars(with = "Nullable<CharId>")]
        after: Option<CharId>,
        /// The characters.
        chunk: TextChunk,
    },
    /// A paragraph break: a paragraph begins.
    Paragraph {
        /// The character it follows; none: the head of the text, before the first paragraph break (D3122, D3073).
        #[schemars(with = "Nullable<CharId>")]
        after: Option<CharId>,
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

/// To the typing window only: a lock session ended, and each provisional id of it that survived became a real id
/// (D3120). The window renames them wherever it holds them; nothing it draws changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NamedEvent {
    /// The session's id series, `~k`.
    pub series: ProvisionalSeries,
    /// What its characters became, a run of consecutive counters each.
    pub ids: Vec<ProvisionalName>,
}

/// A lock session's id series, `~k` (D3120): the series of a provisional id, which only the typing window holds,
/// and which `named` renames once. A type of its own, so that a client keeps provisional ids apart.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct ProvisionalSeries(pub String);

/// One entry of `named` (D3120): the `count` characters `[series, from]` to `[series, from + count - 1]` became `to`
/// and the `count - 1` characters counted on from it in its id series.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProvisionalName {
    /// The counter of the first provisional id.
    pub from: u32,
    /// The real id it became.
    pub to: CharId,
    /// How many consecutive counters became consecutive ones.
    pub count: u32,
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

/// The page changed, by anyone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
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

    fn chunk(series: &str, start: u32, text: &str) -> TextChunk {
        TextChunk {
            series: series.to_owned(),
            start,
            text: text.to_owned(),
            author: None,
            via: None,
            language: None,
        }
    }

    #[test]
    fn a_change_the_windows_own_request_caused_echoes_its_id_as_cause_once_for_all_its_operations() {
        let batch = TextEventBatch {
            cause: Some(RequestId::Number(7)),
            operations: vec![
                TextEvent::Delete {
                    char_ranges: vec![CharRange {
                        from: CharId("a".to_owned(), 8),
                        to: CharId("~2".to_owned(), 2),
                    }],
                },
                TextEvent::Insert {
                    after: Some(CharId("a".to_owned(), 7)),
                    chunk: chunk("~2", 7, "x"),
                },
            ],
        };
        let wire = json!({"cause": 7, "operations": [
            {"op": "delete", "char_ranges": [{"from": ["a", 8], "to": ["~2", 2]}]},
            {"op": "insert", "after": ["a", 7],
             "chunk": {"series": "~2", "start": 7, "text": "x", "author": null, "via": null}},
        ]});
        assert_eq!(serde_json::to_value(&batch).unwrap(), wire);
        assert_eq!(serde_json::from_value::<TextEventBatch>(wire).unwrap(), batch);
    }

    #[test]
    fn someone_elses_change_has_no_cause() {
        let batch: TextEventBatch = serde_json::from_value(json!({"operations": []})).unwrap();
        assert_eq!(batch.cause, None);
        assert_eq!(serde_json::to_value(&batch).unwrap(), json!({"operations": []}));
        assert!(serde_json::from_value::<TextEventBatch>(json!({"op": "delete", "char_ranges": []})).is_err());
    }

    #[test]
    fn a_paragraph_break_at_the_head_of_the_text_follows_null() {
        let event = TextEvent::Paragraph {
            after: None,
            paragraph: ParagraphId(CharId("a".to_owned(), 9)),
            style: StyleId("body".to_owned()),
        };
        let wire = json!({"op": "paragraph", "after": null, "paragraph": ["a", 9], "style": "body"});
        assert_eq!(serde_json::to_value(&event).unwrap(), wire);
        assert_eq!(serde_json::from_value::<TextEvent>(wire).unwrap(), event);
    }

    #[test]
    fn named_says_which_real_id_each_run_of_a_sessions_provisional_ids_became() {
        let named = NamedEvent {
            series: ProvisionalSeries("~1".to_owned()),
            ids: vec![ProvisionalName {
                from: 1,
                to: CharId("a".to_owned(), 5),
                count: 5,
            }],
        };
        let wire = json!({"series": "~1", "ids": [{"from": 1, "to": ["a", 5], "count": 5}]});
        assert_eq!(serde_json::to_value(&named).unwrap(), wire);
        assert_eq!(serde_json::from_value::<NamedEvent>(wire).unwrap(), named);
    }

    #[test]
    fn a_text_event_says_its_operation_in_op() {
        let event: TextEvent = serde_json::from_value(json!({
            "op": "paragraph", "after": ["r1", 4], "paragraph": ["r2", 0], "style": "body"
        }))
        .unwrap();
        assert_eq!(
            event,
            TextEvent::Paragraph {
                after: Some(CharId("r1".to_owned(), 4)),
                paragraph: ParagraphId(CharId("r2".to_owned(), 0)),
                style: StyleId("body".to_owned()),
            }
        );
    }

    #[test]
    fn an_insert_carries_its_characters_as_a_text_chunk_in_chunk() {
        let event = TextEvent::Insert {
            after: Some(CharId("r1".to_owned(), 4)),
            chunk: chunk("r2", 0, "Hi"),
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
