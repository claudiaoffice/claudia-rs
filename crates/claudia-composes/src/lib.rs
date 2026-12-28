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
//!
//! An [`ExchangeText`] is a text as plain values, without ids, history or branches: what an import makes, its creating
//! step with it, and what an export reads from a branch (D3241).
//!
//! A [`ComposeView`] is the text as it is now for somebody who may only look, with nothing deleted and no history (D3198).
//!
//! A [`StepDescription`] says what a step did to the text, for the history (D3109).

mod anchor;
mod compose_view;
mod exchange_text;
mod paragraphs;
mod session_stretch;
mod step_description;
mod typing;

pub use anchor::TextAnchor;
pub use compose_view::{COMPOSE_VIEW_FORMAT, ComposeView, ComposeViewError, ViewParagraph, ViewSource};
pub use exchange_text::{EXCHANGE_TEXT_LIMIT, ExchangeText, TextTooLong, body_key, bytes_in_creating_step};
pub use paragraphs::{Paragraph, TextChunk, paragraphs};
pub use step_description::{STEP_WORDS_LENGTH, StepDescription, StepWords};
pub use typing::{ReplaceTextCommand, TextTyping, TypingEnding, TypingError, TypingFailure, TypingOutcome};
