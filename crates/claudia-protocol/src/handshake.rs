//! The handshake (protocol 4, part 3b): `hello`, the client's first frame, and the core's `welcome`.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize, Serializer};

use crate::ids::{BranchId, ConnectionId, Role, User, Version};
use crate::session::{Checkpoint, Person, Presence};
use crate::session_events::WhyOut;

/// The version of the protocol these types describe (D3006).
pub const PROTOCOL: u32 = 4;

/// The version a hello asks for and a welcome confirms: always [`PROTOCOL`] on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ProtocolVersion;

impl Serialize for ProtocolVersion {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u32(PROTOCOL)
    }
}

impl<'de> Deserialize<'de> for ProtocolVersion {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let version = u32::deserialize(deserializer)?;
        if version == PROTOCOL {
            Ok(Self)
        } else {
            Err(de::Error::custom(format!(
                "protocol {version} is not spoken here, {PROTOCOL} is"
            )))
        }
    }
}

impl JsonSchema for ProtocolVersion {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "ProtocolVersion".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "const": PROTOCOL })
    }
}

/// The client's first frame; credentials change with the cryptography (M9).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Hello {
    /// The version the client speaks.
    pub protocol: ProtocolVersion,
    /// Who.
    pub user: User,
    /// Their password; with `one_time_code`, the one they choose.
    pub password: String,
    /// The one-time code of somebody invited, who opens the document for the first time (D3195).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one_time_code: Option<String>,
    /// Make the document if there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub create: Option<bool>,
    /// What the new document is called, when this hello makes it (D3097).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Create it from this file, as [`FileToImport::import`](crate::imports::FileToImport) names it; with `create` only
    /// (D3255).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import: Option<String>,
    /// The language of the window's interface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    /// The recovery key, instead of a password.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_key: Option<String>,
    /// An access link's secret.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<String>,
}

impl std::fmt::Debug for Hello {
    /// Leaves everything out, so that no name, password or code reaches a log.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hello").finish_non_exhaustive()
    }
}

/// The apps of claudia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum App {
    /// Text.
    Composes,
    /// Sheets.
    Computes,
    /// Slides.
    Creates,
}

/// What the core holds back from a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    /// The most characters one request may put in.
    pub max_text: u32,
}

/// The core's answer to a hello it accepts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Welcome {
    /// The version spoken on this connection.
    pub protocol: ProtocolVersion,
    /// Every version the core speaks (D3006).
    pub supported: Vec<u32>,
    /// Who.
    pub user: User,
    /// What they may do.
    pub role: Role,
    /// Why they are out of the document, whose text they can only copy now; none when they are its user (D3195).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out: Option<WhyOut>,
    /// The document's id.
    pub doc: String,
    /// What the document is called; empty when it has no name (D3097).
    pub name: String,
    /// Its app.
    pub app: App,
    /// The line this window works on.
    pub branch: BranchId,
    /// The state it has reached.
    pub version: Version,
    /// This window's connection.
    pub id: ConnectionId,
    /// Its colour.
    pub color: String,
    /// The language the core speaks to it.
    pub locale: String,
    /// The other windows.
    pub people: Vec<Person>,
    /// Where they are.
    pub presence: Vec<Presence>,
    /// The saved states.
    pub checkpoints: Vec<Checkpoint>,
    /// What the core holds back.
    pub limits: Limits,
    /// Whether this hello made the document: show the recovery key.
    pub created: bool,
    /// Whether one of the document's connections has caught up now (D3164); the `connected` event says when it
    /// changes.
    pub connected: bool,
    /// Whether the device counts itself apart now, which shows the "Not connected" bar (D3129); never with
    /// `connected`.
    pub apart: bool,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_hello_says_protocol_4() {
        let hello: Hello = serde_json::from_value(json!({"protocol": 4, "user": "ann", "password": "pw"})).unwrap();
        assert_eq!(hello.user, User("ann".to_owned()));
        assert_eq!(serde_json::to_value(&hello).unwrap()["protocol"], json!(4));
    }

    #[test]
    fn a_hello_prints_neither_who_nor_with_what() {
        let hello = json!({"protocol": 4, "user": "ann", "password": "pw-1", "one_time_code": "K7QM-4PXR"});
        let hello: Hello = serde_json::from_value(hello).unwrap();
        assert_eq!(format!("{hello:?}"), "Hello { .. }");
    }

    #[test]
    fn a_hello_in_another_protocol_is_refused_with_a_reason() {
        let error = serde_json::from_value::<Hello>(json!({"protocol": 3, "user": "ann", "password": "pw"}))
            .unwrap_err()
            .to_string();
        assert!(error.contains("protocol 3 is not spoken here, 4 is"), "{error}");
    }

    #[test]
    fn the_version_is_a_constant_in_the_schema() {
        let schema = schemars::schema_for!(Hello).to_value();
        assert_eq!(schema["properties"]["protocol"]["const"], json!(4));
    }
}
