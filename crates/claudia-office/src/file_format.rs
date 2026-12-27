//! The file formats of other programs that claudia imports and exports.

/// The file format of an office file. Each story that brings one adds it here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileFormat {
    /// A Word document, `.docx`.
    Docx,
    /// An `OpenDocument` text, `.odt`.
    Odt,
}

impl FileFormat {
    /// Every file format of this build.
    pub const ALL: [Self; 2] = [Self::Docx, Self::Odt];

    /// Its name in the documents people keep (D3247), which never changes: also what its files' names end in.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Docx => "docx",
            Self::Odt => "odt",
        }
    }

    /// The file format named `code`; `None` for one this build does not know.
    #[must_use]
    pub fn of_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|format| format.code() == code)
    }
}
