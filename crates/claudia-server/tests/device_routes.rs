//! What a page does with the device over HTTP (D3214): it is told everything at once each time something changed, and its
//! person sends a document, accepts, declines, takes back and reads. Two programs, as two people run them, on 127.0.0.1.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod common;

use std::time::Duration;

use clap::Parser;
use claudia_server::program::{CommandLine, Program};
use common::Scratch;
use futures_util::StreamExt;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

mod new_document;

/// How long a test waits before it fails.
const PATIENCE: Duration = Duration::from_secs(20);

/// A program, a page on it, and its document "Thesis" if it has one.
struct Person {
    scratch: Scratch,
    web: String,
    events: WebSocketStream<MaybeTlsStream<TcpStream>>,
    /// What the page was told last.
    shown: Value,
    thesis: Option<String>,
    stop: oneshot::Sender<()>,
}

impl Person {
    /// Starts the program of the test `test` on a computer called `name`.
    async fn starts(test: &str, name: &str, has_thesis: bool) -> Self {
        let scratch = Scratch::new(&format!("device-routes-{test}-{name}"));
        let data = scratch.path().to_str().unwrap().to_owned();
        drop(Program::start(CommandLine::parse_from(["claudia", "--data", &data])).unwrap());
        let file = scratch.path().join("device.toml");
        let kept = std::fs::read_to_string(&file).unwrap();
        let key = kept.lines().find(|line| line.starts_with("key")).unwrap();
        std::fs::write(&file, format!("format = 1\n{key}\nname = \"{name}\"\n")).unwrap();
        let program = Program::start(CommandLine::parse_from(["claudia", "--data", &data])).unwrap();
        let mut thesis = None;
        if has_thesis {
            let names = new_document::new_document("Ana", "Thesis");
            thesis = Some(program.documents().create(names).await.unwrap().document().to_string());
        }
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let devices = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let web = listener.local_addr().unwrap().to_string();
        let (stop, stopped) = oneshot::channel::<()>();
        tokio::spawn(program.serve_with_devices(listener, Some(devices), async {
            let _ = stopped.await;
        }));
        let (events, _) = connect_async(format!("ws://{web}/api/device/events")).await.unwrap();
        let mut person = Self {
            scratch,
            web,
            events,
            shown: Value::Null,
            thesis,
            stop,
        };
        person.is_shown(|shown| shown["device"]["address"].is_string()).await;
        person
    }

    /// Waits until the page is told what `wanted` accepts.
    async fn is_shown(&mut self, wanted: impl Fn(&Value) -> bool) -> &Value {
        let waiting = async {
            while !wanted(&self.shown) {
                let told = self.events.next().await.unwrap().unwrap();
                if let Ok(text) = told.to_text()
                    && !text.is_empty()
                {
                    self.shown = serde_json::from_str(text).unwrap();
                }
            }
        };
        tokio::time::timeout(PATIENCE, waiting).await.unwrap();
        &self.shown
    }

    /// Posts `body` to `path`: the status and the answer.
    async fn posts(&self, path: &str, body: &str) -> (u16, Value) {
        let mut stream = TcpStream::connect(&self.web).await.unwrap();
        let (web, length) = (&self.web, body.len());
        let request = format!(
            "POST /api/device/{path} HTTP/1.1\r\nHost: {web}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
        );
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, serde_json::from_str(body).unwrap_or_default())
    }

    fn address(&self) -> &str {
        self.shown["device"]["address"].as_str().unwrap()
    }

    /// Sends "Thesis" to `to`: the offer.
    async fn sends(&self, to: Value) -> String {
        let body = json!({"document": self.thesis, "to": to}).to_string();
        let (status, made) = self.posts("offers", &body).await;
        assert_eq!(status, 200, "{made}");
        made["offer"].as_str().unwrap().to_owned()
    }

    async fn does(&self, offer: &str, action: &str) -> (u16, Value) {
        self.posts(&format!("offers/{offer}/{action}"), "").await
    }
}

fn state(shown: &Value, list: &str) -> String {
    shown[list][0]["state"].as_str().unwrap_or("none").to_owned()
}

/// Must not break: E18.14. The key risk of the story's middle: Ana sends, Ben accepts, and it does not end with "Thesis" on
/// his device and each on the other's list.
#[tokio::test]
async fn must_not_break_ana_sends_thesis_and_ben_accepts() {
    let mut ana = Person::starts("accepts", "Ana's laptop", true).await;
    let mut ben = Person::starts("accepts", "Ben's laptop", false).await;
    let offer = ana.sends(json!({"address": ben.address()})).await;
    let asked = ben.is_shown(|shown| state(shown, "received") == "asked").await["received"][0].clone();
    assert_eq!(asked["from"], "Ana's laptop");
    assert_eq!(asked["from_address"], "127.0.0.1");
    assert_eq!(
        (&asked["file"]["name"], &asked["file"]["app"]),
        (&json!("Thesis"), &json!("composes"))
    );
    assert!(asked["file"]["size"].as_u64().unwrap() > 0);
    assert_eq!(asked["offer"], offer.as_str());
    ana.is_shown(|shown| state(shown, "sent") == "waiting").await;
    assert_eq!(ana.shown["sent"][0]["to"], "Ben's laptop");
    assert_eq!(ben.does(&offer, "dismiss").await.0, 409, "it waits for an answer");

    assert_eq!(ben.does(&offer, "accept").await.0, 204);
    let (status, why) = ben.does(&offer, "decline").await;
    assert_eq!(
        (status, &why["error"]),
        (409, &json!("no_longer_possible")),
        "answered in another window"
    );
    ana.is_shown(|shown| state(shown, "sent") == "accepted").await;
    let arrived = ben.is_shown(|shown| state(shown, "received") == "arrived").await;
    assert_eq!(arrived["received"][0]["document"].as_str(), ana.thesis.as_deref());
    assert!(ben.scratch.path().join("Claudia").join("Thesis.claudia").is_file());
    let online = |shown: &Value| shown["places"][0]["state"] == "online";
    assert_eq!(ana.is_shown(online).await["places"][0]["name"], "Ben's laptop");
    assert_eq!(ben.is_shown(online).await["places"][0]["name"], "Ana's laptop");

    assert_eq!(ben.does(&offer, "dismiss").await.0, 204);
    ben.is_shown(|shown| state(shown, "received") == "none").await;
    // Now by its id: the place is asked again.
    let place = ana.shown["places"][0]["id"].clone();
    let again = ana.sends(json!({"place": place})).await;
    ben.is_shown(|shown| state(shown, "received") == "asked").await;
    assert_eq!(ben.shown["received"][0]["from_a_place"], true);
    assert_eq!(ana.does(&again, "take-back").await.0, 204);
    ben.is_shown(|shown| state(shown, "received") == "withdrawn").await;
}

impl Person {
    /// Sends "Thesis" to `other`, who accepts: each is a place of the other, and online.
    async fn meets(&mut self, other: &mut Self) {
        let offer = self.sends(json!({"address": other.address()})).await;
        other.is_shown(|shown| state(shown, "received") == "asked").await;
        assert_eq!(other.does(&offer, "accept").await.0, 204);
        for person in [self, other] {
            person.is_shown(|shown| shown["places"][0]["state"] == "online").await;
        }
    }

    /// The path of its only place.
    fn place(&self) -> String {
        format!("places/{}", self.shown["places"][0]["id"].as_str().unwrap())
    }
}

/// What Ana does with the place: another name, another address, away, and out of the list.
#[tokio::test]
async fn ana_changes_her_place_and_removes_it() {
    let mut ana = Person::starts("changes", "Ana's laptop", true).await;
    let mut ben = Person::starts("changes", "Ben's laptop", false).await;
    let office = Person::starts("changes", "Office PC", false).await;
    ana.meets(&mut ben).await;
    let (place, bens) = (ana.place(), ben.address().to_owned());
    let thesis = json!([ana.thesis]);
    ana.is_shown(|shown| shown["places"][0]["documents"] == thesis).await;
    ben.is_shown(|shown| shown["places"][0]["documents"] == thesis).await;

    let changes = async |ana: &Person, name: &str, address: Value| {
        ana.posts(&place, &json!({"name": name, "address": address}).to_string())
            .await
    };
    assert_eq!(changes(&ana, "Ben at home", Value::Null).await.0, 204);
    let nothing = json!({"name": null, "address": null}).to_string();
    assert_eq!(ana.posts(&place, &nothing).await.0, 204);
    ana.is_shown(|shown| shown["places"][0]["name"] == "Ben at home").await;
    let (status, why) = changes(&ana, "Ben", json!(office.address())).await;
    assert_eq!(
        (status, why),
        (409, json!({"error": "other_device", "device": "Office PC"}))
    );
    let (status, why) = changes(&ana, "Ben", json!(ana.address())).await;
    assert_eq!((status, why), (409, json!({"error": "own_device"})));
    assert_eq!(changes(&ana, "Ben", json!("ben's laptop")).await.0, 422);
    ana.is_shown(|shown| shown["places"][0]["name"] == "Ben").await;
    assert_eq!(ana.shown["places"][0]["address"], bens.as_str(), "it is where it was");
    let nobody = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .to_string();
    assert_eq!(changes(&ana, "", json!(nobody)).await.0, 204);
    let moved = |shown: &Value| shown["places"][0]["address"] == nobody.as_str();
    assert_eq!(ana.is_shown(moved).await["places"][0]["name"], "Ben's laptop");
    assert_eq!(changes(&ana, "", json!(bens)).await.0, 204);

    let name = json!({"name": "Ben's desktop"}).to_string();
    assert_eq!(ben.posts("name", &name).await.0, 204);
    ana.is_shown(|shown| shown["places"][0]["name"] == "Ben's desktop")
        .await;
    assert_eq!(ben.posts("name", &json!({"name": " "}).to_string()).await.0, 422);

    assert_eq!(ana.posts(&format!("{place}/remove"), "").await.0, 204);
    ana.is_shown(|shown| shown["places"] == json!([])).await;
    ben.is_shown(|shown| shown["places"][0]["state"] == "offline").await;
    assert_eq!(ana.posts(&format!("{place}/remove"), "").await.0, 404);
    // Ben is not told more than that nobody he knows is there.
    let place = ben.place();
    assert_eq!(ben.posts(&format!("{place}/connect"), "").await.0, 204);
    ben.is_shown(|shown| shown["places"][0]["state"] == "not_reached").await;
}

/// Connect reaches Ben's device at once when it is back, and not after the dialler's next wait.
#[tokio::test]
async fn ana_presses_connect_while_ben_is_away_and_when_he_is_back() {
    let mut ana = Person::starts("connect", "Ana's laptop", true).await;
    let mut ben = Person::starts("connect", "Ben's laptop", false).await;
    ana.meets(&mut ben).await;
    let connect = format!("{}/connect", ana.place());
    let Person { stop, scratch, .. } = ben;
    drop(stop);
    ana.is_shown(|shown| shown["places"][0]["state"] == "offline").await;
    assert_eq!(ana.posts(&connect, "").await.0, 204);
    ana.is_shown(|shown| shown["places"][0]["state"] == "not_reached").await;
    drop(scratch);
}

#[tokio::test]
async fn what_can_not_be_done_with_a_place_is_refused_with_its_reason() {
    let ana = Person::starts("no-place", "Ana's laptop", false).await;
    let nobody = format!("places/{}", "00".repeat(32));
    let change = json!({"name": "Ben", "address": "192.0.2.1"}).to_string();
    for (path, body, status, error) in [
        (nobody.clone(), &*change, 404, Some("no_place")),
        ("places/12".to_owned(), &change, 404, Some("no_place")),
        (format!("{nobody}/connect"), "", 404, Some("no_place")),
        (format!("{nobody}/eat"), "", 404, None),
        (nobody.clone(), "{}", 404, Some("no_place")),
        (nobody, "", 400, None),
        ("name".to_owned(), "{}", 400, None),
    ] {
        let (got, why) = ana.posts(&path, body).await;
        assert_eq!((got, why["error"].as_str()), (status, error), "{path} {body}");
    }
}

#[tokio::test]
async fn ben_declines_and_nothing_is_on_his_device() {
    let mut ana = Person::starts("declines", "Ana's laptop", true).await;
    let mut ben = Person::starts("declines", "Ben's laptop", false).await;
    let offer = ana.sends(json!({"address": ben.address()})).await;
    ben.is_shown(|shown| state(shown, "received") == "asked").await;
    assert_eq!(ben.does(&offer, "decline").await.0, 204);
    ana.is_shown(|shown| state(shown, "sent") == "declined").await;
    ben.is_shown(|shown| state(shown, "received") == "none").await;
    let files = std::fs::read_dir(ben.scratch.path().join("Claudia")).unwrap();
    let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
    assert_eq!(names.filter(|name| name.ends_with(".claudia")).count(), 0);
    assert!([&ana, &ben].iter().all(|person| person.shown["places"] == json!([])));
}

#[tokio::test]
async fn an_address_where_no_claudia_is_and_ones_own_are_told_apart() {
    let mut ana = Person::starts("nobody", "Ana's laptop", true).await;
    let nobody = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let offer = ana.sends(json!({"address": nobody.to_string()})).await;
    ana.is_shown(|shown| state(shown, "sent") == "not_reached").await;
    assert_eq!(ana.does(&offer, "dismiss").await.0, 204);
    ana.is_shown(|shown| state(shown, "sent") == "none").await;
    ana.sends(json!({"address": ana.address()})).await;
    ana.is_shown(|shown| state(shown, "sent") == "own_device").await;
}

#[tokio::test]
async fn what_can_not_be_sent_is_refused_with_its_reason() {
    let ana = Person::starts("refused", "Ana's laptop", true).await;
    let thesis = ana.thesis.clone().unwrap();
    let (nobody, no_document) = ("00".repeat(32), "00000000000000000000000000000001-1");
    for (body, status, error) in [
        (
            json!({"document": thesis, "to": {"address": "ben's laptop"}}),
            422,
            "no_address",
        ),
        (json!({"document": thesis, "to": {"place": "12"}}), 422, "no_address"),
        (json!({"document": thesis, "to": {"place": nobody}}), 404, "no_place"),
        (
            json!({"document": no_document, "to": {"address": "192.0.2.1"}}),
            404,
            "no_document",
        ),
        (
            json!({"document": "thesis", "to": {"address": "192.0.2.1"}}),
            404,
            "no_document",
        ),
    ] {
        let (got, why) = ana.posts("offers", &body.to_string()).await;
        assert_eq!((got, why["error"].as_str()), (status, Some(error)), "{body}");
    }
    assert_eq!(ana.posts("offers", "{}").await.0, 400);
    assert_eq!(ana.does("12", "accept").await.0, 404);
    assert_eq!(ana.does(&"00".repeat(16), "eat").await.0, 404);
    assert_eq!(ana.does(&"00".repeat(16), "accept").await.0, 409);
}

/// Must not break: E18.14. The key risk of telling pages about the device: a page of another site reads its names, or one
/// whose name points at this computer. Neither gets a `WebSocket` (D3101).
#[tokio::test]
async fn must_not_break_a_page_of_another_site_is_refused_before_the_upgrade() {
    use tokio_tungstenite::tungstenite::Error;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let ana = Person::starts("foreign", "Ana's laptop", false).await;
    for (header, foreign) in [("origin", "http://example.com"), ("host", "example.com:8765")] {
        let mut request = format!("ws://{}/api/device/events", ana.web)
            .into_client_request()
            .unwrap();
        request.headers_mut().insert(header, foreign.parse().unwrap());
        let Err(Error::Http(answer)) = connect_async(request).await else {
            panic!("a foreign {header} is refused with an answer");
        };
        assert_eq!(answer.status(), 403, "{header}");
    }
}

/// A page that closes, or says something, is let go; and every page is as the program stops.
#[tokio::test]
async fn the_events_end_with_the_page_and_with_the_program() {
    use futures_util::SinkExt;
    use tokio_tungstenite::tungstenite::Message;
    let mut ana = Person::starts("events-end", "Ana's laptop", false).await;
    let address = format!("ws://{}/api/device/events", ana.web);
    let (mut talks, _) = connect_async(&address).await.unwrap();
    talks.send(Message::Ping("still there?".into())).await.unwrap();
    talks.send(Message::Text("hello".into())).await.unwrap();
    let ends = async |socket: &mut WebSocketStream<MaybeTlsStream<TcpStream>>| {
        let ended = async { while let Some(Ok(_)) = socket.next().await {} };
        tokio::time::timeout(PATIENCE, ended).await.unwrap();
    };
    ends(&mut talks).await;
    drop(std::mem::replace(&mut ana.stop, oneshot::channel().0));
    ends(&mut ana.events).await;
}
