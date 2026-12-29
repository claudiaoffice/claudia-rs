//! The styles of a file, and what they say beside how something looks.

mod properties;
mod rules;
mod style;

pub use properties::{Columns, PageLayoutProperties, ParagraphProperties, SectionProperties, TextProperties};
pub use rules::StyleRules;
pub use style::{
    DefaultStyle, DocumentStyles, HeaderOrFooter, MasterPage, MasterPageItem, MasterStyles, PageLayout, Style,
    StyleFamily, Styles,
};
