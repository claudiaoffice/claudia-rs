//! A file of another program from a page becomes a document on this device (Taiga #1233, #1234, #1237): the scenarios of
//! `word-import.feature` and `opendocument.feature` in `doc/specs/e18-10` as far as the program answers for them, over real
//! connections. What a file loses is tested in `claudia-composes-office`, limits and time in `web/imports/tests.rs`.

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
#[expect(dead_code, reason = "the import tests seed no document and send no strange frames")]
mod window_client;

use std::path::{Path, PathBuf};
use std::time::Duration;

use claudia_composes::{ExchangeText, body_key};
use claudia_core::replication::{AllowAll, OpeningId, Replica};
use claudia_office::{FileFormat, LossKind, RecordedImport};
use common::Scratch;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use window_client::{Client, serve, serve_once_free};

/// How long a test waits before it fails.
const PATIENCE: Duration = Duration::from_secs(20);

/// The formats that texts are imported from, by their codes, which their files' names end in.
const TEXT_FORMATS: [FileFormat; 2] = FileFormat::ALL;

/// The file `name` of the tests, in the folder of its ending.
fn office_file(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/office");
    folder.join(name.rsplit_once('.').unwrap().1).join(name)
}

/// The answer to a file sent for import, which stays open until this is dropped.
struct Page {
    connection: BufReader<TcpStream>,
    status: u16,
}

impl Page {
    /// Sends `file` under `name` to the program at `address`, with the `headers` beside.
    async fn sends(address: &str, name: &str, file: &[u8], headers: &str) -> Self {
        let mut connection = TcpStream::connect(address).await.unwrap();
        let length = file.len();
        let head = format!(
            "POST /api/imports HTTP/1.1\r\nHost: {address}\r\nX-Claudia-Name: {name}\r\nContent-Length: {length}\r\n{headers}\r\n"
        );
        connection.write_all(head.as_bytes()).await.unwrap();
        connection.write_all(file).await.unwrap();
        let mut connection = BufReader::new(connection);
        let mut status = String::new();
        tokio::time::timeout(PATIENCE, connection.read_line(&mut status))
            .await
            .expect("an answer in time")
            .unwrap();
        let status = status.split(' ').nth(1).unwrap().parse().unwrap();
        Self { connection, status }
    }

    /// Picks the file `file` of the tests under its own name.
    async fn picks(address: &str, file: &str) -> (Self, Value) {
        let bytes = std::fs::read(office_file(file)).unwrap();
        let mut page = Self::sends(address, file, &bytes, "").await;
        let told = page.told().await;
        (page, told)
    }

    /// The next JSON in the answer.
    async fn told(&mut self) -> Value {
        let mut line = String::new();
        loop {
            line.clear();
            let reading = self.connection.read_line(&mut line);
            let read = tokio::time::timeout(PATIENCE, reading)
                .await
                .expect("a line in time")
                .unwrap();
            assert!(read > 0, "the answer ended");
            if line.starts_with('{') {
                return serde_json::from_str(&line).unwrap();
            }
        }
    }
}

/// A window that asks for a document of `import`, called "Report", with `more` in its hello.
async fn asks_for(address: &str, import: &Value, more: Value) -> Client {
    let mut window = Client::open(address, "new").await;
    let mut hello = json!({"create": true, "name": "Report", "import": import});
    hello.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    window.hello(hello).await;
    window
}

/// The code a hello is refused with, and the close.
async fn refusal(mut window: Client) -> (Value, u16) {
    let answer = window.frame().await;
    let (close, _) = window.closed().await;
    (answer["error"]["code"].clone(), close)
}

/// The names of the claudia files in the working folder of `data`, in order.
fn documents_in(data: &Path) -> Vec<String> {
    let files = std::fs::read_dir(data.join("Claudia")).unwrap();
    let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
    let mut documents: Vec<String> = names.filter(|name| name.ends_with(".claudia")).collect();
    documents.sort();
    documents
}

/// The result of `method`, the second request of the window; events are passed over.
async fn asked(window: &mut Client, method: &str) -> Value {
    window.request(2, method, json!({})).await;
    loop {
        let frame = window.frame().await;
        if frame["id"] == json!(2) {
            return frame["result"].clone();
        }
    }
}

/// What the window reads: the words of each paragraph.
async fn paragraphs(window: &mut Client) -> Vec<String> {
    let answer = asked(window, "paragraphs").await;
    let words = |paragraph: &Value| {
        let chunks = paragraph["chunks"].as_array().unwrap();
        chunks.iter().map(|chunk| chunk["text"].as_str().unwrap()).collect()
    };
    answer["paragraphs"].as_array().unwrap().iter().map(words).collect()
}

/// Must not break: E18.10. The key risk of an import: a document is there before Ana was told what does not come along, or it
/// is not the one she was told of. "A report with two footnotes", and "The Word file stays as it is".
#[tokio::test]
async fn must_not_break_a_report_with_two_footnotes_is_told_of_and_then_made() {
    for format in TEXT_FORMATS {
        let format = format.code();
        let scratch = Scratch::new(&format!("import-report-{format}"));
        let report = format!("report.{format}");
        let before = std::fs::read(office_file(&report)).unwrap();
        let (address, _stop) = serve(scratch.path()).await;
        let (mut picked, told) = Page::picks(&address, &report).await;
        assert_eq!(picked.status, 200);
        let footnotes = json!([{"kind": "footnote", "effect": "changed", "count": 2, "details": []}]);
        assert_eq!(
            (&told["losses"], &told["suggested_name"]),
            (&footnotes, &json!("report"))
        );
        assert_eq!(documents_in(scratch.path()), [""; 0], "nothing is made yet");

        // Her password is too weak first: the file needs no second look.
        let weak = asks_for(&address, &told["import"], json!({"password": "short"})).await;
        assert_eq!(refusal(weak).await, (json!("weak_password"), 4401));
        let mut window = asks_for(&address, &told["import"], json!({})).await;
        let welcome = window.frame().await["result"].clone();
        assert_eq!(
            (&welcome["created"], &welcome["name"]),
            (&json!(true), &json!("Report"))
        );
        assert_eq!(picked.told().await, json!({"ended": "used"}));
        let read = paragraphs(&mut window).await;
        assert_eq!(
            read.len(),
            5,
            "three paragraphs, then the words of two footnotes: {read:?}"
        );
        assert_eq!(documents_in(scratch.path()), ["Report.claudia"]);
        // The history says what is true meanwhile: she created it, once (#1238 says more).
        window.request(3, "log", json!({"limit": 10})).await;
        let log = window.frame().await["result"].clone();
        assert_eq!(log.as_array().map(Vec::len), Some(1), "{log}");
        assert_eq!(
            (&log[0]["description"], &log[0]["author"]),
            (&json!({"kind": "created"}), &json!("Ana"))
        );

        // It was used up.
        let again = asks_for(&address, &told["import"], json!({})).await;
        assert_eq!(refusal(again).await, (json!("import_gone"), 4400));
        assert_eq!(std::fs::read(office_file(&report)).unwrap(), before);
    }
}

/// The import's record is in the document's own file, as any device reads it that gets the document (D3247).
#[tokio::test]
async fn what_an_import_leaves_is_read_from_the_documents_file() {
    for format in TEXT_FORMATS {
        let scratch = Scratch::new(&format!("import-record-{}", format.code()));
        let report = format!("report.{}", format.code());
        let (address, stop) = serve(scratch.path()).await;
        let (page, told) = Page::picks(&address, &report).await;
        let mut window = asks_for(&address, &told["import"], json!({})).await;
        let welcome = window.frame().await["result"].clone();
        let read = paragraphs(&mut window).await;
        drop((page, window, stop));
        // It opens again as any document.
        let (address, stop) = serve_once_free(scratch.path()).await;
        let id = welcome["doc"].as_str().unwrap();
        let (mut window, _) = Client::welcomed(&address, id).await;
        assert_eq!(paragraphs(&mut window).await, read);
        drop((window, stop));
        let free = async {
            while claudia_server::program::DataFolder::lock(scratch.path()).is_err() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(PATIENCE, free).await.unwrap();
        let file = scratch.path().join("Claudia").join("Report.claudia");
        let session = scratch.path().join("documents").join(id).join("session");
        let kept = claudia_document_file::JsonLinesStore::open(file, session).unwrap();
        let replica = Replica::open(OpeningId::from_random(5), kept, &AllowAll).unwrap();
        let creating = &replica.history().steps()[0];
        let imported = RecordedImport::of(&creating.payload).unwrap();
        assert_eq!(
            (imported.file_name.as_str(), imported.file_format),
            (report.as_str(), Some(format))
        );
        let told_of = imported.losses.unwrap();
        assert_eq!(
            told_of
                .report
                .losses()
                .map(claudia_office::Loss::kind)
                .collect::<Vec<_>>(),
            [LossKind::Footnote]
        );
        let text = ExchangeText::of(replica.content().text(&body_key()).unwrap());
        let words = text.paragraphs().iter().map(|paragraph| paragraph.text().to_owned());
        assert_eq!(words.collect::<Vec<_>>(), read);
    }
}

/// "Ana cancels": her page's end of the connection goes, as when she closes the window or it crashes.
#[tokio::test]
async fn what_is_given_up_leaves_no_document() {
    let scratch = Scratch::new("import-cancel");
    let (address, _stop) = serve(scratch.path()).await;
    let (page, told) = Page::picks(&address, "report.docx").await;
    drop(page);
    let gone = async {
        loop {
            // Refused for its password as long as it is held, and nothing is made by asking.
            let asked = asks_for(&address, &told["import"], json!({"password": "short"})).await;
            if refusal(asked).await == (json!("import_gone"), 4400) {
                return;
            }
        }
    };
    tokio::time::timeout(PATIENCE, gone).await.expect("it is forgotten");
    assert_eq!(documents_in(scratch.path()), [""; 0]);
}

/// "A file that can't be imported": she is told why, and the connection takes the next file.
#[tokio::test]
async fn a_file_that_cant_be_imported_says_why_and_makes_nothing() {
    let scratch = Scratch::new("import-refused");
    let (address, _stop) = serve(scratch.path()).await;
    for (file, error) in [
        ("password", "password_protected"),
        ("damaged", "damaged"),
        ("Holiday", "not_this_format"),
    ] {
        let bytes = std::fs::read(office_file(&format!("{file}.docx"))).unwrap();
        let mut page = Page::sends(&address, "a.docx", &bytes, "Connection: close\r\n").await;
        let mut answer = String::new();
        page.connection.read_to_string(&mut answer).await.unwrap();
        let body: Value = serde_json::from_str(answer.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!((page.status, &body["error"]), (422, &json!(error)), "{file}");
    }
    let (page, _) = Page::picks(&address, "letter.docx").await;
    assert_eq!(page.status, 200);
    assert_eq!(documents_in(scratch.path()), [""; 0]);
}

/// Must not break: E18.10. The key risk of a route that takes files: a page of another site hands the program one (D3101).
#[tokio::test]
async fn must_not_break_a_page_of_another_site_can_not_hand_in_a_file() {
    let scratch = Scratch::new("import-foreign");
    let (address, _stop) = serve(scratch.path()).await;
    let page = Page::sends(&address, "a.docx", b"", "Origin: http://example.com\r\n").await;
    assert_eq!(page.status, 403);
    let own = format!("Origin: http://{address}\r\n");
    assert_eq!(Page::sends(&address, "a.docx", b"", &own).await.status, 422);
}

/// "There is a "Report" already".
#[tokio::test]
async fn a_second_report_gets_a_file_of_its_own() {
    let scratch = Scratch::new("import-twice");
    let (address, _stop) = serve(scratch.path()).await;
    let mut first = Client::open(&address, "new").await;
    first.hello(json!({"create": true, "name": "Report"})).await;
    assert_eq!(first.frame().await["ok"], true);
    let (_page, told) = Page::picks(&address, "report.docx").await;
    let mut window = asks_for(&address, &told["import"], json!({})).await;
    assert_eq!(window.frame().await["ok"], true);
    assert_eq!(documents_in(scratch.path()).len(), 2);
    assert_eq!(paragraphs(&mut first).await, [""], "the first is unchanged");
}

/// Stopping does not wait for pages that keep an answer open.
#[tokio::test]
async fn the_program_stops_while_a_file_is_held() {
    let scratch = Scratch::new("import-stops");
    let (address, stop) = serve(scratch.path()).await;
    let (mut page, _) = Page::picks(&address, "letter.docx").await;
    drop(stop);
    assert_eq!(page.told().await, json!({"ended": "stopping"}));
    drop(serve_once_free(scratch.path()).await);
}

/// A file only makes a new document, never goes into one that is there.
#[tokio::test]
async fn a_hello_that_creates_nothing_names_no_import() {
    let scratch = Scratch::new("import-no-create");
    let (address, _stop) = serve(scratch.path()).await;
    let (_page, told) = Page::picks(&address, "letter.docx").await;
    let asked = asks_for(&address, &told["import"], json!({"create": false})).await;
    assert_eq!(refusal(asked).await, (json!("bad_request"), 4400));
}

/// Must not break: E18.10. The key risk of a page in a file: the new document doesn't have it. "A letter on Letter paper" and "Page
/// numbers in the footer" of `page-in-files.feature`.
#[tokio::test]
async fn must_not_break_a_new_document_has_the_page_of_the_file() {
    let page = |margins: [u32; 4], page_numbers: bool, (width, height): (u32, u32)| json!({"width": width, "height": height, "orientation": "portrait", "margins": margins, "page_numbers": page_numbers});
    let files = [
        (
            "letter-paper",
            json!([]),
            page([85_039, 56_693, 85_039, 56_693], false, (612_000, 792_000)),
        ),
        (
            "page-number-at-the-right",
            json!([{"kind": "page-number", "effect": "changed", "count": 1, "details": []}]),
            Value::Null,
        ),
    ];
    for format in TEXT_FORMATS {
        let scratch = Scratch::new(&format!("import-page-{}", format.code()));
        let (address, _stop) = serve(scratch.path()).await;
        for (name, losses, expected) in &files {
            let (_picked, told) = Page::picks(&address, &format!("{name}.{}", format.code())).await;
            assert_eq!(told["losses"], *losses, "{name}");
            let mut window = asks_for(&address, &told["import"], json!({})).await;
            assert_eq!(window.frame().await["ok"], true);
            let page = asked(&mut window, "page").await;
            if expected.is_null() {
                assert_eq!(page["page_numbers"], true, "{name}");
            } else {
                assert_eq!(page, *expected, "{name}");
            }
        }
    }
}
