//! Fonts whose characters are signs. In a file, such a sign is a number that means nothing without its font: the character
//! `J` in Wingdings is a smiling face, and `m` in the font Symbol is the µ of 5 µm.

/// Stands for a sign that no letter is known for, so that a reader sees that something is missing: `5 \u{fffd}m`, not `5 m`.
pub(crate) const UNREADABLE: char = '\u{fffd}';

/// The greek letters of the font Symbol, at the places of `A` to `Z` and of `a` to `z`.
const CAPITALS: &str = "ΑΒΧΔΕΦΓΗΙϑΚΛΜΝΟΠΘΡΣΤΥςΩΞΨΖ";
const SMALL: &str = "αβχδεφγηιϕκλμνοπθρστυϖωξψζ";

/// The signs of the font Symbol that are neither greek nor where other fonts have them.
const OF_SYMBOL: &[(u8, char)] = &[
    (0x22, '∀'),
    (0x24, '∃'),
    (0x27, '∋'),
    (0x2a, '∗'),
    (0x2d, '−'),
    (0x40, '≅'),
    (0x5c, '∴'),
    (0x5e, '⊥'),
    (0x7e, '∼'),
    (0xa2, '′'),
    (0xa3, '≤'),
    (0xa5, '∞'),
    (0xab, '↔'),
    (0xac, '←'),
    (0xad, '↑'),
    (0xae, '→'),
    (0xaf, '↓'),
    (0xb0, '°'),
    (0xb1, '±'),
    (0xb2, '″'),
    (0xb3, '≥'),
    (0xb4, '×'),
    (0xb6, '∂'),
    (0xb7, '•'),
    (0xb8, '÷'),
    (0xb9, '≠'),
    (0xba, '≡'),
    (0xbb, '≈'),
    (0xbc, '…'),
    (0xc7, '∩'),
    (0xc8, '∪'),
    (0xce, '∈'),
    (0xcf, '∉'),
    (0xd6, '√'),
    (0xde, '⇒'),
    (0xe5, '∑'),
    (0xf2, '∫'),
];

/// The signs of Wingdings that people use in texts: faces, boxes, ticks, dots and arrows.
const OF_WINGDINGS: &[(u8, char)] = &[
    (0x4a, '☺'),
    (0x4c, '☹'),
    (0x6c, '●'),
    (0x6e, '■'),
    (0x6f, '□'),
    (0xa7, '▪'),
    (0xa8, '◻'),
    (0xdf, '←'),
    (0xe0, '→'),
    (0xe1, '↑'),
    (0xe2, '↓'),
    (0xfb, '✗'),
    (0xfc, '✓'),
    (0xfd, '☒'),
    (0xfe, '☑'),
];

/// Whether the characters of the font `name` are signs.
pub(crate) fn is_sign_font(name: &str) -> bool {
    let name = name.to_lowercase();
    ["wingdings", "webdings", "symbol", "zapfdingbats", "mt extra", "marlett"]
        .iter()
        .any(|sign_font| {
            // Wingdings has a second and a third font. `Segoe UI Symbol` is no sign font: its characters are as everywhere.
            name.strip_prefix(sign_font)
                .is_some_and(|rest| rest.trim().chars().all(|c| c.is_ascii_digit()))
        })
}

/// Whether `character` is a number that programs give the signs of such fonts.
pub(crate) fn is_sign_number(character: char) -> bool {
    matches!(character, '\u{f000}'..='\u{f0ff}')
}

/// What `character` shows in the sign font `font`, as a character that shows it in any font. `None` when none is known.
pub(crate) fn shown_in(font: Option<&str>, character: char) -> Option<char> {
    if matches!(character, '\u{a0}' | '\u{ad}') {
        // A blank or a hyphen that nobody sees, in whatever font.
        return Some(character);
    }
    let number = u32::from(character);
    let Ok(place) = u8::try_from(if is_sign_number(character) {
        number - 0xf000
    } else {
        number
    }) else {
        // It has a number of its own already, and shows the same everywhere.
        return Some(character);
    };
    if place <= b' ' {
        return Some(char::from(place));
    }
    let of = |signs: &[(u8, char)]| signs.iter().find(|(at, _)| *at == place).map(|(_, sign)| *sign);
    match font.map(str::to_lowercase).as_deref() {
        Some("symbol") => of(OF_SYMBOL).or_else(|| match place {
            b'A'..=b'Z' => CAPITALS.chars().nth(usize::from(place - b'A')),
            b'a'..=b'z' => SMALL.chars().nth(usize::from(place - b'a')),
            // Digits and the most common signs are where they are in every font.
            b'!'..=b'~' => Some(char::from(place)),
            _ => None,
        }),
        Some("wingdings") => of(OF_WINGDINGS),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_font_is_known_by_its_name() {
        for name in [
            "Wingdings",
            "wingdings 2",
            "Wingdings 3",
            "Webdings",
            "Symbol",
            "MT Extra",
        ] {
            assert!(is_sign_font(name), "{name}");
        }
        for name in ["Arial", "Segoe UI Symbol", "Symbola", "Symbol Neu", "MS Gothic", ""] {
            assert!(!is_sign_font(name), "{name}");
        }
    }

    #[test]
    fn a_sign_reads_as_the_character_that_shows_it() {
        let shown = |font: &str, characters: &str| -> String {
            let of = |character| shown_in(Some(font), character).unwrap_or(UNREADABLE);
            characters.chars().map(of).collect()
        };
        assert_eq!(shown("Symbol", "abgdpwmS"), "αβγδπωμΣ");
        assert_eq!(shown("symbol", "\u{f06d} \u{f0b3}5%"), "μ ≥5%");
        assert_eq!(shown("Symbol", "Zz\u{f0a0}"), "Ζζ\u{fffd}");
        assert_eq!(shown("Wingdings", "J\u{f04a}\u{f0fe}K"), "☺☺☑\u{fffd}");
        assert_eq!(
            shown("Wingdings 2", "J\u{f020}☒"),
            "\u{fffd} ☒",
            "a character of its own stays"
        );
        assert_eq!(shown_in(None, '\u{f04a}'), None);
        assert_eq!(shown_in(None, '\u{f020}'), Some(' '));
    }

    #[test]
    fn both_alphabets_of_the_font_symbol_have_26_letters() {
        assert_eq!((CAPITALS.chars().count(), SMALL.chars().count()), (26, 26));
    }

    #[test]
    fn a_sign_number_is_one_of_256() {
        let numbers = ['\u{efff}', '\u{f000}', '\u{f0ff}', '\u{f100}'].map(is_sign_number);
        assert_eq!(numbers, [false, true, true, false]);
    }
}
