//! Where a document is kept on disk. For now this is the unencrypted store, [`JsonLinesStore`]: one file of JSON
//! Lines per document, readable with `jq`, appended to, each line checked by a CRC (D3087), and its saved session in a
//! file beside it (D3088). M9 brings the encrypted document file beside it, behind the same trait, [`Store`] (D3035).
//!
//! [`Store`]: claudia_core::storage::Store

mod base64;
mod compact;
mod crc;
mod durable;
mod error;
mod guard;
mod index;
mod json_lines;
mod record;
mod session;

pub use error::Error;
pub(crate) use error::io_error;
pub use json_lines::JsonLinesStore;
pub use record::FORMAT as FILE_FORMAT;
