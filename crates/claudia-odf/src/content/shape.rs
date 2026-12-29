//! Pictures, boxes and other drawings.

use claudia_office_package::{xml_choice, xml_type};

use super::block::Block;
use super::paragraph::PlainText;
use super::table::Table;
use crate::namespaces::{DR3D, DRAW, OFFICE, SVG, TABLE, XLINK};

xml_choice! {
    /// A drawing. It is the same in the line of a text, on a page, in a sheet and on a slide.
    pub enum Shape {
        /// A frame: around a picture, a text box, a chart or another object.
        element Frame(Box<Frame>) = DRAW "frame",
        /// Drawings that belong together.
        element Group(Box<Group>) = DRAW "g",
        /// A link around a drawing.
        element Link(Box<DrawingLink>) = DRAW "a",
        /// A field of a form, whose content is in [`Forms`](crate::Forms).
        element Control(Box<ControlShape>) = DRAW "control",
        /// A shape of any form, as programs offer them: an arrow, a star, letters drawn as a picture.
        element Custom(Box<DrawnShape>) = DRAW "custom-shape",
        /// A rectangle.
        element Rectangle(Box<DrawnShape>) = DRAW "rect",
        /// A circle.
        element Circle(Box<DrawnShape>) = DRAW "circle",
        /// An ellipse.
        element Ellipse(Box<DrawnShape>) = DRAW "ellipse",
        /// A line.
        element Line(Box<DrawnShape>) = DRAW "line",
        /// Several lines, one after the other.
        element Polyline(Box<DrawnShape>) = DRAW "polyline",
        /// A shape with corners.
        element Polygon(Box<DrawnShape>) = DRAW "polygon",
        /// A shape whose sides are all the same.
        element RegularPolygon(Box<DrawnShape>) = DRAW "regular-polygon",
        /// Any line.
        element Path(Box<DrawnShape>) = DRAW "path",
        /// A line between two other shapes.
        element Connector(Box<DrawnShape>) = DRAW "connector",
        /// A speech bubble.
        element Caption(Box<DrawnShape>) = DRAW "caption",
        /// A line that says how long something is.
        element Measure(Box<DrawnShape>) = DRAW "measure",
        /// A drawing in three dimensions.
        element Scene(Box<DrawnShape>) = DR3D "scene",
        /// A small picture of a slide, on its notes.
        element PageThumbnail(Box<DrawnShape>) = DRAW "page-thumbnail",
    }
}
xml_type! {
    /// A shape, which can have words in it. How it is drawn is `Unread` among them.
    pub struct DrawnShape {
        /// Its title, for people who do not see it.
        child title: PlainText = SVG "title",
        /// What it shows, for people who do not see it.
        child description: PlainText = SVG "desc",
        /// The paragraphs in it.
        ordered items: Block,
    }
}
xml_type! {
    /// Drawings that belong together.
    pub struct Group {
        /// Its title, for people who do not see it.
        child title: PlainText = SVG "title",
        /// What it shows, for people who do not see it.
        child description: PlainText = SVG "desc",
        /// The drawings, from the one at the back to the one in front.
        ordered items: GroupItem,
    }
}
xml_choice! {
    /// What a group, or a link around drawings, is made of.
    pub enum GroupItem {
        /// A drawing.
        any Shape(Shape),
    }
}
xml_type! {
    /// A link around a drawing.
    pub struct DrawingLink {
        /// Where it leads.
        attribute href: String = XLINK "href",
        /// The drawing.
        ordered items: GroupItem,
    }
}
xml_type! {
    /// The place of a field of a form.
    pub struct ControlShape {
        /// The name by which [`Forms::controls`](crate::Forms::controls) finds it.
        attribute control: String = DRAW "control",
        /// Its title, for people who do not see it.
        child title: PlainText = SVG "title",
        /// What it is for, for people who do not see it.
        child description: PlainText = SVG "desc",
    }
}
xml_type! {
    /// A frame. It can have the same thing in several forms, of which the first counts that a program knows: a chart, and
    /// after it a picture of the chart. [`OdfFile::shown_in`](crate::OdfFile::shown_in) says what it shows.
    pub struct Frame {
        /// Its title, for people who do not see it.
        child title: PlainText = SVG "title",
        /// What it shows, for people who do not see it.
        child description: PlainText = SVG "desc",
        /// The forms, the best first.
        ordered items: FrameItem,
    }
}
xml_choice! {
    /// What a frame holds.
    pub enum FrameItem {
        /// A box with paragraphs.
        element TextBox(TextBox) = DRAW "text-box",
        /// A picture.
        element Image(Image) = DRAW "image",
        /// A chart, a formula or a file of an office program.
        element Object(EmbeddedObject) = DRAW "object",
        /// Something of any other program.
        element OleObject(EmbeddedObject) = DRAW "object-ole",
        /// Something that a program inside the file draws.
        element Applet(EmbeddedObject) = DRAW "applet",
        /// Something that a program beside the office program draws, such as a film.
        element Plugin(EmbeddedObject) = DRAW "plugin",
        /// Another file that is shown here.
        element FloatingFrame(EmbeddedObject) = DRAW "floating-frame",
        /// A table on a slide.
        element Table(Table) = TABLE "table",
    }
}
xml_type! {
    /// A box with paragraphs. They are a text of their own.
    pub struct TextBox {
        /// Its paragraphs.
        ordered items: Block,
    }
}
xml_type! {
    /// A picture.
    pub struct Image {
        /// Where it is: a part of the file, or an address outside. Nothing is ever fetched.
        attribute href: String = XLINK "href",
        /// The picture itself, when it stands right here.
        child data: PlainText = OFFICE "binary-data",
        /// Words on it.
        ordered items: Block,
    }
}
xml_type! {
    /// Something of another program. When it stands right here and in no part of its own, it is `unread`.
    pub struct EmbeddedObject {
        /// Where it is: a part of the file, a folder of parts, or an address outside.
        attribute href: String = XLINK "href",
    }
}
