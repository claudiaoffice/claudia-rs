//! What importing and exporting the files of other programs share: which formats this build knows, each an entry of one list
//! that says how it is read and how it is written (`formats`), and how a window is told of them and of what they lose
//! (`to_protocol`). The words are the window's.

mod formats;
#[cfg(test)]
pub(crate) mod made_up_slides;
pub(crate) mod to_protocol;

pub(crate) use formats::{DocumentToExport, OFFICE_FILE_FORMATS, OfficeFileFormat};
