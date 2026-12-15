//! Nothing: the parameters of a method that takes none, the answer of one that says nothing more than that it ran.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// `{}`, and nothing else. In TypeScript `Record<string, never>`: an empty interface would accept any value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("tsType" = "Record<string, never>"))]
pub struct Empty {}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn nothing_is_an_empty_object_and_refuses_anything_in_it() {
        assert_eq!(serde_json::to_value(Empty {}).unwrap(), json!({}));
        assert!(serde_json::from_value::<Empty>(json!({"offset": 4})).is_err());
    }

    #[test]
    fn nothing_says_its_typescript_type_in_the_schema() {
        let schema = schemars::schema_for!(Empty).to_value();
        assert_eq!(schema["tsType"], json!("Record<string, never>"));
    }
}
