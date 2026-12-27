//! Writing a file: its parts, how they point to each other, and what each is.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{Seek, Write};

use claudia_office_package::{Error, Namespace, PackagePartWriter, PackageWriter, XmlType, XmlWriter};

use crate::namespaces::{CONTENT_TYPES, PACKAGE_RELATIONSHIPS};
use crate::relationships::{RelationshipsPart, WrittenRelationship, relationships_part_of};
use crate::{ContentTypes, DefaultContentType, PartContentType, RelationshipType};

const RELATIONSHIPS_TYPE: &str = "application/vnd.openxmlformats-package.relationships+xml";

/// Writes a docx, xlsx or pptx file, part after part. The same parts give the same bytes every time.
pub struct OoxmlWriter<W: Write + Seek> {
    package: PackageWriter<W>,
    content_types: ContentTypes,
    /// By the part they start from.
    relationships: BTreeMap<String, RelationshipsPart>,
}

impl<W: Write + Seek> fmt::Debug for OoxmlWriter<W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OoxmlWriter")
    }
}

impl<W: Write + Seek> OoxmlWriter<W> {
    /// A file written to `target`.
    pub fn new(target: W) -> Self {
        let relationships = DefaultContentType {
            extension: Some("rels".to_owned()),
            content_type: Some(RELATIONSHIPS_TYPE.to_owned()),
            ..Default::default()
        };
        Self {
            package: PackageWriter::new(target),
            content_types: ContentTypes {
                defaults: vec![relationships],
                ..Default::default()
            },
            relationships: BTreeMap::new(),
        }
    }

    /// Starts the part `name`, which is a `content_type`. It ends with the next part, or with the file.
    ///
    /// # Errors
    ///
    /// When the file has a part of this name, or the target cannot be written.
    pub fn start_part(&mut self, name: &str, content_type: &str) -> Result<PackagePartWriter<'_, W>, Error> {
        self.content_types.parts.push(PartContentType {
            part_name: Some(format!("/{name}")),
            content_type: Some(content_type.to_owned()),
            ..Default::default()
        });
        self.package.start_part(name)
    }

    /// Adds a relationship from the part `source`, or from the package itself when it is empty, to the part `target`.
    /// Gives its id, by which `source` can name it.
    pub fn relate(&mut self, source: &str, relationship_type: RelationshipType, target: &str) -> String {
        let of_source = self.relationships.entry(source.to_owned()).or_default();
        let id = format!("rId{}", of_source.relationships.len() + 1);
        of_source.relationships.push(WrittenRelationship {
            id: Some(id.clone()),
            relationship_type: Some(relationship_type.written()),
            target: Some(relative_to(source, target)),
            ..Default::default()
        });
        id
    }

    /// Writes the relationships and content types, and gives the target back.
    ///
    /// # Errors
    ///
    /// When the target cannot be written.
    pub fn finish(mut self) -> Result<W, Error> {
        for (source, relationships) in &self.relationships {
            let root = (&PACKAGE_RELATIONSHIPS, "Relationships");
            write_part(&mut self.package, &relationships_part_of(source), root, relationships)?;
        }
        write_part(
            &mut self.package,
            ContentTypes::PART,
            (&CONTENT_TYPES, "Types"),
            &self.content_types,
        )?;
        self.package.finish()
    }
}

fn write_part<W: Write + Seek, T: XmlType>(
    package: &mut PackageWriter<W>,
    name: &str,
    root: (&Namespace, &str),
    value: &T,
) -> Result<(), Error> {
    let mut xml = XmlWriter::new(package.start_part(name)?, &[*root.0]);
    xml.element(root.0, root.1, value)?;
    xml.finish()
}

/// `target` as it is written in `source`: relative when it is in the same folder or below it.
fn relative_to(source: &str, target: &str) -> String {
    let folder = source.rfind('/').map_or("", |slash| &source[..=slash]);
    target
        .strip_prefix(folder)
        .map_or_else(|| format!("/{target}"), str::to_owned)
}
