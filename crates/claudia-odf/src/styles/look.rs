//! What of a style is a look: something other than what is so anyway.

use std::collections::BTreeMap;

use claudia_office_package::{Unread, UnreadKind, XmlName};

use crate::namespaces::{FO, STYLE};

/// Something that a style says of how paragraphs or words look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookProperty {
    /// Its name.
    pub name: XmlName,
    /// What is said of it.
    pub value: String,
}

/// How a paragraph looks when nobody chose anything, by the name of each property.
pub(super) type PlainLook<'s> = BTreeMap<&'s XmlName, &'s str>;

/// Values with which a property says that there is nothing special.
const NOTHING_SPECIAL: [&str; 14] = [
    "none",
    "normal",
    "false",
    "auto",
    "start",
    "left",
    "lr-tb",
    "lr",
    "page",
    "no-limit",
    "transparent",
    "baseline",
    "100%",
    "",
];

/// Whether a property says more than that something is as it is anyway.
pub(super) fn says_something(property: &Unread, plain_look: &PlainLook<'_>) -> bool {
    if is_no_look(&property.name) {
        return false;
    }
    let plain = plain_look.get(&property.name).copied();
    // Two values can both say that there is nothing special, as `page` and `lr-tb` do of the direction of writing.
    plain != Some(property.raw.as_str())
        && !(is_nothing_special(property.kind, &property.raw)
            && plain.is_none_or(|plain| is_nothing_special(property.kind, plain)))
}

fn is_nothing_special(kind: UnreadKind, value: &str) -> bool {
    if kind == UnreadKind::Element {
        is_empty_element(value)
    } else {
        NOTHING_SPECIAL.contains(&value) || is_zero(value)
    }
}

/// Whether the property is about something that nobody sees: the language, for spelling, the numbers of revisions, and how
/// many lines stay together at the end of a page.
fn is_no_look(name: &XmlName) -> bool {
    let local = name.local.as_str();
    let is_language = ["language", "country", "script", "rfc-language-tag"]
        .iter()
        .any(|start| {
            local
                .strip_prefix(start)
                .is_some_and(|rest| ["", "-asian", "-complex"].contains(&rest))
        });
    let is_known = name.is(&FO, local) || name.is(&STYLE, local);
    matches!(local, "rsid" | "paragraph-rsid" | "orphans" | "widows") || (is_language && is_known)
}

/// Whether the value is a zero of any unit: `0in`, `0cm`, `0%`.
fn is_zero(value: &str) -> bool {
    let number = value.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
    number.parse().is_ok_and(|number: f64| number == 0.0)
}

/// Whether the element, as a file has it, has neither attributes nor anything in it: no tab stops, say.
fn is_empty_element(raw: &str) -> bool {
    let is_open_tag = |tag: &str| !tag.contains([' ', '\t', '\n', '\r', '/']);
    raw.split_once("></")
        .is_some_and(|(tag, rest)| is_open_tag(tag) && rest.matches('<').count() == 0)
}
