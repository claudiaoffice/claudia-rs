//! The engine of composes (`claudia-composes`): its text model, read from the kernel's content. It knows nothing of
//! the network, the store or the protocol.
//!
//! A text, one of the kernel's sequences of characters, reads as [`paragraphs`], each named by its paragraph break and
//! holding its visible characters as [`TextChunk`]s with their ids. A [`TextAnchor`] names a place in a text by the
//! character before it, and turns into an offset and back, so that a caret or a selection stays put while others type.
//!
//! [`TextTyping`] makes the typing window's edits, protocol 4's one command [`ReplaceTextCommand`], through lock
//! sessions: keystrokes go into the live session, and an edit of a paragraph break is a step of its own (D3120,
//! D3121).

mod anchor;
mod paragraphs;
mod session_stretch;
mod typing;

pub use anchor::TextAnchor;
pub use paragraphs::{Paragraph, TextChunk, paragraphs};
pub use typing::{ReplaceTextCommand, TextTyping, TypingEnding, TypingError, TypingFailure, TypingOutcome};
