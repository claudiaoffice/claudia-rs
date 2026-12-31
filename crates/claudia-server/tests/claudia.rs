//! The binary `claudia`, started as a person starts it.

mod common;

use std::io::{BufRead, BufReader};
#[cfg(unix)]
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};

use claudia_server::connection::wire::DeviceId;
use claudia_server::places::Places;
use common::Scratch;

/// `claudia` on the data folder `data`, at `port`.
fn claudia(data: &std::path::Path, port: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_claudia"));
    command
        .arg("--data")
        .arg(data)
        .args(["--port", port, "--listen", "127.0.0.1:0"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    command
}

/// A running program, killed when dropped.
struct Running(Child);

impl Running {
    /// Stops the program as Ctrl-C does and says how it ended. Unix only: Windows cannot send another program a
    /// Ctrl-C; a unit test of `program` covers the stop there.
    #[cfg(unix)]
    #[expect(
        clippy::unwrap_used,
        reason = "a helper of the tests, where a panic is the failure wanted"
    )]
    fn interrupt(mut self) -> std::process::ExitStatus {
        Command::new("kill")
            .args(["-INT", &self.0.id().to_string()])
            .status()
            .unwrap();
        self.0.wait().unwrap()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn claudia_says_where_it_listens_and_a_second_one_on_its_data_folder_is_refused() {
    let scratch = Scratch::new("claudia-twice");
    let mut first = Running(claudia(scratch.path(), "0").spawn().unwrap());
    let mut lines = BufReader::new(first.0.stderr.take().unwrap()).lines();
    let listening = lines.next().unwrap().unwrap();
    assert!(
        listening.contains("listening") && listening.contains("127.0.0.1:"),
        "{listening}"
    );
    // The browser's first, then the other devices' (D3160).
    let for_devices = lines.next().unwrap().unwrap();
    assert!(
        for_devices.contains("listening for devices") && for_devices.contains("127.0.0.1:"),
        "{for_devices}"
    );

    let second = claudia(scratch.path(), "0").output().unwrap();
    assert!(!second.status.success());
    let said = String::from_utf8(second.stderr).unwrap();
    assert!(said.contains("another claudia program uses this data folder"), "{said}");
    #[cfg(unix)]
    assert!(first.interrupt().success());
}

/// The seed `greeting` (Taiga #1049) in `data`, under its document id, the dot of its creating step (D3161).
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a panic is the failure wanted"
)]
fn seed_greeting(data: &std::path::Path) {
    let folder = data.join("Claudia");
    std::fs::create_dir_all(&folder).unwrap();
    let seed = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/documents/greeting");
    std::fs::copy(seed.join("document.jsonl"), folder.join("Greeting.claudia")).unwrap();
}

/// The id of the seed "greeting", as a log says it.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a panic is the failure wanted"
)]
fn greeting_id() -> String {
    let seeds = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/documents");
    std::fs::read_to_string(seeds.join("ID")).unwrap().trim_end().to_owned()
}

/// Each line `running` logs, from a thread of its own, so that a test can wait for one with a timeout.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a panic is the failure wanted"
)]
fn log_lines(running: &mut Running) -> std::sync::mpsc::Receiver<String> {
    let (lines, read) = std::sync::mpsc::channel();
    let stderr = running.0.stderr.take().unwrap();
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if lines.send(line).is_err() {
                return;
            }
        }
    });
    read
}

/// The first line of `lines` that holds `text`, within ten seconds; `None` when none does.
fn said(lines: &std::sync::mpsc::Receiver<String>, text: &str) -> Option<String> {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while let Some(left) = until.checked_duration_since(std::time::Instant::now()) {
        let line = lines.recv_timeout(left).ok()?;
        if line.contains(text) {
            return Some(line);
        }
    }
    None
}

/// Taiga #1059: when two places keep a connection, each says so, with the document and the other's address.
#[test]
fn two_claudias_say_when_they_connect() {
    let (ana, ben) = (Scratch::new("claudia-ana"), Scratch::new("claudia-ben"));
    seed_greeting(ana.path());
    seed_greeting(ben.path());
    let id_of = |data: &Scratch| Places::open(data.path()).unwrap().this_device().id;
    let (anas, bens) = (id_of(&ana), id_of(&ben));
    let knows = |data: &Scratch, id: DeviceId, address: &str| {
        let device =
            id.0.iter()
                .fold(String::new(), |digits, byte| format!("{digits}{byte:02x}"));
        let place = format!("format = 1\n[[places]]\ndevice = \"{device}\"\nname = \"\"\n{address}");
        std::fs::write(data.path().join("places.toml"), place).unwrap();
    };
    knows(&ana, bens, "");
    let mut listening = Running(claudia(ana.path(), "0").spawn().unwrap());
    let ana_says = log_lines(&mut listening);
    let for_devices = said(&ana_says, "listening for devices").unwrap();
    let address = for_devices.rsplit("address=").next().unwrap().trim().to_owned();
    knows(&ben, anas, &format!("address = \"{address}\"\n"));
    let mut dialling = Running(claudia(ben.path(), "0").spawn().unwrap());
    let ben_says = log_lines(&mut dialling);
    let dialled = said(&ben_says, "connected to another device").expect("the dialler says it connected");
    assert!(dialled.contains(&format!("address={address}")), "{dialled}");
    assert!(dialled.contains(&format!("document={}", greeting_id())), "{dialled}");
    let answered = said(&ana_says, "connected to another device").expect("the listener says it connected");
    assert!(answered.contains(&format!("document={}", greeting_id())), "{answered}");
    assert!(answered.contains("address=127.0.0.1:"), "{answered}");
}

#[test]
fn claudia_says_when_its_port_is_taken() {
    let scratch = Scratch::new("claudia-port");
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    let output = claudia(scratch.path(), &port).output().unwrap();
    assert!(!output.status.success());
    let said = String::from_utf8(output.stderr).unwrap();
    assert!(said.contains(&format!("cannot serve at 127.0.0.1:{port}")), "{said}");
}

/// E18.2: a person starts `claudia` with no flags; here only the ports are given, so that tests can run side by side. Its
/// data folder is the system's place for a program's data, which this test points into its own folder.
#[test]
fn claudia_keeps_its_data_in_the_systems_place_when_none_is_given() {
    let scratch = Scratch::new("claudia-default-data");
    // Windows says where a person's documents are whatever the environment says: this test must not make a folder there.
    if cfg!(windows) {
        let data = scratch.path().join("roaming").join("claudia");
        std::fs::create_dir_all(&data).unwrap();
        let text = format!(
            "format = 1\nworking_folder = '{}'\n",
            scratch.path().join("Claudia").display()
        );
        std::fs::write(data.join("settings.toml"), text).unwrap();
    }
    let mut running = Running(
        Command::new(env!("CARGO_BIN_EXE_claudia"))
            .args(["--port", "0", "--listen", "127.0.0.1:0"])
            .env("HOME", scratch.path())
            .env("XDG_DATA_HOME", scratch.path().join("share"))
            .env("XDG_CONFIG_HOME", scratch.path().join("config"))
            .env("APPDATA", scratch.path().join("roaming"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let says = log_lines(&mut running);
    let keeping = said(&says, "keeping the documents").unwrap();
    assert!(keeping.contains(&scratch.path().display().to_string()), "{keeping}");
    let data = if cfg!(windows) {
        scratch.path().join("roaming").join("claudia")
    } else if cfg!(target_os = "macos") {
        scratch.path().join("Library/Application Support/claudia")
    } else {
        scratch.path().join("share").join("claudia")
    };
    assert!(data.join("settings.toml").is_file());
    let working = if cfg!(windows) { "Claudia" } else { "Documents/Claudia" };
    assert!(scratch.path().join(working).is_dir());
}

/// With `--until-input-closes`, the program stops cleanly once its standard input closes, on every system: the stop a
/// program that started it can give it on Windows too (Taiga #1057, the device harness).
#[test]
fn claudia_stops_cleanly_once_its_input_closes() {
    let scratch = Scratch::new("claudia-input");
    let mut running = Running(
        claudia(scratch.path(), "0")
            .arg("--until-input-closes")
            .stdin(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let says = log_lines(&mut running);
    said(&says, "listening for devices").unwrap();
    drop(running.0.stdin.take());
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let ended = loop {
        if let Some(status) = running.0.try_wait().unwrap() {
            break status;
        }
        assert!(
            std::time::Instant::now() < until,
            "claudia still runs with its input closed"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert!(ended.success(), "{ended}");
}

/// What an older claudia says first, in the clear: claudia tells it its version.
#[cfg(unix)]
const OLDER: &[u8] = b"claudia\0\0\0\0\x02";

/// `claudia` on `data`, started with the limits on open files the shell sets with `limits`.
#[cfg(unix)]
fn claudia_with_files(data: &std::path::Path, limits: &str) -> Command {
    let program = claudia(data, "0");
    let mut command = Command::new("sh");
    command.arg("-c").arg(format!("{limits}; exec \"$0\" \"$@\""));
    command.arg(program.get_program()).args(program.get_args());
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    command
}

/// macOS often starts a program with 256: claudia asks for more, and then takes all the connections it is set to.
#[cfg(unix)]
#[test]
fn claudia_started_with_few_open_files_asks_for_more() {
    let scratch = Scratch::new("claudia-files");
    let mut running = Running(
        claudia_with_files(scratch.path(), "ulimit -n 1024; ulimit -Sn 256")
            .spawn()
            .unwrap(),
    );
    let lines = log_lines(&mut running);
    let devices = said(&lines, "listening for devices").unwrap();
    let mut device = std::net::TcpStream::connect(devices.rsplit("address=").next().unwrap().trim()).unwrap();
    // Once it answers, it has said how many connections it takes. It answers an older claudia at once.
    device.write_all(OLDER).unwrap();
    device.read_exact(&mut [0; 4]).unwrap();
    #[cfg(target_os = "linux")]
    {
        let limits = std::fs::read_to_string(format!("/proc/{}/limits", running.0.id())).unwrap();
        let files = limits.lines().find(|line| line.starts_with("Max open files")).unwrap();
        let soft: u64 = files.split_whitespace().nth(3).unwrap().parse().unwrap();
        assert!(soft > 256, "{files}");
    }
    let says: Vec<_> = lines.try_iter().collect();
    assert!(!says.iter().any(|line| line.contains("few open files")), "{says:?}");
}

/// Must not break: E18.14. The key risk of a limit on open files: once it is reached, claudia never takes a connection again,
/// or fills the log.
#[cfg(unix)]
#[test]
fn must_not_break_claudia_takes_connections_again_after_it_had_no_open_file_left() {
    use std::net::TcpStream;
    use std::time::Duration;
    let scratch = Scratch::new("claudia-no-files");
    let mut running = Running(claudia_with_files(scratch.path(), "ulimit -n 64").spawn().unwrap());
    let says = log_lines(&mut running);
    let address = |line: String| line.rsplit("address=").next().unwrap().trim().to_owned();
    let pages = address(said(&says, "listening").unwrap());
    let devices = address(said(&says, "listening for devices").unwrap());
    let fewer = said(&says, "few open files").unwrap();
    assert!(fewer.contains("open=32"), "half of them: {fewer}");
    let answers = || {
        let mut device = TcpStream::connect(&devices).unwrap();
        device.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
        device.write_all(OLDER).is_ok() && device.read_exact(&mut [0; 4]).is_ok()
    };
    assert!(answers());
    let open: Vec<_> = (0..80).map(|_| TcpStream::connect(&pages).unwrap()).collect();
    let until = std::time::Instant::now() + Duration::from_secs(10);
    while answers() {
        assert!(std::time::Instant::now() < until, "there are files left");
    }
    assert!(said(&says, "could not be taken").is_some());
    std::thread::sleep(Duration::from_millis(2_500));
    drop(open);
    let until = std::time::Instant::now() + Duration::from_secs(10);
    while !answers() {
        assert!(std::time::Instant::now() < until, "it never takes one again");
    }
    let more = says
        .try_iter()
        .filter(|line| line.contains("could not be taken"))
        .count();
    assert_eq!(more, 0, "said once a minute");
}
