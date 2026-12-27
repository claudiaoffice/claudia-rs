//! Drawings, as far as they stand in a text. What is drawn stays `unread` in its place, by its own name: a picture
//! (`pic`), a shape (`wsp`), a chart. [`inside`](crate::inside) finds the text boxes and words in it, however deep.

use claudia_office_package::{xml_choice, xml_type};
use claudia_ooxml::namespaces::A;

use crate::namespaces::WP;

xml_type! {
    /// A drawing.
    pub struct Drawing {
        /// How it stands in the text.
        ordered items: DrawingItem,
    }
}
xml_choice! {
    /// How a drawing stands in a text.
    pub enum DrawingItem {
        /// In a line, like a letter.
        element Inline(DrawingFrame) = WP "inline",
        /// Beside, before or behind the text.
        element Floating(DrawingFrame) = WP "anchor",
    }
}
xml_type! {
    /// The frame of a drawing. Its size and its place on the page are `unread`.
    pub struct DrawingFrame {
        /// What is in it.
        child graphic: Graphic = A "graphic",
    }
}
xml_type! {
    /// What a drawing shows.
    pub struct Graphic {
        /// What it shows, by what it is.
        child data: GraphicData = A "graphicData",
    }
}
xml_type! {
    /// What a drawing shows. `unread` has it: a picture, a shape, a chart.
    pub struct GraphicData {
        /// Which kind of thing it is, as the address of its namespace.
        attribute kind: String = "uri",
    }
}
xml_type! {
    /// A drawing as files before Office 2010 have it, or an object of another program. `unread` has its shapes and, for an
    /// object, what it is.
    pub struct VmlDrawing {}
}
