//! The program itself: its data folder and the files it keeps there.

mod document_folder;
mod durable;
mod random;
mod settings;
mod versioned;

pub use document_folder::DocumentFolder;
pub use settings::Settings;
