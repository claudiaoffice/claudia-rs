//! The engine of composes (`claudia-composes`): its text model, read from the kernel's content. It knows nothing of
//! the network, the store or the protocol.
//!
//! A text, one of the kernel's sequences of characters, reads as [`paragraphs`], each named by its paragraph break and
//! holding its visible characters as [`Chunk`]s with their ids.

mod anchor;
mod paragraphs;

pub use anchor::Anchor;
pub use paragraphs::{Chunk, Paragraph, paragraphs};
