//! The `command` event (protocol 4, part 3d): a step was applied. A viewer hears its step and version only; whoever
//! may read the history hears all five fields of what the step was, never some of them.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::ids::{StepId, User, Version};
use crate::nullable::Nullable;
use crate::session::Origin;

/// The id of a request, as the client chose it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum RequestId {
    /// A number.
    Number(i64),
    /// A string.
    Text(String),
}

/// A step was applied, by anyone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "WireCommandEvent", into = "WireCommandEvent")]
pub struct CommandEvent {
    /// The step.
    pub step: StepId,
    /// The state reached.
    pub version: Version,
    /// The request of this connection that caused it (D3011).
    pub cause: Option<RequestId>,
    /// What the step was; none for a viewer.
    pub detail: Option<StepDetail>,
}

/// What a step was, as the history shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepDetail {
    /// Who; none: claudia.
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

/// The event as it travels: the five fields of the detail side by side, each of which may be left out.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireCommandEvent {
    step: StepId,
    version: Version,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cause: Option<RequestId>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    author: Field<User>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    origin: Option<Origin>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    summary: Option<String>,
}

impl TryFrom<WireCommandEvent> for CommandEvent {
    type Error = &'static str;

    fn try_from(wire: WireCommandEvent) -> Result<Self, Self::Error> {
        let detail = match (wire.author, wire.origin, wire.time, wire.label, wire.summary) {
            (Field::Present(author), Some(origin), Some(time), Some(label), Some(summary)) => Some(StepDetail {
                author,
                origin,
                time,
                label,
                summary,
            }),
            (Field::Missing, None, None, None, None) => None,
            _ => return Err("a command event names all of author, origin, time, label and summary, or none of them"),
        };
        Ok(Self {
            step: wire.step,
            version: wire.version,
            cause: wire.cause,
            detail,
        })
    }
}

impl From<CommandEvent> for WireCommandEvent {
    fn from(event: CommandEvent) -> Self {
        let (author, origin, time, label, summary) = match event.detail {
            Some(detail) => (
                Field::Present(detail.author),
                Some(detail.origin),
                Some(detail.time),
                Some(detail.label),
                Some(detail.summary),
            ),
            None => (Field::Missing, None, None, None, None),
        };
        Self {
            step: event.step,
            version: event.version,
            cause: event.cause,
            author,
            origin,
            time,
            label,
            summary,
        }
    }
}

/// A field that may be left out and, when present, may be `null`: the author of a step, who is `null` for claudia.
#[derive(Debug, Default)]
enum Field<T> {
    /// Left out.
    #[default]
    Missing,
    /// There, maybe `null`.
    Present(Option<T>),
}

impl<T> Field<T> {
    fn is_missing(&self) -> bool {
        matches!(self, Self::Missing)
    }
}

impl<T: Serialize> Serialize for Field<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Present(value) => value.serialize(serializer),
            Self::Missing => serializer.serialize_none(),
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Field<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Option::<T>::deserialize(deserializer).map(Self::Present)
    }
}

/// Written by hand: a viewer's event or the whole detail, which a derived schema cannot say.
impl JsonSchema for CommandEvent {
    fn schema_name() -> Cow<'static, str> {
        "CommandEvent".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let step = generator.subschema_for::<StepId>();
        let version = generator.subschema_for::<Version>();
        let cause = generator.subschema_for::<RequestId>();
        let author = generator.subschema_for::<Nullable<User>>();
        let origin = generator.subschema_for::<Origin>();
        json_schema!({
            "description": "A step was applied, by anyone: a viewer hears its step and version only.",
            "anyOf": [
                {
                    "type": "object",
                    "properties": { "step": step, "version": version, "cause": cause },
                    "required": ["step", "version"],
                    "additionalProperties": false,
                },
                {
                    "type": "object",
                    "properties": {
                        "step": step,
                        "version": version,
                        "cause": cause,
                        "author": author,
                        "origin": origin,
                        "time": { "type": "string" },
                        "label": { "type": "string" },
                        "summary": { "type": "string" },
                    },
                    "required": ["step", "version", "author", "origin", "time", "label", "summary"],
                    "additionalProperties": false,
                },
            ],
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn step() -> CommandEvent {
        CommandEvent {
            step: StepId("d1:3".to_owned()),
            version: Version("v3".to_owned()),
            cause: None,
            detail: None,
        }
    }

    #[test]
    fn a_viewer_hears_a_step_and_its_version_only() {
        assert_eq!(
            serde_json::to_value(step()).unwrap(),
            json!({"step": "d1:3", "version": "v3"})
        );
        let read: CommandEvent = serde_json::from_value(json!({"step": "d1:3", "version": "v3"})).unwrap();
        assert_eq!(read, step());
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
    fn a_step_by_claudia_has_a_null_author_which_is_sent() {
        let event = CommandEvent {
            detail: Some(StepDetail {
                author: None,
                origin: Origin::Do,
                time: "t".to_owned(),
                label: "l".to_owned(),
                summary: "s".to_owned(),
            }),
            ..step()
        };
        let wire = serde_json::to_value(&event).unwrap();
        assert_eq!(wire["author"], json!(null));
        assert_eq!(serde_json::from_value::<CommandEvent>(wire).unwrap(), event);
    }

    #[test]
    fn a_detail_with_some_of_its_fields_is_refused() {
        for partial in [
            json!({"step": "s", "version": "v", "author": "ann", "origin": "do"}),
            json!({"step": "s", "version": "v", "author": null}),
            json!({"step": "s", "version": "v", "author": "a", "origin": "do", "time": "t", "label": "l"}),
        ] {
            let error = serde_json::from_value::<CommandEvent>(partial).unwrap_err().to_string();
            assert!(error.contains("or none of them"), "{error}");
        }
    }

    #[test]
    fn a_command_event_refuses_what_it_does_not_know() {
        assert!(serde_json::from_value::<CommandEvent>(json!({"step": "s", "version": "v", "revision": 4})).is_err());
    }

    #[test]
    fn the_schema_says_a_viewers_event_or_the_whole_detail() {
        let schema = schemars::schema_for!(CommandEvent).to_value();
        let [viewer, detail] = schema["anyOf"].as_array().unwrap().as_slice() else {
            panic!("two shapes")
        };
        assert_eq!(viewer["required"], json!(["step", "version"]));
        assert_eq!(
            detail["required"],
            json!(["step", "version", "author", "origin", "time", "label", "summary"])
        );
        assert_eq!(detail["additionalProperties"], json!(false));
    }
}
