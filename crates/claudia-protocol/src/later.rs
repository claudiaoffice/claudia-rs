//! What protocol 4 does not type yet: a shape kept as in protocol 3, typed in the rethink of the milestone that
//! rebuilds the module behind it (protocol 4, part 3).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A value whose shape is as in protocol 3, until the rethink of its milestone types it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct TypedLater(pub serde_json::Value);
