//! The text of composes as the protocol names it (protocol 4, part 3e): characters by id, never by position.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::nullable::Nullable;

use crate::ids::{StyleId, User};
use crate::later::TypedLater;

/// A character's id: the id of its run and its counter within the run (D3013). The first character of a run is
/// `[run, start]`, the next `[run, start + 1]`. On the wire it is a pair, `["r7", 3]`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct CharId(pub String, pub u32);

/// A paragraph's id: the id of the marker that begins it, a character too (P2P design, decision 9).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct ParagraphId(pub CharId);

/// The characters from one to another, both ends inclusive (D3008).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Span {
    /// The first character.
    pub from: CharId,
    /// The last character.
    pub to: CharId,
}

/// Consecutive characters by one author, with consecutive counters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextRun {
    /// The run's id.
    pub run: String,
    /// The counter of its first character.
    pub start: u32,
    /// Its characters; a paragraph marker is not among them, it begins a [`TextParagraph`].
    pub text: String,
    /// Who wrote it; none for text that came with the document.
    #[schemars(with = "Nullable<User>")]
    pub author: Option<User>,
    /// Whom the ai wrote it for.
    #[schemars(with = "Nullable<User>")]
    pub via: Option<User>,
    /// Its language, where it differs from the paragraph's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

/// A paragraph with its visible characters, in order; the client holds no tombstones.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextParagraph {
    /// Its marker.
    pub id: ParagraphId,
    /// Its paragraph style.
    pub style: StyleId,
    /// Its visible characters, in order.
    pub runs: Vec<TextRun>,
    /// Its own language; none: the document's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// The name it can be referred to by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What it is about, for people who cannot see it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Its place in a list, as in protocol 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<TypedLater>,
    /// Its label, as in protocol 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<TypedLater>,
    /// The table of contents it generates, as in protocol 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated: Option<TypedLater>,
    /// The entries of that table, as in protocol 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entries: Option<Vec<TypedLater>>,
    /// Its fields, as in protocol 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<TypedLater>>,
    /// What its fields show, as in protocol 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<Vec<TypedLater>>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_character_is_a_pair_of_its_run_and_its_counter_on_the_wire() {
        let id = CharId("r7".to_owned(), 3);
        assert_eq!(serde_json::to_value(&id).unwrap(), json!(["r7", 3]));
        assert_eq!(serde_json::from_value::<CharId>(json!(["r7", 3])).unwrap(), id);
    }

    #[test]
    fn a_character_is_no_position() {
        assert!(serde_json::from_value::<CharId>(json!(3)).is_err());
        assert!(serde_json::from_value::<CharId>(json!(["r7", -1])).is_err());
    }

    #[test]
    fn a_span_names_its_first_and_last_character() {
        let span: Span = serde_json::from_value(json!({"from": ["a", 0], "to": ["b", 2]})).unwrap();
        assert_eq!(span.to, CharId("b".to_owned(), 2));
        assert!(serde_json::from_value::<Span>(json!({"from": ["a", 0], "to": ["b", 2], "end": 4})).is_err());
    }

    #[test]
    fn a_run_leaves_out_a_language_it_does_not_have_but_always_says_who_wrote_it() {
        let run = TextRun {
            run: "r1".to_owned(),
            start: 0,
            text: "Hi".to_owned(),
            author: None,
            via: None,
            language: None,
        };
        assert_eq!(
            serde_json::to_value(&run).unwrap(),
            json!({"run": "r1", "start": 0, "text": "Hi", "author": null, "via": null})
        );
    }

    #[test]
    fn a_paragraph_reads_with_only_what_it_must_have() {
        let paragraph: TextParagraph =
            serde_json::from_value(json!({"id": ["r1", 0], "style": "body", "runs": []})).unwrap();
        assert_eq!(paragraph.id, ParagraphId(CharId("r1".to_owned(), 0)));
        assert_eq!(paragraph.language, None);
        assert_eq!(
            serde_json::to_value(&paragraph).unwrap(),
            json!({"id": ["r1", 0], "style": "body", "runs": []})
        );
    }
}
