//! The events of M2 (protocol 4, part 3d). An event a request of this connection caused carries the request's id as
//! `cause` (D3011).

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};

use crate::ids::{BranchId, ConnectionId, Role, StepId, User, Version};
use crate::nullable::Nullable;
use crate::region::Region;
use crate::session::{Branch, Origin, UndoState};
use crate::text::Span;

/// The id of a request, as the client chose it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum RequestId {
    /// A number.
    Number(i64),
    /// A string.
    Text(String),
}

/// A step was applied, by anyone; a viewer hears its step and version only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CommandEvent {
    /// The step.
    pub step: StepId,
    /// The state reached.
    pub version: Version,
    /// The request of this connection that caused it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<RequestId>,
    /// What the step was, for those who may read the history.
    #[serde(flatten)]
    pub detail: Option<StepDetail>,
}

/// What a step was, as the history shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StepDetail {
    /// Who; none: claudia.
    #[schemars(with = "Nullable<User>")]
    pub author: Option<User>,
    /// How it came about.
    pub origin: Origin,
    /// When, for people only.
    pub time: String,
    /// What it did, in a few words.
    pub label: String,
    /// What it did, as a sentence.
    pub summary: String,
}

/// What its author can undo and redo now; only to that author.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct HistoryEvent {
    /// What can be undone and redone.
    #[serde(flatten)]
    pub undo: UndoState,
    /// The author.
    #[schemars(with = "Nullable<User>")]
    pub author: Option<User>,
}

/// A window left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LeftEvent {
    /// Its connection.
    pub id: ConnectionId,
    /// Who it was.
    pub user: User,
}

/// Somebody switched to another line; only the window that switched has to snapshot again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SwitchedEvent {
    /// Who.
    pub user: User,
    /// The line left.
    pub from: BranchId,
    /// The line now worked on.
    pub to: BranchId,
}

/// A step of this window waits behind somebody's lock (D3012).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaitingEvent {
    /// The step.
    pub step: StepId,
    /// What is locked.
    pub region: Region,
    /// Who holds it.
    pub held_by: User,
}

/// A waiting step was let through, after the release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReleasedEvent {
    /// The step.
    pub step: StepId,
}

/// Work done offline is offered for merging (D3012).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OfflineBranchEvent {
    /// Its branch.
    pub branch: Branch,
}

/// Something the others should see now, which is not stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EphemeralEvent {
    /// Who sent it.
    pub sender: User,
    /// What kind it is, and what it carries.
    #[serde(flatten)]
    pub what: Ephemeral,
}

/// Written by hand so that the kinds keep their name, [`Ephemeral`]: derived, schemars inlines a flattened enum, and
/// the TypeScript generated from it calls them `EphemeralEvent1`.
impl JsonSchema for EphemeralEvent {
    fn schema_name() -> Cow<'static, str> {
        "EphemeralEvent".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "Something the others should see now, which is not stored.",
            "allOf": [
                {
                    "type": "object",
                    "properties": { "sender": generator.subschema_for::<User>() },
                    "required": ["sender"],
                },
                generator.subschema_for::<Ephemeral>(),
            ],
        })
    }
}

/// The kinds of ephemeral events, each with its data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum Ephemeral {
    /// Where somebody is.
    Presence(PresenceData),
    /// The ai is writing, or stopped.
    Typing(TypingData),
    /// What somebody types in words they hold (P2P design, decision 26).
    Preview(PreviewData),
    /// Somebody left the document's people.
    PersonLeft(PersonData),
    /// Somebody was removed from them.
    PersonRemoved(PersonData),
    /// The document has a new owner.
    OwnerChanged(OwnerData),
    /// Somebody may do something else now.
    RoleChanged(RoleData),
    /// The fonts of the server changed.
    ServerFontsChanged(crate::empty::Empty),
    /// The owner deleted the document.
    DocumentDeleted(crate::empty::Empty),
}

/// Where somebody is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PresenceData {
    /// The parts of the document they look at or hold.
    pub regions: Vec<Region>,
    /// Whether they hold them.
    pub locked: bool,
}

/// Whether the ai is writing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TypingData {
    /// It is.
    pub on: bool,
}

/// What somebody types in words they hold, before it is a step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewData {
    /// The words held.
    pub span: Span,
    /// What they read now.
    pub text: String,
}

/// A person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PersonData {
    /// Who.
    pub user: User,
}

/// The new owner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OwnerData {
    /// Who.
    pub owner: User,
}

/// A person's new role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RoleData {
    /// Who.
    pub user: User,
    /// What they may do now.
    pub role: Role,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_viewer_hears_a_step_and_its_version_only() {
        let event = CommandEvent {
            step: StepId("d1:3".to_owned()),
            version: Version("v3".to_owned()),
            cause: None,
            detail: None,
        };
        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            json!({"step": "d1:3", "version": "v3"})
        );
        let read: CommandEvent = serde_json::from_value(json!({"step": "d1:3", "version": "v3"})).unwrap();
        assert_eq!(read, event);
    }

    #[test]
    fn the_window_that_asked_hears_its_request_as_the_cause() {
        let event: CommandEvent = serde_json::from_value(json!({
            "step": "d1:3", "version": "v3", "cause": 7,
            "author": "ann", "origin": "do", "time": "2026-12-15T10:00:00Z", "label": "Typing", "summary": "typed"
        }))
        .unwrap();
        assert_eq!(event.cause, Some(RequestId::Number(7)));
        assert_eq!(event.detail.unwrap().author, Some(User("ann".to_owned())));
    }

    #[test]
    fn an_ephemeral_event_says_its_kind_beside_its_sender_and_data() {
        let event = EphemeralEvent {
            sender: User("ai".to_owned()),
            what: Ephemeral::Typing(TypingData { on: true }),
        };
        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            json!({"sender": "ai", "kind": "typing", "data": {"on": true}})
        );
        let deleted: EphemeralEvent =
            serde_json::from_value(json!({"sender": "ann", "kind": "document_deleted", "data": {}})).unwrap();
        assert_eq!(deleted.what, Ephemeral::DocumentDeleted(crate::empty::Empty {}));
    }

    #[test]
    fn the_schema_of_an_ephemeral_event_is_its_sender_and_a_named_kind() {
        let schema = schemars::schema_for!(EphemeralEvent).to_value();
        assert_eq!(schema["allOf"][0]["required"], json!(["sender"]));
        assert_eq!(
            schema["allOf"][0]["properties"]["sender"]["$ref"],
            json!("#/$defs/User")
        );
        assert_eq!(schema["allOf"][1]["$ref"], json!("#/$defs/Ephemeral"));
    }

    #[test]
    fn the_history_event_is_the_undo_state_and_its_author_in_one_object() {
        let event = HistoryEvent {
            undo: UndoState {
                can_undo: true,
                can_redo: false,
                undo_label: "Typing".to_owned(),
                redo_label: String::new(),
            },
            author: None,
        };
        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            json!({"can_undo": true, "can_redo": false, "undo_label": "Typing", "redo_label": "", "author": null})
        );
    }
}
