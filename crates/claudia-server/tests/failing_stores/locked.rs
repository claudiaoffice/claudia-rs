//! A store that fails while the document is locked, or as it is (D3093, D3267): the document closes, as at any other time.

use claudia_core::replication::{AllowAll, AuthorId, Branch, DotRange, Replica};
use claudia_core::storage::{MemoryStore, SealedLock, Store};
use claudia_server::host::{DocumentHost, LockEntries, RequestToken, Sealing, TextEdit, ToPeer, WindowCharId};
use claudia_server::program::Settings;

use crate::failing_store::{FailingStore, Then, kept};
use crate::sealed_document::{DEVICE, NewDocument, nothing_but_a_paragraph};
use crate::{LETTER, NOW, Scratch, opened, steps_of_a_peer};

fn locked(scratch: &Scratch, store: FailingStore) -> DocumentHost<FailingStore> {
    DocumentHost::open(scratch.folder(), &Settings::default(), |_| Ok(store)).unwrap()
}

#[test]
fn a_locked_document_whose_store_fails_as_something_comes_closes_and_counts_as_crashed() {
    let steps = steps_of_a_peer(&["hello"]);
    let mut peer = Replica::new(claudia_core::replication::OpeningId::from_random(5));
    peer.receive(steps[0].unseal().unwrap(), &AllowAll).unwrap();
    let holds = vec![DotRange::of(steps[0].id)];
    let claim = SealedLock::seal(peer.claim(AuthorId(5), 0, &Branch::Main, holds).unwrap());
    for step_fails in [false, true] {
        let scratch = Scratch::new(&format!("locked-fails-{step_fails}"));
        let mut store = FailingStore::default();
        if step_fails {
            store.fails_after(1, Then::Fail);
        } else {
            store.locks_from = Some(0);
        }
        let mut host = locked(&scratch, store);
        host.receive(None, &steps[0], NOW).unwrap();
        assert!(!host.store_failed());
        if step_fails {
            host.receive(None, &steps[1], NOW).unwrap();
            assert!(!host.have().steps.contains(steps[1].id));
        } else {
            let entries = LockEntries {
                entries: vec![claim.clone()],
                floor: None,
            };
            host.receive_locks(None, &entries, NOW).unwrap();
            assert!(!host.have().locks.contains(claim.id));
        }
        assert!(host.store_failed());
        assert!(host.close(NOW).store_failed);
        assert!(scratch.folder().is_after_a_crash());
    }
}

/// Were it to go on, the steps of that opening would come, and nobody could check them at the next start.
#[test]
fn a_locked_document_that_can_t_keep_who_opened_it_closes() {
    let new = NewDocument::draw();
    let made = new.make_in(MemoryStore::default(), nothing_but_a_paragraph());
    let records = kept(made.store().openings());
    for fails in [false, true] {
        let scratch = Scratch::new(&format!("keeps-no-opening-{fails}"));
        let mut people = MemoryStore::default();
        crate::signed_in::add_people(&mut people, new.id);
        let mut store = FailingStore::holding(people);
        store.keeps_no_opening = fails;
        let sealing = Some(Sealing::new(new.id.creating_step(), DEVICE));
        let folder = scratch.folder();
        let opened = DocumentHost::open_sealed(folder, &Settings::default(), sealing, |_| Ok(store));
        let mut host = opened.unwrap();
        host.take_openings(None, records.clone(), NOW);
        assert_eq!(host.store_failed(), fails);
        let ids: Vec<_> = records.iter().map(|record| record.id).collect();
        assert_eq!(host.opening_records(&ids).unwrap().len(), usize::from(!fails));
    }
}

/// The words typed are saved, and the next start recovers them.
#[test]
fn a_document_that_can_t_finish_what_is_typed_as_it_is_locked_closes_instead() {
    let scratch = Scratch::new("lock-fails");
    let mut store = FailingStore::default();
    store.fails_after(1, Then::Fail);
    let mut host = opened(&scratch, store);
    let steps = steps_of_a_peer(&[]);
    host.receive(None, &steps[0], NOW).unwrap();
    let window = host.attach(NOW).unwrap().0.window;
    let edit = TextEdit {
        after: Some(WindowCharId::Real(LETTER.creating_step())),
        remove: None,
        text: "Hi".to_owned(),
    };
    let (done, _) = host.replace_text(window, RequestToken("1".to_owned()), edit, NOW);
    assert!(done.is_ok(), "{done:?}");
    let user = host.user();
    host.lock(NOW);
    assert!(host.store_failed());
    assert_eq!(host.user(), user);
    assert!(host.close(NOW).store_failed);
    assert_eq!(scratch.listed().len(), 1);
}

/// The last place is removed, and the claim of whoever was typing there is let go: that it can't be written closes the document.
#[test]
fn a_claim_that_can_t_be_let_go_closes_the_document() {
    let steps = steps_of_a_peer(&["hello"]);
    let mut peer = Replica::new(claudia_core::replication::OpeningId::from_random(5));
    for step in &steps {
        peer.receive(step.unseal().unwrap(), &AllowAll).unwrap();
    }
    // Somebody who counts, on another device.
    let author = crate::signed_in::founding_author(LETTER);
    let holds = vec![DotRange::of(steps[1].id)];
    let claim = SealedLock::seal(peer.claim(author, 0, &Branch::Main, holds).unwrap());
    let somebody = ToPeer {
        device: claudia_encrypt::DeviceId([3; 32]),
        replaces_one: false,
    };
    for fails in [false, true] {
        let scratch = Scratch::new(&format!("let-go-fails-{fails}"));
        let mut store = FailingStore::default();
        store.locks_from = fails.then_some(1);
        let mut host = opened(&scratch, store);
        for step in &steps {
            host.receive(None, step, NOW).unwrap();
        }
        let entries = LockEntries {
            entries: vec![claim.clone()],
            floor: None,
        };
        host.receive_locks(None, &entries, NOW).unwrap();
        let (connection, _, _) = host.attach_connection(somebody, NOW);
        host.caught_up_received(connection, NOW);
        host.detach_connection(connection);
        assert!(!host.store_failed());
        host.no_place_left(NOW);
        assert_eq!(host.store_failed(), fails);
    }
}
