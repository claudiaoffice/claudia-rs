//! The name of a document's file, from the name the person gave the document (D3221): one that every system accepts, so
//! that a working folder can move between them.

/// What a claudia file's name ends in.
const ENDING: &str = ".claudia";

/// The file name of a document that has no name a file could have.
const UNTITLED: &str = "Untitled";

/// How many bytes of a document's name its file's name keeps, at most: with a number, the ending and a temporary
/// file's `.tmp` after it, it stays below the 143 bytes that encrypted home folders on Linux allow; others allow 255.
const LONGEST: usize = 110;

/// The names Windows keeps for devices, whatever comes after a dot in them; `COM` and `LPT` with a digit are too.
const DEVICES: [&str; 6] = ["con", "prn", "aux", "nul", "conin$", "conout$"];

/// The file name of a document called `name`, the `number`th of that name in its folder: `Thesis.claudia`, then
/// `Thesis 2.claudia`.
pub(super) fn numbered(name: &str, number: u32) -> String {
    let stem = stem(name);
    if number == 1 {
        format!("{stem}{ENDING}")
    } else {
        format!("{stem} {number}{ENDING}")
    }
}

/// `file_name`, a claudia file's own, as the `number`th of that name in a folder it is moved to: as it is, then with the
/// number before its ending.
pub(super) fn renumbered(file_name: &str, number: u32) -> String {
    let (stem, ending) = file_name.rsplit_once('.').unwrap_or((file_name, ""));
    if number == 1 {
        file_name.to_owned()
    } else {
        format!("{stem} {number}.{ending}")
    }
}

/// Whether `file_name` is a claudia file's: it has the ending, in any capitals, with something before it. A hidden file
/// is none, such as the `._Thesis.claudia` that macOS leaves beside a file on a drive of another system.
pub(super) fn is_claudia_file(file_name: &str) -> bool {
    let lower = file_name.to_lowercase();
    !lower.starts_with('.') && lower.ends_with(ENDING)
}

/// `file_name` as names are compared: two that differ in capitals only are one, as on Windows and macOS.
pub(super) fn compared(file_name: &str) -> String {
    file_name.to_lowercase()
}

/// `name` as every system accepts it before the ending.
fn stem(name: &str) -> String {
    let accepted: String = name
        .chars()
        .map(|character| if is_refused(character) { '-' } else { character })
        .collect();
    let kept = trimmed(cut(trimmed(&accepted)));
    if kept.is_empty() {
        return UNTITLED.to_owned();
    }
    if is_a_device(kept) {
        return format!("_{kept}");
    }
    kept.to_owned()
}

/// Whether some system refuses `character` in a file's name.
fn is_refused(character: char) -> bool {
    character.is_control() || matches!(character, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
}

/// `name` without the dots and white space around it: Windows drops them at the end, and a dot in front hides the file.
fn trimmed(name: &str) -> &str {
    name.trim_matches(|character: char| character == '.' || character.is_whitespace())
}

/// The first [`LONGEST`] bytes of `name`, no character cut in two.
fn cut(name: &str) -> &str {
    &name[..name.floor_char_boundary(LONGEST)]
}

/// Whether Windows takes a file called `name` for one of its devices.
fn is_a_device(name: &str) -> bool {
    let lower = name.to_lowercase();
    let before_dot = lower.split('.').next().unwrap_or_default().trim_end();
    let numbered = before_dot
        .strip_prefix("com")
        .or_else(|| before_dot.strip_prefix("lpt"))
        .is_some_and(|rest| {
            let mut rest = rest.chars();
            matches!(rest.next(), Some('0'..='9' | '¹' | '²' | '³')) && rest.next().is_none()
        });
    numbered || DEVICES.contains(&before_dot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_gives_its_file_its_name() {
        for (name, file_name) in [
            ("Thesis", "Thesis.claudia"),
            ("Grüße an Ömer 2026", "Grüße an Ömer 2026.claudia"),
            ("v1.2", "v1.2.claudia"),
            ("a/b\\c:d*e?f\"g<h>i|j\tk\0l", "a-b-c-d-e-f-g-h-i-j-k-l.claudia"),
            ("  .hidden. ", "hidden.claudia"),
            ("../../etc/passwd", "-..-etc-passwd.claudia"),
            ("", "Untitled.claudia"),
            (" .. ", "Untitled.claudia"),
            ("con", "_con.claudia"),
            ("NUL.txt", "_NUL.txt.claudia"),
            ("Com1", "_Com1.claudia"),
            ("lpt³", "_lpt³.claudia"),
            ("COM", "COM.claudia"),
            ("com10", "com10.claudia"),
            ("Comet", "Comet.claudia"),
            ("Console", "Console.claudia"),
        ] {
            assert_eq!(numbered(name, 1), file_name, "{name:?}");
        }
    }

    #[test]
    fn a_second_document_of_a_name_is_numbered() {
        assert_eq!(numbered("Thesis", 2), "Thesis 2.claudia");
        assert_eq!(numbered("", 13), "Untitled 13.claudia");
    }

    #[test]
    fn a_file_moved_keeps_its_name_or_is_numbered_before_its_ending() {
        assert_eq!(renumbered("Thesis v1.2.CLAUDIA", 1), "Thesis v1.2.CLAUDIA");
        assert_eq!(renumbered("Thesis v1.2.CLAUDIA", 3), "Thesis v1.2 3.CLAUDIA");
    }

    #[test]
    fn a_long_name_is_cut_between_characters() {
        assert_eq!(numbered(&"a".repeat(500), 1), format!("{}.claudia", "a".repeat(110)));
        // Three bytes each: the 37th would end past the limit.
        assert_eq!(numbered(&"語".repeat(50), 1), format!("{}.claudia", "語".repeat(36)));
        // Cut right after a space, which is not kept.
        let spaced = format!("{} b", "a".repeat(109));
        assert_eq!(numbered(&spaced, 1), format!("{}.claudia", "a".repeat(109)));
    }

    #[test]
    fn a_claudia_file_is_known_by_its_ending() {
        for name in ["Thesis.claudia", "THESIS.CLAUDIA", "v1.2.claudia"] {
            assert!(is_claudia_file(name), "{name}");
        }
        for name in [
            "Thesis.claudia.tmp",
            ".claudia-lock",
            ".claudia",
            "._Thesis.claudia",
            "claudia",
            "Thesis",
        ] {
            assert!(!is_claudia_file(name), "{name}");
        }
    }
}
