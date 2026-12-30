//! Reading the text, one paragraph or table after the other.

use std::sync::Arc;

use claudia_office_package::{Error, Streaming, Unread, XmlReader, xml_choice, xml_type};

use crate::content::{Block, DeletionsOfPart, ShownWords};
use crate::namespaces::{OFFICE, SCRIPT};
use crate::styles::{DocumentStyles, FontFaces, StyleRules, Styles};

xml_type! {
    /// The part with the content, of a file of any kind.
    pub struct DocumentContent {
        /// The version of the format.
        attribute version: String = OFFICE "version",
        /// Macros that stand right here.
        child scripts: Scripts = OFFICE "scripts",
        /// The fonts that the styles in this part name.
        child fonts: FontFaces = OFFICE "font-face-decls",
        /// The styles that programs made up for what is in this part.
        child automatic_styles: Styles = OFFICE "automatic-styles",
    } streams DocumentContentItem {}
}
xml_type! {
    /// Macros that stand in the content, and what runs them. `LibreOffice` writes an empty list into every file.
    pub struct Scripts {
        /// Each of them.
        children scripts: EmbeddedScript = OFFICE "script",
    }
}
xml_type! {
    /// Macros in one language. They are `unread`, and nothing here can run them.
    pub struct EmbeddedScript {
        /// The language.
        attribute language: String = SCRIPT "language",
    }
}
xml_choice! {
    /// What the part with the content holds.
    pub enum DocumentContentItem {
        /// The content.
        streamed Body(DocumentBody) = OFFICE "body",
    }
}
xml_type! {
    /// The content of a file.
    pub struct DocumentBody {} streams DocumentBodyItem {}
}
xml_choice! {
    /// What the content of a file is.
    pub enum DocumentBodyItem {
        /// A text.
        streamed Text(TextBody) = OFFICE "text",
    }
}
xml_type! {
    /// The text from its first paragraph to its last. What is declared before it, such as its variables, is unknown among
    /// them.
    pub struct TextBody {} streams Block {}
}

/// Reads the text, one paragraph or table after the other. No more than one is held; the fields of its forms and
/// its tracked changes come first, each as one.
#[derive(Debug)]
pub struct BodyReader<'f> {
    xml: XmlReader<'f>,
    document: Streaming<DocumentContent>,
    body: Option<Streaming<DocumentBody>>,
    text: Option<Streaming<TextBody>>,
    deletions: DeletionsOfPart,
    end: BodyEnd,
}

/// What the part with the text has beside its paragraphs and tables.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BodyEnd {
    /// The version of the format, as the part says it.
    pub version: Option<String>,
    /// Macros that stand right here.
    pub scripts: Option<Scripts>,
    /// The fonts that the automatic styles name.
    pub fonts: Option<FontFaces>,
    /// The automatic styles of the text. [`BodyReader::style_rules`] says what they say.
    pub automatic_styles: Option<Styles>,
    /// What is unknown around the text.
    pub unread: Vec<Unread>,
}

impl<'f> BodyReader<'f> {
    pub(super) fn begin(mut xml: XmlReader<'f>, deletions: DeletionsOfPart) -> Result<Self, Error> {
        let document = xml.stream_root(&OFFICE, "document-content")?;
        let mut reader = Self {
            xml,
            document,
            body: None,
            text: None,
            deletions,
            end: BodyEnd::default(),
        };
        reader.go_to_text()?;
        Ok(reader)
    }

    /// The next paragraph, table or something else between them, or `None` after the last.
    ///
    /// # Errors
    ///
    /// When the part is damaged or a limit is reached.
    pub fn next_block(&mut self) -> Result<Option<Block>, Error> {
        while let Some(text) = &mut self.text {
            if let Some(block) = text.next(&mut self.xml)? {
                return Ok(Some(block));
            }
            if let Some(text) = self.text.take() {
                let text = text.finish(&mut self.xml)?;
                self.end.unread.extend(text.unread);
            }
            self.go_to_text()?;
        }
        Ok(None)
    }

    /// What finds the words that a person sees in the text. Take one for the whole text.
    #[must_use]
    pub fn shown_words(&self) -> ShownWords {
        ShownWords::new(Arc::new(self.deletions.ranges.clone()))
    }

    /// What the styles say of the text: those of `styles`, and the automatic ones of the text.
    #[must_use]
    pub fn style_rules(&self, styles: &DocumentStyles) -> StyleRules {
        let document = self.document.so_far();
        // Of two fonts with one name, that of the text itself counts.
        let fonts = [styles.fonts.as_ref(), document.fonts.as_ref()];
        StyleRules::of(styles.named.as_ref(), document.automatic_styles.as_ref(), &fonts)
    }

    /// What the part has beside the text, after the last paragraph. Only now it counts as read.
    ///
    /// # Errors
    ///
    /// When there are paragraphs nobody asked for, the part is damaged or a limit is reached.
    pub fn finish(mut self) -> Result<BodyEnd, Error> {
        if self.next_block()?.is_some() {
            return Err(Error::OutOfOrder("there are more paragraphs"));
        }
        let DocumentContent {
            version,
            scripts,
            fonts,
            automatic_styles,
            unread,
        } = self.document.finish(&mut self.xml)?;
        self.xml.finish()?;
        self.end.version = version;
        self.end.scripts = scripts;
        self.end.fonts = fonts;
        self.end.automatic_styles = automatic_styles;
        self.end.unread.extend(unread);
        Ok(self.end)
    }

    /// Goes on to where the next text begins, if there is one. A file has one, unless a program made a mistake: then the
    /// paragraphs of all are handed out.
    fn go_to_text(&mut self) -> Result<(), Error> {
        loop {
            if let Some(body) = &mut self.body {
                match body.next(&mut self.xml)? {
                    Some(DocumentBodyItem::Text(text)) => {
                        self.text = Some(text);
                        return Ok(());
                    }
                    Some(DocumentBodyItem::Unread(unread)) => self.end.unread.push(unread),
                    None => {
                        if let Some(body) = self.body.take() {
                            self.end.unread.extend(body.finish(&mut self.xml)?.unread);
                        }
                    }
                }
                continue;
            }
            match self.document.next(&mut self.xml)? {
                Some(DocumentContentItem::Body(body)) => self.body = Some(body),
                Some(DocumentContentItem::Unread(unread)) => self.end.unread.push(unread),
                None => return Ok(()),
            }
        }
    }
}
