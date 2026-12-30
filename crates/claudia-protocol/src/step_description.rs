//! What a step did, for its line in the history (D3109): typed, so that the client says it in the person's language.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What a step did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum StepDescription {
    /// It created the document.
    Created {},
    /// It put words in.
    Typed {
        /// The words put in.
        words: StepWords,
    },
    /// It took words out.
    Deleted {
        /// The words taken out.
        words: StepWords,
    },
    /// It took words out and put others in.
    Replaced {
        /// The words taken out.
        deleted: StepWords,
        /// The words put in.
        typed: StepWords,
    },
    /// It put in a paragraph break and nothing else.
    NewParagraph {},
    /// It took out a paragraph break and nothing else.
    JoinedParagraphs {},
    /// It merged branches, and changed no text itself.
    Merged {},
    /// It changed the page, and nothing else.
    ChangedPage {},
    /// Something this build has no words for.
    Other {},
}

/// The words a step typed or deleted, from their start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StepWords {
    /// At most 40 characters; a paragraph break among them reads as a space.
    pub text: String,
    /// Whether there were more.
    pub cut: bool,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_description_is_told_by_its_kind() {
        let words = |text: &str| StepWords {
            text: text.to_owned(),
            cut: false,
        };
        for (description, wire) in [
            (StepDescription::Created {}, json!({"kind": "created"})),
            (
                StepDescription::Typed { words: words("Hi") },
                json!({"kind": "typed", "words": {"text": "Hi", "cut": false}}),
            ),
            (
                StepDescription::Replaced {
                    deleted: words("a"),
                    typed: words("b"),
                },
                json!({"kind": "replaced", "deleted": {"text": "a", "cut": false}, "typed": {"text": "b", "cut": false}}),
            ),
            (StepDescription::ChangedPage {}, json!({"kind": "changed_page"})),
            (StepDescription::NewParagraph {}, json!({"kind": "new_paragraph"})),
            (
                StepDescription::JoinedParagraphs {},
                json!({"kind": "joined_paragraphs"}),
            ),
        ] {
            assert_eq!(serde_json::to_value(&description).unwrap(), wire);
            assert_eq!(serde_json::from_value::<StepDescription>(wire).unwrap(), description);
        }
    }

    #[test]
    fn a_description_refuses_what_it_does_not_know() {
        for wrong in [
            json!({"kind": "restyled"}),
            json!({"kind": "created", "words": {"text": "Hi", "cut": false}}),
            json!({"kind": "typed"}),
        ] {
            assert!(serde_json::from_value::<StepDescription>(wrong).is_err());
        }
    }
}
