//! What the styles of a file say, worked out once.

use std::collections::{BTreeMap, BTreeSet};

use claudia_office_package::{Unread, UnreadKind, XmlName};

use super::properties::{Columns, ParagraphProperties, TextProperties};
use super::style::{Style, StyleFamily, Styles};
use crate::content::{Paragraph, Section, SectionDisplay, Span};
use crate::namespaces::{FO, STYLE};

/// The names of the style that a paragraph has when nobody chose one: `LibreOffice`'s, and Word's.
const PLAIN_PARAGRAPH: [&str; 2] = ["Standard", "Normal"];
/// The name of Word's style for words when nobody chose one, without its spaces.
const PLAIN_WORDS: &str = "DefaultParagraphFont";

/// What the styles of a part say of its paragraphs, words and sections, worked out once for all of them.
#[derive(Debug, Clone, Default)]
pub struct StyleRules {
    paragraphs: BTreeMap<String, Rule>,
    words: BTreeMap<String, Rule>,
    /// The sections whose text has several columns.
    with_columns: BTreeSet<String>,
    /// What holds for a paragraph without a style.
    plain: Rule,
}

/// What one style says.
#[derive(Debug, Clone, Copy, Default)]
struct Rule {
    has_look: bool,
    hides: Option<bool>,
    begins_page: bool,
}

/// How a paragraph looks when nobody chose anything, by the name of each property.
type PlainLook<'s> = BTreeMap<&'s XmlName, &'s str>;

impl StyleRules {
    /// The rules of the styles with names and of the automatic ones of a part.
    pub(crate) fn of(named: Option<&Styles>, automatic: Option<&Styles>) -> Self {
        let family = |family| StylesOfFamily::of(named, automatic, family);
        let paragraphs = family(StyleFamily::Paragraph);
        let plain_look = plain_look(named, &paragraphs);
        let sections = family(StyleFamily::Section).said();
        let with_columns = sections.into_iter().filter(|(_, said)| said.columns == Some(true));
        let paragraphs_rules = paragraphs.rules(&plain_look);
        let plain = paragraphs.plain().and_then(|name| paragraphs_rules.get(name));
        Self {
            plain: plain.copied().unwrap_or_default(),
            with_columns: with_columns.map(|(name, _)| name.to_owned()).collect(),
            words: family(StyleFamily::Text).rules(&plain_look),
            paragraphs: paragraphs_rules,
        }
    }

    /// Whether the paragraph looks other than one for which nobody chose anything: by a style with a name, or in a way of
    /// its own. A property that only repeats what is so anyway, as `LibreOffice` writes many, is no look. Whether it is a
    /// heading or stands in a list is not asked here. A style that is not in the file counts as none.
    #[must_use]
    pub fn has_look(&self, paragraph: &Paragraph) -> bool {
        self.of_paragraph(paragraph).has_look
    }

    /// As [`StyleRules::has_look`], for words.
    #[must_use]
    pub fn span_has_look(&self, span: &Span) -> bool {
        self.of_words(span.style.as_ref()).has_look
    }

    /// Whether the words of the paragraph are hidden, unless a span in it says otherwise.
    #[must_use]
    pub fn hides(&self, paragraph: &Paragraph) -> bool {
        self.of_paragraph(paragraph).hides.unwrap_or(false)
    }

    /// Whether the words of the span are hidden; `None` when it says nothing, and what is around it counts.
    #[must_use]
    pub fn span_hides(&self, span: &Span) -> Option<bool> {
        self.of_words(span.style.as_ref()).hides
    }

    /// Whether a page or a column ends before or after the paragraph, or another kind of page begins with it. The first
    /// paragraph of a text may say so of the page it begins on anyway.
    #[must_use]
    pub fn begins_page(&self, paragraph: &Paragraph) -> bool {
        self.of_paragraph(paragraph).begins_page
    }

    /// Whether the text of the section has several columns.
    #[must_use]
    pub fn has_columns(&self, section: &Section) -> bool {
        section
            .style
            .as_ref()
            .is_some_and(|name| self.with_columns.contains(name))
    }

    fn of_paragraph(&self, paragraph: &Paragraph) -> Rule {
        let named = paragraph.style.as_ref().and_then(|name| self.paragraphs.get(name));
        named.copied().unwrap_or(self.plain)
    }

    fn of_words(&self, name: Option<&String>) -> Rule {
        name.and_then(|name| self.words.get(name)).copied().unwrap_or_default()
    }
}

/// The styles of one family by name.
struct StylesOfFamily<'s> {
    family: StyleFamily,
    named: BTreeMap<&'s str, &'s Style>,
    automatic: BTreeMap<&'s str, &'s Style>,
}

impl<'s> StylesOfFamily<'s> {
    fn of(named: Option<&'s Styles>, automatic: Option<&'s Styles>, family: StyleFamily) -> Self {
        let by_name = |styles: Option<&'s Styles>| {
            let styles = styles.into_iter().flat_map(|styles| &styles.styles);
            let of_family = styles.filter(|style| style.family == Some(family));
            of_family
                .filter_map(|style| Some((style.name.as_deref()?, style)))
                .collect()
        };
        Self {
            family,
            named: by_name(named),
            automatic: by_name(automatic),
        }
    }

    /// The style `name` and those it takes from, from the nearest on. One that leads back to itself ends there.
    fn chain(&self, name: &str) -> impl Iterator<Item = &'s Style> {
        let first = self.automatic.get(name).or_else(|| self.named.get(name)).copied();
        let mut seen = BTreeSet::new();
        std::iter::successors(first, |style| self.named.get(style.parent.as_deref()?).copied())
            .take_while(move |style| seen.insert(std::ptr::from_ref::<Style>(style)))
    }

    /// The name of the style that all have for which nobody chose one.
    fn plain(&self) -> Option<&'static str> {
        let mut names = PLAIN_PARAGRAPH.into_iter();
        names.find(|name| self.family == StyleFamily::Paragraph && self.named.contains_key(name))
    }

    fn is_plain(&self, name: &str) -> bool {
        match self.family {
            StyleFamily::Paragraph => self.plain() == Some(name),
            _ => name.replace("_20_", "") == PLAIN_WORDS,
        }
    }

    fn rules(&self, plain_look: &PlainLook<'_>) -> BTreeMap<String, Rule> {
        let rules = self.said().into_iter().map(|(name, said)| {
            let begins_page = [said.master_page, said.break_before, said.break_after].contains(&Some(true));
            let rule = Rule {
                has_look: self.has_look(name, plain_look),
                hides: said.hides,
                begins_page,
            };
            (name.to_owned(), rule)
        });
        rules.collect()
    }

    /// What each style says, with what it takes from others. Each is worked out once: a file can have very long chains.
    fn said(&self) -> BTreeMap<&'s str, Said> {
        let mut said: BTreeMap<&str, Said> = BTreeMap::new();
        for name in self.named.keys() {
            let mut chain = Vec::new();
            let mut next = self.named.get(name);
            // Until its parents are known, a style counts as one that says nothing, so that a chain in a circle ends.
            while let Some(style) = next
                && let Some(name) = style.name.as_deref()
                && !said.contains_key(name)
            {
                said.insert(name, Said::default());
                chain.push((name, *style));
                next = style.parent.as_deref().and_then(|parent| self.named.get(parent));
            }
            for (name, style) in chain.into_iter().rev() {
                let whole = with_parent(style, &said);
                said.insert(name, whole);
            }
        }
        let automatic = self
            .automatic
            .iter()
            .map(|(name, style)| (*name, with_parent(style, &said)));
        let automatic: Vec<_> = automatic.collect();
        said.extend(automatic);
        said
    }

    fn has_look(&self, name: &str, plain_look: &PlainLook<'_>) -> bool {
        let Some(style) = self.automatic.get(name) else {
            return !self.is_plain(name);
        };
        let parent = style.parent.as_deref().filter(|parent| self.named.contains_key(parent));
        let is_numbered = style.list_style.as_deref().is_some_and(|list| !list.is_empty());
        let of_paragraph = style.paragraph.iter().flat_map(|properties| &properties.unread);
        let of_words = style.text.iter().flat_map(|properties| &properties.unread);
        parent.is_some_and(|parent| !self.is_plain(parent))
            || is_numbered
            || of_paragraph
                .chain(of_words)
                .any(|property| says_something(property, plain_look))
    }
}

/// What `style` says, with what it takes from its parent, which is in `said`.
fn with_parent(style: &Style, said: &BTreeMap<&str, Said>) -> Said {
    let parent = style.parent.as_deref().and_then(|parent| said.get(parent));
    Said::by(style).or(parent.copied().unwrap_or_default())
}

/// What a style says of things that are inherited one by one; `None` where it says nothing.
#[derive(Debug, Clone, Copy, Default)]
struct Said {
    hides: Option<bool>,
    /// Whether another kind of page begins.
    master_page: Option<bool>,
    break_before: Option<bool>,
    break_after: Option<bool>,
    /// Whether there are several columns.
    columns: Option<bool>,
}

impl Said {
    /// What the style says itself.
    fn by(style: &Style) -> Self {
        let paragraph = style.paragraph.as_ref();
        let of_break = |written: Option<&String>| written.map(|what| what != "auto");
        let display = style.text.as_ref().and_then(|text| text.display);
        let columns = style.section.as_ref().and_then(|section| section.columns.as_ref());
        Self {
            hides: display.map(|display| display != SectionDisplay::Shown),
            master_page: style.master_page.as_ref().map(|page| !page.is_empty()),
            break_before: of_break(paragraph.and_then(|paragraph| paragraph.break_before.as_ref())),
            break_after: of_break(paragraph.and_then(|paragraph| paragraph.break_after.as_ref())),
            columns: columns.map(Columns::are_several),
        }
    }

    fn or(self, parent: Self) -> Self {
        Self {
            hides: self.hides.or(parent.hides),
            master_page: self.master_page.or(parent.master_page),
            break_before: self.break_before.or(parent.break_before),
            break_after: self.break_after.or(parent.break_after),
            columns: self.columns.or(parent.columns),
        }
    }
}

fn plain_look<'s>(named: Option<&'s Styles>, paragraphs: &StylesOfFamily<'s>) -> PlainLook<'s> {
    let mut look = PlainLook::new();
    let mut take = |paragraph: Option<&'s ParagraphProperties>, text: Option<&'s TextProperties>| {
        let properties = paragraph
            .map(|own| &own.unread)
            .into_iter()
            .chain(text.map(|own| &own.unread));
        look.extend(
            properties
                .flatten()
                .map(|property| (&property.name, property.raw.as_str())),
        );
    };
    let defaults = named.into_iter().flat_map(|styles| &styles.defaults);
    for default in defaults.filter(|default| default.family == Some(StyleFamily::Paragraph)) {
        take(default.paragraph.as_ref(), default.text.as_ref());
    }
    let chain: Vec<_> = paragraphs
        .plain()
        .into_iter()
        .flat_map(|name| paragraphs.chain(name))
        .collect();
    for style in chain.into_iter().rev() {
        take(style.paragraph.as_ref(), style.text.as_ref());
    }
    look
}

/// Values with which a property says that there is nothing special.
const NOTHING_SPECIAL: [&str; 14] = [
    "none",
    "normal",
    "false",
    "auto",
    "start",
    "left",
    "lr-tb",
    "lr",
    "page",
    "no-limit",
    "transparent",
    "baseline",
    "100%",
    "",
];

/// Whether a property says more than that something is as it is anyway.
fn says_something(property: &Unread, plain_look: &PlainLook<'_>) -> bool {
    if is_no_look(&property.name) {
        return false;
    }
    let plain = plain_look.get(&property.name).copied();
    // Two values can both say that there is nothing special, as `page` and `lr-tb` do of the direction of writing.
    plain != Some(property.raw.as_str())
        && !(is_nothing_special(property.kind, &property.raw)
            && plain.is_none_or(|plain| is_nothing_special(property.kind, plain)))
}

fn is_nothing_special(kind: UnreadKind, value: &str) -> bool {
    if kind == UnreadKind::Element {
        is_empty_element(value)
    } else {
        NOTHING_SPECIAL.contains(&value) || is_zero(value)
    }
}

/// Whether the property is about something that nobody sees: the language, for spelling, the numbers of revisions, and how
/// many lines stay together at the end of a page.
fn is_no_look(name: &XmlName) -> bool {
    let local = name.local.as_str();
    let is_language = ["language", "country", "script", "rfc-language-tag"]
        .iter()
        .any(|start| {
            local
                .strip_prefix(start)
                .is_some_and(|rest| ["", "-asian", "-complex"].contains(&rest))
        });
    let is_known = name.is(&FO, local) || name.is(&STYLE, local);
    matches!(local, "rsid" | "paragraph-rsid" | "orphans" | "widows") || (is_language && is_known)
}

/// Whether the value is a zero of any unit: `0in`, `0cm`, `0%`.
fn is_zero(value: &str) -> bool {
    let number = value.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
    number.parse().is_ok_and(|number: f64| number == 0.0)
}

/// Whether the element, as a file has it, has neither attributes nor anything in it: no tab stops, say.
fn is_empty_element(raw: &str) -> bool {
    let is_open_tag = |tag: &str| !tag.contains([' ', '\t', '\n', '\r', '/']);
    raw.split_once("></")
        .is_some_and(|(tag, rest)| is_open_tag(tag) && rest.matches('<').count() == 0)
}
