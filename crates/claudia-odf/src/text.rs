//! What only a text has: the way from its first paragraph to its last, and writing one.

mod body;
mod text_file;
mod writer;

pub use body::{
    BodyEnd, BodyReader, DocumentBody, DocumentBodyItem, DocumentContent, DocumentContentItem, EmbeddedScript, Scripts,
    TextBody,
};
pub use text_file::{TextFile, TextStyles};
pub use writer::{NewFooter, NewPages, NewParagraphStyle, write_text_file};
