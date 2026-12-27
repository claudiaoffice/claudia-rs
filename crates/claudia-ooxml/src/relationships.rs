//! How the parts of a package point to each other, and out of it.

use std::sync::atomic::{AtomicBool, Ordering};

use claudia_office_package::{FilePosition, Unread, UnreadKind, xml_type, xml_value};

use crate::namespaces::PACKAGE_RELATIONSHIPS;

xml_type! {
    /// The relationships of one part, as they are written in a part of their own.
    pub(crate) struct RelationshipsPart {
        /// Each of them.
        children relationships: WrittenRelationship = PACKAGE_RELATIONSHIPS "Relationship",
    }
}
xml_type! {
    /// A relationship as it is written.
    pub(crate) struct WrittenRelationship {
        /// Its name within the part it starts from.
        attribute id: String = "Id",
        /// What it is for.
        attribute relationship_type: String = "Type",
        /// Where it leads.
        attribute target: String = "Target",
        /// Whether that is in the package.
        attribute mode: TargetMode = "TargetMode",
    }
}
xml_value! {
    /// Whether a relationship leads out of the package.
    pub(crate) enum TargetMode {
        Internal = "Internal",
        External = "External",
    }
}

/// The two forms in which the types of Office's own relationships begin: transitional and strict.
const OFFICE_TYPES: [&str; 2] = [
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/",
    "http://purl.oclc.org/ooxml/officeDocument/relationships/",
];

/// What a relationship is for. A file library has a constant for each that it follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelationshipType {
    is_office_type: bool,
    name: &'static str,
    also: &'static [&'static str],
}

impl RelationshipType {
    /// To the main part: the text, the workbook, the presentation.
    pub const MAIN_PART: Self = Self::office("officeDocument");
    /// To a picture.
    pub const IMAGE: Self = Self::office("image");
    /// To where a link leads.
    pub const HYPERLINK: Self = Self::office("hyperlink");
    /// To the colours and fonts of a document.
    pub const THEME: Self = Self::office("theme");
    /// To data of other programs.
    pub const CUSTOM_XML: Self = Self::office("customXml");
    /// To the program that counted the pages, and what it counted.
    pub const EXTENDED_PROPERTIES: Self = Self::office("extended-properties")
        .also(&["http://purl.oclc.org/ooxml/officeDocument/relationships/extendedProperties"]);
    /// To properties a person or a program made up.
    pub const CUSTOM_PROPERTIES: Self = Self::office("custom-properties")
        .also(&["http://purl.oclc.org/ooxml/officeDocument/relationships/customProperties"]);
    /// To the title, the author and the times of a document.
    pub const CORE_PROPERTIES: Self =
        Self::named("http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties")
            // As LibreOffice writes it.
            .also(&["http://schemas.openxmlformats.org/officedocument/2006/relationships/metadata/core-properties"]);
    /// To a small picture of the first page.
    pub const THUMBNAIL: Self =
        Self::named("http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail");
    /// To the macros.
    pub const MACROS: Self = Self::named("http://schemas.microsoft.com/office/2006/relationships/vbaProject");

    /// One of Office's own types, by the last word of its name.
    #[must_use]
    pub const fn office(name: &'static str) -> Self {
        Self {
            is_office_type: true,
            name,
            also: &[],
        }
    }

    /// Another type, by its whole name.
    #[must_use]
    pub const fn named(name: &'static str) -> Self {
        Self {
            is_office_type: false,
            name,
            also: &[],
        }
    }

    const fn also(self, names: &'static [&'static str]) -> Self {
        Self { also: names, ..self }
    }

    /// Whether a file means this type with `written`.
    #[must_use]
    pub fn is(&self, written: &str) -> bool {
        let is_name = if self.is_office_type {
            OFFICE_TYPES
                .iter()
                .any(|start| written.strip_prefix(start) == Some(self.name))
        } else {
            written == self.name
        };
        is_name || self.also.contains(&written)
    }

    /// Whether `unread` is a relationship of this type.
    #[must_use]
    pub fn is_of(&self, unread: &Unread) -> bool {
        unread.kind == UnreadKind::Relationship && self.is(&unread.name.local)
    }

    /// The name as it is written in a new file.
    pub(crate) fn written(&self) -> String {
        let start = if self.is_office_type { OFFICE_TYPES[0] } else { "" };
        format!("{start}{}", self.name)
    }
}

/// Where a relationship leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelationshipTarget {
    /// To this part, by its name in the package.
    Part(String),
    /// Out of the package, to this address. Nothing is ever fetched from it.
    External(String),
    /// Into the package, but there is no such part. As it is written.
    Missing(String),
}

impl RelationshipTarget {
    /// The part, if it leads to one.
    #[must_use]
    pub fn part(&self) -> Option<&str> {
        match self {
            Self::Part(name) => Some(name),
            Self::External(_) | Self::Missing(_) => None,
        }
    }

    fn as_written(&self) -> &str {
        let (Self::Part(target) | Self::External(target) | Self::Missing(target)) = self;
        target
    }
}

/// A relationship that starts from a part, or from the package itself.
#[derive(Debug)]
pub struct Relationship {
    /// The part it starts from; empty for the package itself.
    pub source: String,
    /// Its name within that part.
    pub id: String,
    /// What it is for, as it is written; see [`RelationshipType::is`].
    pub relationship_type: String,
    /// Where it leads.
    pub target: RelationshipTarget,
    pub(crate) was_followed: AtomicBool,
}

impl Relationship {
    /// The relationship `written` in the part `source`, whose target `find_part` looks for in the package.
    pub(crate) fn new(
        source: &str,
        written: WrittenRelationship,
        find_part: impl FnOnce(&str) -> Option<String>,
    ) -> Self {
        let target = written.target.unwrap_or_default();
        let target = if written.mode == Some(TargetMode::External) {
            RelationshipTarget::External(target)
        } else {
            match find_part(&part_name(source, &target)) {
                Some(name) => RelationshipTarget::Part(name),
                None => RelationshipTarget::Missing(target),
            }
        };
        Self {
            source: source.to_owned(),
            id: written.id.unwrap_or_default(),
            relationship_type: written.relationship_type.unwrap_or_default(),
            target,
            was_followed: AtomicBool::new(false),
        }
    }

    pub(crate) fn follow(&self) {
        self.was_followed.store(true, Ordering::Relaxed);
    }

    pub(crate) fn was_followed(&self) -> bool {
        self.was_followed.load(Ordering::Relaxed)
    }

    pub(crate) fn as_unread(&self) -> Unread {
        let position = FilePosition {
            part: self.source.as_str().into(),
            path: [].into(),
        };
        Unread::relationship(&self.relationship_type, self.target.as_written(), position)
    }
}

/// The part that holds the relationships of the part `source`; those of the package itself for an empty name.
pub(crate) fn relationships_part_of(source: &str) -> String {
    let (folder, name) = source
        .rsplit_once('/')
        .map_or(("", source), |(folder, name)| (folder, name));
    let slash = if folder.is_empty() { "" } else { "/" };
    format!("{folder}{slash}_rels/{name}.rels")
}

/// The part whose relationships the part `name` holds, if it holds any.
pub(crate) fn source_of(name: &str) -> Option<String> {
    let name = name.replace('\\', "/");
    let (folder, file) = name.rsplit_once('/')?;
    let source = file.strip_suffix(".rels")?;
    let folder = folder.strip_suffix("_rels")?;
    (folder.is_empty() || folder.ends_with('/')).then(|| format!("{folder}{source}"))
}

/// The name of the part that `target` means in the part `source`: relative to the folder of `source`, or to the package
/// when it begins with a slash. What comes after `#` names something within a part.
fn part_name(source: &str, target: &str) -> String {
    let source = source.replace('\\', "/");
    let target = target.split('#').next().unwrap_or_default().replace('\\', "/");
    let mut folders: Vec<&str> = if target.starts_with('/') {
        Vec::new()
    } else {
        source.split('/').collect()
    };
    folders.pop();
    for step in target.split('/') {
        match step {
            "" | "." => {}
            ".." => {
                folders.pop();
            }
            step => folders.push(step),
        }
    }
    folders.join("/")
}

/// `name` with what is written as `%20` and the like resolved, as a URI has it and a package may not.
pub(crate) fn without_escapes(name: &str) -> String {
    let mut resolved = Vec::with_capacity(name.len());
    let mut rest = name.as_bytes();
    while let Some((byte, after)) = rest.split_first() {
        let escaped = after.split_first_chunk().filter(|_| *byte == b'%');
        let escaped = escaped.and_then(|(digits, after)| Some((byte_of(*digits)?, after)));
        let (byte, after) = escaped.unwrap_or((*byte, after));
        resolved.push(byte);
        rest = after;
    }
    String::from_utf8(resolved).unwrap_or_else(|_| name.to_owned())
}

/// The byte that two hexadecimal digits stand for.
fn byte_of(digits: [u8; 2]) -> Option<u8> {
    u8::from_str_radix(std::str::from_utf8(&digits).ok()?, 16).ok()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use claudia_office_package::{Package, ReadLimits, conservation};

    use super::*;

    #[test]
    fn nothing_is_lost_of_the_relationships_of_the_golden_files() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
        let mut checked = 0;
        for case in [
            "docx/boxes",
            "docx/lists",
            "xlsx/charts",
            "xlsx/pivot-tables",
            "pptx/shapes-and-text",
            "pptx/picture-and-language",
        ] {
            let (format, _) = case.split_once('/').unwrap();
            let bytes = std::fs::read(folder.join(case).join(format!("source.{format}"))).unwrap();
            let package = Package::open(&bytes, ReadLimits::default()).unwrap();
            for name in package.part_names().filter(|name| source_of(name).is_some()) {
                let part = package.read_part(name).unwrap();
                let root = (&PACKAGE_RELATIONSHIPS, "Relationships");
                let lost = conservation::check::<RelationshipsPart>(&part, root, &[PACKAGE_RELATIONSHIPS]).unwrap();
                let is_layout = |finding: &_| matches!(finding, conservation::Finding::BlankDropped { .. });
                assert!(lost.iter().all(is_layout), "{case}: {name}: {lost:?}");
                checked += 1;
            }
        }
        assert!(checked > 40, "{checked}");
    }

    #[test]
    fn a_target_is_relative_to_its_part() {
        for (source, target, name) in [
            ("", "word/document.xml", "word/document.xml"),
            ("", "/word/document.xml", "word/document.xml"),
            ("word/document.xml", "media/a.png", "word/media/a.png"),
            ("word/document.xml", "../customXml/item1.xml", "customXml/item1.xml"),
            ("word/document.xml", "./a.xml", "word/a.xml"),
            ("word/document.xml", "/docProps/app.xml", "docProps/app.xml"),
            ("word/document.xml", "media\\a.png", "word/media/a.png"),
            ("word\\document.xml", "a.xml", "word/a.xml"),
            ("word/document.xml", "../../../a.xml", "a.xml"),
            ("xl/worksheets/sheet1.xml", "a.xml#A1", "xl/worksheets/a.xml"),
        ] {
            assert_eq!(part_name(source, target), name, "{target} in {source}");
        }
    }

    #[test]
    fn the_part_with_the_relationships_is_beside_its_source() {
        for (source, part) in [
            ("", "_rels/.rels"),
            ("a.xml", "_rels/a.xml.rels"),
            ("word/document.xml", "word/_rels/document.xml.rels"),
        ] {
            assert_eq!(relationships_part_of(source), part);
            assert_eq!(source_of(part).as_deref(), Some(source));
            assert_eq!(source_of(&part.replace('/', "\\")).as_deref(), Some(source));
        }
        for other in ["a.rels", "word/a.rels", "my_rels/a.rels", "_rels/a.xml"] {
            assert_eq!(source_of(other), None, "{other}");
        }
    }

    #[test]
    fn a_type_is_known_in_both_forms() {
        let transitional = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
        assert!(RelationshipType::IMAGE.is(transitional));
        assert!(RelationshipType::IMAGE.is("http://purl.oclc.org/ooxml/officeDocument/relationships/image"));
        assert!(!RelationshipType::IMAGE.is("image"));
        assert!(!RelationshipType::IMAGE.is(&format!("{transitional}s")));
        assert_eq!(RelationshipType::IMAGE.written(), transitional);

        let macros = "http://schemas.microsoft.com/office/2006/relationships/vbaProject";
        assert!(RelationshipType::MACROS.is(macros));
        assert!(!RelationshipType::MACROS.is("vbaProject"));
        assert_eq!(RelationshipType::MACROS.written(), macros);

        let strict = "http://purl.oclc.org/ooxml/officeDocument/relationships/extendedProperties";
        assert!(RelationshipType::EXTENDED_PROPERTIES.is(strict));
    }

    #[test]
    fn escapes_of_a_uri_are_resolved() {
        for (written, resolved) in [
            ("a%20b.png", "a b.png"),
            ("%C3%A4.png", "ä.png"),
            ("100%.png", "100%.png"),
            ("%", "%"),
            ("%4", "%4"),
            ("%zz", "%zz"),
            ("%ff", "%ff"),
            ("ä%20", "ä "),
        ] {
            assert_eq!(without_escapes(written), resolved);
        }
    }
}
