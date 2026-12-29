//! Protocol 4, the protocol between the core and its clients, as Rust types (`doc/protocol/protocol-4.md`).
//!
//! The types are the one source of the protocol's shapes (D3011): they derive the JSON Schema that
//! `cargo xtask protocol` writes to `doc/protocol/protocol-4.schema.json`, and the web's TypeScript is generated from
//! that file (D3015). The methods of M4 to M10 are typed in the rethink of their milestone.

pub mod command_event;
pub mod composes;
pub mod empty;
pub mod errors;
pub mod exports;
pub mod handshake;
pub mod ids;
pub mod imports;
pub mod later;
pub mod nullable;
pub mod office_files;
pub mod presence_events;
pub mod previews;
pub mod region;
pub mod session;
pub mod session_events;
pub mod session_methods;
pub mod step_description;
pub mod table;
pub mod text;
pub mod text_events;
pub mod text_methods;

use schemars::generate::SchemaSettings;

use crate::errors::ProtocolError;
use crate::exports::FetchFile;
use crate::handshake::{Hello, Welcome};
use crate::imports::{FileToImport, ImportEnded, ImportRefused};
use schemars::{Schema, json_schema};

/// Where the schema is kept, from the repository's root.
pub const SCHEMA_PATH: &str = "doc/protocol/protocol-4.schema.json";

/// The JSON Schema of protocol 4 (draft-07, D3015): the handshake, every method and every event typed so far, the
/// error of an answer that failed, the lines of the answer to a file sent for import, what fetches an exported file, and
/// the types they use as named definitions.
#[must_use]
pub fn schema() -> Schema {
    let mut generator = SchemaSettings::draft07().into_generator();
    let methods = table::methods(&mut generator);
    let events = table::events(&mut generator);
    let hello = generator.subschema_for::<Hello>();
    let welcome = generator.subschema_for::<Welcome>();
    let error = generator.subschema_for::<ProtocolError>();
    let file_to_import = generator.subschema_for::<FileToImport>();
    let import_refused = generator.subschema_for::<ImportRefused>();
    let import_ended = generator.subschema_for::<ImportEnded>();
    let fetch_file = generator.subschema_for::<FetchFile>();
    let mut definitions = generator.take_definitions(true);
    definitions.insert("Methods".to_owned(), methods.to_value());
    definitions.insert("Events".to_owned(), events.to_value());
    json_schema!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "title": "Protocol",
        "description": "Protocol 4 between the core and its clients (doc/protocol/protocol-4.md).",
        "type": "object",
        "properties": {
            "hello": hello,
            "welcome": welcome,
            "methods": { "$ref": "#/definitions/Methods" },
            "events": { "$ref": "#/definitions/Events" },
            "error": error,
            "file_to_import": file_to_import,
            "import_refused": import_refused,
            "import_ended": import_ended,
            "fetch_file": fetch_file,
        },
        "required": ["hello", "welcome", "methods", "events", "error", "file_to_import", "import_refused", "import_ended", "fetch_file"],
        "additionalProperties": false,
        "definitions": definitions,
    })
}

/// [`schema`] as the text kept in [`SCHEMA_PATH`]: pretty, with a line break at the end.
///
/// # Panics
///
/// Never: a schema is JSON, and JSON can always be written.
#[must_use]
pub fn schema_text() -> String {
    #[expect(clippy::expect_used, reason = "serde_json writes any Value; a failure is a bug")]
    let text = serde_json::to_string_pretty(&schema()).expect("a schema is JSON");
    text + "\n"
}
