//! Word files made of a few pieces of XML, for what no file of the scenarios has.

use std::io::{Cursor, Write};

use claudia_composes_office::ImportedText;
use claudia_ooxml::{OoxmlWriter, RelationshipType};

use crate::import;

const DECLARED: &str = "xmlns:w='http://schemas.openxmlformats.org/wordprocessingml/2006/main' \
     xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships' \
     xmlns:mc='http://schemas.openxmlformats.org/markup-compatibility/2006' \
     xmlns:wp='http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing' \
     xmlns:a='http://schemas.openxmlformats.org/drawingml/2006/main' \
     xmlns:pic='http://schemas.openxmlformats.org/drawingml/2006/picture' \
     xmlns:c='http://schemas.openxmlformats.org/drawingml/2006/chart' \
     xmlns:dgm='http://schemas.openxmlformats.org/drawingml/2006/diagram' \
     xmlns:wps='http://schemas.microsoft.com/office/word/2010/wordprocessingShape' \
     xmlns:w14='http://schemas.microsoft.com/office/word/2010/wordml' \
     xmlns:v='urn:schemas-microsoft-com:vml' xmlns:x='urn:x' \
     xmlns:m='http://schemas.openxmlformats.org/officeDocument/2006/math'";

/// A Word file with these parts, each named by its relationship and its root element.
#[derive(Default)]
pub(crate) struct MadeFile {
    parts: Vec<(&'static str, &'static str, String)>,
    relationships: Vec<&'static str>,
}

impl MadeFile {
    pub(crate) fn of_body(body: &str) -> Self {
        let body = format!("<w:body>{body}</w:body>");
        Self {
            parts: vec![("officeDocument", "document", body)],
            relationships: Vec::new(),
        }
    }

    /// With a part that belongs to the text, such as its styles.
    pub(crate) fn with(mut self, relationship: &'static str, root: &'static str, content: &str) -> Self {
        self.parts.push((relationship, root, content.to_owned()));
        self
    }

    /// With a relationship of this whole name from the package to a part that nobody knows.
    pub(crate) fn related(mut self, relationship: &'static str) -> Self {
        self.relationships.push(relationship);
        self
    }

    pub(crate) fn bytes(&self) -> Vec<u8> {
        let mut file = OoxmlWriter::new(Cursor::new(Vec::new()));
        for (number, (relationship, root, content)) in self.parts.iter().enumerate() {
            let name = format!("word/{root}{number}.xml");
            let mut part = file.start_part(&name, "application/xml").unwrap();
            write!(part, "<w:{root} {DECLARED}>{content}</w:{root}>").unwrap();
            let source = if number == 0 { "" } else { "word/document0.xml" };
            file.relate(source, RelationshipType::office(relationship), &name);
        }
        for (number, relationship) in self.relationships.iter().enumerate() {
            let name = format!("other{number}.xml");
            write!(file.start_part(&name, "application/xml").unwrap(), "<x/>").unwrap();
            file.relate("", RelationshipType::named(relationship), &name);
        }
        file.finish().unwrap().into_inner()
    }

    pub(crate) fn import(&self) -> ImportedText {
        import(&self.bytes()).unwrap()
    }
}

/// A paragraph with these runs or other items.
pub(crate) fn paragraph(items: &str) -> String {
    format!("<w:p>{items}</w:p>")
}

/// A run with these words.
pub(crate) fn run(words: &str) -> String {
    look_run("", words)
}

/// A run with these properties and words.
pub(crate) fn look_run(properties: &str, words: &str) -> String {
    format!("<w:r><w:rPr>{properties}</w:rPr><w:t xml:space='preserve'>{words}</w:t></w:r>")
}

/// A field with this code and these items as its result.
pub(crate) fn field(code: &str, result: &str) -> String {
    let mark = |kind| format!("<w:r><w:fldChar w:fldCharType='{kind}'/></w:r>");
    let code = format!("<w:r><w:instrText>{code}</w:instrText></w:r>");
    [mark("begin"), code, mark("separate"), result.to_owned(), mark("end")].concat()
}

/// A drawing that stands in a line and shows this.
pub(crate) fn drawing(shows: &str) -> String {
    format!(
        "<w:r><w:drawing><wp:inline><wp:extent/><a:graphic><a:graphicData uri='x'>{shows}</a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"
    )
}
