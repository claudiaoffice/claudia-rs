//! The methods of composes' text (protocol 4, part 3f): their parameters and answers.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::text::CharId;

/// `look` and `hold`: where the caret is, and how many words on each side the others see or the lock holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Look {
    /// The caret is after this character.
    pub at: CharId,
    /// Words on each side; none: 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<u32>,
}
