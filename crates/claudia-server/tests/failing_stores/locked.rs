//! A store that fails while the document is locked, or as it is (D3093, D3267): the document closes, as at any other time.

use claudia_core::replication::{AllowAll, AuthorId, Branch, DotRange, Replica};
use claudia_core::storage::SealedLock;
use claudia_server::host::{DocumentHost, LockEntries, RequestToken, TextEdit, WindowCharId};
use claudia_server::program::Settings;

use crate::failing_store::{FailingStore, Then};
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
