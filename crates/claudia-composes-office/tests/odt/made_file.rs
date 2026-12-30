//! `OpenDocument` texts made of a few pieces of XML, for what no file of the scenarios has.

use std::io::Cursor;

use claudia_composes_office::ImportedText;
use claudia_office::{LossEffect, LossKind};
use claudia_office_package::PackageWriter;

use crate::{import, lines, told};

const DECLARED: &str = "xmlns:office='urn:oasis:names:tc:opendocument:xmlns:office:1.0' \
     xmlns:text='urn:oasis:names:tc:opendocument:xmlns:text:1.0' \
     xmlns:table='urn:oasis:names:tc:opendocument:xmlns:table:1.0' \
     xmlns:draw='urn:oasis:names:tc:opendocument:xmlns:drawing:1.0' \
     xmlns:style='urn:oasis:names:tc:opendocument:xmlns:style:1.0' \
     xmlns:fo='urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0' \
     xmlns:svg='urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0' \
     xmlns:form='urn:oasis:names:tc:opendocument:xmlns:form:1.0' \
     xmlns:script='urn:oasis:names:tc:opendocument:xmlns:script:1.0' \
     xmlns:field='urn:openoffice:names:experimental:ooo-ms-interop:xmlns:field:1.0' \
     xmlns:loext='urn:org:documentfoundation:names:experimental:office:xmlns:loext:1.0' \
     xmlns:officeooo='http://openoffice.org/2009/office' xmlns:xlink='http://www.w3.org/1999/xlink' \
     xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:math='http://www.w3.org/1998/Math/MathML' xmlns:x='urn:x'";

/// A text with these pieces.
#[derive(Default)]
pub(crate) struct MadeFile {
    text: String,
    before: String,
    automatic: String,
    named: String,
    layouts: String,
    pages: String,
    parts: Vec<(&'static str, Vec<u8>)>,
}

impl MadeFile {
    pub(crate) fn of_text(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            named: style("paragraph", "Standard", "", ""),
            ..Self::default()
        }
    }

    /// With something in the part of the text that stands before it.
    pub(crate) fn before(mut self, before: &str) -> Self {
        self.before.push_str(before);
        self
    }

    /// With styles that a program made up for the text.
    pub(crate) fn automatic(mut self, styles: &str) -> Self {
        self.automatic.push_str(styles);
        self
    }

    /// With styles that have names for people.
    pub(crate) fn named(mut self, styles: &str) -> Self {
        self.named.push_str(styles);
        self
    }

    /// With pages of this layout, and these headers and footers.
    pub(crate) fn pages(mut self, layout: &str, margins: &str) -> Self {
        self.layouts = format!(
            "<style:page-layout style:name='L'><style:page-layout-properties {layout}</style:page-layout-properties></style:page-layout>"
        );
        self.pages = format!(
            "<style:master-page style:name='Standard' style:page-layout-name='L'>{margins}</style:master-page>"
        );
        self
    }

    pub(crate) fn part(mut self, name: &'static str, content: impl Into<Vec<u8>>) -> Self {
        self.parts.push((name, content.into()));
        self
    }

    pub(crate) fn bytes(&self) -> Vec<u8> {
        let content = format!(
            "<office:document-content {DECLARED}>{}<office:automatic-styles>{}</office:automatic-styles>\
             <office:body><office:text>{}</office:text></office:body></office:document-content>",
            self.before, self.automatic, self.text
        );
        let styles = format!(
            "<office:document-styles {DECLARED}><office:styles>{}</office:styles><office:automatic-styles>{}\
             </office:automatic-styles><office:master-styles>{}</office:master-styles></office:document-styles>",
            self.named, self.layouts, self.pages
        );
        let mut package = PackageWriter::new(Cursor::new(Vec::new()));
        package.add("content.xml", content.as_bytes()).unwrap();
        package.add("styles.xml", styles.as_bytes()).unwrap();
        for (name, content) in &self.parts {
            package.add(name, content).unwrap();
        }
        package.finish().unwrap().into_inner()
    }

    pub(crate) fn import(&self) -> ImportedText {
        import(&self.bytes()).unwrap_or_else(|error| panic!("{}: {error}", self.text))
    }

    pub(crate) fn told(&self) -> Vec<(LossEffect, LossKind, u32)> {
        told(&self.import().report)
    }

    pub(crate) fn lines(&self) -> Vec<String> {
        lines(&self.import()).into_iter().map(str::to_owned).collect()
    }
}

pub(crate) fn told_of(text: &str) -> Vec<(LossEffect, LossKind, u32)> {
    MadeFile::of_text(text).told()
}

pub(crate) fn lines_of(text: &str) -> Vec<String> {
    MadeFile::of_text(text).lines()
}

pub(crate) fn p(items: &str) -> String {
    format!("<text:p>{items}</text:p>")
}

/// A paragraph with the style `style`.
pub(crate) fn styled(style: &str, items: &str) -> String {
    format!("<text:p text:style-name='{style}'>{items}</text:p>")
}

pub(crate) fn span(style: &str, items: &str) -> String {
    format!("<text:span text:style-name='{style}'>{items}</text:span>")
}

pub(crate) fn style(family: &str, name: &str, more: &str, inside: &str) -> String {
    format!("<style:style style:family='{family}' style:name='{name}' {more}>{inside}</style:style>")
}

pub(crate) fn note(class: &str, words: &str) -> String {
    format!(
        "<text:note text:id='n' text:note-class='{class}'><text:note-citation>1</text:note-citation>\
         <text:note-body>{words}</text:note-body></text:note>"
    )
}

pub(crate) fn frame(shows: &str) -> String {
    format!("<draw:frame svg:width='1cm' draw:z-index='0'>{shows}</draw:frame>")
}

pub(crate) fn text_box(content: &str) -> String {
    frame(&format!("<draw:text-box>{content}</draw:text-box>"))
}

/// A table with these rows, each the whole of its element.
pub(crate) fn table(rows: &str) -> String {
    format!("<table:table table:name='T'><table:table-column/>{rows}</table:table>")
}

pub(crate) fn row(cells: &[&str]) -> String {
    let cells: Vec<_> = cells
        .iter()
        .map(|cell| format!("<table:table-cell>{cell}</table:table-cell>"))
        .collect();
    format!("<table:table-row>{}</table:table-row>", cells.concat())
}

/// The list of tracked changes with these.
pub(crate) fn changes(regions: &[String]) -> String {
    format!("<text:tracked-changes>{}</text:tracked-changes>", regions.concat())
}

/// A tracked change by `author`.
pub(crate) fn region(name: &str, kind: &str, author: &str, content: &str) -> String {
    let info = format!(
        "<office:change-info><dc:creator>{author}</dc:creator><dc:date>2026-12-01T09:00:00</dc:date></office:change-info>"
    );
    format!(
        "<text:changed-region xml:id='{name}' text:id='{name}'><text:{kind}>{info}{content}</text:{kind}></text:changed-region>"
    )
}

pub(crate) fn mark(kind: &str, name: &str) -> String {
    format!("<text:{kind} text:change-id='{name}'/>")
}
