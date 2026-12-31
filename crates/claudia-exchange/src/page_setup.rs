//! The page of a document as a plain value: its paper, how it lies, its margins and page numbers. It says nothing of what
//! is on it, so that a text, a sheet and a slide are printed with one type. Lengths are in mpt, thousandths of a point, as
//! in the layout library (`layout/src/flow/paper.ts`), whose limits these are.

/// 25 mm: the shortest side of a paper.
const SHORTEST_SIDE: u32 = 70_866;

/// 1200 mm: the longest side.
const LONGEST_SIDE: u32 = 3_401_575;

/// 10 mm: what the margins leave at least, across and down.
const LEAST_ROOM: u32 = 28_346;

/// 2.5 cm: each margin of a page nobody changed.
const DEFAULT_MARGIN: u32 = 70_866;

/// How a page lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PageOrientation {
    /// Its short side is across.
    Portrait,
    /// Its long side is across.
    Landscape,
}

/// The margins of a page as it lies, in mpt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PageMargins {
    /// Above.
    pub top: u32,
    /// On the right.
    pub right: u32,
    /// Below.
    pub bottom: u32,
    /// On the left.
    pub left: u32,
}

/// The page a document is laid out on, always one that can be printed: its sides are 25 to 1200 mm long, and the margins
/// leave at least 10 mm whichever way it lies, so that turning it never fails. A paper has no name here: its size says
/// which it is, and the two can't contradict each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PageSetup {
    short_side: u32,
    long_side: u32,
    orientation: PageOrientation,
    margins: PageMargins,
    page_numbers: bool,
}

/// Why there can be no such page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageRefusal {
    /// A side of the paper is too short or too long.
    PaperSize,
    /// The margins leave too little room.
    NoRoom,
}

impl PageSetup {
    /// The page of a paper of `width` × `height`, whichever is longer, that lies as `orientation` says.
    ///
    /// # Errors
    ///
    /// When there can be no such page.
    pub fn new(
        width: u32,
        height: u32,
        orientation: PageOrientation,
        margins: PageMargins,
        page_numbers: bool,
    ) -> Result<Self, PageRefusal> {
        let (short_side, long_side) = (width.min(height), width.max(height));
        if short_side < SHORTEST_SIDE || long_side > LONGEST_SIDE {
            return Err(PageRefusal::PaperSize);
        }
        let most = short_side - LEAST_ROOM;
        let across = margins.left.saturating_add(margins.right);
        let down = margins.top.saturating_add(margins.bottom);
        if across > most || down > most {
            return Err(PageRefusal::NoRoom);
        }
        Ok(Self {
            short_side,
            long_side,
            orientation,
            margins,
            page_numbers,
        })
    }

    /// The same page, with its number on each or without.
    #[must_use]
    pub fn with_page_numbers(self, page_numbers: bool) -> Self {
        Self { page_numbers, ..self }
    }

    /// The short side of its paper, in mpt.
    #[must_use]
    pub fn short_side(&self) -> u32 {
        self.short_side
    }

    /// The long side of its paper, in mpt.
    #[must_use]
    pub fn long_side(&self) -> u32 {
        self.long_side
    }

    /// How it lies.
    #[must_use]
    pub fn orientation(&self) -> PageOrientation {
        self.orientation
    }

    /// Its margins.
    #[must_use]
    pub fn margins(&self) -> PageMargins {
        self.margins
    }

    /// Whether each page has its number on it.
    #[must_use]
    pub fn has_page_numbers(&self) -> bool {
        self.page_numbers
    }
}

impl Default for PageSetup {
    /// The page of a document whose page nobody changed: A4 upright, margins of 2.5 cm, no page numbers.
    fn default() -> Self {
        Self {
            short_side: 595_276,
            long_side: 841_890,
            orientation: PageOrientation::Portrait,
            margins: PageMargins {
                top: DEFAULT_MARGIN,
                right: DEFAULT_MARGIN,
                bottom: DEFAULT_MARGIN,
                left: DEFAULT_MARGIN,
            },
            page_numbers: false,
        }
    }
}

impl std::fmt::Display for PageRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::PaperSize => "a side of the paper is shorter than 25 mm or longer than 1200 mm",
            Self::NoRoom => "the margins leave less than 10 mm for what is on the page",
        })
    }
}

impl std::error::Error for PageRefusal {}
