//! Which kind of `OpenDocument` file something is.

use std::fmt;

use claudia_office_package::XmlName;

use crate::namespaces::OFFICE;

/// A kind of `OpenDocument` file, or of an object inside one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OdfKind {
    /// A text (`.odt`), a template for one (`.ott`), a text for the web (`.oth`), or one made of several files (`.odm`).
    Text,
    /// A table (`.ods`).
    Spreadsheet,
    /// A presentation (`.odp`).
    Presentation,
    /// A drawing (`.odg`).
    Drawing,
    /// A chart (`.odc`).
    Chart,
    /// A formula (`.odf`).
    Formula,
    /// A picture (`.odi`).
    Image,
    /// A database (`.odb`).
    Database,
}

const MEDIA_TYPES: &str = "application/vnd.oasis.opendocument.";

impl OdfKind {
    /// The kind of something of this media type; `None` for one that is not of `OpenDocument`. Templates and the like are
    /// of the kind they are for.
    #[must_use]
    pub fn of_media_type(media_type: &str) -> Option<Self> {
        let name = media_type.trim().strip_prefix(MEDIA_TYPES)?;
        let name = name.strip_suffix("-template").unwrap_or(name);
        Some(match name {
            "text" | "text-master" | "text-web" => Self::Text,
            "spreadsheet" => Self::Spreadsheet,
            "presentation" => Self::Presentation,
            "graphics" => Self::Drawing,
            "chart" => Self::Chart,
            "formula" => Self::Formula,
            "image" => Self::Image,
            "base" | "database" => Self::Database,
            _ => return None,
        })
    }

    /// The kind whose content is an element of this name in `office:body`.
    pub(crate) fn of_content(name: &XmlName) -> Option<Self> {
        if !name.is(&OFFICE, &name.local) {
            return None;
        }
        Some(match name.local.as_str() {
            "text" => Self::Text,
            "spreadsheet" => Self::Spreadsheet,
            "presentation" => Self::Presentation,
            "drawing" => Self::Drawing,
            "chart" => Self::Chart,
            "image" => Self::Image,
            "database" => Self::Database,
            _ => return None,
        })
    }
}

impl fmt::Display for OdfKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Text => "a text",
            Self::Spreadsheet => "a spreadsheet",
            Self::Presentation => "a presentation",
            Self::Drawing => "a drawing",
            Self::Chart => "a chart",
            Self::Formula => "a formula",
            Self::Image => "a picture",
            Self::Database => "a database",
        })
    }
}
