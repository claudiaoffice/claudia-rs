//! The namespaces of `OpenDocument`, and those `LibreOffice` adds of its own.

use claudia_office_package::Namespace;

/// What the parts of a file and its text are made of.
pub const OFFICE: Namespace = Namespace::new("office", "urn:oasis:names:tc:opendocument:xmlns:office:1.0");
/// Paragraphs, lists, fields and notes.
pub const TEXT: Namespace = Namespace::new("text", "urn:oasis:names:tc:opendocument:xmlns:text:1.0");
/// Tables.
pub const TABLE: Namespace = Namespace::new("table", "urn:oasis:names:tc:opendocument:xmlns:table:1.0");
/// Drawings.
pub const DRAW: Namespace = Namespace::new("draw", "urn:oasis:names:tc:opendocument:xmlns:drawing:1.0");
pub(crate) const DR3D: Namespace = Namespace::new("dr3d", "urn:oasis:names:tc:opendocument:xmlns:dr3d:1.0");
/// Styles.
pub const STYLE: Namespace = Namespace::new("style", "urn:oasis:names:tc:opendocument:xmlns:style:1.0");
/// How things look. Under the name of the standard it was taken from too, as drafts of `OpenDocument` had it; so is [`SVG`].
pub const FO: Namespace = Namespace::new("fo", "urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0")
    .also(&["http://www.w3.org/1999/XSL/Format"]);
/// Sizes, places and titles of drawings.
pub const SVG: Namespace = Namespace::new("svg", "urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0")
    .also(&["http://www.w3.org/2000/svg"]);
pub(crate) const FORM: Namespace = Namespace::new("form", "urn:oasis:names:tc:opendocument:xmlns:form:1.0");
pub(crate) const SCRIPT: Namespace = Namespace::new("script", "urn:oasis:names:tc:opendocument:xmlns:script:1.0");
pub(crate) const META: Namespace = Namespace::new("meta", "urn:oasis:names:tc:opendocument:xmlns:meta:1.0");
pub(crate) const NUMBER: Namespace = Namespace::new("number", "urn:oasis:names:tc:opendocument:xmlns:datastyle:1.0");
pub(crate) const CONFIG: Namespace = Namespace::new("config", "urn:oasis:names:tc:opendocument:xmlns:config:1.0");
pub(crate) const MANIFEST: Namespace = Namespace::new("manifest", "urn:oasis:names:tc:opendocument:xmlns:manifest:1.0");
pub(crate) const DC: Namespace = Namespace::new("dc", "http://purl.org/dc/elements/1.1/");
pub(crate) const XLINK: Namespace = Namespace::new("xlink", "http://www.w3.org/1999/xlink");
/// Formulas.
pub const MATH: Namespace = Namespace::new("math", "http://www.w3.org/1998/Math/MathML");
/// What `LibreOffice` adds to the standard.
pub const LOEXT: Namespace = Namespace::new(
    "loext",
    "urn:org:documentfoundation:names:experimental:office:xmlns:loext:1.0",
);
/// The fields of Word's forms, which `LibreOffice` keeps as they were.
pub(crate) const FIELD: Namespace = Namespace::new(
    "field",
    "urn:openoffice:names:experimental:ooo-ms-interop:xmlns:field:1.0",
);
pub(crate) const XML: Namespace = Namespace::XML;

/// All namespaces this library knows something of. The check that nothing is lost
/// ([`conservation`](claudia_office_package::conservation)) needs them.
pub const NAMESPACES: &[Namespace] = &[
    OFFICE, TEXT, TABLE, DRAW, DR3D, STYLE, FO, SVG, FORM, SCRIPT, META, NUMBER, CONFIG, MANIFEST, DC, XLINK, MATH,
    LOEXT, FIELD,
];
