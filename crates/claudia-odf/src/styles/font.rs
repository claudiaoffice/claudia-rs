//! The fonts of a file. A style names a font by a name of the file's own, such as `Wingdings1`, and a list says which one that
//! is.

use claudia_office_package::xml_type;

use crate::namespaces::{STYLE, SVG};

xml_type! {
    /// The fonts that the styles of a part name.
    pub struct FontFaces {
        /// Each of them.
        children faces: FontFace = STYLE "font-face",
    }
}
xml_type! {
    /// A font.
    pub struct FontFace {
        /// The name by which a style refers to it.
        attribute name: String = STYLE "name",
        /// The name that people know it by, which may stand in quotes.
        attribute family: String = SVG "font-family",
    }
}

/// The name of a font family without the quotes around it.
pub(super) fn without_quotes(family: &str) -> &str {
    family.trim().trim_matches(['\'', '"'])
}
