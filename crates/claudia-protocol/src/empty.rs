//! Nothing: the parameters of a method that takes none, the answer of one that says nothing more than that it ran.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// `{}`, and nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Empty {}
