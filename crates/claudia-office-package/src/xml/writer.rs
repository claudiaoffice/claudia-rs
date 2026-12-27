//! Writing XML by namespace.

use std::collections::VecDeque;
use std::fmt;
use std::io::Write;

use super::is_xml_character;
use crate::{Error, Namespace, OpenElement, Unread, UnreadKind, XmlChild, XmlReader, XmlType};

/// How many written characters are held before they go to the target.
const BUFFER_SIZE: usize = 32_768;

/// Writes the XML of one part.
///
/// Names are given by namespace; the prefixes are the ones the [`Namespace`]s prefer, declared where they are first
/// needed or on the root element. What XML cannot hold, such as a control character, is refused.
pub struct XmlWriter<'a> {
    target: Box<dyn Write + 'a>,
    buffer: String,
    /// Still to be declared, on the root element.
    declared: Vec<Namespace>,
    /// The namespaces declared so far, the innermost last.
    bindings: Vec<Binding>,
    open: Vec<OpenTag>,
    /// Whether the start tag written last still takes attributes.
    in_start_tag: bool,
    puts_back_unread: bool,
}

struct Binding {
    prefix: String,
    uri: String,
}

struct OpenTag {
    name: String,
    /// How many bindings there were outside it.
    bindings_outside: usize,
    child_elements: usize,
    /// What still has to be put back among its children.
    put_back: VecDeque<Unread>,
}

impl fmt::Debug for XmlWriter<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("XmlWriter")
    }
}

impl<'a> XmlWriter<'a> {
    /// Writes to `target`, with `namespaces` declared on the root element.
    pub fn new(target: impl Write + 'a, namespaces: &[Namespace]) -> Self {
        Self {
            target: Box::new(target),
            buffer: String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"),
            declared: namespaces.to_vec(),
            bindings: vec![Binding {
                prefix: Namespace::XML.prefix.to_owned(),
                uri: Namespace::XML.uri.to_owned(),
            }],
            open: Vec::new(),
            in_start_tag: false,
            puts_back_unread: false,
        }
    }

    /// Writes every [`Unread`] of a value too, where it was found. Only to check that nothing is missing: what a program
    /// does not know has no place in a file it makes.
    pub(crate) fn putting_back_unread(target: impl Write + 'a, namespaces: &[Namespace]) -> Self {
        Self {
            puts_back_unread: true,
            ..Self::new(target, namespaces)
        }
    }

    /// Writes the element `local` of `namespace` with everything in `value`.
    ///
    /// # Errors
    ///
    /// When the target cannot be written, or XML cannot hold a character of `value`.
    pub fn element<T: XmlType>(&mut self, namespace: &Namespace, local: &str, value: &T) -> Result<(), Error> {
        self.start(namespace, local)?;
        value.write_content(self)?;
        self.end()
    }

    /// Starts the element `local` of `namespace`. Its attributes come next, then its children, then [`XmlWriter::end`].
    ///
    /// # Errors
    ///
    /// When the target cannot be written.
    pub fn start(&mut self, namespace: &Namespace, local: &str) -> Result<(), Error> {
        self.start_named(namespace.prefix, namespace.uri, local)
    }

    /// Gives the element started last the attribute `local` of `namespace`.
    ///
    /// # Errors
    ///
    /// When XML cannot hold a character of `value`, or the element has children already.
    pub fn attribute(&mut self, namespace: &Namespace, local: &str, value: &str) -> Result<(), Error> {
        self.attribute_named(namespace.prefix, namespace.uri, local, value)
    }

    /// Writes characters into the element that is open.
    ///
    /// # Errors
    ///
    /// When the target cannot be written, XML cannot hold a character of `text`, or no element is open.
    pub fn text(&mut self, text: &str) -> Result<(), Error> {
        if self.open.is_empty() {
            return Err(Error::OutOfOrder("text needs an open element"));
        }
        self.end_start_tag();
        escape(&mut self.buffer, text, false)?;
        self.write_when_full()
    }

    /// Ends the element started last.
    ///
    /// # Errors
    ///
    /// When the target cannot be written, or no element is open.
    pub fn end(&mut self) -> Result<(), Error> {
        self.put_back_rest()?;
        let tag = self.open.pop().ok_or(Error::OutOfOrder("there is no element to end"))?;
        self.bindings.truncate(tag.bindings_outside);
        if self.in_start_tag {
            self.buffer.push_str("/>");
            self.in_start_tag = false;
        } else {
            self.buffer.push_str("</");
            self.buffer.push_str(&tag.name);
            self.buffer.push('>');
        }
        self.write_when_full()
    }

    /// Writes what is still held, after the root element has ended.
    ///
    /// # Errors
    ///
    /// When the target cannot be written, or an element is still open.
    pub fn finish(mut self) -> Result<(), Error> {
        if !self.open.is_empty() {
            return Err(Error::OutOfOrder("an element is still open"));
        }
        self.write_buffer()?;
        self.target.flush().map_err(cannot_write)
    }

    /// Takes what the value of the element just started did not know. It is left out: what a program does not know has no
    /// place in a file it makes. Only the writer of [`conservation`](crate::conservation) puts it back, so an
    /// [`XmlType`](crate::XmlType) written by hand has to give it here, after its attributes and before its children. A
    /// type with several lists of it gives one after the other; each piece goes to where it was found.
    ///
    /// # Errors
    ///
    /// When the target cannot be written.
    pub fn unread(&mut self, unread: &[Unread]) -> Result<(), Error> {
        if !self.puts_back_unread {
            return Ok(());
        }
        for unread in unread {
            if unread.elements_before.is_none() {
                self.attribute_named("", &unread.name.namespace, &unread.name.local, &unread.raw)?;
            } else if let Some(open) = self.open.last_mut() {
                open.put_back.push_back(unread.clone());
            }
        }
        if let Some(open) = self.open.last_mut() {
            // Characters with as many children before them as an element are written before it, wherever they are here: what
            // is still to be put back goes before every child that is started.
            open.put_back
                .make_contiguous()
                .sort_by_key(|unread| unread.elements_before);
        }
        Ok(())
    }

    /// Takes what a list of children did not know, at its place in the list. It is left out as in [`XmlWriter::unread`].
    ///
    /// # Errors
    ///
    /// When the target cannot be written.
    pub fn unread_child(&mut self, unread: &Unread) -> Result<(), Error> {
        if self.puts_back_unread {
            self.put_back(unread)
        } else {
            Ok(())
        }
    }

    fn put_back(&mut self, unread: &Unread) -> Result<(), Error> {
        if unread.kind != UnreadKind::Element {
            return self.text(&unread.raw);
        }
        let mut xml = XmlReader::inside(unread)?;
        let root = xml.root()?;
        self.copy(&root, &mut xml)
    }

    /// Writes `element` and everything that `xml` finds in it.
    fn copy(&mut self, element: &OpenElement, xml: &mut XmlReader<'_>) -> Result<(), Error> {
        self.start_named("", &element.name.namespace, &element.name.local)?;
        for attribute in &element.attributes {
            self.attribute_named("", &attribute.name.namespace, &attribute.name.local, &attribute.value)?;
        }
        while let Some(child) = xml.next_child(element)? {
            match child {
                XmlChild::Element(child) => self.copy(&child, xml)?,
                XmlChild::Text(text) => self.text(&text)?,
            }
        }
        self.end()
    }

    /// Puts back what stood before the next child, going by how many children are written.
    fn put_back_before_next(&mut self) -> Result<(), Error> {
        while let Some(open) = self.open.last_mut() {
            let written = open.child_elements;
            match open
                .put_back
                .pop_front_if(|unread| unread.elements_before <= Some(written))
            {
                Some(unread) => self.put_back(&unread)?,
                None => break,
            }
        }
        Ok(())
    }

    fn put_back_rest(&mut self) -> Result<(), Error> {
        while let Some(unread) = self.open.last_mut().and_then(|open| open.put_back.pop_front()) {
            self.put_back(&unread)?;
        }
        Ok(())
    }

    fn start_named(&mut self, preferred: &str, uri: &str, local: &str) -> Result<(), Error> {
        self.put_back_before_next()?;
        self.end_start_tag();
        if let Some(parent) = self.open.last_mut() {
            parent.child_elements += 1;
        }
        let bindings_outside = self.bindings.len();
        for namespace in std::mem::take(&mut self.declared) {
            // Of two with one prefix, the second is declared where it is needed.
            let is_free = self.bindings.iter().all(|binding| binding.prefix != namespace.prefix);
            if is_free && !namespace.uri.is_empty() {
                self.bind(namespace.prefix, namespace.uri);
            }
        }
        let prefix = match self.prefix_of(uri, true) {
            Some(prefix) => prefix,
            None => self.bind_new(preferred, uri, true),
        };
        let name = qualified(&prefix, local);
        self.buffer.push('<');
        self.buffer.push_str(&name);
        for index in bindings_outside..self.bindings.len() {
            self.declare(index)?;
        }
        self.open.push(OpenTag {
            name,
            bindings_outside,
            child_elements: 0,
            put_back: VecDeque::new(),
        });
        self.in_start_tag = true;
        self.write_when_full()
    }

    fn attribute_named(&mut self, preferred: &str, uri: &str, local: &str, value: &str) -> Result<(), Error> {
        if !self.in_start_tag {
            return Err(Error::OutOfOrder("attributes come before children"));
        }
        let prefix = if uri.is_empty() {
            String::new()
        } else if let Some(prefix) = self.prefix_of(uri, false) {
            prefix
        } else {
            let prefix = self.bind_new(preferred, uri, false);
            self.declare(self.bindings.len() - 1)?;
            prefix
        };
        self.write_attribute(&qualified(&prefix, local), value)
    }

    /// The prefix that stands for `uri` here. The empty one is only for elements.
    fn prefix_of(&self, uri: &str, for_element: bool) -> Option<String> {
        let mut usable = self.bindings.iter().enumerate().rev().filter(|(index, binding)| {
            let is_hidden = self.bindings[index + 1..]
                .iter()
                .any(|inner| inner.prefix == binding.prefix);
            binding.uri == uri && !is_hidden && (for_element || !binding.prefix.is_empty())
        });
        match usable.next() {
            Some((_, binding)) => Some(binding.prefix.clone()),
            // Without any default namespace, a name without a prefix has none.
            None if uri.is_empty() && !self.bindings.iter().any(|binding| binding.prefix.is_empty()) => {
                Some(String::new())
            }
            None => None,
        }
    }

    /// Binds a prefix to `uri`: the preferred one, if it is free.
    fn bind_new(&mut self, preferred: &str, uri: &str, for_element: bool) -> String {
        let is_bound = |prefix: &str| self.bindings.iter().any(|binding| binding.prefix == prefix);
        let prefix = if preferred.is_empty() && for_element && (uri.is_empty() || !is_bound("")) {
            String::new()
        } else if !preferred.is_empty() && !is_bound(preferred) {
            preferred.to_owned()
        } else {
            let mut number = 1;
            while is_bound(&format!("ns{number}")) {
                number += 1;
            }
            format!("ns{number}")
        };
        self.bind(&prefix, uri);
        prefix
    }

    fn bind(&mut self, prefix: &str, uri: &str) {
        self.bindings.push(Binding {
            prefix: prefix.to_owned(),
            uri: uri.to_owned(),
        });
    }

    /// Writes the declaration of the binding `index` into the open start tag.
    fn declare(&mut self, index: usize) -> Result<(), Error> {
        let Binding { prefix, uri } = &self.bindings[index];
        let name = if prefix.is_empty() {
            "xmlns".to_owned()
        } else {
            format!("xmlns:{prefix}")
        };
        let uri = uri.clone();
        self.write_attribute(&name, &uri)
    }

    fn write_attribute(&mut self, name: &str, value: &str) -> Result<(), Error> {
        self.buffer.push(' ');
        self.buffer.push_str(name);
        self.buffer.push_str("=\"");
        escape(&mut self.buffer, value, true)?;
        self.buffer.push('"');
        Ok(())
    }

    fn end_start_tag(&mut self) {
        if self.in_start_tag {
            self.buffer.push('>');
            self.in_start_tag = false;
        }
    }

    fn write_when_full(&mut self) -> Result<(), Error> {
        if self.buffer.len() < BUFFER_SIZE {
            Ok(())
        } else {
            self.write_buffer()
        }
    }

    fn write_buffer(&mut self) -> Result<(), Error> {
        self.target.write_all(self.buffer.as_bytes()).map_err(cannot_write)?;
        self.buffer.clear();
        Ok(())
    }
}

#[expect(clippy::needless_pass_by_value, reason = "it is given to map_err")]
fn cannot_write(error: std::io::Error) -> Error {
    Error::CannotWrite(error.to_string())
}

fn qualified(prefix: &str, local: &str) -> String {
    if prefix.is_empty() {
        local.to_owned()
    } else {
        format!("{prefix}:{local}")
    }
}

/// Adds `text` to `target` so that it is read back as it is. Readers turn a line break of any kind into a line feed,
/// and in an attribute every white space into a space, unless it is a reference.
fn escape(target: &mut String, text: &str, in_attribute: bool) -> Result<(), Error> {
    for c in text.chars() {
        match c {
            '&' => target.push_str("&amp;"),
            '<' => target.push_str("&lt;"),
            '>' => target.push_str("&gt;"),
            '\r' => target.push_str("&#13;"),
            '"' if in_attribute => target.push_str("&quot;"),
            '\t' if in_attribute => target.push_str("&#9;"),
            '\n' if in_attribute => target.push_str("&#10;"),
            c if is_xml_character(c) => target.push(c),
            c => {
                let code = u32::from(c);
                return Err(Error::CannotWrite(format!("XML has no character U+{code:04X}")));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
