//! The table of protocol 4: every method with its parameters, answer and effect, and every event with its data. One
//! list each, from which both the Rust side ([`METHODS`], [`EVENTS`]) and the schema are made, so they cannot differ.

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde_json::{Map, Value};

use crate::empty::Empty;
use crate::text_events::TextEvent;
use crate::text_methods::Look;

/// What running a method does to the document (D2026); it decides who may run it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Reads, for anybody.
    Read,
    /// Reads what a window shows; a replay may answer it from the past.
    View,
    /// Changes the document: one step of its history.
    Command,
    /// Changes how it prints.
    Print,
    /// Moves in its history.
    History,
    /// Tells the others something, without changing the document.
    Shared,
    /// Changes who may do what.
    People,
    /// Concerns this window alone.
    Private,
}

/// A method of the protocol: its name and its effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Method {
    /// Its name on the wire.
    pub name: &'static str,
    /// What running it does to the document.
    pub effect: Effect,
}

macro_rules! protocol_table {
    (
        methods { $($method:ident($params:ty) -> $answer:ty, $effect:ident;)* }
        events { $($event:ident: $data:ty;)* }
    ) => {
        /// Every method of protocol 4 typed so far, in the order of the table.
        pub const METHODS: &[Method] = &[$(Method { name: stringify!($method), effect: Effect::$effect }),*];

        /// The name of every event of protocol 4 typed so far, in the order of the table.
        pub const EVENTS: &[&str] = &[$(stringify!($event)),*];

        /// The schema of the methods: for each, its parameters, its answer and its effect.
        pub(crate) fn methods(generator: &mut SchemaGenerator) -> Schema {
            let mut properties = Map::new();
            $(properties.insert(
                stringify!($method).to_owned(),
                method::<$params, $answer>(generator, Effect::$effect),
            );)*
            table("Methods", "Every method: its parameters, its answer and its effect.", &properties)
        }

        /// The schema of the events: for each, what its data carries.
        pub(crate) fn events(generator: &mut SchemaGenerator) -> Schema {
            let mut properties = Map::new();
            $(properties.insert(stringify!($event).to_owned(), generator.subschema_for::<$data>().to_value());)*
            table("Events", "Every event: what its data carries.", &properties)
        }
    };
}

protocol_table! {
    methods {
        look(Look) -> Empty, View;
    }
    events {
        text: TextEvent;
    }
}

fn method<P: JsonSchema, A: JsonSchema>(generator: &mut SchemaGenerator, effect: Effect) -> Value {
    json_schema!({
        "type": "object",
        "properties": {
            "params": generator.subschema_for::<P>(),
            "result": generator.subschema_for::<A>(),
            "effect": { "const": effect.name() },
        },
        "required": ["params", "result", "effect"],
        "additionalProperties": false,
    })
    .to_value()
}

fn table(title: &str, description: &str, properties: &Map<String, Value>) -> Schema {
    let required: Vec<&String> = properties.keys().collect();
    json_schema!({
        "title": title,
        "description": description,
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

impl Effect {
    /// Its name on the wire.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::View => "view",
            Self::Command => "command",
            Self::Print => "print",
            Self::History => "history",
            Self::Shared => "shared",
            Self::People => "people",
            Self::Private => "private",
        }
    }
}
