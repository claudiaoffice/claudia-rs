//! The command line of `claudia-linux`.

use std::net::SocketAddr;
use std::path::PathBuf;

use clap::Parser;
use claudia_server::program;

use crate::app::App;

/// What `claudia-linux` is started with. A second start hands it to the claudia that runs, which takes the app and nothing
/// else.
/// No `Debug`: the folders in it may name a person, and must reach no log (coding standards §6).
#[derive(Clone, Parser)]
#[command(name = "claudia-linux", about = "claudia as programs of the GNOME desktop")]
pub struct CommandLine {
    /// The app to open a window of.
    #[arg(long, value_enum, default_value_t = App::Composes)]
    pub(crate) app: App,
    /// The data folder, as for `claudia`.
    #[arg(long, value_name = "FOLDER")]
    data: Option<PathBuf>,
    /// The port on 127.0.0.1 for the windows' pages, as for `claudia`. What the pages keep belongs to it.
    #[arg(long, default_value_t = 8765)]
    port: u16,
    /// The address other devices connect to, as for `claudia`.
    #[arg(long, value_name = "ADDRESS")]
    listen: Option<SocketAddr>,
    /// The folder of the web build, as for `claudia`.
    #[arg(long, value_name = "FOLDER")]
    web: Option<PathBuf>,
}

impl CommandLine {
    /// The command line of the core.
    pub(crate) fn core(&self) -> program::CommandLine {
        program::CommandLine {
            data: self.data.clone(),
            port: self.port,
            listen: self.listen,
            web: self.web.clone().or_else(program::web_build),
            debug: false,
            debug_clock_offset: 0,
            until_input_closes: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_opens_composes_on_the_documents_of_claudia_unless_told_otherwise() {
        let line = CommandLine::parse_from(["claudia-linux"]);
        assert_eq!(line.app, App::Composes);
        let core = line.core();
        assert_eq!(
            (core.data, core.port, core.listen, core.debug),
            (None, 8765, None, false)
        );
    }

    #[test]
    fn what_it_is_told_reaches_the_core() {
        let told = [
            "claudia-linux",
            "--app",
            "creates",
            "--data",
            "d",
            "--port",
            "9",
            "--listen",
            "127.0.0.1:7",
            "--web",
            "w",
        ];
        let line = CommandLine::parse_from(told);
        assert_eq!(line.app, App::Creates);
        let core = line.core();
        assert_eq!((core.data, core.port), (Some("d".into()), 9));
        assert_eq!((core.listen, core.web), ("127.0.0.1:7".parse().ok(), Some("w".into())));
    }

    #[test]
    fn an_app_that_is_none_is_refused() {
        assert!(CommandLine::try_parse_from(["claudia-linux", "--app", "draws"]).is_err());
    }
}
