//! The program itself: its data folder and the files it keeps there.

mod data_folder;
mod document_folder;
mod durable;
mod random;
mod settings;
mod versioned;

pub use data_folder::DataFolder;
pub use document_folder::DocumentFolder;
pub use settings::Settings;
