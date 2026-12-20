//! Presence as each window holds it (D3107): the words others hold and where the other windows are, each
//! event the window's whole set now, sent when it changed, as `previews` is. An item names this
//! device's author in another window with `own_window`; `user` is a person's name, null only where it is not known
//! here, as in `other_waited` and `waiting` (D3130).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ids::User;
use crate::nullable::Nullable;
use crate::text::{CharId, CharRange};

/// Every stretch of words someone else holds now, as the window is to mark them and keep out of them (D3120); none:
/// nobody else holds any. The window that types sees no mark of its own lock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HeldEvent {
    /// The held words, each once.
    pub items: Vec<HeldWords>,
}

/// Words someone holds: `after` and every character from there to the end of `char_range`, as `PreviewData` places
/// them (D3107).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HeldWords {
    /// What names them, the same as the preview of what is typed there: `~k` for a lock session of this device.
    pub id: String,
    /// Who holds them; none when their name is not known here: "another device" (D3130).
    #[schemars(with = "Nullable<User>")]
    pub user: Option<User>,
    /// Whether this device's author holds them in another window, "her in another window": `user` is then her name.
    pub own_window: bool,
    /// The character right before the words held; none: they begin the text.
    #[schemars(with = "Nullable<CharId>")]
    pub after: Option<CharId>,
    /// The words held, by real ids only (D3120); none when there are none, as after all of them were deleted.
    #[schemars(with = "Nullable<CharRange>")]
    pub char_range: Option<CharRange>,
}

/// Where every other window on the document is now, each that shows a caret or a selection; none: no other shows
/// anything.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PeopleEvent {
    /// The other windows, each once.
    pub items: Vec<WindowPlace>,
}

/// Where another window is, by real ids only (D3120): a caret in words its author types in is placed by the preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WindowPlace {
    /// What names it: its connection's id, in decimal.
    pub id: String,
    /// Whose it is; none when their name is not known here: "another device" (D3130).
    #[schemars(with = "Nullable<User>")]
    pub user: Option<User>,
    /// Whether it is another window of this device's author: `user` is then her name.
    pub own_window: bool,
    /// Its caret; none when it is not shown.
    #[schemars(with = "Nullable<CaretPlace>")]
    pub caret: Option<CaretPlace>,
    /// Its selection, from one end to the other.
    #[schemars(with = "Nullable<CharRange>")]
    pub selection: Option<CharRange>,
}

/// Where a caret is: right after a character, or at the start of the text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CaretPlace {
    /// The character the caret is right after; none: the start of the text.
    #[schemars(with = "Nullable<CharId>")]
    pub after: Option<CharId>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn held_words_of_the_other_window_say_so_and_name_her() {
        let held = HeldEvent {
            items: vec![HeldWords {
                id: "~2".to_owned(),
                user: Some(User("Ana".to_owned())),
                own_window: true,
                after: None,
                char_range: Some(CharRange {
                    from: CharId("a".to_owned(), 1),
                    to: CharId("a".to_owned(), 4),
                }),
            }],
        };
        assert_eq!(
            serde_json::to_value(&held).unwrap(),
            json!({"items": [{"id": "~2", "user": "Ana", "own_window": true, "after": null,
                "char_range": {"from": ["a", 1], "to": ["a", 4]}}]})
        );
    }

    #[test]
    fn a_caret_at_the_start_of_the_text_is_after_nothing() {
        let place: WindowPlace = serde_json::from_value(
            json!({"id": "1", "user": null, "own_window": false, "caret": {"after": null},
                "selection": null}),
        )
        .unwrap();
        assert_eq!(place.caret, Some(CaretPlace { after: None }));
        let hidden: WindowPlace = serde_json::from_value(
            json!({"id": "1", "user": "Ana", "own_window": true, "caret": null, "selection": null}),
        )
        .unwrap();
        assert_eq!(hidden.caret, None);
        assert!(
            serde_json::from_value::<WindowPlace>(json!({"id": "1", "user": "Ana", "caret": null, "selection": null}))
                .is_err(),
            "own_window is required"
        );
    }
}
