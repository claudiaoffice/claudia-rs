//! The events of M2 (protocol 4, part 3d). An event a request of this connection caused carries the request's id as
//! `cause` (D3011).

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};

use crate::ids::{BranchId, ConnectionId, Role, StepId, User};
use crate::nullable::Nullable;
use crate::region::Region;
use crate::session::Branch;
#[cfg(doc)]
use crate::session::UndoState;
use crate::text::{CharId, CharRange};

/// What its author can undo and redo now ([`UndoState`] and the author); only to that author.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HistoryEvent {
    /// Whether there is a step to undo.
    pub can_undo: bool,
    /// Whether there is a step to redo.
    pub can_redo: bool,
    /// What undo would undo, for the menu.
    pub undo_label: String,
    /// What redo would redo, for the menu.
    pub redo_label: String,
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
    /// What is locked; none where the core does not know it yet (D3130).
    #[schemars(with = "Nullable<Region>")]
    pub region: Option<Region>,
    /// Who holds it; none when their name is not known here: "another device" (D3130).
    #[schemars(with = "Nullable<User>")]
    pub held_by: Option<User>,
}

/// A waiting step was let through, after the release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReleasedEvent {
    /// The step.
    pub step: StepId,
}

/// The device's connection to other devices on this document changed (D3164, D3129): both fields together, so that a
/// window never sees `apart` and `connected` both true.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConnectedEvent {
    /// One of the document's connections has caught up (D3164): the connection indicator.
    pub connected: bool,
    /// The device counts itself apart: no connection caught up for a second, on a document that met another device
    /// before (the design skeleton's Q1). Never with `connected`. The "Not connected to other devices" bar shows
    /// while it is true, and not on a device that never met another (D3129).
    pub apart: bool,
}

/// A note for the window of the person whose claim won a race (the design skeleton's §2.5): another person's step
/// waited behind their words, and was let through at their release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OtherWaitedEvent {
    /// The step that waited.
    pub step: StepId,
    /// Who made it; none when their name is not known here: "another device".
    #[schemars(with = "Nullable<User>")]
    pub user: Option<User>,
}

/// Work done offline is offered for merging (D3012); or, after both devices wrote while apart, the other's branch, its
/// label their name (the design skeleton's Q7).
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

/// What somebody types in words they hold, before it is a step (D3120): `text` stands in place of the characters of
/// `char_range`, right after `after`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewData {
    /// The character right before the words held; none: they begin the text. A character range cannot be empty, so
    /// this places a preview whose words were all deleted (D3120).
    #[schemars(with = "Nullable<CharId>")]
    pub after: Option<CharId>,
    /// The words held, by real ids only (D3120).
    pub char_range: CharRange,
    /// What they read now.
    pub text: String,
    /// How many characters of `text` come before the caret of the person typing, counted in Unicode scalar values
    /// (D3123), not in UTF-16 code units: a client converts.
    pub caret: u32,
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
    fn a_preview_names_the_words_held_in_char_range_not_span() {
        let range = json!({"from": ["a", 0], "to": ["a", 3]});
        let preview: PreviewData =
            serde_json::from_value(json!({"after": null, "char_range": range, "text": "Thus", "caret": 4})).unwrap();
        assert_eq!(preview.char_range.from, CharId("a".to_owned(), 0));
        assert!(
            serde_json::from_value::<PreviewData>(json!({"after": null, "span": range, "text": "Thus", "caret": 4}))
                .is_err()
        );
    }

    #[test]
    fn a_preview_places_its_text_after_a_character_and_says_where_the_caret_stands_in_it() {
        let preview = PreviewData {
            after: Some(CharId("a".to_owned(), 14)),
            char_range: CharRange {
                from: CharId("a".to_owned(), 15),
                to: CharId("a".to_owned(), 26),
            },
            text: "brown red fox jumps".to_owned(),
            caret: 9,
        };
        let wire = json!({
            "after": ["a", 14], "char_range": {"from": ["a", 15], "to": ["a", 26]},
            "text": "brown red fox jumps", "caret": 9
        });
        assert_eq!(serde_json::to_value(&preview).unwrap(), wire);
        assert_eq!(serde_json::from_value::<PreviewData>(wire).unwrap(), preview);
    }

    #[test]
    fn connected_says_whether_and_other_waited_names_whose_step_waited_or_null() {
        assert_eq!(
            serde_json::to_value(ConnectedEvent {
                connected: false,
                apart: true
            })
            .unwrap(),
            json!({"connected": false, "apart": true})
        );
        let note: OtherWaitedEvent = serde_json::from_value(json!({"step": "b:4", "user": null})).unwrap();
        assert_eq!(note.user, None);
        assert_eq!(
            serde_json::to_value(OtherWaitedEvent {
                step: StepId("b:4".to_owned()),
                user: Some(User("Ben".to_owned())),
            })
            .unwrap(),
            json!({"step": "b:4", "user": "Ben"})
        );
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
    fn the_history_event_is_the_undo_state_and_its_author_and_nothing_else() {
        let event = HistoryEvent {
            can_undo: true,
            can_redo: false,
            undo_label: "Typing".to_owned(),
            redo_label: String::new(),
            author: None,
        };
        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            json!({"can_undo": true, "can_redo": false, "undo_label": "Typing", "redo_label": "", "author": null})
        );
        let extra = json!({"can_undo": true, "can_redo": false, "undo_label": "", "redo_label": "", "author": null,
                           "revision": 4});
        assert!(serde_json::from_value::<HistoryEvent>(extra).is_err());
    }
}
