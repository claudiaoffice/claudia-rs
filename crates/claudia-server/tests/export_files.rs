//! A window's text becomes a Word file or an `OpenDocument` text (Taiga #1235): the scenarios of `word-export.feature` and
//! `opendocument.feature` in `doc/specs/e18-10` as far as the program answers for them, over real connections. What a file
//! loses, how long one is held and what stops it is tested in `window/exporting/tests.rs`; that `LibreOffice` opens the files,
//! in `claudia-composes-office`.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

#[expect(dead_code, reason = "used by the seed of `window_client`, which is not used here")]
mod claudia_file;
mod common;
mod signed_in;
#[expect(dead_code, reason = "the export tests seed no document and send no strange frames")]
mod window_client;

use std::io::Read;
use std::time::Duration;

use claudia_composes_office::{ImportedText, OdtFormat, WordFormat, read_text};
use claudia_office::{ReadError, ReadLimits};
use common::Scratch;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use window_client::{Client, serve, serve_once_free};

/// How long a test waits before it fails.
const PATIENCE: Duration = Duration::from_secs(40);

/// A format that a text is exported to.
#[derive(Clone, Copy)]
struct TextFormat {
    code: &'static str,
    media_type: &'static str,
    read: fn(&[u8], ReadLimits) -> Result<ImportedText, ReadError>,
}

const WORD: TextFormat = TextFormat {
    code: "docx",
    media_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    read: read_text::<WordFormat>,
};
/// Each scenario of a file's content holds for all of them.
const TEXT_FORMATS: [TextFormat; 2] = [
    WORD,
    TextFormat {
        code: "odt",
        media_type: "application/vnd.oasis.opendocument.text",
        read: read_text::<OdtFormat>,
    },
];

impl TextFormat {
    /// The paragraphs of `file`, in which nothing else is.
    fn read(self, file: &[u8]) -> Vec<String> {
        let imported = (self.read)(file, ReadLimits::default()).unwrap();
        assert!(imported.report.is_empty());
        let paragraphs = imported.text.paragraphs().iter();
        paragraphs.map(|paragraph| paragraph.text().to_owned()).collect()
    }
}

/// An answer over HTTP. The connection stays open until this is dropped.
struct Response {
    status: u16,
    /// Its headers, in small letters.
    headers: String,
    body: BufReader<TcpStream>,
}

impl Response {
    /// The whole body, of the length its headers say.
    async fn bytes(&mut self) -> Vec<u8> {
        let length = self
            .headers
            .lines()
            .find_map(|line| line.strip_prefix("content-length: "));
        let mut bytes = vec![0; length.unwrap().parse().unwrap()];
        self.body.read_exact(&mut bytes).await.unwrap();
        bytes
    }
}

/// Sends `body` to `path` of the program at `address`, with the `headers` beside.
async fn post(address: &str, path: &str, headers: &str, body: &[u8]) -> Response {
    let answering = async {
        let mut connection = TcpStream::connect(address).await.unwrap();
        let length = body.len();
        let head = format!("POST {path} HTTP/1.1\r\nHost: {address}\r\nContent-Length: {length}\r\n{headers}\r\n");
        connection.write_all(head.as_bytes()).await.unwrap();
        connection.write_all(body).await.unwrap();
        let mut body = BufReader::new(connection);
        let mut headers = String::new();
        while !headers.ends_with("\r\n\r\n") {
            assert!(body.read_line(&mut headers).await.unwrap() > 0, "the answer ended");
        }
        let status = headers.split(' ').nth(1).unwrap().parse().unwrap();
        let headers = headers.to_lowercase();
        Response { status, headers, body }
    };
    tokio::time::timeout(PATIENCE, answering)
        .await
        .expect("an answer in time")
}

/// Fetches the file `export` names.
async fn fetch(address: &str, export: &Value) -> Response {
    post(
        address,
        "/api/exports",
        "",
        json!({"export": export}).to_string().as_bytes(),
    )
    .await
}

/// Ana's window on a document.
struct Window {
    client: Client,
    welcome: Value,
    /// The id of the last request sent.
    last: i64,
}

impl Window {
    /// A new document called "Report", which `user` creates with `text`, a line for each paragraph.
    async fn creates(address: &str, user: &str, text: &str) -> Self {
        let mut client = Client::open(address, "new").await;
        client
            .hello(json!({"create": true, "name": "Report", "user": user}))
            .await;
        let welcome = client.frame().await["result"].clone();
        let mut window = Self {
            client,
            welcome,
            last: 1,
        };
        let mut after = window.ask("paragraphs", json!({})).await["paragraphs"][0]["id"].clone();
        for (number, line) in text.split('\n').enumerate() {
            if number > 0 {
                after = window.types(&after, "\u{2029}").await;
            }
            if !line.is_empty() {
                after = window.types(&after, line).await;
            }
        }
        window
    }

    /// The result of `method`; events are passed over.
    async fn ask(&mut self, method: &str, params: Value) -> Value {
        self.last += 1;
        self.client.request(self.last, method, params).await;
        loop {
            let frame = self.client.frame().await;
            if frame["id"] == json!(self.last) {
                assert_eq!(frame["ok"], true, "{frame}");
                return frame["result"].clone();
            }
        }
    }

    /// Types `text` after a character, and returns the last one typed.
    async fn types(&mut self, after: &Value, text: &str) -> Value {
        self.ask("replace_text", json!({"after": after, "text": text})).await["cursor"].clone()
    }

    /// A new document made of the file that this one is exported to, in which claudia finds nothing that is lost.
    async fn sends_back(&mut self, address: &str, format: TextFormat) -> Self {
        let told = self.exports(format).await;
        let file = fetch(address, &told["export"]).await.bytes().await;
        let mut picked = post(address, "/api/imports", "X-Claudia-Name: Report\r\n", &file).await;
        let mut line = String::new();
        while !line.starts_with('{') {
            line.clear();
            assert!(picked.body.read_line(&mut line).await.unwrap() > 0);
        }
        let imported: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(imported["losses"], json!([]));
        let mut client = Client::open(address, "new").await;
        client
            .hello(json!({"create": true, "name": "Report", "import": imported["import"]}))
            .await;
        let welcome = client.frame().await["result"].clone();
        Self {
            client,
            welcome,
            last: 1,
        }
    }

    async fn exports(&mut self, format: TextFormat) -> Value {
        self.ask("export_office", json!({"format": format.code})).await
    }

    /// What it reads: the words of each paragraph, and every character's id.
    async fn paragraphs(&mut self) -> Vec<String> {
        let answer = self.ask("paragraphs", json!({})).await;
        words_of(&answer)
    }
}

fn words_of(answer: &Value) -> Vec<String> {
    let words = |paragraph: &Value| {
        let chunks = paragraph["chunks"].as_array().unwrap();
        chunks.iter().map(|chunk| chunk["text"].as_str().unwrap()).collect()
    };
    answer["paragraphs"].as_array().unwrap().iter().map(words).collect()
}

/// Must not break: E18.10. The key risk of an export: the file lacks something Ana sees, such as what she typed just now. "Ana
/// exports a text to Word", "The words Ana typed just now", and "The document stays as it is".
#[tokio::test]
async fn must_not_break_ana_exports_what_she_typed_just_now() {
    for format in TEXT_FORMATS {
        let scratch = Scratch::new(&format!("export-report-{}", format.code));
        let (address, _stop) = serve(scratch.path()).await;
        let mut window = Window::creates(&address, "Ana", "Dear Ben,\nMeet me at noon. Bring bread.").await;
        let told = window.exports(format).await;
        let mut file = fetch(&address, &told["export"]).await;
        let bytes = file.bytes().await;
        assert_eq!(format.read(&bytes), ["Dear Ben,", "Meet me at noon. Bring bread."]);
        assert_eq!(
            (&told["format"], &told["size"], &told["losses"]),
            (&json!(format.code), &json!(bytes.len()), &json!([]))
        );
        assert_eq!(file.status, 200);
        for header in [
            format!("content-type: {}", format.media_type).as_str(),
            "cache-control: no-store",
            "x-content-type-options: nosniff",
        ] {
            assert!(file.headers.contains(header), "{header} in {}", file.headers);
        }
        // Saving went wrong: she can fetch it again.
        assert_eq!(fetch(&address, &told["export"]).await.bytes().await, bytes);
        // Nothing of it is in the history, and nothing of the text changed.
        let before = window.ask("log", json!({})).await;
        let again = window.exports(format).await;
        assert_ne!(again["export"], told["export"]);
        assert_eq!(window.ask("log", json!({})).await, before);
        assert_eq!(window.paragraphs().await, format.read(&bytes));
    }
}

/// Must not break: E18.10. The key risk of a route that gives out files: somebody who only knows a document's id gets its text, or
/// what was given up can still be fetched.
#[tokio::test]
async fn must_not_break_only_the_window_that_asked_can_name_a_file() {
    let scratch = Scratch::new("export-token");
    let (address, _stop) = serve(scratch.path()).await;
    let mut window = Window::creates(&address, "Ana", "Hi").await;
    let told = window.exports(WORD).await;
    for unknown in [&window.welcome["doc"], &json!(""), &json!("0".repeat(32))] {
        assert_eq!(fetch(&address, unknown).await.status, 404);
    }
    let named = json!({"export": told["export"]}).to_string();
    let foreign = "Origin: http://example.com\r\n";
    assert_eq!(
        post(&address, "/api/exports", foreign, named.as_bytes()).await.status,
        403
    );
    assert_eq!(post(&address, "/api/exports", "", b"{}").await.status, 400);
    window.ask("cancel_export", json!({})).await;
    assert_eq!(fetch(&address, &told["export"]).await.status, 404);
    let told = window.exports(WORD).await;
    window.client.close().await;
    let forgotten = async { while fetch(&address, &told["export"]).await.status != 404 {} };
    tokio::time::timeout(PATIENCE, forgotten)
        .await
        .expect("it goes with its window");
}

/// "Ana's device is locked": after claudia was started again, nobody exports before Ana has opened the document.
#[tokio::test]
async fn nobody_exports_a_locked_document() {
    let scratch = Scratch::new("export-locked");
    let (address, stop) = serve(scratch.path()).await;
    let mut window = Window::creates(&address, "Ana", "Hi").await;
    let told = window.exports(WORD).await;
    let id = window.welcome["doc"].as_str().unwrap().to_owned();
    drop((window, stop));
    let (address, _stop) = serve_once_free(scratch.path()).await;
    assert_eq!(fetch(&address, &told["export"]).await.status, 404);
    let mut nobody = Client::open(&address, &id).await;
    nobody.request(1, "export_office", json!({"format": "docx"})).await;
    assert_eq!(nobody.closed().await.0, 4400);
    let mut wrong = Client::open(&address, &id).await;
    wrong.hello(json!({"password": "Guess-2027"})).await;
    wrong.request(2, "export_office", json!({"format": "docx"})).await;
    let (close, frames) = wrong.closed().await;
    assert_eq!(close, 4401);
    assert!(frames.iter().all(|frame| frame["ok"] == json!(false)), "{frames:?}");
    let (client, welcome) = Client::welcomed(&address, &id).await;
    let mut window = Window {
        client,
        welcome,
        last: 1,
    };
    let told = window.exports(WORD).await;
    assert_eq!(WORD.read(&fetch(&address, &told["export"]).await.bytes().await), ["Hi"]);
}

/// Every string of `value`, and every number of more than four digits, such as a time: what of a document names something.
fn names_in(value: &Value, names: &mut Vec<String>) {
    match value {
        Value::String(text) => names.push(text.clone()),
        Value::Number(number) if number.to_string().len() > 4 => names.push(number.to_string()),
        Value::Array(items) => items.iter().for_each(|item| names_in(item, names)),
        Value::Object(fields) => fields.values().for_each(|item| names_in(item, names)),
        _ => {}
    }
}

/// Must not break: E18.10. The key risk of a file that Ana gives away: it says more than the text, such as what she deleted, who
/// wrote it, on which computer or when. "What Ana deleted isn't in the file", "The file doesn't say who wrote the text".
#[tokio::test]
async fn must_not_break_only_the_text_leaves() {
    for format in TEXT_FORMATS {
        let scratch = Scratch::new(&format!("export-only-the-text-{}", format.code));
        let (address, _stop) = serve(scratch.path()).await;
        let renamed = post(&address, "/api/device/name", "", br#"{"name": "Zebulon's laptop"}"#).await;
        assert_eq!(renamed.status, 204);
        let mut window = Window::creates(&address, "Zebulon", "Dear Ben,\nMeet me at noon.").await;
        window
            .ask("add_user", json!({"user": "Quirina", "role": "editor"}))
            .await;
        // One deletion is in the history, the other only in the lock session.
        let head = window.ask("paragraphs", json!({})).await["paragraphs"][0]["id"].clone();
        for ends_the_session in [true, false] {
            let first = window.types(&head, "B").await;
            let last = window.types(&first, "en is always late.").await;
            if ends_the_session {
                window.ask("paragraphs", json!({})).await;
            }
            let deleted = json!({"after": head, "remove": {"from": first, "to": last}, "text": ""});
            window.ask("replace_text", deleted).await;
        }
        let told = window.exports(format).await;
        let file = fetch(&address, &told["export"]).await.bytes().await;
        assert_eq!(format.read(&file), ["Dear Ben,", "Meet me at noon."]);

        // Whatever the program tells of the document, but its text.
        let mut names = Vec::new();
        names_in(&window.ask("log", json!({})).await, &mut names);
        names_in(&window.ask("roster", json!({})).await, &mut names);
        names_in(&window.welcome, &mut names);
        names_in(&told["export"], &mut names);
        let paragraphs = window.ask("paragraphs", json!({})).await["paragraphs"].clone();
        for paragraph in paragraphs.as_array().unwrap() {
            names_in(&paragraph["id"], &mut names);
            for chunk in paragraph["chunks"].as_array().unwrap() {
                names_in(&chunk["series"], &mut names);
            }
        }
        let today = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
            / 100_000;
        names.push(today.to_string());
        // What the history quotes of the text is in the file, of course; and these are the format's own words.
        let own = ["main", "text", "composes"];
        names.retain(|name| {
            name.len() > 3 && !own.contains(&name.as_str()) && !format.read(&file).join("\n").contains(name)
        });
        for sure in ["Zebulon", "Quirina", "Report"] {
            assert!(names.iter().any(|name| name == sure), "{sure} is asked for: {names:?}");
        }
        names.extend(["always late", "en is", "laptop", "Zebulon's"].map(str::to_owned));
        let year = &names
            .iter()
            .find(|name| name.starts_with("20") && name.contains('T'))
            .expect("a time")[..4];
        let on_this_day = [
            format!("{year}-"),
            "dcterms".to_owned(),
            "dc:creator".to_owned(),
            "lastModified".to_owned(),
        ];
        names.extend(on_this_day);

        let mut package = zip::ZipArchive::new(std::io::Cursor::new(&file)).unwrap();
        assert_eq!(package.comment(), b"");
        let mut everything = vec![(
            "the file as it is".to_owned(),
            String::from_utf8_lossy(&file).into_owned(),
        )];
        for index in 0..package.len() {
            let mut part = package.by_index(index).unwrap();
            let time = part.last_modified().unwrap();
            assert_eq!(
                (time.year(), time.month(), time.day()),
                (1980, 1, 1),
                "no time of its own"
            );
            assert_eq!((time.hour(), time.minute(), time.second()), (0, 0, 0));
            assert!(part.comment().is_empty() && part.extra_data().as_deref().is_none_or(<[u8]>::is_empty));
            let mut words = String::new();
            part.read_to_string(&mut words).unwrap();
            let name = part.name().unwrap().into_owned();
            let words = format!("{name} {words}");
            everything.push((name, words));
        }
        assert!(
            everything.iter().any(|(_, words)| words.contains("Meet me at noon.")),
            "it was unpacked"
        );
        for (part, words) in &everything {
            let words = words.to_lowercase();
            for name in &names {
                assert!(!words.contains(&name.to_lowercase()), "{name:?} is in {part}");
            }
        }
    }
}

/// "Words that are easily damaged on the way" and "An empty text", through the whole program and back. How `LibreOffice` reads them
/// is checked in `claudia-composes-office`.
#[tokio::test]
async fn words_that_are_easily_damaged_arrive_as_she_wrote_them() {
    for format in TEXT_FORMATS {
        let scratch = Scratch::new(&format!("export-words-{}", format.code));
        let (address, _stop) = serve(scratch.path()).await;
        let words = "Grüße, Žofie\n你好\n🙂\n👩‍👩‍👧\na < b & c > d\ntwo  spaces\tand a tab\none\n\nthree";
        for text in [words, ""] {
            let mut window = Window::creates(&address, "Ana", text).await;
            let told = window.exports(format).await;
            let file = fetch(&address, &told["export"]).await.bytes().await;
            assert_eq!(format.read(&file), text.split('\n').collect::<Vec<_>>());
        }
    }
}

/// "Ben sends the file back unchanged".
#[tokio::test]
async fn a_file_sent_back_unchanged_becomes_the_same_text() {
    for format in TEXT_FORMATS {
        let scratch = Scratch::new(&format!("export-back-{}", format.code));
        let (address, _stop) = serve(scratch.path()).await;
        let mut window = Window::creates(&address, "Ana", "Dear Ben,\nMeet me at noon.").await;
        let mut new = window.sends_back(&address, format).await;
        assert_eq!(new.paragraphs().await, window.paragraphs().await);
    }
}

/// Must not break: E18.10. The key risk of the page on its way through the device: the export or the import forgets it. "Ana exports a
/// text with a page of her own" and "The file comes back unchanged" of `page-in-files.feature`.
#[tokio::test]
async fn must_not_break_the_page_goes_along_and_comes_back() {
    for format in TEXT_FORMATS {
        let scratch = Scratch::new(&format!("export-page-{}", format.code));
        let (address, _stop) = serve(scratch.path()).await;
        let mut window = Window::creates(&address, "Ana", "Dear Ben,").await;
        let a5 = json!({"width": 419_528, "height": 595_276, "orientation": "portrait",
                        "margins": [70_866, 70_866, 70_866, 70_866], "page_numbers": true});
        window.ask("set_page", json!({"setup": a5})).await;
        let mut new = window.sends_back(&address, format).await;
        assert_eq!(new.ask("page", json!({})).await, a5, "{}", format.code);
    }
}
