//! How a primitive names the sequence or register it changes, and what a register holds (D3046).

use serde::{Deserialize, Serialize};

use super::{Dot, PositionKey};

/// The name of a sequence or a register: a property of a thing, or of the document itself. The kernel never reads the
/// property; the domain chooses it, such as `"text"` for a text box's words or `"font-size"` for a style's. A sequence
/// or register is there, empty, until something is written to it, and the primitive's kind says which of the two a key
/// names: a sequence and a register with one key are two different things.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Key {
    /// The property, opaque to the kernel. It orders first, so that the registers of one property stand together.
    pub property: String,
    /// The thing the property belongs to, named by its dot; `None` for the document itself.
    pub thing: Option<Dot>,
}

impl Key {
    /// The key of `property` of the document itself.
    #[must_use]
    pub fn of_document(property: &str) -> Self {
        Self {
            property: property.to_owned(),
            thing: None,
        }
    }

    /// The key of `property` of the thing `thing`.
    #[must_use]
    pub fn of(thing: Dot, property: &str) -> Self {
        Self {
            property: property.to_owned(),
            thing: Some(thing),
        }
    }
}

/// What a register holds. The kernel reads only ids and position keys, for the views of lists and parents and, later,
/// for footprints (D3030): an id hidden inside [`Value::Bytes`] is not seen, so whatever names a thing has a register
/// of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Value {
    /// A whole number.
    Integer(i64),
    /// A text, such as a name.
    Text(String),
    /// A thing, by its dot: a parent, a style, a layout.
    Id(Dot),
    /// A place in an ordered list.
    Position(PositionKey),
    /// Anything else, encoded by the domain, such as an object's frame.
    Bytes(Vec<u8>),
}
