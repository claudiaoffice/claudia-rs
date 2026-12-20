//! The previews a window is shown (P2P design, decision 26; D3120, D3133): what others type in words they hold, before
//! it is a step, outside the history.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ids::User;
use crate::nullable::Nullable;
use crate::text::{CharId, CharRange};

/// Every preview the window is to show now, which replaces those it showed (D3133): one that is not among them is
/// gone, and an empty list says that none is left. Sent when the set changes; at a release, before the text event
/// with the real characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewsEvent {
    /// The previews.
    pub items: Vec<Preview>,
}

/// What somebody types in words they hold, before it is a step (D3120, D3133): `text` stands in place of the
/// characters of `char_range`, right after `after`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Preview {
    /// Names the preview while it lasts, so that a client tells which one a new set replaces; a client keeps it
    /// opaque (D3133).
    pub id: String,
    /// Who types; none when their name is not known here, as in D3130. The device's author in another window is
    /// named, as `own_window` says (D3133).
    #[schemars(with = "Nullable<User>")]
    pub user: Option<User>,
    /// Whether it is typed in another window of this device, by its author: a client tells "you, in another window"
    /// by this alone, never by comparing names (D3133).
    pub own_window: bool,
    /// The character right before the words held; none: they begin the text (D3120).
    #[schemars(with = "Nullable<CharId>")]
    pub after: Option<CharId>,
    /// The words held, by real ids only, the ones the typist deleted included (D3120); none when they hold no
    /// character that was there before: `text` then goes right after `after`, in place of nothing (D3133).
    #[schemars(with = "Nullable<CharRange>")]
    pub char_range: Option<CharRange>,
    /// What they read now.
    pub text: String,
    /// How many characters of `text` come before the caret of the person typing, counted in Unicode scalar values
    /// (D3123), not in UTF-16 code units: a client converts.
    pub caret: u32,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_preview_places_its_text_after_a_character_names_who_types_and_where_the_caret_stands() {
        let preview = Preview {
            id: "~2".to_owned(),
            user: Some(User("Ana".to_owned())),
            own_window: true,
            after: Some(CharId("a".to_owned(), 14)),
            char_range: Some(CharRange {
                from: CharId("a".to_owned(), 15),
                to: CharId("a".to_owned(), 26),
            }),
            text: "brown red fox jumps".to_owned(),
            caret: 9,
        };
        let wire = json!({
            "id": "~2", "user": "Ana", "own_window": true, "after": ["a", 14], "char_range": {"from": ["a", 15], "to": ["a", 26]},
            "text": "brown red fox jumps", "caret": 9
        });
        assert_eq!(serde_json::to_value(&preview).unwrap(), wire);
        assert_eq!(serde_json::from_value::<Preview>(wire).unwrap(), preview);
    }

    #[test]
    fn a_preview_of_words_that_held_no_character_before_has_no_char_range() {
        let wire = json!({"id": "~1", "user": null, "own_window": false, "after": null, "char_range": null, "text": "Thus", "caret": 4});
        let preview: Preview = serde_json::from_value(wire).unwrap();
        assert_eq!(preview.char_range, None);
        assert_eq!((preview.user, preview.own_window), (None, false));
    }

    #[test]
    fn the_previews_event_is_the_whole_set_and_says_none_by_an_empty_list() {
        assert_eq!(
            serde_json::to_value(PreviewsEvent { items: Vec::new() }).unwrap(),
            json!({"items": []})
        );
        assert!(serde_json::from_value::<PreviewsEvent>(json!({"items": [], "number": 3})).is_err());
    }
}
