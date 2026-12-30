//! What Word says about a paragraph or a run beside its words. How it looks comes in with styles (E18.4): until then, a
//! look is `unread` here, and [`StyleRules`](crate::StyleRules) says whether there is one.

use claudia_office_package::{Error, Unread, XmlReader, xml_type, xml_value};
use claudia_ooxml::OnOff;
use claudia_ooxml::namespaces::R;

use crate::namespaces::W;
use crate::page_length::PageLength;

xml_type! {
    /// Something that is so when it is there, unless it says otherwise.
    pub struct Toggle {
        /// Whether it is so.
        attribute value: OnOff = W "val",
    }
}

impl Toggle {
    /// Whether it is so. A value nobody knows is `unread`, and it is so.
    #[must_use]
    pub fn is_on(&self) -> bool {
        self.value != Some(OnOff::Off)
    }
}

xml_type! {
    /// A name or another text, such as the style of a paragraph by its id.
    pub struct NamedValue {
        /// The name.
        attribute value: String = W "val",
    }
}
xml_type! {
    /// Who made a tracked change, and when.
    pub struct TrackedMark {
        /// Its number among the changes.
        attribute id: String = W "id",
        /// Who made it.
        attribute author: String = W "author",
        /// When, as `2026-12-27T09:00:00Z`.
        attribute date: String = W "date",
    }
}
xml_type! {
    /// The fonts of a run.
    pub struct Fonts {
        /// Which of its fonts a character has that is in several. This alone is no look.
        attribute hint: String = W "hint",
    }
}
xml_type! {
    /// The languages of a run, for spelling and hyphenation.
    pub struct Languages {
        /// Of most words.
        attribute value: String = W "val",
        /// Of words in Chinese, Japanese and Korean.
        attribute east_asian: String = W "eastAsia",
        /// Of words written from right to left.
        attribute complex: String = W "bidi",
    }
}
xml_type! {
    /// The properties of a run, or of the mark at the end of a paragraph. Everything in `unread` is how it looks.
    pub struct RunProperties {
        /// Only of a paragraph's mark: someone put it in, which split a paragraph in two.
        child inserted: TrackedMark = W "ins",
        /// Only of a paragraph's mark: someone took it out, which joins the paragraph with the next.
        child deleted: TrackedMark = W "del",
        /// Only of a paragraph's mark: the paragraph was moved away from here.
        child moved_from: TrackedMark = W "moveFrom",
        /// Only of a paragraph's mark: the paragraph was moved to here.
        child moved_to: TrackedMark = W "moveTo",
        /// Its character style, by its id.
        child style: NamedValue = W "rStyle",
        /// Its fonts.
        child fonts: Fonts = W "rFonts",
        /// Whether its spelling is left alone.
        child no_proofing: Toggle = W "noProof",
        /// Whether its words are hidden. See [`StyleRules::hides`](crate::StyleRules::hides).
        child hidden: Toggle = W "vanish",
        /// Its colour, as `FF0000`, or `auto`.
        child color: NamedValue = W "color",
        /// How large its letters are, in halves of a point.
        child size: NamedValue = W "sz",
        /// Its languages.
        child languages: Languages = W "lang",
        /// Someone changed how it looks. What it looked like before is `unread` in it.
        child look_changed: TrackedMark = W "rPrChange",
    }
}
xml_value! {
    /// On which side the lines of a paragraph are even.
    pub enum Alignment {
        /// Where a line begins.
        Start = "start",
        /// On the left.
        Left = "left",
        /// Where a line ends.
        End = "end",
        /// On the right.
        Right = "right",
        /// On neither.
        Center = "center",
        /// On both.
        Both = "both",
    }
}
xml_type! {
    /// How the lines of a paragraph are set.
    pub struct ParagraphAlignment {
        /// On which side they are even.
        attribute value: Alignment = W "val",
    }
}
xml_type! {
    /// The properties of a paragraph. Everything in `unread` is how it looks, the number or the dot of a list included.
    pub struct ParagraphProperties {
        /// Its style, by its id.
        child style: NamedValue = W "pStyle",
        /// Whether it is written from right to left.
        child right_to_left: Toggle = W "bidi",
        /// How its lines are set.
        child alignment: ParagraphAlignment = W "jc",
        /// The properties of the mark at its end, tracked changes of the mark included.
        child mark: RunProperties = W "rPr",
        /// The section that ends with this paragraph.
        child section: SectionProperties = W "sectPr",
        /// Someone changed how it looks. What it looked like before is `unread` in it.
        child look_changed: TrackedMark = W "pPrChange",
    }
}
xml_type! {
    /// The size of a page as it lies.
    pub struct PageSize {
        /// From left to right.
        attribute width: PageLength = W "w",
        /// From top to bottom.
        attribute height: PageLength = W "h",
        /// How the paper lies in the printer. A page is as wide and as high as it says, whatever stands here.
        attribute orientation: PaperOrientation = W "orient",
    }
}
xml_value! {
    /// How the paper lies.
    pub enum PaperOrientation {
        /// Its short side is across.
        Portrait = "portrait",
        /// Its long side is across.
        Landscape = "landscape",
    }
}
xml_type! {
    /// The margins of a page as it lies.
    pub struct PageMargins {
        /// Above the text. Below 0 it is as wide as without the sign, and a tall header then lies over the text.
        attribute top: PageLength = W "top",
        /// On the right.
        attribute right: PageLength = W "right",
        /// Below the text; below 0 as above it.
        attribute bottom: PageLength = W "bottom",
        /// On the left.
        attribute left: PageLength = W "left",
        /// From the upper edge of the paper to the header.
        attribute header: PageLength = W "header",
        /// From the lower edge of the paper to the footer.
        attribute footer: PageLength = W "footer",
        /// Extra room at one side for the binding.
        attribute gutter: PageLength = W "gutter",
    }
}
xml_type! {
    /// How the pages of a section are counted.
    pub struct PageNumbering {
        /// In which digits: `decimal`, if it does not say, `lowerRoman` and others.
        attribute format: String = W "fmt",
        /// The number of its first page; one more than the page before, if it does not say.
        attribute start: String = W "start",
    }
}
xml_type! {
    /// The columns of a section's text.
    pub struct SectionColumns {
        /// How many; one, if it does not say.
        attribute count: i64 = W "num",
    }
}
xml_type! {
    /// The pages of a section. Their borders are `unread`.
    pub struct SectionProperties {
        /// Its headers.
        children headers: HeaderReference = W "headerReference",
        /// Its footers.
        children footers: HeaderReference = W "footerReference",
        /// How large a page is.
        child page: PageSize = W "pgSz",
        /// Its margins.
        child margins: PageMargins = W "pgMar",
        /// How its pages are counted.
        child numbering: PageNumbering = W "pgNumType",
        /// The columns of its text.
        child columns: SectionColumns = W "cols",
        /// Whether its first page has a header and a footer of its own, those with `first`.
        child has_first_page: Toggle = W "titlePg",
    }
}
xml_type! {
    /// Which header or footer some pages of a section have.
    pub struct HeaderReference {
        /// Which pages: `default`, `first` or `even`.
        attribute pages: String = W "type",
        /// The relationship to the part with the header or footer.
        attribute relationship: String = R "id",
    }
}

/// Values with which a property says that there is nothing special.
const NOTHING_SPECIAL: [&str; 6] = ["0", "false", "off", "none", "auto", "baseline"];

impl RunProperties {
    /// Whether the run looks in its own way, apart from its style. A property that only says that something is not so,
    /// as `LibreOffice` writes many, is no look.
    #[must_use]
    pub fn has_look(&self) -> bool {
        let has_fonts = self.fonts.as_ref().is_some_and(|fonts| !fonts.unread.is_empty());
        let has_color = self.color.as_ref().is_some_and(NamedValue::says_something);
        let has_size = self.size.is_some();
        has_fonts || has_color || has_size || self.unread.iter().any(says_something)
    }
}

impl NamedValue {
    /// Whether it says more than that there is nothing special.
    fn says_something(&self) -> bool {
        let is_special = |value: &String| !NOTHING_SPECIAL.contains(&value.as_str());
        self.value.as_ref().is_some_and(is_special) || !self.unread.is_empty()
    }
}

impl ParagraphProperties {
    /// As [`RunProperties::has_look`]. The look of the mark at the paragraph's end does not count, as no words have it.
    #[must_use]
    pub fn has_look(&self) -> bool {
        let begins_elsewhere = self
            .alignment
            .as_ref()
            .is_some_and(|alignment| !matches!(alignment.value, Some(Alignment::Start | Alignment::Left)));
        let is_right_to_left = self.right_to_left.as_ref().is_some_and(Toggle::is_on);
        begins_elsewhere || is_right_to_left || self.unread.iter().any(says_something)
    }

    /// Whether the paragraph ends no more once all tracked changes are accepted, so that the next one continues it.
    #[must_use]
    pub fn joins_the_next(&self) -> bool {
        let mark = self.mark.as_ref();
        mark.is_some_and(|mark| mark.deleted.is_some() || mark.moved_from.is_some())
    }
}

/// Whether an unknown property says more than that something is not so.
fn says_something(unread: &Unread) -> bool {
    !says_nothing(unread).unwrap_or(false)
}

/// Whether the property has only a value, and one that is nothing special.
fn says_nothing(unread: &Unread) -> Result<bool, Error> {
    let mut xml = XmlReader::inside(unread)?;
    let property = xml.root()?;
    let has_such_a_value = match property.attributes.as_slice() {
        [only] => only.name.is(&W, "val") && NOTHING_SPECIAL.contains(&only.value.as_str()),
        _ => false,
    };
    Ok(has_such_a_value && xml.next_child(&property)?.is_none())
}
