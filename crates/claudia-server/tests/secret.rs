//! What somebody can read who found a document's file and has no password for it (D3193): its cover, and nothing else.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod common;
mod new_document;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use claudia_core::people::Role;
use claudia_core::storage::Store;
use claudia_document_file::read;
use claudia_encrypt::{DeviceId, PasswordCost, ReceivingKeyPair, Secret, random};
use claudia_server::documents::Documents;
use claudia_server::host::{AttachedWindow, Invitee, RequestToken, TextEdit, WindowCharId};
use claudia_server::program::{DataFolder, DocumentId};
use claudia_server::sealed::{DocumentBytes, OwnKeys, PeoplePart};
use common::Scratch;
use new_document::new_document;

fn started(data: &Path) -> Documents {
    let documents = Documents::new(DataFolder::lock(data).unwrap())
        .with_password_cost(PasswordCost::cheap())
        .sealed_on(DeviceId([4; 32]));
    documents.open_all().unwrap();
    documents
}

fn file(data: &Path) -> PathBuf {
    data.join("Claudia").join("Thesis.claudia")
}

async fn types(window: &AttachedWindow, text: &str) {
    let edit = TextEdit {
        after: Some(WindowCharId::Real(window.document().creating_step())),
        remove: None,
        text: text.to_owned(),
    };
    window.replace_text(RequestToken("1".to_owned()), edit).await.unwrap();
    // The end of the typing is kept.
    window.shown_text().await.unwrap();
}

/// "Thesis", in which Ana wrote and invited Ben, who came in and wrote too; and what the two wrote and are called.
async fn written_by_two(data: &Path) -> (DocumentId, Vec<&'static str>) {
    let ana = started(data);
    let window = ana.create(new_document("Annabelle", "Thesis")).await.unwrap();
    let id = window.document();
    types(&window, "marshland").await;
    let ben = Invitee::New {
        name: "Benedict".to_owned(),
        role: Role::Editor,
    };
    let code = ana.invite(window.people_requests(), ben).await.unwrap();
    drop(window);
    ana.stop().await;
    drop(ana);
    let ben = started(data);
    let window = ben
        .open_with_code(id, "Benedict", code.shown().as_ref(), "Garden-2028")
        .await
        .unwrap();
    types(&window, "heron").await;
    drop(window);
    ben.stop().await;
    drop(ben);
    // Ana's claudia confirms him, and begins an epoch for that.
    let ana = started(data);
    let window = ana.open_as(id, "Annabelle", "Thesis-2027").await.unwrap();
    types(&window, "reeds").await;
    drop(window);
    ana.stop().await;
    (id, vec!["marshland", "heron", "reeds", "Annabelle", "Benedict"])
}

/// The bytes that the base64 in `text` stands for, as far as it is some: everything the file has that isn't in plain letters.
fn decoded(text: &str) -> Vec<u8> {
    let value = |byte: u8| -> Option<u32> {
        Some(u32::from(match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        }))
    };
    let mut bytes = Vec::new();
    for word in text.split('"') {
        let digits: Option<Vec<u32>> = word.trim_end_matches('=').bytes().map(value).collect();
        for four in digits.unwrap_or_default().chunks(4) {
            let all = (0..4).fold(0, |all, at| all << 6 | four.get(at).copied().unwrap_or_default());
            bytes.extend(all.to_be_bytes()[1..].iter().take(four.len().saturating_sub(1)));
        }
    }
    bytes
}

fn holds(bytes: &[u8], word: &str) -> bool {
    bytes.windows(word.len()).any(|bytes| bytes == word.as_bytes())
}

/// Must not break: E18.9. The key risk of the whole story: somebody finds the file, on a stick or in a cloud folder, and reads in it.
#[tokio::test]
async fn must_not_break_whoever_finds_the_file_reads_its_cover_and_nothing_else() {
    let scratch = Scratch::new("secret");
    let (id, words) = written_by_two(scratch.path()).await;
    let text = std::fs::read_to_string(file(scratch.path())).unwrap();
    let bytes = decoded(&text);
    assert!(bytes.len() > 10_000, "there is much to look through: {}", bytes.len());
    for word in words {
        assert!(!text.contains(word) && !holds(&bytes, word), "{word} is in the clear");
    }
    assert!(!holds(&bytes, "Thesis"), "the title is in the cover alone");

    // All a claudia could do with keys of its own: it opens no key, no record and no opening.
    let store = read(&file(scratch.path())).unwrap();
    let Ok(kept) = store.people();
    let own = OwnKeys {
        secret: Secret::new(random::bytes().unwrap()),
        receiving: vec![ReceivingKeyPair::draw().unwrap()],
    };
    let mut part = PeoplePart::new(DocumentBytes::of(id.creating_step()), Arc::new(own));
    part.take_in(&kept);
    assert_eq!((part.read().records.len(), part.read().keys.epochs().count()), (0, 0));
    assert!(kept.records.len() > 6 && kept.epoch_keys.len() > 2);

    // Ana's own password still opens everything.
    let ana = started(scratch.path());
    let window = ana.open_as(id, "Annabelle", "Thesis-2027").await.unwrap();
    let shown = window.shown_text().await.unwrap().paragraphs;
    let shown: String = shown
        .into_iter()
        .flat_map(|paragraph| paragraph.chunks)
        .map(|chunk| chunk.text)
        .collect();
    for word in ["marshland", "heron", "reeds"] {
        assert!(shown.contains(word), "{word} in {shown}");
    }
    drop(window);
    ana.stop().await;
}

/// Must not break: E18.9. The key risk of an invitation that is confirmed: whoever kept the code goes on reading with its keys.
#[tokio::test]
async fn must_not_break_what_is_written_after_ben_was_confirmed_is_sealed_with_new_keys() {
    let scratch = Scratch::new("secret-epochs");
    written_by_two(scratch.path()).await;
    let store = read(&file(scratch.path())).unwrap();
    let Ok(openings) = store.openings();
    let epochs: std::collections::BTreeSet<_> = openings
        .iter()
        .map(|record| claudia_server::sealed::epoch_of(&record.bytes).unwrap())
        .collect();
    assert_eq!(openings.len(), 3);
    assert_eq!(epochs.len(), 2, "Ana's last opening has the keys that no code opened");
}

/// Every file below `folder`.
fn files_below(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(files_below(&path));
        } else {
            files.push(path);
        }
    }
    files
}

/// Must not break: E18.9. The key risk of a stolen laptop: what stands beside the file, such as what Ana was typing as claudia was killed, or who wrote.
#[tokio::test]
async fn must_not_break_nothing_beside_the_file_says_what_is_written_or_by_whom() {
    let scratch = Scratch::new("secret-beside");
    let (id, mut words) = written_by_two(scratch.path()).await;
    let ana = started(scratch.path());
    let window = ana.open_as(id, "Annabelle", "Thesis-2027").await.unwrap();
    let edit = TextEdit {
        after: Some(WindowCharId::Real(id.creating_step())),
        remove: None,
        text: "cormorant".to_owned(),
    };
    window.replace_text(RequestToken("1".to_owned()), edit).await.unwrap();
    words.push("cormorant");
    // While she types: as a kill leaves it.
    let files = files_below(scratch.path());
    let session = files.iter().find(|file| {
        file.file_name()
            .is_some_and(|name| name.to_string_lossy().contains("session"))
    });
    assert!(
        session.is_some_and(|file| std::fs::metadata(file).unwrap().len() > 50),
        "it is saved: {files:?}"
    );
    for file in &files {
        // Claudia holds these while it runs, and Windows then lets nobody read them: there is nothing in them.
        if file.ends_with("lock") || file.ends_with(".claudia-lock") {
            assert_eq!(std::fs::metadata(file).unwrap().len(), 0, "{}", file.display());
            continue;
        }
        let bytes = std::fs::read(file).unwrap();
        let decoded = decoded(&String::from_utf8_lossy(&bytes));
        for word in &words {
            assert!(
                !holds(&bytes, word) && !holds(&decoded, word),
                "{word} in {}",
                file.display()
            );
        }
    }
    drop(window);
    ana.stop().await;
}
