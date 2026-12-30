//! Lengths as files write them.

/// How many thousandths of a point each unit has.
const UNITS: [(&str, f64); 7] = [
    ("cm", 72_000.0 / 2.54),
    ("mm", 7_200.0 / 2.54),
    ("in", 72_000.0),
    ("pt", 1_000.0),
    ("pc", 12_000.0),
    // Another name of the pica.
    ("pi", 12_000.0),
    ("px", 750.0),
];

/// Longer than anything on paper, and small enough that lengths can be added up without a second thought.
const LONGEST: f64 = 1e12;

/// The length `written` as a number and its unit, such as `21cm` or `8.5in`, in thousandths of a point. `None` when it is
/// none, or in a unit that says nothing by itself, such as `%`. A length beyond every measure is a very long one.
///
/// ```
/// use claudia_office_package::length_in_mpt;
///
/// assert_eq!(length_in_mpt("21cm"), Some(595_276));
/// assert_eq!(length_in_mpt("-0.5in"), Some(-36_000));
/// assert_eq!(length_in_mpt("50%"), None);
/// ```
#[must_use]
pub fn length_in_mpt(written: &str) -> Option<i64> {
    let written = written.trim();
    let unit = written.find(|c: char| c.is_ascii_alphabetic())?;
    let (number, unit) = written.split_at(unit);
    let (_, mpt) = UNITS.iter().find(|(name, _)| *name == unit)?;
    rounded(number.trim().parse::<f64>().ok()? * mpt)
}

/// The length of `written` units of `mpt` thousandths of a point each, as [`length_in_mpt`] gives it, for formats that write a
/// number alone.
#[must_use]
pub fn number_in_mpt(written: &str, mpt: u32) -> Option<i64> {
    let number: f64 = written.trim().parse().ok()?;
    rounded(number * f64::from(mpt))
}

fn rounded(mpt: f64) -> Option<i64> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "it is within the longest length, which fits"
    )]
    let whole = |mpt: f64| mpt.clamp(-LONGEST, LONGEST).round() as i64;
    (!mpt.is_nan()).then(|| whole(mpt))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_unit_has_its_length() {
        let lengths = ["2.54cm", "25.4mm", "1in", "72pt", "6pc", "6pi", "96px", " 1 in "];
        for written in lengths {
            assert_eq!(length_in_mpt(written), Some(72_000), "{written}");
        }
        assert_eq!(length_in_mpt("0.9839in"), Some(70_841));
        assert_eq!(number_in_mpt("1417", 50), Some(70_850));
        assert_eq!(number_in_mpt(" -1.5 ", 50), Some(-75));
    }

    #[test]
    fn what_is_no_length_is_none() {
        for written in [
            "",
            "cm",
            "21",
            "21 furlongs",
            "50%",
            "1e5cm",
            "x1cm",
            "1cm2",
            "NaNcm",
            "infcm",
        ] {
            assert_eq!(length_in_mpt(written), None, "{written}");
        }
        for written in ["", "a", "1cm", "NaN"] {
            assert_eq!(number_in_mpt(written, 50), None, "{written}");
        }
    }

    #[test]
    fn an_absurd_length_is_a_very_long_one() {
        let nines = "9".repeat(400);
        for (written, mpt) in [
            (nines.clone(), 1_000_000_000_000),
            (format!("-{nines}"), -1_000_000_000_000),
        ] {
            assert_eq!(length_in_mpt(&format!("{written}cm")), Some(mpt));
            assert_eq!(number_in_mpt(&written, 50), Some(mpt));
        }
    }
}
