//! Values that attributes of all three formats have.

use claudia_office_package::xml_value;

xml_value! {
    /// Whether something is so.
    pub enum OnOff {
        /// It is so.
        On = "true" | "1" | "on",
        /// It is not so.
        Off = "false" | "0" | "off",
    }
}
