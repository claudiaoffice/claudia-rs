//! Whatever happens and in whatever order it comes, every device has the same people and the same text (Taiga #1214).

use claudia_core::replication::Branch;
use proptest::prelude::*;
use proptest::sample::Index;

use super::*;
use crate::host::MainFingerprint;

/// Ana's laptop and her desktop; and three on which somebody can come in as Ben.
const DEVICES: usize = 5;
const ANAS: usize = 2;

/// One thing that happens.
#[derive(Debug, Clone)]
enum Event {
    /// Ana invites Ben on one of her devices, or makes him a new code.
    Invite { device: usize, looks_only: bool },
    /// Somebody comes in as Ben with one of the codes, on a device where nobody did yet, if they can.
    ComeIn { device: usize, code: Index },
    /// Somebody types, in a session that stays open until the text is read.
    Type { device: usize },
    /// `to` gets part of what `from` has, in any order.
    Sync { from: usize, to: usize, things: Vec<Index> },
    /// `to` gets all of it.
    SyncAll { from: usize, to: usize },
}

fn event() -> impl Strategy<Value = Event> {
    let device = 0..DEVICES;
    let things = proptest::collection::vec(any::<Index>(), 1..12);
    prop_oneof![
        1 => (0..ANAS, any::<bool>()).prop_map(|(device, looks_only)| Event::Invite { device, looks_only }),
        2 => (ANAS..DEVICES, any::<Index>()).prop_map(|(device, code)| Event::ComeIn { device, code }),
        3 => device.clone().prop_map(|device| Event::Type { device }),
        2 => (device.clone(), device.clone(), things).prop_map(|(from, to, things)| Event::Sync { from, to, things }),
        3 => (device.clone(), device).prop_map(|(from, to)| Event::SyncAll { from, to }),
    ]
}

/// The main text, with all it is made of, as every device where its user counts has it.
fn main_of(device: &mut Device) -> MainFingerprint {
    device.text();
    device.host.main_fingerprint().unwrap()
}

/// Everybody passes everything on, until nobody has anything new: Ana's devices say who came in meanwhile.
fn everybody_meets(devices: &mut [Device]) {
    loop {
        let before: Vec<usize> = devices.iter_mut().map(|device| device.has().len()).collect();
        for from in 0..devices.len() {
            let things = devices[from].has();
            for (to, device) in devices.iter_mut().enumerate() {
                if to != from {
                    for thing in &things {
                        device.takes(thing);
                    }
                }
            }
        }
        let after: Vec<usize> = devices.iter_mut().map(|device| device.has().len()).collect();
        if before == after {
            return;
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: ProptestConfig::default().cases / 5, ..ProptestConfig::default() })]

    /// Must not break: E18.14. The key risk of judging again: two devices that have the same differ in who is a user or in the
    /// text, by the order in which it came.
    #[test]
    fn must_not_break_every_device_has_the_same_people_and_text(
        events in proptest::collection::vec(event(), 1..24),
        order in any::<u64>(),
    ) {
        let name = |device: usize| format!("agreeing-{device}");
        let mut devices: Vec<Device> = (0..ANAS).map(|device| Device::anas(&name(device))).collect();
        devices.extend((ANAS..DEVICES).map(|device| Device::locked(&name(device))));
        let mut codes = Vec::new();
        for (number, event) in events.into_iter().enumerate() {
            match event {
                Event::Invite { device, looks_only } => {
                    let role = if looks_only { Role::Viewer } else { Role::Editor };
                    codes.extend(devices[device].invites_ben(role));
                }
                Event::ComeIn { device, code } if !codes.is_empty() && devices[device].window.is_none() => {
                    let _in_or_refused = devices[device].ben_comes_in(code.get(&codes));
                }
                Event::Type { device } => {
                    let _typed_or_refused = devices[device].types(&format!("{number} "));
                }
                Event::Sync { from, to, things } if from != to => {
                    let has = devices[from].has();
                    for thing in &things { devices[to].takes(thing.get(&has)); }
                }
                Event::SyncAll { from, to } if from != to => {
                    let has = devices[from].has();
                    for thing in &has { devices[to].takes(thing); }
                }
                _ => {}
            }
        }
        everybody_meets(&mut devices);
        // Somebody who opens it only now, having got everything in another order.
        let mut late = Device::locked(&name(DEVICES));
        let mut things = devices[0].has();
        things.sort_by_key(|thing| sha256(&[format!("{thing:?}").as_bytes(), &order.to_be_bytes()].concat()));
        for thing in &things { late.takes(thing); }
        late.signs_in(founder(THESIS).holder());
        devices.push(late);

        let (people, main) = (devices[0].host.listed_people(), main_of(&mut devices[0]));
        prop_assert!(people.iter().all(|person| person.invited != Some(InvitationState::Unconfirmed)));
        for (number, device) in devices.iter_mut().enumerate().filter(|(_, device)| device.window.is_some()) {
            prop_assert_eq!(&device.host.listed_people(), &people, "{}", number);
            if device.host.why_out().is_none() {
                prop_assert_eq!(&main_of(device), &main, "{}", number);
                prop_assert_eq!(device.host.replica().unwrap().claims(&Branch::Main), [] as [&_; 0]);
            }
        }
    }
}
