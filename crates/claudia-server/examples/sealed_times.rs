//! How long a sealed document takes (D3274): `cargo run --release -p claudia-server --example sealed_times -- [openings] [steps in each]`. It
//! makes a document, opens it as a locked device does, reads it as who signs in, and takes it in as a first copy.

#![expect(clippy::print_stdout, reason = "it says what it measured")]

use std::error::Error;
use std::sync::Arc;
use std::time::Instant;

use claudia_core::people::{PeopleChange, PeopleRecord};
use claudia_core::replication::{AllowAll, Dot, Key, OpeningId, Primitive, Primitives, Replica, VersionVector};
use claudia_core::storage::{Checks, Keeper, MemoryStore, Seals, Store};
use claudia_encrypt::{DeviceId, EpochKeys, OpeningKey, ReceivingKeyPair, SigningKeyPair};
use claudia_server::people_records;
use claudia_server::sealed::{DocumentBytes, DocumentChecks, DocumentSeals, Openers, OwnOpening};

fn typing(text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: text.to_owned(),
    }])
}

#[expect(clippy::too_many_lines, reason = "one thing after the other, each measured")]
fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1).map(|argument| argument.parse::<usize>());
    let openings = arguments.next().transpose()?.unwrap_or(1000);
    let steps = arguments.next().transpose()?.unwrap_or(10);

    let signing = Arc::new(SigningKeyPair::draw()?);
    let user = people_records::user_of(&people_records::public_key(&signing));
    let first = Arc::new(OpeningKey::draw()?);
    let document = Dot {
        opening: OpeningId::from_bytes(first.id()),
        counter: 1,
    };
    let founded = PeopleRecord {
        signer: people_records::public_key(&signing),
        knew: [].into(),
        change: PeopleChange::Founded {
            document,
            user,
            name: "Ana".to_owned(),
            keys: people_records::public_keys(&signing, &ReceivingKeyPair::draw()?)?,
        },
    };
    let record = people_records::id_of(&people_records::signed(&founded, &signing)?);
    let people = claudia_core::people::People::of(record, &[(record, founded)].into()).ok_or("no people")?;
    let keys = EpochKeys::known_to_everybody(DocumentBytes::of(document).as_bytes());
    let checks: Arc<dyn Checks> = Arc::new(DocumentChecks::new(document));
    let seals = |key: &Arc<OpeningKey>, openers: Openers| -> Arc<dyn Seals> {
        let own = OwnOpening {
            key: Arc::clone(key),
            user,
            signing: Arc::clone(&signing),
            device: DeviceId([4; 32]),
            knew: [].into(),
        };
        Arc::new(DocumentSeals::new(document, (record, keys.clone()), openers, Some(own)))
    };

    let begun = Instant::now();
    let mut keeper = Keeper::open_checked(MemoryStore::default(), Arc::clone(&checks))?.0;
    // Each opening writes on its own, as if apart, so that making them takes no time that grows with the square of their number.
    let mut everything = MemoryStore::default();
    for number in 0..openings {
        let key = if number == 0 {
            Arc::clone(&first)
        } else {
            Arc::new(OpeningKey::draw()?)
        };
        let opening = OpeningId::from_bytes(key.id());
        let mut replica = Replica::unlock_sealed(
            opening,
            keeper.clone(),
            Some(seals(&key, Openers::default())),
            &AllowAll,
        )
        .map_err(|error| error.error.to_string())?;
        if number == 0 {
            replica.create(user, 0, typing("a"), &AllowAll)?;
            keeper = replica.keeper().clone();
        } else {
            let mut openers = Openers::default();
            openers.judge(&keeper.openings()?, &keys, &people);
            replica
                .read_with(seals(&key, openers), &AllowAll)
                .map_err(|error| error.to_string())?;
            for _ in 0..steps {
                replica.make(user, 0, typing("some words "), &AllowAll)?;
            }
        }
        for record in replica.store().openings()? {
            if record.id == opening {
                everything.add_opening(record)?;
            }
        }
        for step in replica.store().missing_from(&VersionVector::default())? {
            if step.id.opening == opening {
                everything.append(step)?;
            }
        }
    }
    let all = everything.missing_from(&VersionVector::default())?;
    let bytes: usize = all.iter().map(|step| step.bytes.len()).sum();
    println!(
        "{} openings, {} steps of {} bytes on average, made in {:.1?}",
        openings,
        all.len(),
        bytes / all.len(),
        begun.elapsed()
    );

    let begun = Instant::now();
    let (kept, taken_back) = Keeper::open_checked(everything.clone(), Arc::clone(&checks))?;
    println!(
        "opened locked: {:.2?} ({} taken back)",
        begun.elapsed(),
        taken_back.len()
    );

    let begun = Instant::now();
    let mut openers = Openers::default();
    openers.judge(&kept.openings()?, &keys, &people);
    println!("judged who opened what: {:.2?}", begun.elapsed());
    let key = Arc::new(OpeningKey::draw()?);
    let opening = OpeningId::from_bytes(key.id());
    let replica = Replica::unlock_sealed(opening, kept, Some(seals(&key, openers)), &AllowAll)
        .map_err(|error| error.error.to_string())?;
    println!(
        "read as who signs in, with that: {:.2?} ({} steps)",
        begun.elapsed(),
        replica.history().steps().len()
    );

    let begun = Instant::now();
    let (mut copy, _) = Keeper::open_checked(MemoryStore::default(), checks)?;
    for record in everything.openings()? {
        copy.keep_opening(record)?;
    }
    for step in all {
        let envelope = copy.read_step(&step)?;
        copy.keep_step(envelope, step).map_err(|error| error.error)?;
    }
    println!(
        "taken in as a first copy, without the disk: {:.2?} ({} kept)",
        begun.elapsed(),
        copy.number_kept()
    );
    Ok(())
}
