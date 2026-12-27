//! Importing files (D3254, D3255): which formats this build imports (`formats`), how one file is read within limits
//! (`reading`), and what was read until a document is made of it or nobody waits for it any more (`held`). Nothing here
//! touches the disk. What a file is called, its words and what it lost reach no log (coding standards §6).

mod formats;
mod held;
mod reading;

use std::sync::Arc;
use std::time::Duration;

use claudia_office::ReadLimits;
use tokio::sync::Semaphore;

pub(crate) use formats::ImportFormat;
#[cfg(test)]
pub(crate) use formats::ImportedPiece;
pub(crate) use held::{HeldImport, HeldImports};
#[cfg(test)]
pub(crate) use reading::is_picture;
pub(crate) use reading::{ReadFile, Refused};

/// What an import may take of a person's own computer, which has other things to do. The reasons are in D3254.
#[derive(Debug, Clone)]
pub(crate) struct ImportLimits {
    /// How much of one file is read, and how large it may be.
    pub(crate) file: ReadLimits,
    /// How many files are received and read at a time; the others wait.
    pub(crate) at_a_time: usize,
    /// How long nothing may come of a file on its way.
    pub(crate) silent_for: Duration,
    /// How long all of a file may take to come.
    pub(crate) receive_for: Duration,
    /// How long reading one file may take.
    pub(crate) read_for: Duration,
    /// How many files that were read are held; a further one takes the place of the oldest.
    pub(crate) held: usize,
    /// How long one is held.
    pub(crate) held_for: Duration,
}

impl Default for ImportLimits {
    fn default() -> Self {
        Self {
            file: ReadLimits {
                file_size: 128 << 20,
                unpacked_size: 512 << 20,
                held: 64 << 20,
                ..ReadLimits::default()
            },
            at_a_time: 2,
            silent_for: Duration::from_secs(30),
            receive_for: Duration::from_mins(5),
            read_for: Duration::from_secs(60),
            held: 4,
            held_for: Duration::from_mins(30),
        }
    }
}

/// The imports of a program: shared by the route that takes files in and the windows that make documents of them.
#[derive(Debug)]
pub(crate) struct Imports {
    pub(crate) limits: ImportLimits,
    formats: &'static [ImportFormat],
    pub(crate) held: Arc<HeldImports>,
    /// A permit for each file that is received or read.
    pub(crate) at_a_time: Arc<Semaphore>,
}

impl Default for Imports {
    fn default() -> Self {
        Self::new(ImportLimits::default(), formats::IMPORT_FORMATS)
    }
}

impl Imports {
    /// The imports of files of `formats` within `limits`.
    pub(crate) fn new(limits: ImportLimits, formats: &'static [ImportFormat]) -> Self {
        Self {
            held: Arc::new(HeldImports::of_at_most(limits.held)),
            at_a_time: Arc::new(Semaphore::new(limits.at_a_time)),
            formats,
            limits,
        }
    }
}
