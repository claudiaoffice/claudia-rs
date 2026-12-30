//! The styles of a file, and what they say beside how something looks.

mod font;
mod look;
mod properties;
mod rules;
mod style;

pub use font::{FontFace, FontFaces};
pub use look::LookProperty;
pub use properties::{
    BackgroundImage, Columns, HeaderFooterProperties, HeaderFooterStyle, PageLayoutProperties, ParagraphProperties,
    SectionProperties, TableProperties, TextProperties,
};
pub use rules::StyleRules;
pub use style::{
    DefaultStyle, DocumentStyles, HeaderOrFooter, LineNumbers, MasterPage, MasterPageItem, MasterStyles, PageLayout,
    Style, StyleFamily, Styles,
};
