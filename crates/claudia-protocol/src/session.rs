//! The shared types of a session (protocol 4, part 3a): people, presence, history, branches and chat.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ids::{BranchId, CheckpointId, ConnectionId, StepId, User, Version};
use crate::nullable::Nullable;
use crate::region::Region;
use crate::step_description::StepDescription;

/// A window connected to the document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Person {
    /// Its connection.
    pub id: ConnectionId,
    /// Who it is.
    pub user: User,
    /// The colour the others see it in.
    pub color: String,
}

/// Where a person is: what presence shows, and whether it is locked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Presence {
    /// Who.
    pub user: User,
    /// The parts of the document it looks at or holds.
    pub regions: Vec<Region>,
    /// Whether it holds them.
    pub locked: bool,
}

/// Whether this author can undo or redo, and what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UndoState {
    /// Whether there is a step to undo.
    pub can_undo: bool,
    /// Whether there is a step to redo.
    pub can_redo: bool,
    /// What undo would undo, for the menu.
    pub undo_label: String,
    /// What redo would redo, for the menu.
    pub redo_label: String,
}

/// A saved state of the document; the number people see is derived from the order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    /// Its id: two replicas can save one at the same time.
    pub id: CheckpointId,
    /// What it is called.
    pub label: String,
    /// Who saved it; none: claudia did.
    #[schemars(with = "Nullable<User>")]
    pub author: Option<User>,
    /// The state it marks.
    pub marks: Version,
    /// When, for people only: nothing is ordered by it.
    pub time: String,
}

/// How a step came about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// Somebody did something.
    Do,
    /// Somebody undid a step.
    Undo,
    /// Somebody redid one.
    Redo,
}

/// One entry of the visible history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LogEntry {
    /// The step.
    pub step: StepId,
    /// Who; none: a person whose name is not known here (D3130).
    #[schemars(with = "Nullable<User>")]
    pub author: Option<User>,
    /// How it came about.
    pub origin: Origin,
    /// When, for people only.
    pub time: String,
    /// What it did (D3109).
    pub description: StepDescription,
    /// The step it undid or redid.
    #[schemars(with = "Nullable<StepId>")]
    pub of: Option<StepId>,
    /// Whether its content was redacted.
    pub redacted: bool,
    /// The history of an owner's export this step imported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<Vec<OriginalEntry>>,
}

/// One entry of an imported history, as the export said it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OriginalEntry {
    /// When.
    pub when: String,
    /// Who.
    #[schemars(with = "Nullable<User>")]
    pub who: Option<User>,
    /// What.
    pub what: String,
    /// Whether it was said in the chat.
    pub said: bool,
}

/// What kind of line of the history a branch is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BranchKind {
    /// The main line.
    Main,
    /// Work done offline that crossed an edit (P2P design, decision 13).
    Offline,
    /// A restore (decision 20).
    Restore,
    /// A removal that crossed an edit (decision 14).
    Removal,
}

/// A line of the history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Branch {
    /// Its id.
    pub id: BranchId,
    /// What kind it is.
    pub kind: BranchKind,
    /// What it is called.
    pub label: String,
    /// Whether this window works on it.
    pub active: bool,
    /// The step it forked from; none: the main line, or not known here (the other's branch after both wrote apart).
    #[schemars(with = "Nullable<StepId>")]
    pub forked_from: Option<StepId>,
    /// Its last step; none: it has none.
    #[schemars(with = "Nullable<StepId>")]
    pub head: Option<StepId>,
    /// On main as somebody else wrote on it: whether this window's person wrote on it too meanwhile, not sharing the document, so
    /// that both texts are together in it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub together: bool,
}

/// Whom a chat message is for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Recipient {
    /// Everybody: `"all"`.
    All(AllPeople),
    /// One person.
    One(User),
}

/// `"all"`: everybody connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AllPeople {
    /// Everybody.
    All,
}

/// Who answered for the ai (E7.11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Via {
    /// The provider.
    pub provider: String,
    /// Its name, for people.
    pub label: String,
    /// Whether it runs elsewhere.
    pub remote: bool,
    /// What people should know about it.
    pub note: String,
}

/// A message of the chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChatMessage {
    /// Its number in the chat.
    pub number: u32,
    /// Who wrote it.
    pub author: User,
    /// Whom it is for.
    pub to: Recipient,
    /// What it says.
    pub text: String,
    /// When, for people only.
    pub time: String,
    /// The step the document was at.
    #[schemars(with = "Nullable<StepId>")]
    pub at: Option<StepId>,
    /// Whether it was redacted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redacted: Option<bool>,
    /// Who answered for the ai.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<Via>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_message_for_everybody_says_all() {
        let to: Recipient = serde_json::from_value(json!("all")).unwrap();
        assert_eq!(to, Recipient::All(AllPeople::All));
        let to: Recipient = serde_json::from_value(json!("ann")).unwrap();
        assert_eq!(to, Recipient::One(User("ann".to_owned())));
    }

    #[test]
    fn a_checkpoint_by_claudia_has_a_null_author() {
        let checkpoint = Checkpoint {
            id: CheckpointId("c1".to_owned()),
            label: "Draft".to_owned(),
            author: None,
            marks: Version("v".to_owned()),
            time: "2026-12-15T10:00:00Z".to_owned(),
        };
        assert_eq!(serde_json::to_value(&checkpoint).unwrap()["author"], json!(null));
    }

    #[test]
    fn a_branch_says_what_kind_of_line_it_is() {
        let branch: Branch = serde_json::from_value(json!({
            "id": "b2", "kind": "offline", "label": "On the train", "active": false,
            "forked_from": "d1:40", "head": "d1:52"
        }))
        .unwrap();
        assert_eq!(branch.kind, BranchKind::Offline);
    }
}
