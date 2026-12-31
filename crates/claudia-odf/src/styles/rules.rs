//! What the styles of a file say, worked out once.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::font::{FontFaces, without_quotes};
use super::look::{LookProperty, PlainLook, says_something};
use super::properties::{Columns, ParagraphProperties, TextProperties};
use super::style::{Style, StyleFamily, Styles};
use crate::content::{Paragraph, Section, SectionDisplay, Span, Table};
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
    tables: BTreeMap<String, Rule>,
    /// What holds for a paragraph without a style.
    plain: Rule,
}

/// What one style says.
#[derive(Debug, Clone, Default)]
struct Rule {
    has_look: bool,
    /// Whether the look is its own, and not only that of a style with a name.
    has_own_look: bool,
    /// What it says itself, if that is all of its look.
    own_look: Option<Arc<[LookProperty]>>,
    /// The kind of page that begins with it.
    master_page: Option<Arc<str>>,
    page_number: Option<Arc<str>>,
    font: Option<Arc<str>>,
    hides: Option<bool>,
    breaks: Breaks,
}

/// Whether a page or a column ends before something, and after it.
#[derive(Debug, Clone, Copy, Default)]
struct Breaks {
    before: bool,
    after: bool,
}

impl StyleRules {
    /// The rules of the styles with names and of the automatic ones of a part, whose fonts are in `fonts`.
    pub(crate) fn of(named: Option<&Styles>, automatic: Option<&Styles>, fonts: &[Option<&FontFaces>]) -> Self {
        let family = |family| StylesOfFamily::of(named, automatic, family);
        let fonts = Fonts::of(fonts);
        let paragraphs = family(StyleFamily::Paragraph);
        let plain_look = plain_look(named, &paragraphs);
        let sections = family(StyleFamily::Section).said();
        let with_columns = sections.into_iter().filter(|(_, said)| said.columns == Some(true));
        let paragraphs_rules = paragraphs.rules(&plain_look, &fonts);
        let plain = paragraphs.plain().and_then(|name| paragraphs_rules.get(name));
        Self {
            plain: plain.cloned().unwrap_or_default(),
            with_columns: with_columns.map(|(name, _)| name.to_owned()).collect(),
            tables: family(StyleFamily::Table).rules(&plain_look, &fonts),
            words: family(StyleFamily::Text).rules(&plain_look, &fonts),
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

    /// Whether the paragraph looks special in a way of its own, whatever style with a name it has. It is for notes: programs
    /// give each of them such a style, which nobody chose.
    #[must_use]
    pub fn has_look_of_its_own(&self, paragraph: &Paragraph) -> bool {
        self.of_paragraph(paragraph).has_own_look
    }

    /// What makes the paragraph look other than one for which nobody chose anything; `None` when that is a style with a name
    /// or a list, whose look is not known here.
    #[must_use]
    pub fn own_look(&self, paragraph: &Paragraph) -> Option<&[LookProperty]> {
        own_look(Some(self.of_paragraph(paragraph)))
    }

    /// As [`StyleRules::own_look`], for words, beside what their paragraph says.
    #[must_use]
    pub fn span_own_look(&self, span: &Span) -> Option<&[LookProperty]> {
        own_look(self.of_words(span.style.as_ref()))
    }

    /// The kind of page that begins with the paragraph, by the name of its [`MasterPage`](crate::MasterPage).
    #[must_use]
    pub fn master_page_of(&self, paragraph: &Paragraph) -> Option<&str> {
        self.of_paragraph(paragraph).master_page.as_deref()
    }

    /// As [`StyleRules::master_page_of`], for a table.
    #[must_use]
    pub fn table_master_page_of(&self, table: &Table) -> Option<&str> {
        self.of_table(table)?.master_page.as_deref()
    }

    /// The number that the page beginning with the paragraph has, as it is written, if it is not simply the next one.
    #[must_use]
    pub fn page_number_of(&self, paragraph: &Paragraph) -> Option<&str> {
        self.of_paragraph(paragraph).page_number.as_deref()
    }

    /// The font of the paragraph's words, by the name people know, if a style of it names one.
    #[must_use]
    pub fn font_of(&self, paragraph: &Paragraph) -> Option<&str> {
        self.of_paragraph(paragraph).font.as_deref()
    }

    /// The font that the span names; `None` when it names none, and that of what is around it counts.
    #[must_use]
    pub fn font_of_span(&self, span: &Span) -> Option<&str> {
        self.of_words(span.style.as_ref())?.font.as_deref()
    }

    /// As [`StyleRules::has_look`], for words.
    #[must_use]
    pub fn span_has_look(&self, span: &Span) -> bool {
        self.of_words(span.style.as_ref()).is_some_and(|rule| rule.has_look)
    }

    /// Whether the words of the paragraph are hidden, unless a span in it says otherwise.
    #[must_use]
    pub fn hides(&self, paragraph: &Paragraph) -> bool {
        self.of_paragraph(paragraph).hides.unwrap_or(false)
    }

    /// Whether the words of the span are hidden; `None` when it says nothing, and what is around it counts.
    #[must_use]
    pub fn span_hides(&self, span: &Span) -> Option<bool> {
        self.of_words(span.style.as_ref())?.hides
    }

    /// Whether a page or a column ends before the paragraph, or another kind of page begins with it. The first paragraph of a
    /// text may say so of the page it begins on anyway.
    #[must_use]
    pub fn begins_page(&self, paragraph: &Paragraph) -> bool {
        self.of_paragraph(paragraph).breaks.before
    }

    /// Whether a page or a column ends after the paragraph.
    #[must_use]
    pub fn ends_page(&self, paragraph: &Paragraph) -> bool {
        self.of_paragraph(paragraph).breaks.after
    }

    /// As [`StyleRules::begins_page`], for a table.
    #[must_use]
    pub fn table_begins_page(&self, table: &Table) -> bool {
        self.of_table(table).is_some_and(|rule| rule.breaks.before)
    }

    /// As [`StyleRules::ends_page`], for a table.
    #[must_use]
    pub fn table_ends_page(&self, table: &Table) -> bool {
        self.of_table(table).is_some_and(|rule| rule.breaks.after)
    }

    /// Whether the text of the section has several columns.
    #[must_use]
    pub fn has_columns(&self, section: &Section) -> bool {
        section
            .style
            .as_ref()
            .is_some_and(|name| self.with_columns.contains(name))
    }

    fn of_paragraph(&self, paragraph: &Paragraph) -> &Rule {
        let named = paragraph.style.as_ref().and_then(|name| self.paragraphs.get(name));
        named.unwrap_or(&self.plain)
    }

    fn of_table(&self, table: &Table) -> Option<&Rule> {
        self.tables.get(table.style.as_ref()?)
    }

    fn of_words(&self, name: Option<&String>) -> Option<&Rule> {
        self.words.get(name?)
    }
}

fn own_look(rule: Option<&Rule>) -> Option<&[LookProperty]> {
    match rule {
        Some(rule) if rule.has_look => rule.own_look.as_deref(),
        _ => Some(&[]),
    }
}

/// The fonts of a file by the names that its styles have for them.
struct Fonts<'s>(BTreeMap<&'s str, Arc<str>>);

impl<'s> Fonts<'s> {
    fn of(lists: &[Option<&'s FontFaces>]) -> Self {
        let faces = lists.iter().copied().flatten().flat_map(|list| &list.faces);
        let by_name =
            faces.filter_map(|face| Some((face.name.as_deref()?, without_quotes(face.family.as_deref()?).into())));
        Self(by_name.collect())
    }

    fn family(&self, font: &NamedFont<'_>) -> Arc<str> {
        match font {
            NamedFont::ByName(name) => self.0.get(name).cloned().unwrap_or_else(|| (*name).into()),
            NamedFont::Family(family) => without_quotes(family).into(),
        }
    }
}

/// The font that a style says.
#[derive(Debug, Clone, Copy)]
enum NamedFont<'s> {
    /// By the name that the file has for it.
    ByName(&'s str),
    /// By the name that people know.
    Family(&'s str),
}

impl<'s> NamedFont<'s> {
    fn of(text: &'s TextProperties) -> Option<Self> {
        let value = |namespace, local| {
            let mut properties = text.unread.iter();
            let property = properties.find(|property| property.name.is(namespace, local));
            property.map(|property| property.raw.as_str())
        };
        let by_name = value(&STYLE, "font-name").map(Self::ByName);
        by_name.or_else(|| value(&FO, "font-family").map(Self::Family))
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

    fn rules(&self, plain_look: &PlainLook<'_>, fonts: &Fonts<'_>) -> BTreeMap<String, Rule> {
        let rules = self.said().into_iter().map(|(name, said)| {
            let own_look = self.own_look(name, plain_look);
            let has_own_look = own_look.as_ref().is_none_or(|own| !own.is_empty());
            let has_named_look = self.has_named_look(name);
            let page_number = said.page_number.filter(|number| !["auto", ""].contains(number));
            let rule = Rule {
                has_look: has_own_look || has_named_look,
                has_own_look,
                own_look: own_look.filter(|_| !has_named_look && has_own_look).map(Arc::from),
                master_page: said.master_page.filter(|page| !page.is_empty()).map(Arc::from),
                page_number: page_number.map(Arc::from),
                font: said.font.map(|font| fonts.family(&font)),
                hides: said.hides,
                breaks: Breaks {
                    before: said.master_page.is_some_and(|page| !page.is_empty()) || said.break_before == Some(true),
                    after: said.break_after == Some(true),
                },
            };
            (name.to_owned(), rule)
        });
        rules.collect()
    }

    /// What each style says, with what it takes from others. Each is worked out once: a file can have very long chains.
    fn said(&self) -> BTreeMap<&'s str, Said<'s>> {
        let mut said: BTreeMap<&str, Said<'s>> = BTreeMap::new();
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

    /// Whether the style is one with a name that somebody chose, or takes from one.
    fn has_named_look(&self, name: &str) -> bool {
        let Some(style) = self.automatic.get(name) else {
            return !self.is_plain(name);
        };
        let parent = style.parent.as_deref().filter(|parent| self.named.contains_key(parent));
        parent.is_some_and(|parent| !self.is_plain(parent))
    }

    /// What the style says itself that is special, if it is an automatic one; `None` when it gives numbers or dots, too.
    fn own_look(&self, name: &str, plain_look: &PlainLook<'_>) -> Option<Vec<LookProperty>> {
        let Some(style) = self.automatic.get(name) else {
            return Some(Vec::new());
        };
        let is_numbered = style.list_style.as_deref().is_some_and(|list| !list.is_empty());
        let of_paragraph = style.paragraph.iter().flat_map(|properties| &properties.unread);
        let of_words = style.text.iter().flat_map(|properties| &properties.unread);
        let special = of_paragraph
            .chain(of_words)
            .filter(|property| says_something(property, plain_look));
        let look = special.map(|property| LookProperty {
            name: property.name.clone(),
            value: property.raw.clone(),
        });
        (!is_numbered).then(|| look.collect())
    }
}

/// What `style` says, with what it takes from its parent, which is in `said`.
fn with_parent<'s>(style: &'s Style, said: &BTreeMap<&str, Said<'s>>) -> Said<'s> {
    let parent = style.parent.as_deref().and_then(|parent| said.get(parent));
    Said::by(style).or(parent.copied().unwrap_or_default())
}

/// What a style says of things that are inherited one by one; `None` where it says nothing.
#[derive(Debug, Clone, Copy, Default)]
struct Said<'s> {
    hides: Option<bool>,
    font: Option<NamedFont<'s>>,
    /// The kind of page that begins. An empty name says that none does.
    master_page: Option<&'s str>,
    page_number: Option<&'s str>,
    break_before: Option<bool>,
    break_after: Option<bool>,
    /// Whether there are several columns.
    columns: Option<bool>,
}

impl<'s> Said<'s> {
    /// What the style says itself.
    fn by(style: &'s Style) -> Self {
        let paragraph = style.paragraph.as_ref();
        let table = style.table.as_ref();
        let of_break = |written: Option<&String>| written.map(|what| what != "auto");
        let break_before = paragraph.and_then(|paragraph| paragraph.break_before.as_ref());
        let break_after = paragraph.and_then(|paragraph| paragraph.break_after.as_ref());
        let display = style.text.as_ref().and_then(|text| text.display);
        let columns = style.section.as_ref().and_then(|section| section.columns.as_ref());
        Self {
            font: style.text.as_ref().and_then(NamedFont::of),
            hides: display.map(|display| display != SectionDisplay::Shown),
            master_page: style.master_page.as_deref(),
            page_number: paragraph.and_then(|paragraph| paragraph.page_number.as_deref()),
            break_before: of_break(break_before.or_else(|| table?.break_before.as_ref())),
            break_after: of_break(break_after.or_else(|| table?.break_after.as_ref())),
            columns: columns.map(Columns::are_several),
        }
    }

    fn or(self, parent: Self) -> Self {
        Self {
            font: self.font.or(parent.font),
            hides: self.hides.or(parent.hides),
            master_page: self.master_page.or(parent.master_page),
            page_number: self.page_number.or(parent.page_number),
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
