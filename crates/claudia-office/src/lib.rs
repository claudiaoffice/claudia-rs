//! What every import and export of an office file shares (`claudia-office`), whatever the app and the file format.
//!
//! A [`Loss`] is something that does not come along, or comes along changed (D3242): its [`LossKind`], a thing a person
//! knows, its [`LossEffect`], how many there were, and where. A [`LossReport`] holds them as a person reads them: one line
//! for each kind, what is gone before what is changed.
//!
//! The crate has no words for people: the window says them, in the person's language.
//!
//! It stands above the engines, which never learn of losses or files, and below the mappings, which report them.

mod file_format;
mod loss;
mod loss_report;
mod shown_text;

pub use file_format::FileFormat;
pub use loss::{Loss, LossEffect, LossKind, LossSpot};
pub use loss_report::LossReport;
