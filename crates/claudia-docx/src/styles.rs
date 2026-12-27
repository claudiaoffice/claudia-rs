//! The styles of a file, as far as they say something beside how words look.

use std::collections::BTreeMap;

use claudia_office_package::{xml_type, xml_value};
use claudia_ooxml::OnOff;

use crate::namespaces::W;
use crate::paragraph::Paragraph;
use crate::properties::{NamedValue, ParagraphProperties, RunProperties};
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

/// What the styles of a file say, worked out once for all its paragraphs and runs.
#[derive(Debug, Clone, Default)]
pub struct StyleRules {
    of_paragraphs: RulesOfKind,
    of_runs: RulesOfKind,
}

/// The rules of the styles for paragraphs, or of those for words.
#[derive(Debug, Clone, Default)]
struct RulesOfKind {
    /// Whether each style hides words, by its id.
    hides: BTreeMap<String, bool>,
    default: Option<String>,
}

impl Styles {
    /// What they say of paragraphs and runs.
    #[must_use]
    pub fn rules(&self) -> StyleRules {
        StyleRules {
            of_paragraphs: self.rules_of(StyleKind::Paragraph),
            of_runs: self.rules_of(StyleKind::Character),
        }
    }

    fn rules_of(&self, kind: StyleKind) -> RulesOfKind {
        // A style that does not say what it is for is for paragraphs.
        let of_kind = |style: &&Style| style.kind.unwrap_or(StyleKind::Paragraph) == kind;
        let styles: Vec<&Style> = self.styles.iter().filter(of_kind).collect();
        let mut by_id = BTreeMap::new();
        for style in &styles {
            if let Some(id) = style.id.as_deref() {
                by_id.entry(id).or_insert(*style);
            }
        }
        let mut hides = BTreeMap::new();
        for id in by_id.keys() {
            find_out_hiding(id, &by_id, &mut hides);
        }
        let marked = styles.iter().find(|style| style.is_default == Some(OnOff::On));
        let default = marked.or_else(|| styles.iter().find(|style| style.is_normal()));
        RulesOfKind {
            hides: hides.into_iter().map(|(id, hides)| (id.to_owned(), hides)).collect(),
            default: default.and_then(|style| style.id.clone()),
        }
    }
}

impl Style {
    fn is_normal(&self) -> bool {
        self.name.as_ref().and_then(|name| name.value.as_deref()) == Some(NORMAL)
    }
}

/// Finds out whether the style `id` hides words, and with it those it is based on: each as it says itself, or else as the
/// one it is based on. One that leads back to itself, or to a style that is not there, hides nothing.
fn find_out_hiding<'s>(id: &'s str, by_id: &BTreeMap<&'s str, &'s Style>, hides: &mut BTreeMap<&'s str, bool>) {
    let mut chain = Vec::new();
    let mut next = Some(id);
    let mut result = false;
    while let Some(id) = next {
        if let Some(known) = hides.get(id) {
            result = *known;
            break;
        }
        let Some(style) = by_id.get(id) else { break };
        // Until the end of the chain is known, so that a chain in a circle ends.
        hides.insert(id, false);
        chain.push(id);
        if let Some(hidden) = style.run.as_ref().and_then(|run| run.hidden.as_ref()) {
            result = hidden.is_on();
            break;
        }
        next = style.based_on.as_ref().and_then(|based_on| based_on.value.as_deref());
    }
    hides.extend(chain.into_iter().map(|id| (id, result)));
}

impl StyleRules {
    /// Whether the paragraph looks other than one that says nothing: by its style or in a way of its own. What its runs say
    /// is not asked here. A style that is not in the file counts as none, as it does in Word.
    #[must_use]
    pub fn has_look(&self, paragraph: &Paragraph) -> bool {
        paragraph
            .properties
            .as_ref()
            .is_some_and(|properties| properties.has_look() || self.of_paragraphs.is_special(properties.style.as_ref()))
    }

    /// As [`StyleRules::has_look`], for a run.
    #[must_use]
    pub fn run_has_look(&self, run: &Run) -> bool {
        let properties = run.properties.as_ref();
        properties.is_some_and(|properties| properties.has_look() || self.of_runs.is_special(properties.style.as_ref()))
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
        self.of_runs.hides(of_run) != self.of_paragraphs.hides(of_paragraph)
    }
}

impl RulesOfKind {
    /// Whether `named` is a style of the file, and not the one of all that name none.
    fn is_special(&self, named: Option<&NamedValue>) -> bool {
        let id = named.and_then(|named| named.value.as_ref());
        id.is_some_and(|id| self.hides.contains_key(id) && self.default.as_ref() != Some(id))
    }

    fn hides(&self, named: Option<&NamedValue>) -> bool {
        let id = named.and_then(|named| named.value.as_ref());
        let of_style = id.and_then(|id| self.hides.get(id));
        let of_default = || self.default.as_ref().and_then(|id| self.hides.get(id));
        of_style.or_else(of_default).copied().unwrap_or(false)
    }
}
