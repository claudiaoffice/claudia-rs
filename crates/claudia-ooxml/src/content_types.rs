//! What each part of a package is, by its content type.

use claudia_office_package::xml_type;

use crate::namespaces::CONTENT_TYPES;

xml_type! {
    /// The content types of a package, in its part `[Content_Types].xml`.
    pub struct ContentTypes {
        /// By the ending of a part's name.
        children defaults: DefaultContentType = CONTENT_TYPES "Default",
        /// By the name of a part, which goes before its ending.
        children parts: PartContentType = CONTENT_TYPES "Override",
    }
}
xml_type! {
    /// What parts are whose names end alike.
    pub struct DefaultContentType {
        /// The ending, without its dot.
        attribute extension: String = "Extension",
        /// What the parts are.
        attribute content_type: String = "ContentType",
    }
}
xml_type! {
    /// What one part is.
    pub struct PartContentType {
        /// The part's name, with a slash before it.
        attribute part_name: String = "PartName",
        /// What the part is.
        attribute content_type: String = "ContentType",
    }
}

impl ContentTypes {
    /// The name of the part that holds them.
    pub const PART: &str = "[Content_Types].xml";

    /// What the part `name` is, if the file says so. Upper and lower case are the same, as everywhere in part names.
    #[must_use]
    pub fn of(&self, name: &str) -> Option<&str> {
        let is_named = |part: &&PartContentType| {
            let written = part.part_name.as_deref().unwrap_or_default();
            written.trim_start_matches('/').eq_ignore_ascii_case(name)
        };
        if let Some(part) = self.parts.iter().find(is_named) {
            return part.content_type.as_deref();
        }
        let (_, ending) = name.rsplit_once('.')?;
        let has_ending = |default: &&DefaultContentType| {
            let extension = default.extension.as_deref().unwrap_or_default();
            extension.eq_ignore_ascii_case(ending)
        };
        self.defaults.iter().find(has_ending)?.content_type.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parts_own_type_goes_before_that_of_its_ending() {
        let types = ContentTypes {
            defaults: vec![DefaultContentType {
                extension: Some("XML".into()),
                content_type: Some("application/xml".into()),
                ..Default::default()
            }],
            parts: vec![PartContentType {
                part_name: Some("/Main/a.xml".into()),
                content_type: Some("text/main".into()),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(types.of("main/A.xml"), Some("text/main"));
        assert_eq!(types.of("main/b.xml"), Some("application/xml"));
        assert_eq!(types.of("main/b.png"), None);
        assert_eq!(types.of("main"), None);
    }
}
