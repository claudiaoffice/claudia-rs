//! The settings of a file, as far as they say how its pages are.

use claudia_office_package::xml_type;

use crate::namespaces::W;
use crate::properties::Toggle;

xml_type! {
    /// What holds for the whole file. Everything that says nothing of the pages is `unread`.
    pub struct Settings {
        /// Whether the margins of the pages on the left are those of the pages on the right in a mirror.
        child has_mirrored_margins: Toggle = W "mirrorMargins",
        /// Whether two pages are printed on one sheet, one above the other.
        child has_two_on_one: Toggle = W "printTwoOnOne",
        /// Whether the pages on the left have headers and footers of their own, those with `even`.
        child has_even_pages: Toggle = W "evenAndOddHeaders",
        /// Whether the pages are printed as a booklet that is folded from right to left.
        child is_booklet_from_right: Toggle = W "bookFoldRevPrinting",
        /// Whether the pages are printed as a booklet.
        child is_booklet: Toggle = W "bookFoldPrinting",
    }
}
