//! Opening a Word file, and walking through its parts.

use std::marker::PhantomData;

use claudia_office_package::{Error, ReadLimits, StreamedXmlType, Streaming, Unread, XmlReader, XmlType};
use claudia_ooxml::{OoxmlFile, Relationship, RelationshipType};

use crate::namespaces::W;
use crate::parts::{Body, Comments, Document, DocumentItem, HeaderOrFooter, Notes, PartRoot};
use crate::settings::Settings;
use crate::styles::Styles;
use crate::{Block, OpenError, SectionProperties, ShownWords};

const DOCUMENT: &str = "document";

/// A Word file.
///
/// [`WordFile::parts`] gives every part with words of its own, and each says what it is. What nobody read is in
/// [`WordFile::unread`], which is asked last.
#[derive(Debug)]
pub struct WordFile<'a> {
    file: OoxmlFile<'a>,
    main: String,
}

/// A part of a Word file, by what it is.
#[derive(Debug)]
pub enum WordPart<'f> {
    /// The text.
    Body(BodyPart<'f>),
    /// All footnotes.
    Footnotes(PartToRead<'f, Notes>),
    /// All endnotes.
    Endnotes(PartToRead<'f, Notes>),
    /// All comments.
    Comments(PartToRead<'f, Comments>),
    /// A header. A file has one for each kind of page, and Word writes empty ones too.
    Header(PartToRead<'f, HeaderOrFooter>),
    /// A footer, as a header.
    Footer(PartToRead<'f, HeaderOrFooter>),
    /// The macros. They are not read, and nothing here can run them.
    Macros,
}

/// The part with the text, which can be read.
#[derive(Debug)]
pub struct BodyPart<'f>(PartToRead<'f, Document>);

/// A part that can be read, more than once if need be.
#[derive(Debug)]
pub struct PartToRead<'f, T> {
    file: &'f OoxmlFile<'f>,
    name: &'f str,
    root: &'static str,
    of: PhantomData<T>,
}

fn damaged(reason: &str) -> OpenError {
    OpenError::Unreadable(Error::Damaged {
        part: None,
        reason: reason.to_owned(),
    })
}

impl<'a> WordFile<'a> {
    /// Opens the file `bytes`.
    ///
    /// # Errors
    ///
    /// When it is no Word file, or cannot be read. A part that is itself damaged is found when it is read.
    pub fn open(bytes: &'a [u8], limits: ReadLimits) -> Result<Self, OpenError> {
        let file = OoxmlFile::open(bytes, limits)?;
        let Some(main) = file.main_part().map(str::to_owned) else {
            let names_one = file
                .unread()
                .iter()
                .any(|unread| RelationshipType::MAIN_PART.is_of(unread));
            return Err(if names_one {
                damaged("its main part is missing")
            } else {
                OpenError::NotAWordFile
            });
        };
        let root = XmlReader::new(file.part(&main)?).root()?;
        if root.name.is(&W, DOCUMENT) {
            Ok(Self { file, main })
        } else {
            Err(OpenError::NotAWordFile)
        }
    }

    /// The parts, each by what it is: first the text, then what belongs to it.
    #[must_use]
    pub fn parts(&self) -> Vec<WordPart<'_>> {
        let mut parts = vec![WordPart::Body(BodyPart(self.part(&self.main, DOCUMENT)))];
        parts.extend(self.parts_of("footnotes", "footnotes").map(WordPart::Footnotes));
        parts.extend(self.parts_of("endnotes", "endnotes").map(WordPart::Endnotes));
        parts.extend(self.parts_of("comments", "comments").map(WordPart::Comments));
        parts.extend(self.parts_of("header", "hdr").map(WordPart::Header));
        parts.extend(self.parts_of("footer", "ftr").map(WordPart::Footer));
        for macros in self.file.follow(&self.main, RelationshipType::MACROS) {
            self.file.answer_for(macros);
            parts.push(WordPart::Macros);
        }
        parts
    }

    /// The styles. A file without any has none; one that names several parts has those of the first.
    ///
    /// # Errors
    ///
    /// When the part is damaged or a limit is reached.
    pub fn styles(&self) -> Result<Styles, Error> {
        self.first_part("styles")
    }

    /// The settings of the whole file. A file without any has none; one that names several parts has those of the first.
    ///
    /// # Errors
    ///
    /// When the part is damaged or a limit is reached.
    pub fn settings(&self) -> Result<Settings, Error> {
        self.first_part("settings")
    }

    /// The first part of the kind `kind`, whose root has that name too; what says nothing if there is none.
    fn first_part<T: XmlType + Default>(&self, kind: &'static str) -> Result<T, Error> {
        match self.file.follow(&self.main, RelationshipType::office(kind)).first() {
            Some(name) => XmlReader::new(self.file.part(name)?).read_root(&W, kind),
            None => Ok(T::default()),
        }
    }

    /// Where the relationship `id` leads that something in the part `part` names, such as a [`Link`](crate::Link). Whoever
    /// asks answers for it: it is then no longer unread. Nothing outside the file is ever fetched.
    #[must_use]
    pub fn follow_id(&self, part: &str, id: &str) -> Option<&Relationship> {
        self.file.follow_id(part, id)
    }

    /// Where all relationships lead that something unknown names, such as a picture. Whoever asks answers for the thing and
    /// for these as one.
    ///
    /// # Errors
    ///
    /// When `unread` cannot be read once more, which would be a mistake of this library.
    pub fn follow_all_in(&self, unread: &Unread) -> Result<Vec<&Relationship>, Error> {
        self.file.follow_all_in(unread)
    }

    /// What nobody read so far, apart from what the parts that were read have `unread` themselves: relationships that nobody
    /// followed, and parts that nobody read. See [`OoxmlFile::unread`].
    #[must_use]
    pub fn unread(&self) -> Vec<Unread> {
        self.file.unread()
    }

    fn parts_of<T>(&self, relationship: &'static str, root: &'static str) -> impl Iterator<Item = PartToRead<'_, T>> {
        let names = self.file.follow(&self.main, RelationshipType::office(relationship));
        names.into_iter().map(move |name| self.part(name, root))
    }

    fn part<'f, T>(&'f self, name: &'f str, root: &'static str) -> PartToRead<'f, T> {
        PartToRead {
            file: &self.file,
            name,
            root,
            of: PhantomData,
        }
    }
}

impl<'f, T: StreamedXmlType + PartRoot> PartToRead<'f, T> {
    /// The part's name, for [`WordFile::follow_id`].
    #[must_use]
    pub fn name(&self) -> &'f str {
        self.name
    }

    /// Begins to read the part.
    ///
    /// # Errors
    ///
    /// When it is damaged or a limit is reached.
    pub fn read(&self) -> Result<PartReader<'f, T>, Error> {
        self.read_with(XmlReader::new(self.file.part(self.name)?))
    }

    /// Begins to read the part, for who keeps every item: together they are held to what may be held at a time.
    ///
    /// # Errors
    ///
    /// As [`PartToRead::read`].
    pub fn read_to_keep(&self) -> Result<PartReader<'f, T>, Error> {
        self.read_with(XmlReader::new(self.file.part(self.name)?).keeping_items())
    }

    fn read_with(&self, mut xml: XmlReader<'f>) -> Result<PartReader<'f, T>, Error> {
        let items = xml.stream_root(&W, self.root)?;
        Ok(PartReader { xml, items })
    }
}

/// Reads a part, one item after the other.
#[derive(Debug)]
pub struct PartReader<'f, T> {
    xml: XmlReader<'f>,
    items: Streaming<T>,
}

impl<T: StreamedXmlType + PartRoot> PartReader<'_, T> {
    /// The next item, or `None` after the last.
    ///
    /// # Errors
    ///
    /// When the part is damaged or a limit is reached.
    pub fn next_item(&mut self) -> Result<Option<T::Item>, Error> {
        self.items.next(&mut self.xml)
    }

    /// What finds the words that a person sees in this part. Each note and each comment is a text of its own and needs a
    /// new one.
    #[must_use]
    pub fn shown_words(&self) -> ShownWords {
        ShownWords::new(self.items.so_far().keeps_spaces())
    }

    /// The rest of the part, after the last item. Only now it counts as read.
    ///
    /// # Errors
    ///
    /// When there are items nobody asked for, the part is damaged or a limit is reached.
    pub fn finish(mut self) -> Result<T, Error> {
        let value = self.items.finish(&mut self.xml)?;
        self.xml.finish()?;
        Ok(value)
    }
}

impl<'f> BodyPart<'f> {
    /// The part's name, for [`WordFile::follow_id`].
    #[must_use]
    pub fn name(&self) -> &'f str {
        self.0.name
    }

    /// Begins to read the text.
    ///
    /// # Errors
    ///
    /// When the part is damaged or a limit is reached.
    pub fn read(&self) -> Result<BodyReader<'f>, Error> {
        Ok(BodyReader {
            document: self.0.read()?,
            body: None,
            end: BodyEnd::default(),
        })
    }
}

/// Reads the text, one paragraph or table after the other. No more than one is held.
#[derive(Debug)]
pub struct BodyReader<'f> {
    document: PartReader<'f, Document>,
    body: Option<Streaming<Body>>,
    end: BodyEnd,
}

/// What the main part has beside its paragraphs and tables.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BodyEnd {
    /// How many texts the part has: one, unless a program made a mistake. The paragraphs of all are handed out.
    pub bodies: usize,
    /// The pages of the last section of each.
    pub sections: Vec<SectionProperties>,
    /// What is unknown around the text.
    pub unread: Vec<Unread>,
}

impl BodyReader<'_> {
    /// The next paragraph, table or something else between them, or `None` after the last.
    ///
    /// # Errors
    ///
    /// When the part is damaged or a limit is reached.
    pub fn next_block(&mut self) -> Result<Option<Block>, Error> {
        loop {
            if let Some(body) = &mut self.body
                && let Some(block) = body.next(&mut self.document.xml)?
            {
                return Ok(Some(block));
            }
            if let Some(body) = self.body.take() {
                let body = body.finish(&mut self.document.xml)?;
                self.end.sections.extend(body.section);
                self.end.unread.extend(body.unread);
            }
            match self.document.next_item()? {
                Some(DocumentItem::Body(body)) => {
                    self.end.bodies += 1;
                    self.body = Some(body);
                }
                Some(DocumentItem::Unread(unread)) => self.end.unread.push(unread),
                None => return Ok(None),
            }
        }
    }

    /// What finds the words that a person sees in the text.
    #[must_use]
    pub fn shown_words(&self) -> ShownWords {
        self.document.shown_words()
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
        let document = self.document.finish()?;
        self.end.unread.extend(document.unread);
        Ok(self.end)
    }
}
