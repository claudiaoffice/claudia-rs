//! The state of composes beyond its text chunks (protocol 4, part 3e): proposals, the page, and what a command answers.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::ids::{ProposalId, StyleId, User, Version};
use crate::later::TypedLater;
use crate::nullable::Nullable;
use crate::text::{CharRange, ParagraphId, TextParagraph};

/// What a command answers, unless it says more (D3010, D3012).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Done {
    /// The state reached.
    pub version: Version,
    /// Whether the step waits behind a lock.
    pub waiting: bool,
}

/// Where a proposal stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProposalState {
    /// Waiting for an answer.
    Open,
    /// Taken into the text.
    Accepted,
    /// Turned down.
    Rejected,
    /// Put aside without an answer.
    Dismissed,
    /// Taken back by its author.
    Withdrawn,
}

/// A change somebody proposes, or a remark.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    /// Its id.
    pub id: ProposalId,
    /// Who proposes it.
    pub author: User,
    /// The words it is about.
    pub char_range: CharRange,
    /// The words as they were.
    pub original: String,
    /// What they would become; none: a remark.
    #[schemars(with = "Nullable<String>")]
    pub replacement: Option<String>,
    /// Why.
    pub reason: String,
    /// Where it stands.
    pub state: ProposalState,
    /// Whether the words changed since.
    pub outdated: bool,
}

/// Portrait or landscape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    /// Taller than wide.
    Portrait,
    /// Wider than tall.
    Landscape,
}

/// The page, its lengths in mpt, thousandths of a point (D904). Its paper is known by its size: it has no name that could
/// say something else (D3287). Each side is 25 to 1200 mm long, and the margins leave at least 10 mm, whichever way the
/// page lies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PageSetup {
    /// The width of its paper standing upright: the short side. The core takes the two sides in either order.
    pub width: u32,
    /// The height of its paper standing upright: the long side.
    pub height: u32,
    /// Portrait or landscape.
    pub orientation: Orientation,
    /// The margins of the page as it lies: top, right, bottom, left.
    pub margins: (u32, u32, u32, u32),
    /// Whether each page has its number on it.
    pub page_numbers: bool,
}

/// A paragraph in a read: a line of its text, for people and the ai.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ParagraphSummary {
    /// The paragraph.
    pub id: ParagraphId,
    /// Its place, counted from 0, for people (D3008).
    pub index: u32,
    /// Its style.
    pub style: StyleId,
    /// Its text.
    pub text: String,
    /// Its label, as in protocol 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<TypedLater>,
    /// The name it can be referred to by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// The whole state of an app, as `snapshot` sends it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "app", rename_all = "snake_case")]
pub enum AppState {
    /// Composes' state.
    Composes(ComposesState),
    /// Computes' state, typed with M7.
    Computes(UntypedState),
    /// Creates' state, typed with M6.
    Creates(UntypedState),
}

/// Composes' state; what is not named here is typed with M4 and M5.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ComposesState {
    /// The paragraphs.
    pub paragraphs: Vec<TextParagraph>,
    /// The open proposals.
    pub proposals: Vec<Proposal>,
    /// The page.
    pub page: PageSetup,
    /// The rest, as in protocol 3.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

/// The state of an app whose milestone has not typed it yet, as in protocol 3.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct UntypedState {
    /// All of it.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_state_says_its_app() {
        let state: AppState = serde_json::from_value(json!({
            "app": "composes", "paragraphs": [], "proposals": [],
            "page": {"width": 595_276, "height": 841_890, "orientation": "portrait",
                     "margins": [70_866, 70_866, 70_866, 70_866], "page_numbers": false},
            "styles": {}
        }))
        .unwrap();
        let AppState::Composes(composes) = state else {
            panic!("composes")
        };
        assert_eq!(composes.page.margins, (70_866, 70_866, 70_866, 70_866));
        assert!(composes.rest.contains_key("styles"));
    }

    #[test]
    fn a_remark_proposes_no_replacement() {
        let mut wire = json!({
            "id": "p1", "author": "ai", "char_range": {"from": ["a", 0], "to": ["a", 3]}, "original": "Thsi",
            "replacement": null, "reason": "a typo?", "state": "open", "outdated": false
        });
        let proposal: Proposal = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(proposal.replacement, None);
        let range = wire["char_range"].take();
        wire["span"] = range;
        assert!(
            serde_json::from_value::<Proposal>(wire).is_err(),
            "the words are in char_range, not span"
        );
    }
}
