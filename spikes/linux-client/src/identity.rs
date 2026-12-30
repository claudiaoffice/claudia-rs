//! What tells the three apps apart.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App {
    Composes,
    Computes,
    Creates,
}

impl App {
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "composes" => Some(Self::Composes),
            "computes" => Some(Self::Computes),
            "creates" => Some(Self::Creates),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Composes => "composes",
            Self::Computes => "computes",
            Self::Creates => "creates",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Composes => "Claudia Composes",
            Self::Computes => "Claudia Computes",
            Self::Creates => "Claudia Creates",
        }
    }

    /// The id a window has on Wayland: the name of the app's .desktop file, by which GNOME finds its icon.
    pub fn window_id(self) -> String {
        format!("de.claudiaoffice.trial.{}", self.name())
    }
}
