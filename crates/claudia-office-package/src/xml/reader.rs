//! Reading XML: one child after the other, so that a part of any length needs little memory.

use std::borrow::Cow;
use std::fmt;
use std::io::BufRead;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use quick_xml::events::{BytesDecl, BytesRef, BytesStart, Event};
use quick_xml::name::{Namespace as Uri, PrefixDeclaration, QName, ResolveResult};
use quick_xml::{NsReader, XmlVersion};

use super::{is_blank, is_xml_character};
use crate::unread::NamespaceScope;
use crate::{Error, FilePosition, Limit, Namespace, PackagePart, PathStep, ReadLimits, Unread, UnreadKind, XmlName};

/// How many namespace URIs a reader shares between names. A file has a few dozen at most.
const SHARED_URIS: usize = 64;

/// Reads the XML of one part.
///
/// An element that was handed out has to be read to its end, by asking for its children until there are none, or
/// captured as an [`Unread`]. Whoever forgets it gets an error, so nothing is passed over silently.
///
/// Only the five entities that XML itself defines are known, and nothing is ever fetched. A document type declaration
/// is not followed; one with declarations of its own is refused. Comments and processing instructions are passed over:
/// XML does not count them as content.
pub struct XmlReader<'a> {
    source: NsReader<Box<dyn BufRead + 'a>>,
    buffer: Vec<u8>,
    part: Arc<str>,
    depth_limit: usize,
    held_limit: u64,
    /// What counts towards the limit of this part, since the last item was handed out unless items are kept.
    held: u64,
    /// The same of the parts of the package that were read to their end before.
    held_before: Arc<AtomicU64>,
    /// Whether the items handed out one after the other are all kept.
    keeps_items: bool,
    /// Where the outermost element of the source stands, when the source is only a piece of a part.
    around: Arc<[PathStep]>,
    open: Vec<OpenStep>,
    /// What ended the text that was handed out last.
    after_text: Option<Token>,
    /// The start tag of the element handed out last, as written, without its brackets; empty once more was read of it.
    start_tag: String,
    /// The start tag read last, whose element may still have to be handed out.
    next_start_tag: String,
    uris: Vec<Arc<str>>,
    scope: Arc<NamespaceScope>,
    /// The path of the element handed out last, once it was asked for.
    path: Option<Arc<[PathStep]>>,
}

/// An element that is open while its children are read.
struct OpenStep {
    step: PathStep,
    child_elements: usize,
}

/// An element that was handed out: its start tag is read, its children are not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenElement {
    /// The element's name.
    pub name: XmlName,
    /// Its attributes in the order of the file, without the declarations of namespaces.
    pub attributes: Vec<XmlAttribute>,
    /// How many elements are open with it.
    depth: usize,
}

/// An attribute as a file has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlAttribute {
    /// The attribute's name.
    pub name: XmlName,
    /// Its value, with references resolved.
    pub value: String,
}

/// A child of an element.
#[derive(Debug, PartialEq, Eq)]
pub enum XmlChild {
    /// An element, to be read to its end or captured.
    Element(OpenElement),
    /// All characters up to the next tag, never empty.
    Text(String),
}

enum Token {
    Start(XmlName, Vec<XmlAttribute>),
    End,
    Text(String),
    EndOfPart,
}

impl fmt::Debug for XmlReader<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "XmlReader({})", self.part)
    }
}

impl<'a> XmlReader<'a> {
    /// Reads the package part `part`, whose limits and stop signal hold here too.
    #[must_use]
    pub fn new(part: PackagePart<'a>) -> Self {
        let (name, limits) = (part.name().into(), part.limits());
        let (depth, held, held_before) = (limits.depth, limits.held, part.held_before());
        let mut reader = Self::over(Box::new(part), name, depth, held);
        reader.held_before = held_before;
        reader
    }

    /// Reads `bytes`, the XML of the part `part`.
    #[must_use]
    pub fn from_bytes(bytes: &'a [u8], part: &str, limits: &ReadLimits) -> Self {
        Self::from_source(bytes, part, limits)
    }

    /// Reads the XML of the part `part` from `source`, as far as it is needed. Of the limits, the depth and
    /// what is held at a time count here.
    pub fn from_source(source: impl BufRead + 'a, part: &str, limits: &ReadLimits) -> Self {
        Self::over(Box::new(source), part.into(), limits.depth, limits.held)
    }

    /// Reads once more the element that `unread` holds, as when a file library knows some of what is inside.
    /// This is how the words within something unknown are found: only the format knows which characters are words.
    /// Positions are those in the file.
    ///
    /// # Errors
    ///
    /// When `unread` is not an element.
    pub fn inside(unread: &'a Unread) -> Result<Self, Error> {
        if unread.kind != UnreadKind::Element {
            return Err(Error::OutOfOrder("only an element can be read inside"));
        }
        // It was held to the limits when it was captured.
        let mut reader = Self::over(
            Box::new(unread.raw.as_bytes()),
            Arc::clone(&unread.position.part),
            usize::MAX,
            u64::MAX,
        );
        let resolver = reader.source.resolver_mut();
        for (prefix, uri) in unread.scope.iter() {
            let prefix = if prefix.is_empty() {
                PrefixDeclaration::Default
            } else {
                PrefixDeclaration::Named(prefix)
            };
            resolver
                .add(prefix, Uri(uri))
                .map_err(|error| Error::damaged(&unread.position.part, error))?;
        }
        reader.around = Arc::clone(&unread.position.path);
        Ok(reader)
    }

    fn over(source: Box<dyn BufRead + 'a>, part: Arc<str>, depth_limit: usize, held_limit: u64) -> Self {
        let mut source = NsReader::from_reader(source);
        source.config_mut().expand_empty_elements = true;
        Self {
            source,
            buffer: Vec::new(),
            part,
            depth_limit,
            held_limit,
            held: 0,
            held_before: Arc::default(),
            keeps_items: false,
            around: Arc::default(),
            open: Vec::new(),
            after_text: None,
            start_tag: String::new(),
            next_start_tag: String::new(),
            uris: Vec::new(),
            scope: Arc::default(),
            path: None,
        }
    }

    /// The root element: the first thing to ask for.
    ///
    /// # Errors
    ///
    /// When the part does not begin like XML, or a limit is reached.
    pub fn root(&mut self) -> Result<OpenElement, Error> {
        if !self.open.is_empty() {
            return Err(NOT_READ_TO_ITS_END);
        }
        loop {
            match self.token(None)? {
                Token::Start(name, attributes) => return self.hand_out(name, attributes),
                Token::Text(text) if is_blank(&text) => {}
                Token::Text(_) | Token::End => return Err(self.damaged("there is text before the root element")),
                Token::EndOfPart => return Err(self.damaged("there is no root element")),
            }
        }
    }

    /// The root element, which has to be `local` of `namespace`.
    pub(crate) fn root_named(&mut self, namespace: &Namespace, local: &str) -> Result<OpenElement, Error> {
        let root = self.root()?;
        if root.name.is(namespace, local) {
            Ok(root)
        } else {
            Err(self.damaged(&format!("its root element is {}, not {local}", root.name.local)))
        }
    }

    /// The next child of `parent`, or `None` once it was read to its end.
    ///
    /// # Errors
    ///
    /// When the XML is damaged, a limit is reached, or the child handed out before was not read to its end.
    pub fn next_child(&mut self, parent: &OpenElement) -> Result<Option<XmlChild>, Error> {
        if self.open.len() != parent.depth {
            return Err(NOT_READ_TO_ITS_END);
        }
        self.start_tag.clear();
        let mut text = String::new();
        loop {
            let token = match self.after_text.take() {
                Some(token) => token,
                None => self.token(None)?,
            };
            match token {
                Token::Text(more) => text.push_str(&more),
                other if !text.is_empty() => {
                    self.after_text = Some(other);
                    return Ok(Some(XmlChild::Text(text)));
                }
                Token::Start(name, attributes) => {
                    return self
                        .hand_out(name, attributes)
                        .map(|element| Some(XmlChild::Element(element)));
                }
                Token::End => {
                    self.close();
                    return Ok(None);
                }
                Token::EndOfPart => return Err(self.damaged("it ends within an element")),
            }
        }
    }

    /// Reads the part to its end, after the root element was read to its own. Only then is a package part known to be
    /// whole, and counts as read.
    ///
    /// # Errors
    ///
    /// When something follows the root element, or the root was not read to its end.
    pub fn finish(mut self) -> Result<(), Error> {
        if !self.open.is_empty() {
            return Err(NOT_READ_TO_ITS_END);
        }
        loop {
            match self.token(None)? {
                Token::EndOfPart => {
                    self.held_before.fetch_add(self.held, Ordering::Relaxed);
                    return Ok(());
                }
                Token::Text(text) if is_blank(&text) => {}
                _ => return Err(self.damaged("something follows the root element")),
            }
        }
    }

    /// Reads `element`, of which nothing was read yet, to its end and keeps all of it.
    ///
    /// # Errors
    ///
    /// When the XML is damaged, a limit is reached, or `element` is not the one handed out last.
    pub fn capture(&mut self, element: OpenElement) -> Result<Unread, Error> {
        if self.open.len() != element.depth || self.start_tag.is_empty() {
            return Err(Error::OutOfOrder("only an element handed out just now can be captured"));
        }
        let position = self.position();
        let elements_before = position.path.last().map_or(0, |step| step.number - 1);
        let scope = self.scope();
        let mut raw = format!("<{}>", self.start_tag);
        let mut inside = 1;
        while inside > 0 {
            match self.token(Some(&mut raw))? {
                Token::Start(..) => inside += 1,
                Token::End => inside -= 1,
                Token::Text(_) => {}
                Token::EndOfPart => return Err(self.damaged("it ends within an element")),
            }
            if self.open.len() - 1 + inside > self.depth_limit {
                return Err(Error::TooLarge(Limit::Depth));
            }
        }
        self.start_tag.clear();
        self.close();
        Ok(Unread {
            kind: UnreadKind::Element,
            name: element.name,
            raw,
            elements_before: Some(elements_before),
            position,
            scope,
        })
    }

    /// Where the element stands that was handed out last and is not read to its end.
    pub fn position(&mut self) -> FilePosition {
        let path = match &self.path {
            Some(path) => Arc::clone(path),
            None => Arc::clone(self.path.insert(path_of(&self.around, &self.open))),
        };
        FilePosition {
            part: Arc::clone(&self.part),
            path,
        }
    }

    /// The URI that `prefix` stands for where the element handed out last begins, for formats that name a prefix in a value.
    /// The empty prefix is that of the default namespace. To be asked before anything inside the element.
    #[must_use]
    pub fn namespace_of(&self, prefix: &str) -> Option<&str> {
        let mut bindings = self.source.resolver().bindings();
        bindings.find_map(|(declared, uri)| {
            let is_it = match declared {
                PrefixDeclaration::Default => prefix.is_empty(),
                PrefixDeclaration::Named(name) => name == prefix,
            };
            is_it.then_some(uri.0)
        })
    }

    /// How many child elements of the element handed out last were handed out so far.
    pub(crate) fn child_elements(&self) -> usize {
        self.open.last().map_or(0, |open| open.child_elements)
    }

    fn hand_out(&mut self, name: XmlName, attributes: Vec<XmlAttribute>) -> Result<OpenElement, Error> {
        if self.open.len() >= self.depth_limit {
            return Err(Error::TooLarge(Limit::Depth));
        }
        std::mem::swap(&mut self.start_tag, &mut self.next_start_tag);
        let number = match self.open.last_mut() {
            Some(parent) => {
                parent.child_elements += 1;
                parent.child_elements
            }
            None => 1,
        };
        self.path = None;
        self.open.push(OpenStep {
            step: PathStep {
                name: name.clone(),
                number,
            },
            child_elements: 0,
        });
        Ok(OpenElement {
            name,
            attributes,
            depth: self.open.len(),
        })
    }

    fn close(&mut self) {
        self.open.pop();
        self.path = None;
    }

    /// This reader, for who keeps the items that are handed out one after the other: [`ReadLimits::held`] then counts all of
    /// them together, and not each by itself.
    #[must_use]
    pub fn keeping_items(mut self) -> Self {
        self.keeps_items = true;
        self
    }

    /// What was read so far is let go: what is held is counted anew. For who only passes through a part and keeps nothing.
    pub fn let_go(&mut self) {
        self.held = 0;
    }

    /// The next item is asked for. Unless items are kept, the one before was let go: what is held is counted anew.
    pub(crate) fn begin_item(&mut self) {
        if !self.keeps_items {
            self.held = 0;
        }
    }

    /// Counts `token` towards what is held at a time.
    fn hold(&mut self, token: &Token) -> Result<(), Error> {
        let bytes = |text: &str| u64::try_from(text.len()).unwrap_or(u64::MAX);
        let weighs = match token {
            // The whole tag as written: its names are held too.
            Token::Start(_, attributes) => attributes
                .iter()
                .fold(ReadLimits::HELD_NAME, |sum, _| sum + ReadLimits::HELD_NAME)
                .saturating_add(bytes(&self.next_start_tag)),
            Token::Text(text) => bytes(text),
            Token::End | Token::EndOfPart => 0,
        };
        self.held = self.held.saturating_add(weighs);
        let before = self.held_before.load(Ordering::Relaxed);
        if before.saturating_add(self.held) > self.held_limit {
            return Err(Error::TooLarge(Limit::Held));
        }
        Ok(())
    }

    /// The next token; whatever is read for it is added to `raw` as written.
    fn token(&mut self, mut raw: Option<&mut String>) -> Result<Token, Error> {
        loop {
            self.buffer.clear();
            let event = self
                .source
                .read_event_into(&mut self.buffer)
                .map_err(|error| reading_error(&self.part, error))?;
            if let Some(raw) = raw.as_deref_mut() {
                add_as_written(raw, &event);
            }
            let token = match event {
                Event::Start(start) => {
                    self.next_start_tag.clear();
                    self.next_start_tag.push_str(&start);
                    let names = Names {
                        source: &self.source,
                        part: &self.part,
                        uris: &mut self.uris,
                    };
                    names.start(&start)?
                }
                Event::End(_) => Token::End,
                Event::Text(text) => Token::Text(checked(text.xml10_content(), &self.part)?),
                Event::CData(text) => Token::Text(checked(text.xml10_content(), &self.part)?),
                Event::GeneralRef(reference) => Token::Text(checked(referenced(&reference, &self.part)?, &self.part)?),
                Event::Eof => Token::EndOfPart,
                Event::Decl(declaration) => {
                    check_encoding(&declaration, &self.part)?;
                    continue;
                }
                Event::DocType(declaration) if declaration.contains('[') => {
                    return Err(self.damaged("its document type has declarations of its own"));
                }
                // The reader is told to give an empty element as its start and its end.
                Event::Empty(_) | Event::Comment(_) | Event::PI(_) | Event::DocType(_) => continue,
            };
            self.hold(&token)?;
            return Ok(token);
        }
    }

    /// The namespaces in scope, shared with the last ones asked for when they are the same.
    fn scope(&mut self) -> Arc<NamespaceScope> {
        let in_scope = || {
            self.source.resolver().bindings().map(|(prefix, uri)| match prefix {
                PrefixDeclaration::Default => ("", uri.0),
                PrefixDeclaration::Named(prefix) => (prefix, uri.0),
            })
        };
        if !self.scope.iter().eq(in_scope()) {
            self.scope = Arc::new(in_scope().collect());
        }
        Arc::clone(&self.scope)
    }

    fn damaged(&self, reason: &str) -> Error {
        Error::damaged(&self.part, reason)
    }
}

/// The path to the innermost of the `open` elements, the outermost of which is the last step of `around`, if any.
fn path_of(around: &[PathStep], open: &[OpenStep]) -> Arc<[PathStep]> {
    let own = open.iter().map(|open| &open.step);
    if around.is_empty() {
        own.cloned().collect()
    } else {
        around.iter().chain(own.skip(1)).cloned().collect()
    }
}

/// Finds out the names in a start tag.
struct Names<'r, 'a> {
    source: &'r NsReader<Box<dyn BufRead + 'a>>,
    part: &'r str,
    uris: &'r mut Vec<Arc<str>>,
}

impl Names<'_, '_> {
    fn start(mut self, start: &BytesStart<'_>) -> Result<Token, Error> {
        let (uri, local) = self.source.resolver().resolve_element(start.name());
        let name = self.name(&uri, start.name(), local.as_ref())?;
        let mut attributes = Vec::new();
        for attribute in start.attributes() {
            let attribute = attribute.map_err(|error| Error::damaged(self.part, error))?;
            if attribute.key.as_namespace_binding().is_some() {
                continue;
            }
            let (uri, local) = self.source.resolver().resolve_attribute(attribute.key);
            let value = attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|error| reading_error(self.part, error))?;
            attributes.push(XmlAttribute {
                name: self.name(&uri, attribute.key, local.as_ref())?,
                value: checked(value, self.part)?,
            });
        }
        Ok(Token::Start(name, attributes))
    }

    fn name(&mut self, uri: &ResolveResult<'_>, written: QName<'_>, local: &str) -> Result<XmlName, Error> {
        let uri = match uri {
            ResolveResult::Bound(uri) => uri.0,
            ResolveResult::Unbound => "",
            ResolveResult::Unknown(_) => {
                let reason = format!("the prefix of {} is not declared", written.as_ref());
                return Err(Error::damaged(self.part, reason));
            }
        };
        Ok(XmlName {
            namespace: self.shared(uri),
            local: local.to_owned(),
        })
    }

    fn shared(&mut self, uri: &str) -> Arc<str> {
        if let Some(known) = self.uris.iter().find(|known| ***known == *uri) {
            return Arc::clone(known);
        }
        let new: Arc<str> = uri.into();
        if self.uris.len() < SHARED_URIS {
            self.uris.push(Arc::clone(&new));
        }
        new
    }
}

const NOT_READ_TO_ITS_END: Error = Error::OutOfOrder("the element handed out before was not read to its end");

fn reading_error(part: &str, error: quick_xml::Error) -> Error {
    match error {
        quick_xml::Error::Io(error) => Error::from_reading(part, &error),
        other => Error::damaged(part, other),
    }
}

/// The characters `text`, all of which XML has to know: a program that took others could never write them again.
fn checked<'t>(text: impl Into<Cow<'t, str>>, part: &str) -> Result<String, Error> {
    let text = text.into();
    match text.chars().find(|c| !is_xml_character(*c)) {
        None => Ok(text.into_owned()),
        Some(c) => Err(Error::damaged(
            part,
            format!("XML has no character U+{:04X}", u32::from(c)),
        )),
    }
}

/// The text a reference to a character or to one of XML's own five entities stands for.
fn referenced(reference: &BytesRef<'_>, part: &str) -> Result<String, Error> {
    let character = reference
        .resolve_char_ref()
        .map_err(|error| reading_error(part, error))?;
    if let Some(character) = character {
        return Ok(character.to_string());
    }
    quick_xml::escape::resolve_predefined_entity(reference)
        .map(str::to_owned)
        .ok_or_else(|| Error::damaged(part, format!("the entity {} is not defined", &**reference)))
}

/// Refuses an encoding that would be read wrongly: only UTF-8, and with it ASCII, is read.
fn check_encoding(declaration: &BytesDecl<'_>, part: &str) -> Result<(), Error> {
    let Some(encoding) = declaration.encoding() else {
        return Ok(());
    };
    let encoding = encoding.map_err(|error| Error::damaged(part, error))?;
    if ["utf-8", "utf8", "us-ascii"]
        .iter()
        .any(|known| encoding.eq_ignore_ascii_case(known))
    {
        Ok(())
    } else {
        Err(Error::damaged(part, format!("its encoding is {encoding}, not UTF-8")))
    }
}

fn add_as_written(raw: &mut String, event: &Event<'_>) {
    let (before, written, after): (&str, &str, &str) = match event {
        Event::Start(tag) => ("<", tag, ">"),
        Event::End(tag) => ("</", tag, ">"),
        Event::Text(text) => ("", text, ""),
        Event::CData(text) => ("<![CDATA[", text, "]]>"),
        Event::GeneralRef(reference) => ("&", reference, ";"),
        // What does not count as content, and what the reader never gives inside an element.
        Event::Comment(_) | Event::PI(_) | Event::Empty(_) | Event::Decl(_) | Event::DocType(_) | Event::Eof => return,
    };
    raw.push_str(before);
    raw.push_str(written);
    raw.push_str(after);
}

#[cfg(test)]
mod tests;
