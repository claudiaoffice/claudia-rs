//! The route without a connection: what is answered, how long something is held, and how much is done at a time. A made-up
//! format of slides stands beside Word's, as one that a later story brings.

use std::time::Duration;

use claudia_composes_office::WordFormat;
use claudia_core::replication::{AllowAll, Key, OpeningId, Primitive, Primitives, Replica};
use claudia_encrypt::PasswordCost;
use claudia_office::{LossReport, OfficeFile, ReadLimits, StopSignal};
use claudia_office::{NextPiece, OfficeFormat, PieceReader, PieceWriter, ReadError, WriteError};
use claudia_protocol::handshake::App;
use serde_json::{Value, json};

use super::*;
use crate::Error;
use crate::documents::{DocumentToCreate, Documents};
use crate::imports::{ImportFormat, ImportLimits, ImportedPiece};
use crate::logged::Logged;
use crate::new_document::new_document;
use crate::program::DataFolder;

/// A slide, of an app that is not built yet.
struct Slide(String);

impl ImportedPiece for Slide {
    const APP: App = App::Creates;

    fn start(pieces: Vec<Self>) -> Result<Primitives, ReadError> {
        let slides = pieces.into_iter().map(|Self(text)| Primitive::Insert {
            sequence: Key::of_document("slides"),
            after: None,
            text,
        });
        Ok(Primitives(slides.collect()))
    }
}

/// Slides, one on each line after the word "slides". Two more words try what a reader may do.
#[derive(Debug)]
struct SlidesFormat;

struct SlideReader(Vec<String>);

impl PieceReader for SlideReader {
    type Piece = Slide;

    fn next_piece(mut self) -> Result<NextPiece<Self>, ReadError> {
        Ok(match self.0.pop() {
            Some(slide) => NextPiece::Piece(Slide(slide), self),
            None => NextPiece::End(LossReport::from_iter([
                Loss::new(LossKind::Chart, LossEffect::Gone).detailed("Sales")
            ])),
        })
    }
}

/// Nothing is exported here.
struct NoWriter;

impl PieceWriter for NoWriter {
    type Piece = Slide;

    fn write_piece(&mut self, _: Slide) -> Result<(), WriteError> {
        Err(WriteError::CannotWrite)
    }

    fn finish(self) -> Result<OfficeFile, WriteError> {
        Err(WriteError::CannotWrite)
    }
}

impl OfficeFormat for SlidesFormat {
    // There is none for slides yet; OpenDocument's code is free, as nothing reads it here.
    const FILE_FORMAT: FileFormat = FileFormat::Odt;
    type Piece = Slide;
    type Reader<'f> = SlideReader;
    type Writer = NoWriter;

    fn read(bytes: &[u8], limits: ReadLimits) -> Result<SlideReader, ReadError> {
        let text = std::str::from_utf8(bytes).map_err(|_| ReadError::NotThisFormat)?;
        if text == "without end" {
            loop {
                limits.stop.check()?;
                std::thread::yield_now();
            }
        }
        assert!(text != "a mistake", "secret words of the file");
        let slides = text.strip_prefix("slides\n").ok_or(ReadError::NotThisFormat)?;
        Ok(SlideReader(slides.lines().rev().map(str::to_owned).collect()))
    }

    fn write(_: StopSignal) -> Result<NoWriter, WriteError> {
        Err(WriteError::CannotWrite)
    }
}

/// What a later story adds: one entry.
const WITH_SLIDES: &[ImportFormat] = &[ImportFormat::of::<WordFormat>(), ImportFormat::of::<SlidesFormat>()];

/// The route within `limits`, and what stops the program.
fn importing(limits: ImportLimits) -> (Importing, watch::Sender<bool>) {
    let (stop, stopping) = watch::channel(false);
    let imports = Arc::new(Imports::new(limits, WITH_SLIDES));
    (Importing { imports, stopping }, stop)
}

/// The route within the limits of the program, but that a computer busy with other tests may take its time to read.
fn as_the_program() -> (Importing, watch::Sender<bool>) {
    importing(ImportLimits {
        read_for: Duration::from_hours(1),
        ..ImportLimits::default()
    })
}

fn request(name: Option<&str>, body: impl Into<Body>) -> Request {
    let mut request = Request::new(body.into());
    if let Some(name) = name {
        request.headers_mut().insert(FILE_NAME, name.parse().unwrap());
    }
    request
}

async fn sent(importing: &Importing, name: &str, body: impl Into<Body>) -> Response {
    import(State(importing.clone()), request(Some(name), body)).await
}

fn word_file(name: &str) -> Vec<u8> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/office/docx");
    std::fs::read(folder.join(format!("{name}.docx"))).unwrap()
}

/// The next line of an answer; `None` once it ended.
async fn next_line(answer: &mut BodyDataStream) -> Option<Value> {
    let line = answer.next().await?.unwrap();
    assert!(line.ends_with(b"\n"));
    Some(serde_json::from_slice(&line).unwrap())
}

/// The first line of an answer that stays open, and the rest.
async fn held(answer: Response) -> (Value, BodyDataStream) {
    assert_eq!(answer.status(), 200);
    assert_eq!(answer.headers()[header::CONTENT_TYPE], "application/x-ndjson");
    let mut rest = answer.into_body().into_data_stream();
    (next_line(&mut rest).await.unwrap(), rest)
}

/// The status and the whole of a refusal.
async fn why(answer: Response) -> (u16, Value) {
    let status = answer.status().as_u16();
    let mut body = answer.into_body().into_data_stream();
    let said = body.next().await.unwrap().unwrap();
    assert!(body.next().await.is_none(), "a refusal ends");
    (status, serde_json::from_slice(&said).unwrap())
}

#[tokio::test]
async fn a_file_is_told_with_what_will_not_come_along() {
    let (importing, _stop) = as_the_program();
    let file = word_file("comments-header-table");
    let size = file.len();
    let (told, rest) = held(sent(&importing, "C:%5CAna%5CR%C3%A9sum%C3%A9.v2.docx", file).await).await;
    let losses: Vec<[Value; 3]> = told["losses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|loss| [loss["kind"].clone(), loss["effect"].clone(), loss["count"].clone()])
        .collect();
    assert_eq!(
        losses,
        [
            [json!("comment"), json!("gone"), json!(3)],
            [json!("header-or-footer"), json!("gone"), json!(1)],
            [json!("table"), json!("changed"), json!(1)],
        ]
    );
    assert_eq!(told["name"], "Résumé.v2.docx");
    assert_eq!(told["suggested_name"], "Résumé.v2");
    assert_eq!(
        (&told["format"], &told["app"], &told["size"]),
        (&json!("docx"), &json!("composes"), &json!(size))
    );
    assert_eq!(told["import"].as_str().unwrap().len(), 32);
    assert_eq!(importing.imports.held.count(), 1);
    // Cancel, a closed window, a crash: the page's end goes.
    drop(rest);
    assert_eq!(importing.imports.held.count(), 0);
}

#[tokio::test]
async fn each_reason_is_told_apart() {
    let (importing, _stop) = as_the_program();
    for (name, body, answer) in [
        (
            "Report.docx",
            word_file("password"),
            json!({"error": "password_protected"}),
        ),
        ("Report.docx", word_file("damaged"), json!({"error": "damaged"})),
        (
            "Archive.docx",
            word_file("too-much-text"),
            json!({"error": "too_large"}),
        ),
        (
            "Archive.docx",
            word_file("unpacks-to-very-much"),
            json!({"error": "too_large"}),
        ),
        (
            "Holiday.DOCX",
            word_file("Holiday"),
            json!({"error": "not_this_format", "named_as": "docx", "looks_like": "picture"}),
        ),
        (
            "Notes.docx",
            b"notes".to_vec(),
            json!({"error": "not_this_format", "named_as": "docx"}),
        ),
        (
            "Holiday.png",
            word_file("Holiday"),
            json!({"error": "unknown_kind", "looks_like": "picture"}),
        ),
        ("docx", b"notes".to_vec(), json!({"error": "unknown_kind"})),
        ("Report.docx", b"a mistake".to_vec(), json!({"error": "damaged"})),
    ] {
        let refused = why(sent(&importing, name, body).await).await;
        assert_eq!(refused, (422, answer), "{name}");
    }
    assert_eq!(importing.imports.held.count(), 0);
    let (_, _rest) = held(sent(&importing, "Holiday.png", word_file("letter")).await).await;
}

#[test]
fn a_picture_is_known_by_its_first_bytes() {
    use crate::imports::is_picture;
    let pictures: [&[u8]; 6] = [
        b"\xff\xd8\xff\xe0",
        b"GIF87a",
        b"GIF89a",
        b"II*\0",
        b"MM\0*",
        b"RIFF\x01\0\0\0WEBPVP8 ",
    ];
    assert!(pictures.into_iter().all(is_picture));
    let others: [&[u8]; 4] = [b"", b"GIF", b"RIFF\x01\0\0\0WAVEfmt ", b"abcdefghWEBP"];
    assert!(!others.into_iter().any(is_picture));
}

#[tokio::test]
async fn a_file_without_a_name_that_can_be_read_is_a_bad_request() {
    let (importing, _stop) = as_the_program();
    for name in [None, Some("%FF.docx")] {
        let answer = import(State(importing.clone()), request(name, word_file("letter"))).await;
        assert_eq!(why(answer).await, (400, json!({"error": "bad_request"})), "{name:?}");
    }
}

#[test]
fn a_name_is_suggested_that_a_document_may_have() {
    assert_eq!(suggested_name("Report.docx"), "Report");
    assert_eq!(suggested_name("Report"), "Report");
    assert_eq!(suggested_name(".docx"), "");
    assert_eq!(suggested_name("Plan.v2.odt"), "Plan.v2");
    for no_ending in ["Letter to Mr. Smith", "Plan v1.25", "Mr. Ng", "Plan.final"] {
        assert_eq!(suggested_name(no_ending), no_ending);
    }
    assert_eq!(
        suggested_name(&format!("{} tail.docx", "é".repeat(199))),
        "é".repeat(199)
    );
    assert_eq!(suggested_name(&"a".repeat(300)).len(), LONGEST_NAME);
}

/// The window reads the codes that documents keep (D3247).
#[test]
fn every_code_is_the_one_documents_keep() {
    let code = |value: Value| value.as_str().unwrap().to_owned();
    for kind in LossKind::ALL {
        assert_eq!(code(json!(loss_kind(kind))), kind.code());
    }
    for effect in LossEffect::ALL {
        assert_eq!(
            code(json!(loss(&Loss::new(LossKind::Table, effect)).effect)),
            effect.code()
        );
    }
    for format in FileFormat::ALL {
        assert_eq!(code(json!(format_code(format))), format.code());
    }
}

#[tokio::test]
async fn a_file_that_is_too_large_is_refused_once_it_has_come() {
    let limits = || ImportLimits {
        file: ReadLimits {
            file_size: 7,
            ..ReadLimits::default()
        },
        ..ImportLimits::default()
    };
    let too_large = (413, json!({"error": "file_too_large", "most_bytes": 7}));
    let (importing, _stop) = importing(limits());
    // As it comes, in pieces of which only the last is too much.
    let came = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = Arc::clone(&came);
    let pieces = stream::iter(["slides\n", "a", "b"]).map(move |piece| {
        counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok::<_, std::convert::Infallible>(piece)
    });
    assert_eq!(
        why(sent(&importing, "a", Body::from_stream(pieces)).await).await,
        too_large
    );
    assert_eq!(
        came.load(std::sync::atomic::Ordering::Relaxed),
        3,
        "the rest was taken off the page's hands"
    );
    // As its length says, before a permit is waited for.
    let all = Arc::clone(&importing.imports.at_a_time)
        .acquire_many_owned(2)
        .await
        .unwrap();
    let mut request = request(Some("a"), "slides\na");
    request
        .headers_mut()
        .insert(header::CONTENT_LENGTH, "8".parse().unwrap());
    assert_eq!(why(import(State(importing.clone()), request).await).await, too_large);
    drop(all);
    let mut fits = self::request(Some("a"), "slides\n");
    fits.headers_mut().insert(header::CONTENT_LENGTH, "7".parse().unwrap());
    let (_, _rest) = held(import(State(importing), fits).await).await;
}

#[tokio::test(start_paused = true)]
async fn what_was_read_is_forgotten_after_a_while() {
    let (importing, _stop) = as_the_program();
    let (told, mut rest) = held(sent(&importing, "a", "slides\n").await).await;
    let before = tokio::time::Instant::now();
    assert_eq!(next_line(&mut rest).await, Some(json!({"ended": "expired"})));
    assert_eq!(before.elapsed().as_secs(), 30 * 60);
    assert_eq!(importing.imports.held.count(), 0);
    let gone = importing
        .imports
        .held
        .make(told["import"].as_str().unwrap(), async |_| Ok(()))
        .await;
    assert!(matches!(gone, Err(Error::ImportGone)), "{gone:?}");
    assert_eq!(next_line(&mut rest).await, None);
}

#[tokio::test]
async fn a_fifth_file_takes_the_place_of_the_oldest() {
    let (importing, _stop) = as_the_program();
    let mut all = Vec::new();
    for _ in 0..4 {
        all.push(held(sent(&importing, "a", "slides\n").await).await);
    }
    assert_eq!(importing.imports.held.count(), 4);
    let _fifth = held(sent(&importing, "a", "slides\n").await).await;
    assert_eq!(importing.imports.held.count(), 4);
    let mut endings = all.into_iter().map(|(_, rest)| rest);
    assert_eq!(
        next_line(&mut endings.next().unwrap()).await,
        Some(json!({"ended": "replaced"}))
    );
    let second = tokio::time::timeout(Duration::from_millis(50), next_line(&mut endings.next().unwrap())).await;
    assert!(second.is_err(), "the second is held on");
}

#[tokio::test]
async fn nothing_is_held_or_waited_for_once_the_program_stops() {
    let (importing, stop) = as_the_program();
    let (_, mut rest) = held(sent(&importing, "a", "slides\n").await).await;
    let never = Body::from_stream(stream::pending::<Result<Bytes, std::convert::Infallible>>());
    let (on_its_way, ()) = tokio::join!(sent(&importing, "a", never), async {
        tokio::task::yield_now().await;
        stop.send_replace(true);
    });
    assert_eq!(on_its_way.status(), 503);
    assert_eq!(next_line(&mut rest).await, Some(json!({"ended": "stopping"})));
    assert_eq!(importing.imports.held.count(), 0);
}

/// Must not break: E18.10. The key risk of reading files on a person's own computer: many at a time take all it has, or
/// one that was given up goes on for ever.
#[tokio::test]
async fn must_not_break_two_files_are_read_at_a_time_and_one_given_up_stops() {
    let (importing, _stop) = as_the_program();
    let start = |body: &'static str| {
        let importing = importing.clone();
        tokio::spawn(async move { sent(&importing, "a", body).await })
    };
    let endless = [start("without end"), start("without end")];
    while importing.imports.at_a_time.available_permits() > 0 {
        tokio::task::yield_now().await;
    }
    let mut third = start("slides\n");
    let waits = tokio::time::timeout(Duration::from_millis(50), &mut third).await;
    assert!(waits.is_err(), "the third waits");
    // The page of the first two goes: the threads end, and with them what they held.
    endless.iter().for_each(tokio::task::JoinHandle::abort);
    let answer = tokio::time::timeout(Duration::from_secs(10), third)
        .await
        .unwrap()
        .unwrap();
    let (_, _rest) = held(answer).await;
    let both = tokio::time::timeout(Duration::from_secs(10), importing.imports.at_a_time.acquire_many(2)).await;
    assert!(both.unwrap().is_ok());
}

/// The same over a real connection, whose end is all the program learns.
#[tokio::test]
async fn reading_stops_when_the_connection_of_the_page_ends() {
    use tokio::io::AsyncWriteExt;
    let (importing, _stop) = as_the_program();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(axum::serve(listener, router(importing.clone())).into_future());
    let mut page = tokio::net::TcpStream::connect(address).await.unwrap();
    let request = "POST /api/imports HTTP/1.1\r\nHost: a\r\nX-Claudia-Name: a\r\nContent-Length: 11\r\n\r\nwithout end";
    page.write_all(request.as_bytes()).await.unwrap();
    while importing.imports.at_a_time.available_permits() == 2 {
        tokio::task::yield_now().await;
    }
    drop(page);
    let both = tokio::time::timeout(Duration::from_secs(10), importing.imports.at_a_time.acquire_many(2)).await;
    assert!(both.unwrap().is_ok(), "the thread ended");
    server.abort();
}

#[tokio::test]
async fn reading_stops_when_it_takes_too_long() {
    let limits = ImportLimits {
        read_for: Duration::from_millis(20),
        ..ImportLimits::default()
    };
    let (importing, _stop) = importing(limits);
    assert_eq!(
        why(sent(&importing, "a.docx", "without end").await).await,
        (422, json!({"error": "took_too_long"}))
    );
}

/// `piece` every `seconds` seconds, without end.
fn trickle(piece: &'static str, seconds: u64) -> Body {
    Body::from_stream(stream::repeat(piece).then(move |piece| async move {
        tokio::time::sleep(Duration::from_secs(seconds)).await;
        Ok::<_, std::convert::Infallible>(piece)
    }))
}

#[tokio::test(start_paused = true)]
async fn a_page_that_sends_too_slowly_keeps_nobody_waiting() {
    let (importing, _stop) = as_the_program();
    for (every, seconds) in [(31, 30), (29, 5 * 60)] {
        let before = tokio::time::Instant::now();
        let answer = sent(&importing, "a", trickle("a", every)).await;
        assert_eq!(why(answer).await, (422, json!({"error": "took_too_long"})));
        assert_eq!(before.elapsed().as_secs(), seconds);
        assert_eq!(importing.imports.at_a_time.available_permits(), 2);
    }
    // The rest of a file that is too large is not waited for without end either.
    let mut request = request(Some("a"), trickle("a", 29));
    let too_large = (128_u64 << 20) + 1;
    request.headers_mut().insert(header::CONTENT_LENGTH, too_large.into());
    let before = tokio::time::Instant::now();
    assert_eq!(why(import(State(importing), request).await).await.0, 413);
    assert_eq!(before.elapsed().as_secs(), 5 * 60);
}

/// Must not break: E18.10. The key risk of the logs: they hold a file's name, its words, or a detail of what it lost.
#[tokio::test]
async fn must_not_break_nothing_of_a_file_is_logged() {
    let logged = Logged::from_now_on();
    let (importing, _stop) = as_the_program();
    let (told, _rest) = held(sent(&importing, "Secret plan.pptx", "slides\nMeet me").await).await;
    assert_eq!(told["losses"][0]["details"], json!(["Sales"]));
    let _ = why(sent(&importing, "Secret plan.docx", "a mistake").await).await;
    let _ = why(sent(&importing, "Secret plan.docx", word_file("damaged")).await).await;
    let lines = logged.lines();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("reading a file for import panicked"), "{lines:?}");
    let shown = format!("{:?}", importing.imports);
    for secret in ["Secret", "Meet me", "Sales", told["import"].as_str().unwrap()] {
        assert!(
            !lines[0].contains(secret) && !shown.contains(secret),
            "{secret} in {lines:?} {shown}"
        );
    }
}

/// Must not break: E18.10. The key risk of the formats to come: the device's code knows Word where it should know any format.
/// A format of slides, one entry of the list, gives a document that starts with its slides and says where it came from.
#[tokio::test]
async fn must_not_break_a_format_of_another_app_needs_one_entry_only() {
    let (importing, _stop) = as_the_program();
    let (told, mut rest) = held(sent(&importing, "Talk.odt", "slides\nHello\nThanks").await).await;
    assert_eq!((&told["app"], &told["format"]), (&json!("creates"), &json!("odt")));
    let folder = std::env::temp_dir().join(format!("claudia-server-import-slides-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let documents = Documents::new(DataFolder::lock(&folder).unwrap()).with_password_cost(PasswordCost::cheap());
    let token = told["import"].as_str().unwrap();
    let make = async |start| {
        documents
            .create(DocumentToCreate {
                start,
                ..new_document("Ana", "Talk")
            })
            .await
    };
    let window = importing.imports.held.make(token, make).await.unwrap();
    assert_eq!(next_line(&mut rest).await, Some(json!({"ended": "used"})));
    let id = window.document().to_string();
    drop(window);
    documents.stop().await;
    let file = folder.join("Claudia").join("Talk.claudia");
    let store =
        claudia_document_file::JsonLinesStore::open(file, folder.join("documents").join(id).join("session")).unwrap();
    let replica = Replica::open(OpeningId::from_random(5), store, &AllowAll).unwrap();
    let step = replica.history().steps()[0].clone();
    drop(replica);
    let _ = std::fs::remove_dir_all(&folder);
    let words: Vec<&str> = step
        .payload
        .0
        .iter()
        .filter_map(|primitive| match primitive {
            Primitive::Insert { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(words, ["Hello", "Thanks"]);
    let imported = claudia_office::RecordedImport::of(&step.payload).unwrap();
    assert_eq!(imported.file_name, "Talk.odt");
}
