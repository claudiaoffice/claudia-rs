//! The few words the client says itself (D3323): while claudia starts, and when something went wrong. Everything else the
//! person reads is the page's.

use claudia_server::Error;

/// What went wrong, as the person is told it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    /// Another claudia holds the folders.
    InUse,
    /// Another program holds this port.
    PortTaken(u16),
    /// A newer claudia wrote what is there.
    Newer,
    /// This file or folder could not be read or written.
    Unreadable(String),
    /// The core ended by itself.
    Ended,
    /// The page's process ended before it showed anything.
    PageBroke,
    /// Something nobody can do much about; the log tells more.
    Other,
}

impl Failure {
    /// Why the core did not start.
    pub(crate) fn of(error: &Error) -> Self {
        match error {
            Error::Locked { .. } | Error::WorkingFolderLocked { .. } => Self::InUse,
            Error::Bind { address, .. } => Self::PortTaken(address.port()),
            Error::NewerFormat { .. } => Self::Newer,
            Error::Io { path, .. } | Error::Corrupt { path, .. } => Self::Unreadable(path.display().to_string()),
            _ => Self::Other,
        }
    }
}

/// The client's words in one language.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Words {
    /// While claudia is starting.
    pub(crate) starting: &'static str,
    /// The button for another try.
    pub(crate) try_again: &'static str,
    /// The page's process ended, and the page is shown anew.
    pub(crate) page_shown_anew: &'static str,
    could_not_start: &'static str,
    has_ended: &'static str,
    in_use: &'static str,
    /// With `{port}`.
    port_taken: &'static str,
    newer: &'static str,
    /// With `{path}`.
    unreadable: &'static str,
    kept_so_far: &'static str,
    page_broke: &'static str,
    other: &'static str,
}

const ENGLISH: Words = Words {
    starting: "Claudia is starting…",
    try_again: "Try Again",
    page_shown_anew: "The page broke down and was opened again. The last words you typed may be missing.",
    could_not_start: "Claudia could not start",
    has_ended: "Claudia has stopped",
    in_use: "Another claudia is using your documents, perhaps one started in a terminal. End that one, then try again.",
    port_taken: "Another program is using port {port}, which claudia needs. End that program, then try again.",
    newer: "A newer version of claudia has worked with your documents. Update claudia, then try again.",
    unreadable: "Claudia can’t read or write “{path}”. Check that it is there and belongs to you, then try again.",
    kept_so_far: "It ended by itself. Your documents are kept. Start it again to go on.",
    page_broke: "The window’s page broke down as it was opened.",
    other: "Something went wrong that claudia did not expect. Your documents are as they were.",
};

const GERMAN: Words = Words {
    starting: "Claudia startet…",
    try_again: "Erneut versuchen",
    page_shown_anew: "Die Seite ist abgestürzt und wurde neu geöffnet. Die zuletzt getippten Wörter können fehlen.",
    could_not_start: "Claudia konnte nicht starten",
    has_ended: "Claudia wurde beendet",
    in_use: "Ein anderes Claudia verwendet Ihre Dokumente, vielleicht eines, das in einem Terminal gestartet wurde. Beenden Sie es und versuchen Sie es erneut.",
    port_taken: "Ein anderes Programm verwendet den Port {port}, den Claudia braucht. Beenden Sie es und versuchen Sie es erneut.",
    newer: "Eine neuere Version von Claudia hat mit Ihren Dokumenten gearbeitet. Aktualisieren Sie Claudia und versuchen Sie es erneut.",
    unreadable: "Claudia kann „{path}“ nicht lesen oder schreiben. Prüfen Sie, ob es vorhanden ist und Ihnen gehört, und versuchen Sie es erneut.",
    kept_so_far: "Es hat sich selbst beendet. Ihre Dokumente sind gesichert. Starten Sie es erneut, um weiterzuarbeiten.",
    page_broke: "Die Seite des Fensters ist beim Öffnen abgestürzt.",
    other: "Etwas ist schiefgegangen, womit Claudia nicht gerechnet hat. Ihre Dokumente sind unverändert.",
};

impl Words {
    /// The words for a person whose system speaks `languages`, the first one they like best, such as `de_AT.UTF-8`.
    pub(crate) fn for_languages(languages: impl IntoIterator<Item = impl AsRef<str>>) -> &'static Self {
        languages
            .into_iter()
            .find_map(|language| match language.as_ref().split(['_', '.', '@']).next() {
                Some("de") => Some(&GERMAN),
                Some("en" | "C") => Some(&ENGLISH),
                _ => None,
            })
            .unwrap_or(&ENGLISH)
    }

    /// The heading and the words that say `failure`.
    pub(crate) fn failure(&self, failure: &Failure) -> (&'static str, String) {
        let start = self.could_not_start;
        match failure {
            Failure::InUse => (start, self.in_use.to_owned()),
            Failure::PortTaken(port) => (start, self.port_taken.replace("{port}", &port.to_string())),
            Failure::Newer => (start, self.newer.to_owned()),
            Failure::Unreadable(path) => (start, self.unreadable.replace("{path}", path)),
            Failure::Ended => (self.has_ended, self.kept_so_far.to_owned()),
            Failure::PageBroke => (start, self.page_broke.to_owned()),
            Failure::Other => (start, self.other.to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_language_claudia_speaks_is_taken() {
        let words = |languages: &[&str]| Words::for_languages(languages).try_again;
        assert_eq!(words(&["de_AT.UTF-8", "en"]), GERMAN.try_again);
        assert_eq!(words(&["fr", "de@euro"]), GERMAN.try_again);
        assert_eq!(words(&["en_GB", "de"]), ENGLISH.try_again);
        assert_eq!(words(&["C", "de"]), ENGLISH.try_again);
        assert_eq!(words(&["fr"]), ENGLISH.try_again);
        assert_eq!(words(&["den"]), ENGLISH.try_again);
    }

    #[test]
    fn what_kept_the_core_from_starting_is_said_so_that_the_person_can_act() {
        let io = || std::io::Error::other("x");
        let address = std::net::SocketAddr::from(([127, 0, 0, 1], 8765));
        let told = [
            (Error::Locked { path: "d".into() }, Failure::InUse, "Another claudia"),
            (
                Error::WorkingFolderLocked { path: "d".into() },
                Failure::InUse,
                "Another claudia",
            ),
            (
                Error::Bind { address, source: io() },
                Failure::PortTaken(8765),
                "port 8765",
            ),
            (
                Error::NewerFormat {
                    path: "d".into(),
                    found: 2,
                },
                Failure::Newer,
                "Update claudia",
            ),
            (
                Error::Io {
                    path: "d/x".into(),
                    source: io(),
                },
                Failure::Unreadable("d/x".into()),
                "“d/x”",
            ),
            (
                Error::Corrupt {
                    path: "d/x".into(),
                    reason: "y".into(),
                },
                Failure::Unreadable("d/x".into()),
                "“d/x”",
            ),
            (Error::NoDataFolder, Failure::Other, "did not expect"),
        ];
        for (error, failure, words) in told {
            assert_eq!(Failure::of(&error), failure);
            let (heading, said) = ENGLISH.failure(&failure);
            assert_eq!(heading, "Claudia could not start");
            assert!(said.contains(words), "{said}");
        }
    }

    #[test]
    fn every_failure_is_said_in_both_languages_with_nothing_left_to_fill_in() {
        let failures = [
            Failure::InUse,
            Failure::PortTaken(1),
            Failure::Newer,
            Failure::Unreadable("d".into()),
            Failure::Ended,
            Failure::PageBroke,
            Failure::Other,
        ];
        for failure in failures {
            let [(english, more), (german, mehr)] = [&ENGLISH, &GERMAN].map(|words| words.failure(&failure));
            assert_ne!(english, german);
            assert_ne!(more, mehr);
            assert!(!format!("{more}{mehr}").contains(['{', '}']), "{more} {mehr}");
        }
        assert_eq!(ENGLISH.failure(&Failure::Ended).0, "Claudia has stopped");
    }
}
