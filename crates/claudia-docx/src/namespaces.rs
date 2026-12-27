//! The namespaces of Word's own words, and which ones this library understands in alternate content.

use claudia_office_package::Namespace;
use claudia_ooxml::namespaces::{M, MC, R, V};

/// Word's words.
pub const W: Namespace = Namespace::new("w", "http://schemas.openxmlformats.org/wordprocessingml/2006/main")
    .also(&["http://purl.oclc.org/ooxml/wordprocessingml/main"]);
/// How a drawing stands in a text.
pub(crate) const WP: Namespace = Namespace::new(
    "wp",
    "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing",
)
.also(&["http://purl.oclc.org/ooxml/drawingml/wordprocessingDrawing"]);
const WP14: Namespace = Namespace::new(
    "wp14",
    "http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing",
);
const W14: Namespace = Namespace::new("w14", "http://schemas.microsoft.com/office/word/2010/wordml");
const WPS: Namespace = Namespace::new(
    "wps",
    "http://schemas.microsoft.com/office/word/2010/wordprocessingShape",
);
const WPG: Namespace = Namespace::new(
    "wpg",
    "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup",
);
const WPC: Namespace = Namespace::new(
    "wpc",
    "http://schemas.microsoft.com/office/word/2010/wordprocessingCanvas",
);

/// What an alternative may need and still be taken: shapes and groups, in which every text box is found, and Word 2010's
/// additions, which hold no words. Others, such as new charts, 3D models and emoji, have a fallback that shows more here.
pub(crate) const UNDERSTOOD: &[Namespace] = &[WPS, WPG, WPC, WP14, W14, V];

/// The namespaces with two forms, or for the root of a part that is written, for
/// [`conservation::check`](claudia_office_package::conservation::check).
pub const NAMESPACES: &[Namespace] = &[W, R, WP, MC, M, claudia_ooxml::namespaces::A];
