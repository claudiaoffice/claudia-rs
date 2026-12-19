//! The schema of a field that is always sent but may be `null`: `T | null` in TypeScript, not `field?: T`.
//!
//! The field stays an `Option<T>` in Rust and names this type in `#[schemars(with = "Nullable<T>")]`. Without it,
//! schemars would mark the field as one that may be left out, which the core never does.

use std::borrow::Cow;
use std::marker::PhantomData;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};

/// The schema of `T` or `null`, for a field that is always present.
pub struct Nullable<T>(PhantomData<T>);

impl<T: JsonSchema> JsonSchema for Nullable<T> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        format!("Nullable_{}", T::schema_name()).into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({ "anyOf": [generator.subschema_for::<T>(), { "type": "null" }] })
    }
}

#[cfg(test)]
mod tests {
    use schemars::JsonSchema;
    use serde::{Deserialize, Serialize};
    use serde_json::json;

    use super::*;

    #[derive(Serialize, Deserialize, JsonSchema)]
    struct Authored {
        #[schemars(with = "Nullable<String>")]
        author: Option<String>,
    }

    #[test]
    fn a_nullable_field_is_required_and_may_be_null() {
        let schema = schemars::schema_for!(Authored).to_value();
        assert_eq!(schema["required"], json!(["author"]));
        assert_eq!(
            schema["properties"]["author"],
            json!({"anyOf": [{"type": "string"}, {"type": "null"}]})
        );
    }

    #[test]
    fn a_nullable_field_is_sent_as_null() {
        assert_eq!(
            serde_json::to_value(Authored { author: None }).unwrap(),
            json!({"author": null})
        );
    }
}
