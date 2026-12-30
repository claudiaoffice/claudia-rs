//! The page that a file says, as a document can have it. What each format calls its paper and its margins is for the mappings;
//! what they come to is the same for a text, a sheet and slides.

use claudia_exchange::{PageMargins, PageOrientation, PageRefusal, PageSetup};

/// Short and long side of the papers with a name, in mpt: A3, A4, A5, A6, B5, Letter, Legal, Tabloid, Executive, and a wide
/// slide. They are those of the window's list, `PAPER_SIZES` in `layout/src/flow/paper.ts`, which a test compares.
const KNOWN_PAPERS: [(i64, i64); 10] = [
    (841_890, 1_190_551),
    (595_276, 841_890),
    (419_528, 595_276),
    (297_638, 419_528),
    (498_898, 708_661),
    (612_000, 792_000),
    (612_000, 1_008_000),
    (792_000, 1_224_000),
    (522_000, 756_000),
    (540_000, 960_000),
];

/// 0.2 mm: how far a paper may be from a known one that it is meant to be. Word counts in twentieths of a point, and programs
/// have written an A4 of 11900, 11906, 11907 and 11909 of them.
const NEAR_PAPER: i64 = 567;

/// 0.035 mm: how far a length may be from a tenth of a millimetre that it is meant to be. A program may have rounded it to a
/// twentieth of a point, another to a hundredth of a millimetre, and the first again.
const NEAR_TENTH: i64 = 100;

/// A length as a file says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LengthInFile {
    /// The file does not say it.
    #[default]
    Unsaid,
    /// The file says something that is no length.
    Unreadable,
    /// So many thousandths of a point.
    Mpt(i64),
}

/// The page that a file says, as it lies. By default it says nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PageInFile {
    /// From left to right.
    pub width: LengthInFile,
    /// From top to bottom.
    pub height: LengthInFile,
    /// Whether the paper lies with its long side across. It only counts for a square page and for one of which the file says no size:
    /// any other is as wide as it is.
    pub lies_across: bool,
    /// The margin above what is on the page.
    pub top: LengthInFile,
    /// The margin on the right.
    pub right: LengthInFile,
    /// The margin below.
    pub bottom: LengthInFile,
    /// The margin on the left.
    pub left: LengthInFile,
}

impl LengthInFile {
    /// What the file wrote, and what `read` makes of it.
    pub fn of<T>(written: Option<T>, read: impl FnOnce(T) -> Option<i64>) -> Self {
        written.map_or(Self::Unsaid, |written| {
            read(written).map_or(Self::Unreadable, Self::Mpt)
        })
    }

    /// This length, or `default` where the file does not say it; `None` when it says what no page can have.
    fn or(self, default: u32) -> Option<i64> {
        match self {
            Self::Unsaid => Some(default.into()),
            Self::Unreadable => None,
            Self::Mpt(mpt) => (mpt >= 0).then_some(mpt),
        }
    }
}

impl PageInFile {
    /// The page of a document, without page numbers. A paper within rounding of one with a name is exactly that, and every other
    /// length within rounding of a tenth of a millimetre that, so that a page that goes out and comes back is the same
    /// (D3292). What the file does not say is as on the default page.
    ///
    /// # Errors
    ///
    /// When no document can have it: it is too small or too large, leaves no room, or says what is no length.
    pub fn to_page(&self) -> Result<PageSetup, PageRefusal> {
        let default = PageSetup::default();
        let width = self.width.or(default.short_side()).ok_or(PageRefusal::PaperSize)?;
        let height = self.height.or(default.long_side()).ok_or(PageRefusal::PaperSize)?;
        let (short, long) = paper(width.min(height), width.max(height));
        let says_no_size = self.width == LengthInFile::Unsaid && self.height == LengthInFile::Unsaid;
        let lies_across = if says_no_size || width == height {
            self.lies_across
        } else {
            width > height
        };
        let orientation = if lies_across {
            PageOrientation::Landscape
        } else {
            PageOrientation::Portrait
        };
        let of_default = default.margins();
        let margin = |said: LengthInFile, default| {
            let mpt = said.or(default).ok_or(PageRefusal::NoRoom)?;
            u32::try_from(whole_tenth(mpt)).map_err(|_| PageRefusal::NoRoom)
        };
        let margins = PageMargins {
            top: margin(self.top, of_default.top)?,
            right: margin(self.right, of_default.right)?,
            bottom: margin(self.bottom, of_default.bottom)?,
            left: margin(self.left, of_default.left)?,
        };
        let side = |mpt: i64| u32::try_from(mpt).map_err(|_| PageRefusal::PaperSize);
        PageSetup::new(side(short)?, side(long)?, orientation, margins, false)
    }
}

/// The paper that one of `short` × `long` is meant to be.
fn paper(short: i64, long: i64) -> (i64, i64) {
    let is_near = |known: &&(i64, i64)| (known.0 - short).abs() <= NEAR_PAPER && (known.1 - long).abs() <= NEAR_PAPER;
    let known = KNOWN_PAPERS.iter().find(is_near).copied();
    known.unwrap_or_else(|| (whole_tenth(short), whole_tenth(long)))
}

/// The tenth of a millimetre that `mpt` is meant to be, rounded as the layout library does it (`umToMpt`); `mpt` itself when
/// it is not near one.
fn whole_tenth(mpt: i64) -> i64 {
    let tenths = (mpt * 254 + 36_000) / 72_000;
    let exact = (tenths * 72_000 + 127) / 254;
    if (exact - mpt).abs() <= NEAR_TENTH { exact } else { mpt }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window's list is the one that people choose from.
    #[test]
    fn the_known_papers_are_those_of_the_window() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../layout/src/flow/paper.ts");
        let source = std::fs::read_to_string(path).unwrap();
        let (_, list) = source.split_once("PAPER_SIZES: readonly PaperSize[] = [").unwrap();
        let (list, _) = list.split_once("\n]").unwrap();
        let mut papers = Vec::new();
        for line in list.lines().map(str::trim) {
            let numbers = |from: &str| -> Vec<i64> {
                let numbers = from
                    .split(|c: char| !c.is_ascii_digit())
                    .filter(|digits| !digits.is_empty());
                numbers.map(|digits| digits.parse().unwrap()).collect()
            };
            if let Some(paper) = line.strip_prefix("mm(") {
                let [short, long] = numbers(paper.splitn(3, ',').nth(2).unwrap())[..] else {
                    panic!("{line}")
                };
                papers.push(((short * 720_000 + 127) / 254, (long * 720_000 + 127) / 254));
            } else if let Some(paper) = line.strip_prefix("inch(") {
                let sides = numbers(paper.splitn(3, ',').nth(2).unwrap());
                papers.push((sides[0] * 72, sides[1] * 72));
            } else if let Some((_, sides)) = line.split_once("width: ") {
                let sides = numbers(sides);
                papers.push((sides[0], sides[1]));
            }
        }
        assert_eq!(papers, KNOWN_PAPERS);
    }

    fn sized(width: i64, height: i64) -> PageInFile {
        PageInFile {
            width: LengthInFile::Mpt(width),
            height: LengthInFile::Mpt(height),
            ..PageInFile::default()
        }
    }

    fn with_margins(mpt: i64) -> PageInFile {
        let margin = LengthInFile::Mpt(mpt);
        PageInFile {
            top: margin,
            right: margin,
            bottom: margin,
            left: margin,
            ..PageInFile::default()
        }
    }

    #[test]
    fn a_file_that_says_nothing_has_the_default_page() {
        assert_eq!(PageInFile::default().to_page(), Ok(PageSetup::default()));
    }

    #[test]
    fn a_paper_within_rounding_of_a_known_one_is_that() {
        for (width, height) in [
            (595_300, 841_900),
            (595_000, 842_000),
            (595_450, 841_700),
            (595_276, 841_890),
        ] {
            assert_eq!(
                sized(width, height).to_page(),
                Ok(PageSetup::default()),
                "{width} × {height}"
            );
        }
        let turned = sized(841_900, 595_300).to_page().unwrap();
        assert_eq!((turned.short_side(), turned.long_side()), (595_276, 841_890));
        assert_eq!(turned.orientation(), PageOrientation::Landscape);
        // B5 as Japan has it is another paper.
        let other = sized(515_900, 728_500).to_page().unwrap();
        assert_eq!((other.short_side(), other.long_side()), (515_906, 728_504));
        // Only one side is that of A4.
        let long = sized(595_300, 900_020).to_page().unwrap();
        assert_eq!((long.short_side(), long.long_side()), (595_276, 900_000));
        for (off, is_a4) in [(567, true), (568, false), (-567, true), (-568, false)] {
            let page = sized(595_276, 841_890 + off).to_page().unwrap();
            assert_eq!(page.long_side() == 841_890, is_a4, "{off}");
            let page = sized(595_276 + off, 841_890).to_page().unwrap();
            assert_eq!(page.short_side() == 595_276, is_a4, "{off}");
        }
    }

    #[test]
    fn a_length_within_rounding_of_a_tenth_of_a_millimetre_is_that() {
        for (said, meant) in [
            (0, 0),
            (70_850, 70_866),
            (70_800, 70_866),
            (99_200, 99_213),
            (36_000, 36_000),
            (70_966, 70_866),
            (70_967, 70_967),
            // 1.25 inches lie between two tenths.
            (90_000, 90_000),
        ] {
            let margins = with_margins(said).to_page().unwrap().margins();
            assert_eq!(
                [margins.top, margins.right, margins.bottom, margins.left],
                [meant; 4],
                "{said}"
            );
        }
    }

    #[test]
    fn each_margin_is_the_one_the_file_says() {
        let page = PageInFile {
            top: LengthInFile::Mpt(28_346),
            right: LengthInFile::Mpt(56_693),
            left: LengthInFile::Mpt(85_039),
            ..PageInFile::default()
        };
        let expected = PageMargins {
            top: 28_346,
            right: 56_693,
            bottom: 70_866,
            left: 85_039,
        };
        assert_eq!(page.to_page().unwrap().margins(), expected);
    }

    #[test]
    fn only_a_square_page_or_one_without_a_size_lies_as_the_file_says() {
        let lies = |width, height, lies_across| {
            let page = PageInFile {
                lies_across,
                ..sized(width, height)
            };
            page.to_page().unwrap().orientation()
        };
        assert_eq!(lies(566_929, 566_929, true), PageOrientation::Landscape);
        assert_eq!(lies(566_929, 566_929, false), PageOrientation::Portrait);
        assert_eq!(lies(566_929, 600_000, true), PageOrientation::Portrait);
        assert_eq!(lies(600_000, 566_929, false), PageOrientation::Landscape);
        let without_a_size = PageInFile {
            lies_across: true,
            ..PageInFile::default()
        };
        assert_eq!(
            without_a_size.to_page().unwrap().orientation(),
            PageOrientation::Landscape
        );
        let as_wide_as_a_default = PageInFile {
            height: LengthInFile::Mpt(900_000),
            ..without_a_size
        };
        assert_eq!(
            as_wide_as_a_default.to_page().unwrap().orientation(),
            PageOrientation::Portrait
        );
    }

    #[test]
    fn a_page_that_no_document_can_have_is_refused() {
        let most = 1_000_000_000_000;
        for (width, height) in [(0, 0), (-1, 841_890), (595_276, most), (most, most), (25_000, 25_000)] {
            assert_eq!(
                sized(width, height).to_page(),
                Err(PageRefusal::PaperSize),
                "{width} × {height}"
            );
        }
        for margin in [-1, 290_000, most] {
            assert_eq!(with_margins(margin).to_page(), Err(PageRefusal::NoRoom), "{margin}");
        }
        let unreadable = LengthInFile::of(Some("wide"), |_| None);
        let page = PageInFile {
            left: unreadable,
            ..PageInFile::default()
        };
        assert_eq!(page.to_page(), Err(PageRefusal::NoRoom));
        let page = PageInFile {
            height: unreadable,
            ..PageInFile::default()
        };
        assert_eq!(page.to_page(), Err(PageRefusal::PaperSize));
        assert_eq!(LengthInFile::of(None::<i64>, Some), LengthInFile::Unsaid);
    }
}
