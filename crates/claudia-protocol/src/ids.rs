//! Ids (D3007): opaque strings the core makes, compared only for equality. A character's id is the exception: it is
//! a pair, [`CharId`](crate::text::CharId), so that a client can count within an id series (D3013).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

macro_rules! string_ids {
    ($($(#[doc = $doc:literal])* $name:ident;)*) => {$(
        $(#[doc = $doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
        #[serde(transparent)]
        pub struct $name(pub String);
    )*};
}

string_ids! {
    /// An object on a page, a slide or a sheet.
    ObjectId;
    /// A slide of creates.
    SlideId;
    /// A sheet of computes.
    SheetId;
    /// A table.
    TableId;
    /// A style of the style book.
    StyleId;
    /// A row of a sheet or of a table.
    RowId;
    /// A column of a sheet or of a table.
    ColumnId;
    /// One step of the history: its device and counter (P2P design, decision 5).
    StepId;
    /// A line of the history: the main one, an offline branch, a restore, a removal.
    BranchId;
    /// A saved checkpoint; the number people see is derived from the order.
    CheckpointId;
    /// The state a replica has reached, a version vector (D3010).
    Version;
    /// A name in the document's list of people.
    User;
    /// A proposal of a change, or a remark.
    ProposalId;
}

/// One window's connection to the core, for presence and joined and left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct ConnectionId(pub u32);

/// What a person may do with a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Everything, people and keys included.
    Owner,
    /// Change the document.
    Editor,
    /// Read it.
    Viewer,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_id_is_a_bare_string_on_the_wire() {
        assert_eq!(serde_json::to_value(StyleId("body".to_owned())).unwrap(), json!("body"));
        assert_eq!(serde_json::to_value(ConnectionId(4)).unwrap(), json!(4));
    }

    #[test]
    fn a_role_is_its_name() {
        assert_eq!(serde_json::to_value(Role::Editor).unwrap(), json!("editor"));
        assert!(serde_json::from_value::<Role>(json!("admin")).is_err());
    }
}
