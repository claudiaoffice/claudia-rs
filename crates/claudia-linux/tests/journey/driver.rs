//! The program as a test steers it: over `WebDriver`, the protocol of `WebKitWebDriver`, in plain HTTP.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// The program under test.
const PROGRAM: &str = env!("CARGO_BIN_EXE_claudia-linux");
/// Says where the driver is, when it is not on the path.
const DRIVER: &str = "CLAUDIA_WEBKIT_DRIVER";
/// How long anything may take, on a busy computer too.
const LONGEST: Duration = Duration::from_secs(20);
/// The data folder of one test, and the port its pages belong to.
pub(crate) struct Folder {
    path: PathBuf,
    port: u16,
}

impl Folder {
    pub(crate) fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("claudia-linux-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self {
            path,
            port: free_port(),
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    fn arguments(&self) -> Vec<String> {
        let data = self.path.to_string_lossy().into_owned();
        let port = self.port.to_string();
        ["--data", &data, "--port", &port, "--listen", "127.0.0.1:0"]
            .map(str::to_owned)
            .into()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .unwrap()
        .port()
}

/// A program of its own session bus, started by the driver, with its first window.
pub(crate) struct Client {
    driver: Child,
    port: u16,
    session: String,
    arguments: Vec<String>,
}

impl Client {
    pub(crate) fn start(folder: &Folder) -> Self {
        let port = free_port();
        let driver = std::env::var(DRIVER).unwrap_or_else(|_| "WebKitWebDriver".to_owned());
        let driver = Command::new("dbus-run-session")
            .args(["--", &driver, &format!("--port={port}")])
            .env("CLAUDIA_AUTOMATION", "1")
            // The desktop's portals are not what is tested, and take seconds to start on a new session bus.
            .env("GDK_DEBUG", "no-portals")
            .spawn()
            .expect("dbus-run-session is there");
        let mut client = Self {
            driver,
            port,
            session: String::new(),
            arguments: folder.arguments(),
        };
        let deadline = Instant::now() + LONGEST;
        while TcpStream::connect(("127.0.0.1", port)).is_err() {
            assert!(
                Instant::now() < deadline,
                "the driver does not listen: is WebKitWebDriver installed?"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        let options = json!({ "binary": PROGRAM, "args": client.arguments });
        let wanted = json!({ "capabilities": { "alwaysMatch": { "webkitgtk:browserOptions": options } } });
        let session = client.ask("POST", "/session", Some(&wanted));
        session["sessionId"]
            .as_str()
            .expect("a session")
            .clone_into(&mut client.session);
        client.wait_until("the front page is there", |client| {
            client.shows("main", "Write together.")
        });
        client
    }

    /// The title of the page, which is the window's.
    pub(crate) fn title(&self) -> String {
        self.told("GET", "title", None).as_str().unwrap_or_default().to_owned()
    }

    /// Whether an element that `selector` finds holds `words`. Read by script: the driver leaves out words that are cut off
    /// on the screen, as a long name is in a list.
    pub(crate) fn shows(&self, selector: &str, words: &str) -> bool {
        let script = "const [selector, words] = arguments;
            return [...document.querySelectorAll(selector)].some((each) => each.textContent.includes(words))";
        self.run(script, &[selector, words]) == true
    }

    /// Puts `text` where the caret is in what `selector` finds. As script does it: in GTK 4 `WebKit` doesn't let its driver
    /// press keys or click.
    pub(crate) fn type_into(&self, selector: &str, text: &str) {
        self.act(
            selector,
            text,
            "element.focus(); return document.execCommand('insertText', false, words)",
        );
    }

    /// Clicks the first element that `selector` finds.
    pub(crate) fn click(&self, selector: &str) {
        self.act(selector, "", "element.click(); return true");
    }

    /// Clicks the button that says `words` and nothing else.
    pub(crate) fn click_button(&self, words: &str) {
        let script =
            "const button = [...element.querySelectorAll('button')].find((each) => each.innerText.trim() === words);
            button?.click(); return !!button";
        self.act("main", words, script);
    }

    /// Runs `script` on the `element` that `selector` finds, with `words`; it returns whether it could.
    fn act(&self, selector: &str, words: &str, script: &str) {
        self.wait_until(selector, |client| client.shows(selector, ""));
        let script =
            format!("const [selector, words] = arguments; const element = document.querySelector(selector); {script}");
        assert_eq!(self.run(&script, &[selector, words]), true, "{selector} {words}");
    }

    fn run(&self, script: &str, arguments: &[&str]) -> Value {
        let body = json!({ "script": script, "args": arguments });
        self.told("POST", "execute/sync", Some(&body))
    }

    pub(crate) fn wait_until(&self, what: &str, holds: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + LONGEST;
        while !holds(self) {
            if Instant::now() > deadline {
                let page = self.run("return document.body.textContent", &[]);
                panic!("not in time: {what}; the page shows: {page:#?}");
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Starts the program once more, in the same session of the desktop.
    pub(crate) fn start_again(&self, more: &[&str]) -> Output {
        let environment = std::fs::read(format!("/proc/{}/environ", self.pids()[0])).unwrap();
        let bus = environment
            .split(|&byte| byte == 0)
            .find_map(|variable| variable.strip_prefix(b"DBUS_SESSION_BUS_ADDRESS="))
            .expect("a session bus");
        Command::new(PROGRAM)
            .args(more)
            .env("DBUS_SESSION_BUS_ADDRESS", String::from_utf8_lossy(bus).as_ref())
            .output()
            .unwrap()
    }

    /// How many programs run on this test's folder.
    pub(crate) fn programs(&self) -> usize {
        self.pids().len()
    }

    /// Ends the program as the end of the desktop session does, and waits until it is gone.
    pub(crate) fn end(self) {
        let pids = self.pids();
        assert_eq!(pids.len(), 1);
        let asked = Command::new("kill").args(["-TERM", &pids[0]]).status();
        assert!(asked.is_ok_and(|status| status.success()));
        self.wait_until("the program has ended", |client| client.programs() == 0);
    }

    fn pids(&self) -> Vec<String> {
        let data = &self.arguments[1];
        let processes = std::fs::read_dir("/proc").unwrap().flatten();
        processes
            .filter(|process| {
                let line = std::fs::read(process.path().join("cmdline")).unwrap_or_default();
                let words: Vec<&[u8]> = line.split(|&byte| byte == 0).collect();
                words[0] == PROGRAM.as_bytes() && words.contains(&data.as_bytes())
            })
            .map(|process| process.file_name().to_string_lossy().into_owned())
            .collect()
    }

    fn told(&self, method: &str, path: &str, body: Option<&Value>) -> Value {
        self.ask(method, &format!("/session/{}/{path}", self.session), body)
    }

    /// What the driver answers: a value. A refusal fails the test.
    fn ask(&self, method: &str, path: &str, body: Option<&Value>) -> Value {
        let body = body.map_or_default(ToString::to_string);
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream.set_read_timeout(Some(LONGEST)).unwrap();
        let head = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n");
        write!(stream, "{head}Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut answer = BufReader::new(stream);
        let mut length = 0;
        loop {
            let mut line = String::new();
            answer.read_line(&mut line).unwrap();
            if let Some(told) = line.to_lowercase().strip_prefix("content-length:") {
                length = told.trim().parse().unwrap();
            }
            if line.trim().is_empty() {
                break;
            }
        }
        let mut answered = vec![0; length];
        answer.read_exact(&mut answered).unwrap();
        let told: Value = serde_json::from_slice(&answered).unwrap();
        assert!(told["value"]["error"].is_null(), "{method} {path} {body}: {told}");
        told["value"].clone()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        for pid in self.pids() {
            let _ = Command::new("kill").args(["-KILL", &pid]).status();
        }
        // The driver is a child of `dbus-run-session`, which ends with it.
        let _ = Command::new("pkill")
            .args(["-P", &self.driver.id().to_string()])
            .status();
        let _ = self.driver.wait();
    }
}

/// What a program says in its log that starts on `folder` while another claudia uses it. It goes on, and is ended here.
pub(crate) fn said_beside(folder: &Folder) -> String {
    let mut program = Command::new("dbus-run-session")
        .args(["--", PROGRAM])
        .args(folder.arguments())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let lines = BufReader::new(program.stderr.take().unwrap()).lines();
    let said = lines
        .map_while(Result::ok)
        .find(|line| line.contains("could not start"));
    std::thread::sleep(Duration::from_millis(500));
    assert!(program.try_wait().unwrap().is_none(), "its window stays open");
    let _ = Command::new("pkill").args(["-P", &program.id().to_string()]).status();
    let _ = program.wait();
    said.unwrap_or_default()
}
