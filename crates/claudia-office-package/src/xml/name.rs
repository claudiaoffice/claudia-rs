//! Names by namespace, and where in a file something stands.

use std::fmt;
use std::sync::Arc;

/// A namespace a format uses, in the one table where a file library names them all.
///
/// Files are read by the namespace's URI whatever prefix they give it, and written with the prefix named here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Namespace {
    pub(crate) prefix: &'static str,
    pub(crate) uri: &'static str,
    also: &'static [&'static str],
}

impl Namespace {
    /// No namespace: what an attribute without a prefix has.
    pub const NONE: Self = Self::new("", "");
    /// The namespace of `xml:space` and `xml:lang`.
    pub const XML: Self = Self::new("xml", "http://www.w3.org/XML/1998/namespace");

    /// The namespace `uri`, written with `prefix`, or as the default namespace when `prefix` is empty.
    #[must_use]
    pub const fn new(prefix: &'static str, uri: &'static str) -> Self {
        Self { prefix, uri, also: &[] }
    }

    /// This namespace, read under other URIs too, as when a format has a second version with its own.
    #[must_use]
    pub const fn also(self, uris: &'static [&'static str]) -> Self {
        Self { also: uris, ..self }
    }

    /// Whether this namespace is meant by `uri`.
    #[must_use]
    pub fn has_uri(&self, uri: &str) -> bool {
        self.uri == uri || self.also.contains(&uri)
    }
}

/// The name of an element or attribute as a file has it: its namespace and its local part, without the prefix.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct XmlName {
    /// The namespace's URI; empty for a name without one.
    pub namespace: Arc<str>,
    /// The name within the namespace.
    pub local: String,
}

impl XmlName {
    /// Whether this is the name `local` of `namespace`.
    #[must_use]
    pub fn is(&self, namespace: &Namespace, local: &str) -> bool {
        self.local == local && namespace.has_uri(&self.namespace)
    }
}

impl fmt::Display for XmlName {
    /// `{namespace}local`, or `local` alone without a namespace.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.namespace.is_empty() {
            write!(f, "{{{}}}", self.namespace)?;
        }
        f.write_str(&self.local)
    }
}

/// Where in a file something stands: its part, and the elements around it from the root on.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FilePosition {
    /// The name of the part.
    pub part: Arc<str>,
    /// The elements from the root on. Empty for the part as a whole.
    pub path: Arc<[PathStep]>,
}

/// One element on the way to a [`FilePosition`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PathStep {
    /// The element's name.
    pub name: XmlName,
    /// Which child element of its parent it is, of any name, from 1 on.
    pub number: usize,
}

impl fmt::Display for FilePosition {
    /// The part and the local names with their numbers: `content.xml/document[1]/body[2]`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.part)?;
        for step in self.path.iter() {
            write!(f, "/{}[{}]", step.name.local, step.number)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Namespace = Namespace::new("a", "urn:a").also(&["urn:a:strict"]);

    fn name(namespace: &str, local: &str) -> XmlName {
        XmlName {
            namespace: namespace.into(),
            local: local.into(),
        }
    }

    #[test]
    fn a_name_is_known_under_every_uri_of_its_namespace() {
        assert!(name("urn:a", "x").is(&A, "x"));
        assert!(name("urn:a:strict", "x").is(&A, "x"));
        assert!(!name("urn:b", "x").is(&A, "x"));
        assert!(!name("urn:a", "y").is(&A, "x"));
        assert!(name("", "x").is(&Namespace::NONE, "x"));
    }

    #[test]
    fn a_position_and_a_name_can_be_shown() {
        let position = FilePosition {
            part: "a.xml".into(),
            path: [
                PathStep {
                    name: name("urn:a", "r"),
                    number: 1,
                },
                PathStep {
                    name: name("", "c"),
                    number: 12,
                },
            ]
            .into(),
        };
        assert_eq!(position.to_string(), "a.xml/r[1]/c[12]");
        assert_eq!(name("urn:a", "x").to_string(), "{urn:a}x");
        assert_eq!(name("", "x").to_string(), "x");
    }
}
