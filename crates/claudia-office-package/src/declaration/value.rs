//! What an attribute or the text of an element can say.

use std::borrow::Cow;

/// A value written as characters. Lists of words are declared with [`xml_value!`](crate::xml_value).
pub trait XmlValue: Sized {
    /// The value that `written` stands for. `None` when it is not one of the values this type knows: the reader then
    /// keeps `written` as an [`Unread`](crate::Unread). Never guess here, as nobody would learn of it.
    fn from_xml(written: &str) -> Option<Self>;

    /// The value as it is written.
    fn to_xml(&self) -> Cow<'_, str>;
}

impl XmlValue for String {
    fn from_xml(written: &str) -> Option<Self> {
        Some(written.to_owned())
    }

    fn to_xml(&self) -> Cow<'_, str> {
        Cow::Borrowed(self)
    }
}

/// As XML Schema has it: `true` and `1`, `false` and `0`.
impl XmlValue for bool {
    fn from_xml(written: &str) -> Option<Self> {
        match written {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        }
    }

    fn to_xml(&self) -> Cow<'_, str> {
        Cow::Borrowed(if *self { "true" } else { "false" })
    }
}

/// Finite numbers only.
impl XmlValue for f64 {
    fn from_xml(written: &str) -> Option<Self> {
        written.parse().ok().filter(|number: &Self| number.is_finite())
    }

    fn to_xml(&self) -> Cow<'_, str> {
        Cow::Owned(self.to_string())
    }
}

macro_rules! whole_numbers {
    ($($number:ty)*) => {$(
        impl XmlValue for $number {
            fn from_xml(written: &str) -> Option<Self> {
                written.parse().ok()
            }

            fn to_xml(&self) -> Cow<'_, str> {
                Cow::Owned(self.to_string())
            }
        }
    )*};
}

whole_numbers!(i32 i64 u32 u64);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_it_does_not_know_is_none() {
        assert_eq!(bool::from_xml("on"), None);
        assert_eq!(u32::from_xml("-1"), None);
        assert_eq!(i64::from_xml("1.0"), None);
        for written in ["NaN", "inf", "1e999", "", "1,5"] {
            assert_eq!(f64::from_xml(written), None, "{written}");
        }
    }

    #[test]
    fn a_value_is_read_and_written() {
        fn again<T: XmlValue>(written: &str) -> Option<String> {
            T::from_xml(written).map(|value| value.to_xml().into_owned())
        }
        assert_eq!(again::<bool>("1").as_deref(), Some("true"));
        assert_eq!(again::<bool>("true").as_deref(), Some("true"));
        assert_eq!(again::<bool>("0").as_deref(), Some("false"));
        assert_eq!(again::<bool>("false").as_deref(), Some("false"));
        assert_eq!(again::<i32>("-7").as_deref(), Some("-7"));
        assert_eq!(again::<f64>("-0.5").as_deref(), Some("-0.5"));
        assert_eq!(again::<String>(" a ").as_deref(), Some(" a "));
    }
}
