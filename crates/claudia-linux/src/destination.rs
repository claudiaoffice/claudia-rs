//! Where a page may go: nowhere but to the core's own address. The documents in it can come from anybody.

/// What becomes of an address the page wants to go to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Destination {
    /// The window's page, or a part of it.
    Page,
    /// The person's browser, or their mail program.
    Elsewhere,
    /// Nothing opens it.
    Nowhere,
}

/// How the page wants to go there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Way {
    /// Whether the person clicked or pressed a key for it.
    pub(crate) by_person: bool,
    /// Whether it asks for a window of its own.
    pub(crate) new_window: bool,
}

/// What becomes of `address`, which the page of the core at `origin` wants to go to. Only what the person asked for leaves
/// claudia, so that no document opens a page by itself.
pub(crate) fn of(address: &str, way: Way, origin: &str) -> Destination {
    let of_page = ["about:", "blob:"].iter().any(|scheme| address.starts_with(scheme));
    let of_core = address
        .strip_prefix(origin)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#']));
    let of_others = ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| address.starts_with(scheme));
    if of_page || of_core {
        // A window of the page's own is not built: `open_window` of contract 2 brings it.
        if way.new_window {
            Destination::Nowhere
        } else {
            Destination::Page
        }
    } else if of_others && way.by_person {
        Destination::Elsewhere
    } else {
        Destination::Nowhere
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: &str = "http://127.0.0.1:8765";
    const CLICK: Way = Way {
        by_person: true,
        new_window: false,
    };
    const BY_ITSELF: Way = Way {
        by_person: false,
        new_window: false,
    };

    /// Must not break: E18.12. The key risk of the page in the window: a document leads it to a page of somebody else, which
    /// then looks like claudia.
    #[test]
    fn must_not_break_the_page_stays_with_its_own_core() {
        for own in ["", "/", "/?app=composes", "?app=composes", "#x", "/api/exports/1"] {
            assert_eq!(
                of(&format!("{ORIGIN}{own}"), BY_ITSELF, ORIGIN),
                Destination::Page,
                "{own}"
            );
        }
        let foreign = [
            "http://127.0.0.1:87650/",
            "http://127.0.0.1:8765.example.org/",
            "http://127.0.0.1:8765@example.org/",
            "http://127.0.0.1:9000/",
            "https://example.org/",
        ];
        for address in foreign {
            assert_eq!(of(address, CLICK, ORIGIN), Destination::Elsewhere, "{address}");
            assert_eq!(of(address, BY_ITSELF, ORIGIN), Destination::Nowhere, "{address}");
        }
    }

    #[test]
    fn a_link_opens_elsewhere_whether_or_not_it_asks_for_a_window() {
        let new_window = Way {
            new_window: true,
            ..CLICK
        };
        for way in [CLICK, new_window] {
            assert_eq!(of("https://example.org/", way, ORIGIN), Destination::Elsewhere);
            assert_eq!(of("mailto:ana@example.org", way, ORIGIN), Destination::Elsewhere);
        }
        assert_eq!(of("http://127.0.0.1:8765/", new_window, ORIGIN), Destination::Nowhere);
    }

    #[test]
    fn nothing_opens_a_file_or_a_program() {
        for address in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,x",
            "ssh://x",
            "",
        ] {
            assert_eq!(of(address, CLICK, ORIGIN), Destination::Nowhere, "{address}");
        }
        assert_eq!(of("about:blank", BY_ITSELF, ORIGIN), Destination::Page);
        assert_eq!(of("blob:http://127.0.0.1:8765/1", BY_ITSELF, ORIGIN), Destination::Page);
    }
}
