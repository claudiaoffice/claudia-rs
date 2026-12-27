//! The styles of a file, as far as they say something beside how words look.

use claudia_office_package::{xml_type, xml_value};
use claudia_ooxml::OnOff;

use crate::namespaces::W;
use crate::paragraph::Paragraph;
use crate::properties::{NamedValue, ParagraphProperties, RunProperties, Toggle};
use crate::run::Run;

xml_value! {
    /// What a style is for.
    pub enum StyleKind {
        /// For paragraphs.
        Paragraph = "paragraph",
        /// For words.
        Character = "character",
        /// For tables.
        Table = "table",
        /// For lists.
        Numbering = "numbering",
    }
}
xml_type! {
    /// All styles. What every text looks like that has none is `unread`.
    pub struct Styles {
        /// Each of them.
        children styles: Style = W "style",
    }
}
xml_type! {
    /// A style. Its look is `unread` in its properties.
    pub struct Style {
        /// What it is for.
        attribute kind: StyleKind = W "type",
        /// Whether it is that of all that name none.
        attribute is_default: OnOff = W "default",
        /// The name by which a text refers to it.
        attribute id: String = W "styleId",
        /// The name a person sees.
        child name: NamedValue = W "name",
        /// The style from which it takes what it does not say itself.
        child based_on: NamedValue = W "basedOn",
        /// What it says of paragraphs.
        child paragraph: ParagraphProperties = W "pPr",
        /// What it says of words.
        child run: RunProperties = W "rPr",
    }
}

/// The name of the style that Word gives a paragraph without one. `LibreOffice` does not mark it as the default.
const NORMAL: &str = "Normal";

impl Styles {
    /// Whether the paragraph looks other than one that says nothing: by its style or in a way of its own. What its runs say
    /// is not asked here. A style that is not in the file counts as none, as it does in Word.
    #[must_use]
    pub fn has_look(&self, paragraph: &Paragraph) -> bool {
        paragraph.properties.as_ref().is_some_and(|properties| {
            properties.has_look() || self.is_special(StyleKind::Paragraph, properties.style.as_ref())
        })
    }

    /// As [`Styles::has_look`], for a run.
    #[must_use]
    pub fn run_has_look(&self, run: &Run) -> bool {
        run.properties.as_ref().is_some_and(|properties| {
            properties.has_look() || self.is_special(StyleKind::Character, properties.style.as_ref())
        })
    }

    /// Whether the words of `run`, in a paragraph with `paragraph`, are hidden: by themselves, or by their styles.
    #[must_use]
    pub fn hides(&self, paragraph: Option<&ParagraphProperties>, run: &Run) -> bool {
        let run = run.properties.as_ref();
        if let Some(hidden) = run.and_then(|run| run.hidden.as_ref()) {
            return hidden.is_on();
        }
        let of_run = run.and_then(|run| run.style.as_ref());
        let of_paragraph = paragraph.and_then(|paragraph| paragraph.style.as_ref());
        // Of two styles that both hide, one takes back what the other says: so does Word with all such properties.
        self.style_hides(StyleKind::Character, of_run) != self.style_hides(StyleKind::Paragraph, of_paragraph)
    }

    fn is_special(&self, kind: StyleKind, named: Option<&NamedValue>) -> bool {
        let style = self.named(kind, named);
        style.is_some_and(|style| self.default(kind).is_none_or(|default| default.id != style.id))
    }

    /// What the style `named`, or the default one, says of hiding, or the first one it is based on that says something.
    fn style_hides(&self, kind: StyleKind, named: Option<&NamedValue>) -> bool {
        let mut style = self.named(kind, named).or_else(|| self.default(kind));
        // No chain of styles is longer than their number, unless it leads back to itself.
        for _ in 0..self.styles.len() {
            let Some(current) = style else { break };
            if let Some(hidden) = current.run.as_ref().and_then(|run| run.hidden.as_ref()) {
                return Toggle::is_on(hidden);
            }
            style = current
                .based_on
                .as_ref()
                .and_then(|based_on| self.named(kind, Some(based_on)));
        }
        false
    }

    fn named(&self, kind: StyleKind, named: Option<&NamedValue>) -> Option<&Style> {
        let id = named?.value.as_deref()?;
        self.of_kind(kind).find(|style| style.id.as_deref() == Some(id))
    }

    fn default(&self, kind: StyleKind) -> Option<&Style> {
        let marked = self.of_kind(kind).find(|style| style.is_default == Some(OnOff::On));
        marked.or_else(|| {
            let is_normal = |style: &&Style| style.name.as_ref().and_then(|name| name.value.as_deref()) == Some(NORMAL);
            self.of_kind(kind).find(is_normal)
        })
    }

    /// The styles of a kind. One that does not say is for paragraphs.
    fn of_kind(&self, kind: StyleKind) -> impl Iterator<Item = &Style> {
        let of_kind = move |style: &&Style| style.kind.unwrap_or(StyleKind::Paragraph) == kind;
        self.styles.iter().filter(of_kind)
    }
}
