//! Opening an `OpenDocument` file: which kind it is, its parts, and what stands beside its content.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::ops::Bound;

use claudia_office_package::{Error, OpenElement, Package, PackagePart, ReadLimits, Unread, XmlChild, XmlReader};

use super::{Manifest, OdfKind, OpenError};
use crate::content::DeletionsOfPart;
use crate::namespaces::{MANIFEST, MATH, OFFICE};

pub(crate) const CONTENT: &str = "content.xml";
pub(crate) const STYLES: &str = "styles.xml";
const MEDIA_TYPE: &str = "mimetype";
/// The part that is the whole file, encrypted. `LibreOffice` writes files with a password like this since 2024.
const ENCRYPTED_FILE: &str = "encrypted-package";
/// The kind of a file is said in its first few letters. Whoever reads more of it reads something else.
const LONGEST_MEDIA_TYPE: u64 = 255;

/// An `OpenDocument` file of any kind.
///
/// What nobody read is in [`OdfFile::unread`], which is asked last.
#[derive(Debug)]
pub struct OdfFile<'a> {
    package: Package<'a>,
    /// The names of all parts.
    parts: BTreeSet<String>,
    /// What the manifest says of parts and folders.
    media_types: BTreeMap<String, String>,
    kind: OdfKind,
    is_template: bool,
    /// Parts that somebody answered for without reading them.
    answered_for: RefCell<BTreeSet<String>>,
}

/// What a file has beside its content and that is known for what it is. None of it is read, and nothing here runs a macro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BesideTheContent {
    /// How many modules and dialogs of macros there are. The empty lists of them that `LibreOffice` writes are none, and
    /// are left unread.
    pub macros: usize,
    /// How many parts with signatures there are: of the file, of its macros.
    pub signatures: usize,
    /// How many earlier versions of itself the file has, which `LibreOffice` keeps with File > Versions.
    pub earlier_versions: usize,
}

fn damaged(part: Option<&str>, reason: &str) -> Error {
    Error::Damaged {
        part: part.map(str::to_owned),
        reason: reason.to_owned(),
    }
}

impl<'a> OdfFile<'a> {
    /// Opens the file `bytes`. What kind it is, is said by its content and not by its name.
    ///
    /// # Errors
    ///
    /// When it is no `OpenDocument` file, is saved as a single XML file, or cannot be read. A part that is itself damaged is
    /// found when it is read.
    pub fn open(bytes: &'a [u8], limits: ReadLimits) -> Result<Self, OpenError> {
        let of_a_flat_file = limits.clone();
        let package = match Package::open(bytes, limits) {
            Ok(package) => package,
            Err(Error::NotAPackage) => return Err(what_it_is_instead(bytes, &of_a_flat_file)),
            // An encrypted file of Microsoft's programs is no zip, and nothing of ours.
            Err(Error::PasswordProtected) if !bytes.starts_with(b"PK") => return Err(OpenError::NotAnOdfFile),
            Err(error) => return Err(error.into()),
        };
        let parts: BTreeSet<String> = package.part_names().map(str::to_owned).collect();
        let has = |name: &str| parts.contains(name);
        let written = if has(MEDIA_TYPE) {
            media_type(&package)?
        } else {
            String::new()
        };
        let manifest = match manifest_of(&package, &parts) {
            Err(Error::Damaged { .. }) if OdfKind::of_media_type(&written).is_none() && !has(CONTENT) => {
                return Err(OpenError::NotAnOdfFile);
            }
            manifest => manifest?,
        };
        if [CONTENT, STYLES, ENCRYPTED_FILE]
            .iter()
            .any(|part| manifest.is_encrypted(part))
        {
            return Err(Error::PasswordProtected.into());
        }
        let named = OdfKind::of_media_type(&written)
            .map(|kind| (kind, written.as_str()))
            .or_else(|| {
                let of_manifest = manifest.media_type("/")?;
                Some((OdfKind::of_media_type(of_manifest)?, of_manifest))
            });
        let is_template = named.is_some_and(|(_, media_type)| media_type.trim().ends_with("-template"));
        let named = named.map(|(kind, _)| kind);
        if !has(CONTENT) {
            return Err(match named {
                Some(_) => damaged(None, "its content is missing").into(),
                None => OpenError::NotAnOdfFile,
            });
        }
        let kind = match kind_of_content(passing_through(&package, CONTENT)?) {
            // A file that says nothing and has something of the same name is another program's.
            Err(Error::Damaged { .. }) if named.is_none() => return Err(OpenError::NotAnOdfFile),
            found => found?,
        };
        let kind = match (kind, named) {
            (Some(kind), _) => kind,
            (None, Some(_)) => return Err(damaged(Some(CONTENT), "it is no content of an OpenDocument file").into()),
            (None, None) => return Err(OpenError::NotAnOdfFile),
        };
        Ok(Self {
            package,
            parts,
            media_types: manifest.media_types(),
            kind,
            is_template,
            answered_for: RefCell::default(),
        })
    }

    /// Which kind of file it is.
    #[must_use]
    pub fn kind(&self) -> OdfKind {
        self.kind
    }

    /// Whether it is a template, from which programs make new files.
    #[must_use]
    pub fn is_template(&self) -> bool {
        self.is_template
    }

    /// The part `name`, to be read.
    ///
    /// # Errors
    ///
    /// When there is no such part, or it is packed in a way office files do not use.
    pub fn part(&self, name: &str) -> Result<PackagePart<'a>, Error> {
        self.package.part(name)
    }

    /// Whether there is a part `name`.
    #[must_use]
    pub fn has_part(&self, name: &str) -> bool {
        self.parts.contains(name)
    }

    /// What the file has beside its content. Whoever asks answers for it: it is then no longer unread.
    ///
    /// # Errors
    ///
    /// When a part with signatures is damaged.
    pub fn beside_the_content(&self) -> Result<BesideTheContent, Error> {
        let mut beside = BesideTheContent::default();
        for name in &self.parts {
            match name.split_once('/') {
                Some(("Basic" | "Dialogs" | "Scripts", inside)) => {
                    beside.macros += usize::from(!is_list_of_macros(inside));
                }
                Some(("Versions", _)) => beside.earlier_versions += 1,
                Some(("META-INF", inside)) if inside.contains("signatures") && self.has_signatures(name)? => {
                    beside.signatures += 1;
                    self.answer_for(name);
                }
                _ => {}
            }
        }
        if beside.macros > 0 {
            for folder in ["Basic/", "Dialogs/", "Scripts/"] {
                self.answer_for_folder(folder);
            }
        }
        if beside.earlier_versions > 0 {
            self.answer_for_folder("Versions/");
            self.answer_for("VersionList.xml");
        }
        Ok(beside)
    }

    /// What nobody read so far, apart from what the parts that were read have `unread` themselves.
    #[must_use]
    pub fn unread(&self) -> Vec<Unread> {
        let answered_for = self.answered_for.borrow();
        let parts = self.package.unread_parts();
        parts.filter(|part| !answered_for.contains(&part.name.local)).collect()
    }

    /// The part or the folder that `href` leads to, or `None` when it leads out of the file or nowhere. A folder ends
    /// with `/`.
    pub(crate) fn follow(&self, href: &str) -> Option<String> {
        let path = href.strip_prefix("./").unwrap_or(href);
        [path.to_owned(), without_percent_signs(path)]
            .into_iter()
            .filter(|path| !path.is_empty())
            .find_map(|path| {
                let path = path.trim_end_matches('/');
                let folder = format!("{path}/");
                let is_folder = self.parts_in(&folder).next().is_some();
                if self.has_part(path) {
                    Some(path.to_owned())
                } else {
                    is_folder.then_some(folder)
                }
            })
    }

    /// Answers for the part or the folder that `href` leads to, if it leads to one.
    pub(crate) fn answer_for_href(&self, href: &str) {
        match self.follow(href) {
            Some(path) if path.ends_with('/') => self.answer_for_folder(&path),
            Some(path) => self.answer_for(&path),
            None => {}
        }
    }

    /// What the part `name` says of deletions. What was taken out with them is answered for: the change is what a person
    /// learns of.
    pub(crate) fn deletions_of(&self, name: &str) -> Result<DeletionsOfPart, Error> {
        let deletions = DeletionsOfPart::find(passing_through(&self.package, name)?)?;
        deletions.hrefs.iter().for_each(|href| self.answer_for_href(href));
        Ok(deletions)
    }

    /// The kind of the object in the folder `folder`.
    pub(crate) fn kind_of_object(&self, folder: &str) -> Result<Option<OdfKind>, Error> {
        let named = self
            .media_types
            .get(folder)
            .and_then(|name| OdfKind::of_media_type(name));
        let content = format!("{folder}{CONTENT}");
        if named.is_some() || !self.has_part(&content) {
            return Ok(named);
        }
        kind_of_content(passing_through(&self.package, &content)?)
    }

    fn answer_for(&self, name: &str) {
        self.answered_for.borrow_mut().insert(name.to_owned());
    }

    fn answer_for_folder(&self, folder: &str) {
        self.answered_for.borrow_mut().extend(self.parts_in(folder).cloned());
    }

    fn parts_in<'f>(&'f self, folder: &'f str) -> impl Iterator<Item = &'f String> {
        let from_there_on = self.parts.range::<str, _>((Bound::Included(folder), Bound::Unbounded));
        from_there_on.take_while(move |part| part.starts_with(folder))
    }

    /// Whether the part has a signature. Programs leave a list without any when a signature was taken off.
    fn has_signatures(&self, name: &str) -> Result<bool, Error> {
        let mut xml = passing_through(&self.package, name)?;
        let root = xml.root()?;
        while let Some(child) = xml.next_child(&root)? {
            if matches!(child, XmlChild::Element(_)) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// A reader for who only looks into a part and lets go of what it read. The part is not read to its end by that.
fn passing_through<'a>(package: &Package<'a>, name: &str) -> Result<XmlReader<'a>, Error> {
    Ok(XmlReader::new(package.part(name)?))
}

fn media_type(package: &Package<'_>) -> Result<String, Error> {
    let mut start = Vec::new();
    let mut part = package.part(MEDIA_TYPE)?.take(LONGEST_MEDIA_TYPE);
    part.read_to_end(&mut start).map_err(|error| {
        let own = error.get_ref().and_then(|inner| inner.downcast_ref::<Error>());
        own.cloned()
            .unwrap_or_else(|| damaged(Some(MEDIA_TYPE), "it cannot be read"))
    })?;
    Ok(String::from_utf8_lossy(&start).into_owned())
}

/// The manifest; an empty one, if the file has none.
fn manifest_of(package: &Package<'_>, parts: &BTreeSet<String>) -> Result<Manifest, Error> {
    if parts.contains(Manifest::PART) {
        XmlReader::new(package.part(Manifest::PART)?).read_root(&MANIFEST, "manifest")
    } else {
        Ok(Manifest::default())
    }
}

/// Whether the part of a folder of macros is only a list of what is in it.
fn is_list_of_macros(name: &str) -> bool {
    let name = name.rsplit('/').next().unwrap_or(name);
    ["script-lc.xml", "script-lb.xml", "dialog-lc.xml", "dialog-lb.xml"].contains(&name)
}

/// The kind of the content that `xml` reads; `None` when it is none of `OpenDocument`.
fn kind_of_content(mut xml: XmlReader<'_>) -> Result<Option<OdfKind>, Error> {
    let root = xml.root()?;
    if root.name.is(&MATH, "math") {
        return Ok(Some(OdfKind::Formula));
    }
    if root.name.is(&OFFICE, "document-content") {
        kind_of_body(&root, &mut xml)
    } else {
        Ok(None)
    }
}

/// The kind that the first element in `office:body` says, which is a child of `root`.
fn kind_of_body(root: &OpenElement, xml: &mut XmlReader<'_>) -> Result<Option<OdfKind>, Error> {
    while let Some(child) = xml.next_child(root)? {
        let XmlChild::Element(child) = child else { continue };
        if !child.name.is(&OFFICE, "body") {
            pass_over(child, xml)?;
            continue;
        }
        while let Some(content) = xml.next_child(&child)? {
            if let XmlChild::Element(content) = content {
                return Ok(OdfKind::of_content(&content.name));
            }
        }
    }
    Ok(None)
}

/// Reads `element` to its end and keeps nothing of it.
fn pass_over(element: OpenElement, xml: &mut XmlReader<'_>) -> Result<(), Error> {
    let mut open = vec![element];
    while let Some(parent) = open.last() {
        xml.let_go();
        match xml.next_child(parent)? {
            Some(XmlChild::Element(child)) => open.push(child),
            Some(XmlChild::Text(_)) => {}
            None => {
                open.pop();
            }
        }
    }
    Ok(())
}

/// Why something that is no zip cannot be opened.
fn what_it_is_instead(bytes: &[u8], limits: &ReadLimits) -> OpenError {
    let without_mark = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let is_xml = without_mark.trim_ascii_start().starts_with(b"<");
    let kind = is_xml.then(|| flat_kind(without_mark, limits));
    match kind {
        Some(Ok(Some(kind))) => OpenError::Flat(kind),
        _ => OpenError::NotAnOdfFile,
    }
}

fn flat_kind(bytes: &[u8], limits: &ReadLimits) -> Result<Option<OdfKind>, Error> {
    let mut xml = XmlReader::from_bytes(bytes, "", limits);
    let root = xml.root()?;
    if !root.name.is(&OFFICE, "document") {
        return Ok(None);
    }
    let mut attributes = root.attributes.iter();
    let named = attributes.find(|attribute| attribute.name.is(&OFFICE, "mimetype"));
    match named.and_then(|named| OdfKind::of_media_type(&named.value)) {
        Some(kind) => Ok(Some(kind)),
        None => kind_of_body(&root, &mut xml),
    }
}

/// `path` with `%20` read as a space, and so on. What makes no sense stays as it is.
fn without_percent_signs(path: &str) -> String {
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let [first, after @ ..] = rest {
        let code = after.get(..2).and_then(|digits| {
            let digits = std::str::from_utf8(digits).ok()?;
            u8::from_str_radix(digits, 16).ok()
        });
        match code {
            Some(code) if *first == b'%' => {
                bytes.push(code);
                rest = &after[2..];
            }
            _ => {
                bytes.push(*first);
                rest = after;
            }
        }
    }
    String::from_utf8(bytes).unwrap_or_else(|_| path.to_owned())
}
