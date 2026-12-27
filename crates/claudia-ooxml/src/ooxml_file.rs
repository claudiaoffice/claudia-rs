//! Opening a file: from the package to its main part, and from part to part.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, PoisonError};

use claudia_office_package::{
    Error, OpenElement, Package, PackagePart, ReadLimits, Unread, UnreadKind, XmlChild, XmlReader,
};

use crate::namespaces::{CONTENT_TYPES, PACKAGE_RELATIONSHIPS, R};
use crate::relationships::{RelationshipsPart, source_of, without_escapes};
use crate::{ContentTypes, Relationship, RelationshipType};

/// A docx, xlsx or pptx file, whose parts are found by following relationships.
///
/// Every relationship and every part that nobody asked for is in [`OoxmlFile::unread`]. Whoever follows a relationship
/// answers for it: it is then no longer unread, but the part it leads to still is, until it is read.
#[derive(Debug)]
pub struct OoxmlFile<'a> {
    package: Package<'a>,
    content_types: ContentTypes,
    /// By the part they start from.
    relationships: BTreeMap<String, FromOnePart>,
    /// What the parts with the relationships have that this crate does not know.
    unread: Vec<Unread>,
    /// The parts somebody answers for without reading them.
    answered_for: Mutex<BTreeSet<String>>,
}

/// The relationships that start from one part, in the order they are written.
#[derive(Debug, Default)]
struct FromOnePart {
    all: Vec<Relationship>,
    /// Where in `all` each is, by its id.
    by_id: BTreeMap<String, usize>,
}

impl<'a> OoxmlFile<'a> {
    /// Opens the file `bytes`, and reads which parts it has and how they point to each other.
    ///
    /// # Errors
    ///
    /// When the file is not a package, is protected with a password or is beyond a limit, or when it is damaged as far as
    /// it is read here. A package that is no office file at all is none: it has no main part.
    pub fn open(bytes: &'a [u8], limits: ReadLimits) -> Result<Self, Error> {
        let package = Package::open(bytes, limits)?;
        let names = PartNames::of(&package);
        let content_types: ContentTypes = match names.find(ContentTypes::PART) {
            Some(name) => XmlReader::new(package.part(&name)?).read_root(&CONTENT_TYPES, "Types")?,
            None => ContentTypes::default(),
        };
        let mut relationships: BTreeMap<String, FromOnePart> = BTreeMap::new();
        let mut unread = Vec::new();
        for (name, source) in package.part_names().filter_map(|name| Some((name, source_of(name)?))) {
            let xml = XmlReader::new(package.part(name)?);
            let part: RelationshipsPart = xml.read_root(&PACKAGE_RELATIONSHIPS, "Relationships")?;
            let source = names.find(&source).unwrap_or(source);
            unread.extend(part.unread);
            let of_source = relationships.entry(source.clone()).or_default();
            for mut written in part.relationships {
                unread.append(&mut written.unread);
                let relationship = Relationship::new(&source, written, |target| names.find(target));
                let index = of_source.all.len();
                of_source.by_id.entry(relationship.id.clone()).or_insert(index);
                of_source.all.push(relationship);
            }
        }
        unread.extend(unread_of(&content_types));
        Ok(Self {
            package,
            content_types,
            relationships,
            unread,
            answered_for: Mutex::default(),
        })
    }

    /// The name of the main part: the text, the workbook or the presentation. `None` when the package does not say, and
    /// so is no office file, or when it names a part that is not there.
    #[must_use]
    pub fn main_part(&self) -> Option<&str> {
        self.follow("", RelationshipType::MAIN_PART).first().copied()
    }

    /// Follows the relationships of a type from the part `source` to other parts, and gives the names of these in the order
    /// they are written, each once. One that leads out of the package, or to a part that is not there, stays unread.
    pub fn follow(&self, source: &str, relationship_type: RelationshipType) -> Vec<&str> {
        let mut given = BTreeSet::new();
        self.of(source)
            .filter(|relationship| relationship_type.is(&relationship.relationship_type))
            .filter_map(|relationship| relationship.target.part().inspect(|_| relationship.follow()))
            .filter(|part| given.insert(*part))
            .collect()
    }

    /// Follows the relationship `id` that starts from the part `source`.
    #[must_use]
    pub fn follow_id(&self, source: &str, id: &str) -> Option<&Relationship> {
        let of_source = self.relationships.get(source)?;
        let relationship = of_source.all.get(*of_source.by_id.get(id)?)?;
        relationship.follow();
        Some(relationship)
    }

    /// Follows all relationships that are named somewhere inside `unread`, such as the picture of a drawing that nobody
    /// knows. Whoever calls it answers for the drawing and the picture as one thing, so the parts are no longer unread.
    ///
    /// # Errors
    ///
    /// When `unread` cannot be read once more, which would be a mistake of this library.
    pub fn follow_all_in(&self, unread: &Unread) -> Result<Vec<&Relationship>, Error> {
        if unread.kind != UnreadKind::Element {
            return Ok(Vec::new());
        }
        let mut ids = Vec::new();
        let mut xml = XmlReader::inside(unread)?;
        let root = xml.root()?;
        relationship_ids(&root, &mut xml, &mut ids)?;
        let source = &unread.position.part;
        let followed: Vec<_> = ids.iter().filter_map(|id| self.follow_id(source, id)).collect();
        for part in followed.iter().filter_map(|relationship| relationship.target.part()) {
            self.answer_for(part);
        }
        Ok(followed)
    }

    /// The part `name`, to be read.
    ///
    /// # Errors
    ///
    /// When there is no such part, or it is packed in a way office files do not use.
    pub fn part(&self, name: &str) -> Result<PackagePart<'a>, Error> {
        self.package.part(name)
    }

    /// What the part `name` is, if the file says so.
    #[must_use]
    pub fn content_type(&self, name: &str) -> Option<&str> {
        self.content_types.of(name)
    }

    /// Answers for the part `name` without reading it, as for macros: they are named for what they are, and nobody opens
    /// them. The part is then not unread, nor is what only it leads to.
    pub fn answer_for(&self, name: &str) {
        let mut answered_for = self.answered_for.lock().unwrap_or_else(PoisonError::into_inner);
        answered_for.insert(name.to_owned());
    }

    /// Everything that nobody asked for so far:
    ///
    /// - relationships that start from the package or from a part somebody followed a relationship to. What such a
    ///   relationship leads to belongs to it, and is not named again;
    /// - parts to which somebody followed a relationship without reading them to their end;
    /// - parts that nothing leads to;
    /// - what the parts read by this library have that it does not know.
    #[must_use]
    pub fn unread(&self) -> Vec<Unread> {
        let answered_for = self.answered_for.lock().unwrap_or_else(PoisonError::into_inner);
        let followed: BTreeSet<&str> = self
            .all_relationships()
            .filter(|relationship| relationship.was_followed())
            .filter_map(|relationship| relationship.target.part())
            .collect();
        let is_open = |source: &str| source.is_empty() || (followed.contains(source) && !answered_for.contains(source));
        let (mut unread, mut leads_from) = (self.unread.clone(), Vec::new());
        for relationship in self.all_relationships() {
            if is_open(&relationship.source) && !relationship.was_followed() {
                unread.push(relationship.as_unread());
                leads_from.extend(relationship.target.part());
            }
        }
        leads_from.extend(answered_for.iter().map(String::as_str));
        let belongs_to_another = self.reached_from(leads_from);
        unread.extend(self.package.unread_parts().filter(|part| {
            let name = part.name.local.as_str();
            let is_followed = followed.contains(name) && !answered_for.contains(name);
            is_followed || !belongs_to_another.contains(name)
        }));
        unread
    }

    fn of(&self, source: &str) -> impl Iterator<Item = &Relationship> {
        self.relationships.get(source).into_iter().flat_map(|from| &from.all)
    }

    fn all_relationships(&self) -> impl Iterator<Item = &Relationship> {
        self.relationships.values().flat_map(|from| &from.all)
    }

    /// `parts`, and all parts that relationships lead to from them.
    fn reached_from<'s>(&'s self, mut parts: Vec<&'s str>) -> BTreeSet<&'s str> {
        let mut reached = BTreeSet::new();
        while let Some(part) = parts.pop() {
            if reached.insert(part) {
                parts.extend(self.of(part).filter_map(|relationship| relationship.target.part()));
            }
        }
        reached
    }
}

fn unread_of(content_types: &ContentTypes) -> Vec<Unread> {
    let defaults = content_types.defaults.iter().flat_map(|default| &default.unread);
    let parts = content_types.parts.iter().flat_map(|part| &part.unread);
    content_types
        .unread
        .iter()
        .chain(defaults)
        .chain(parts)
        .cloned()
        .collect()
}

fn relationship_ids(element: &OpenElement, xml: &mut XmlReader<'_>, ids: &mut Vec<String>) -> Result<(), Error> {
    let named = element
        .attributes
        .iter()
        .filter(|attribute| attribute.name.is(&R, &attribute.name.local));
    ids.extend(named.map(|attribute| attribute.value.clone()));
    while let Some(child) = xml.next_child(element)? {
        if let XmlChild::Element(child) = child {
            relationship_ids(&child, xml, ids)?;
        }
    }
    Ok(())
}

/// The parts by a name in which upper and lower case and both slashes are the same, as the format wants it.
struct PartNames(BTreeMap<String, String>);

impl PartNames {
    fn of(package: &Package<'_>) -> Self {
        Self(
            package
                .part_names()
                .map(|name| (Self::key(name), name.to_owned()))
                .collect(),
        )
    }

    fn key(name: &str) -> String {
        name.trim_start_matches('/').replace('\\', "/").to_lowercase()
    }

    /// The part that is meant by `name`, by its name in the package.
    fn find(&self, name: &str) -> Option<String> {
        let as_written = self.0.get(&Self::key(name));
        as_written
            .or_else(|| self.0.get(&Self::key(&without_escapes(name))))
            .cloned()
    }
}
