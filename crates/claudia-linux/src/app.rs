//! The three apps as GNOME tells them apart: a window belongs to one for as long as it is open (D3324).

use clap::ValueEnum;

/// An app of claudia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum App {
    /// Texts.
    Composes,
    /// Tables.
    Computes,
    /// Slides.
    Creates,
}

impl App {
    /// Its name in the web UI's addresses.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Composes => "composes",
            Self::Computes => "computes",
            Self::Creates => "creates",
        }
    }

    /// What its window is called while no document is open.
    pub(crate) const fn title(self) -> &'static str {
        match self {
            Self::Composes => "Claudia Composes",
            Self::Computes => "Claudia Computes",
            Self::Creates => "Claudia Creates",
        }
    }

    /// The id its windows have on Wayland: the name of its `.desktop` file, by which GNOME finds its icon.
    pub(crate) const fn window_id(self) -> &'static str {
        match self {
            Self::Composes => "de.claudiaoffice.composes",
            Self::Computes => "de.claudiaoffice.computes",
            Self::Creates => "de.claudiaoffice.creates",
        }
    }

    /// Its front page at the core's `origin`.
    pub(crate) fn front_page(self, origin: &str) -> String {
        format!("{origin}/?app={}", self.name())
    }

    /// The title of its window, whose page is called `page`: that names the document, and no app while there is none.
    pub(crate) fn window_title(self, page: Option<&str>) -> &str {
        match page {
            None | Some("" | "Claudia") => self.title(),
            Some(title) => title,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [App; 3] = [App::Composes, App::Computes, App::Creates];

    #[test]
    fn each_app_has_an_id_and_a_front_page_of_its_own() {
        for app in ALL {
            assert_eq!(app.window_id(), format!("de.claudiaoffice.{}", app.name()));
            assert_eq!(app.front_page("http://d"), format!("http://d/?app={}", app.name()));
            assert!(app.title().to_lowercase().ends_with(app.name()));
        }
        assert_eq!(ALL.map(App::name), ["composes", "computes", "creates"]);
    }

    #[test]
    fn a_window_is_called_as_its_document_and_else_as_its_app() {
        let title = |page| App::Composes.window_title(page).to_owned();
        assert_eq!(title(Some("Thesis – Claudia Composes")), "Thesis – Claudia Composes");
        for nameless in [None, Some(""), Some("Claudia")] {
            assert_eq!(title(nameless), "Claudia Composes");
        }
    }

    /// GNOME finds a window's icon and name through the `.desktop` file called as its id.
    #[test]
    fn the_desktop_file_of_composes_is_the_one_of_its_windows() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("desktop");
        let id = App::Composes.window_id();
        let entry = std::fs::read_to_string(folder.join(format!("{id}.desktop"))).unwrap();
        assert!(entry.contains(&format!("\nIcon={id}\n")), "{entry}");
        assert!(entry.contains("\nExec=claudia-linux --app composes\n"), "{entry}");
        assert!(folder.join(format!("{id}.svg")).is_file());
    }
}
