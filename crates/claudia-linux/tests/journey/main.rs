//! The program itself in a Wayland session, steered by the driver that comes with `WebKit`: the scenarios of
//! `doc/specs/e18-12/linux-client.feature` that are built.
//!
//! They need a Wayland display, `dbus-run-session`, `WebKitWebDriver` and the web build, which not every computer has, so
//! `cargo xtask gate` leaves them out as ignored. CI runs them in a job of their own, where they fail without those:
//!
//! ```text
//! cargo test -p claudia-linux --test journey -- --ignored
//! ```
#![cfg(target_os = "linux")]

#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]
mod driver;

use claudia_server::program::{CommandLine, RunningProgram};
use driver::{Client, Folder};

const PASSWORD: &str = "Thesis-2027";

/// Creates "Thesis" as Ana on the front page, and is in its text.
fn create_thesis(client: &Client) {
    client.type_into("input[name=document]", "Thesis");
    client.type_into("input[name=user]", "Ana");
    client.type_into("input[name=password]", PASSWORD);
    client.click_button("Create document");
    client.wait_until("the text is there", |client| client.shows("[data-testid=text]", ""));
}

/// Must not break: E18.12. The key risk of the desktop client: what Ana writes in its window is not there the next time.
#[test]
#[ignore = "needs a Wayland display and WebKit's driver"]
fn must_not_break_what_ana_wrote_in_her_window_is_there_again() {
    let folder = Folder::new("wrote");
    let client = Client::start(&folder);
    create_thesis(&client);
    assert_eq!(client.title(), "Thesis – Claudia Composes");
    client.type_into("[data-testid=text]", "Grüße, élève");
    client.wait_until("the text is shown", |client| {
        client.shows("[data-testid=text]", "Grüße, élève")
    });
    client.type_into("[data-testid=text]", " the end");
    // At once: nothing waits for the words to be kept.
    client.end();

    let client = Client::start(&folder);
    // Not from the documents opened before: `WebKit` gives a page that is steered a memory of its own, which ends with it.
    client.wait_until("Thesis is in the list", |client| {
        client.shows("[data-testid=server-documents] li", "Thesis")
    });
    client.click("[data-testid=server-documents] li .doc");
    client.type_into("input[name=user]", "Ana");
    client.type_into("input[name=password]", PASSWORD);
    client.click_button("Open");
    client.wait_until("the text is there again", |client| {
        client.shows("[data-testid=text]", "Grüße, élève the end")
    });
    client.end();
}

/// A second start opens its window in the claudia that runs, and ends; the first window stays as it was.
#[test]
#[ignore = "needs a Wayland display and WebKit's driver"]
fn a_second_start_hands_over_to_the_first() {
    let folder = Folder::new("second");
    let client = Client::start(&folder);
    create_thesis(&client);
    let second = client.start_again(&["--app", "composes"]);
    assert!(second.status.success(), "{second:?}");
    let wrong = client.start_again(&["--app", "draws"]);
    assert_eq!(wrong.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("composes"), "{wrong:?}");
    assert_eq!(client.title(), "Thesis – Claudia Composes");
    assert_eq!(client.programs(), 1);
    client.end();
}

/// The claudia in the terminal goes on, and the desktop client stays to say so.
#[test]
#[ignore = "needs a Wayland display and WebKit's driver"]
fn beside_another_claudia_it_says_so_and_leaves_that_one_alone() {
    let folder = Folder::new("beside");
    let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let line = CommandLine {
        data: Some(folder.path().to_path_buf()),
        port: 0,
        listen: "127.0.0.1:0".parse().ok(),
        web: None,
        debug: false,
        debug_clock_offset: 0,
        until_input_closes: false,
    };
    let other = runtime.block_on(RunningProgram::start(line)).unwrap();
    let said = driver::said_beside(&folder);
    assert!(said.contains("another claudia program uses this data folder"), "{said}");
    assert!(std::net::TcpStream::connect(other.address()).is_ok());
}
