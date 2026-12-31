//! Position keys (P2P design, decision 8; D3047): places in an ordered list that are made between two others.

use serde::{Deserialize, Serialize};

use super::OpeningId;

/// The last byte of every key made here. A key that ends in a byte greater than 0 always has room after it before
/// the next longer key: no key stands between `[5]` and `[5, 0]`, but many stand between `[5, 128]` and `[5, 129]`.
const END: u8 = 0x80;

/// A place in an ordered list: a fraction in base 256, its digits compared one by one, shorter keys first among keys
/// that start alike. Keys are made between two others where a step is made, and every replica sorts them alike. Two
/// things with an equal key stand in the order of their dots.
///
/// A key made here is the shortest fraction between its neighbours, then the opening that made it, then the item's
/// number in its move: the items one step places at one spot share a beginning that no other opening's key has, so two
/// moves made at once never interleave. Keys from peers are taken as they are; any bytes sort.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PositionKey(pub Vec<u8>);

impl PositionKey {
    /// `count` keys in order, each after `before` and before `after`, made by `opening`: `None` stands for the start or
    /// the end of the list. Where `after` is not greater than `before`, it is passed over and the keys go after
    /// `before`.
    #[must_use]
    pub fn between(before: Option<&Self>, after: Option<&Self>, opening: OpeningId, count: u32) -> Vec<Self> {
        let lower = before.map_or(&[][..], |key| key.0.as_slice());
        let upper = after.map(|key| key.0.as_slice()).filter(|upper| *upper > lower);
        let mut prefix = midpoint(lower, upper);
        prefix.extend_from_slice(&opening.to_bytes());
        (1..=count)
            .map(|number| {
                let mut key = prefix.clone();
                key.extend_from_slice(&number.to_be_bytes());
                key.push(END);
                Self(key)
            })
            .collect()
    }
}

/// The shortest digits greater than `lower` and less than `upper`, `None` being past every key, such that every key
/// that starts with them is so too. `upper` is greater than `lower`.
fn midpoint(lower: &[u8], mut upper: Option<&[u8]>) -> Vec<u8> {
    let mut digits = Vec::new();
    for position in 0.. {
        let low = u16::from(lower.get(position).copied().unwrap_or(0));
        // An `upper` that ends here is `lower` and zeros, from a peer: nothing stands between, so it is passed over.
        let high = upper
            .and_then(|upper| upper.get(position))
            .map_or(256, |&digit| u16::from(digit));
        if high > low + 1 {
            digits.push(digit(low.midpoint(high)));
            break;
        }
        digits.push(digit(low));
        if high == low + 1 {
            // From here on every key is below `upper`: it is smaller at this digit.
            upper = None;
        }
    }
    digits
}

/// A digit below 256.
fn digit(value: u16) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::PositionKey;
    use crate::replication::OpeningId;

    const ANA: OpeningId = OpeningId::from_random(0xa11a);
    const BEN: OpeningId = OpeningId::from_random(0xbe11);

    fn one(before: Option<&PositionKey>, after: Option<&PositionKey>, opening: OpeningId) -> PositionKey {
        PositionKey::between(before, after, opening, 1).remove(0)
    }

    #[test]
    fn a_key_in_an_empty_list_is_the_middle_of_all_keys() {
        assert_eq!(one(None, None, ANA).0[0], 128);
    }

    #[test]
    fn keys_of_one_move_stand_in_order_between_their_neighbours() {
        let first = one(None, None, ANA);
        let last = one(Some(&first), None, ANA);
        let keys = PositionKey::between(Some(&first), Some(&last), BEN, 3);
        assert!(first < keys[0] && keys[0] < keys[1] && keys[1] < keys[2] && keys[2] < last);
    }

    #[test]
    fn a_key_goes_between_two_keys_that_differ_by_one_digit() {
        let low = PositionKey(vec![5, 255, 7]);
        let high = PositionKey(vec![6, 1]);
        let key = one(Some(&low), Some(&high), ANA);
        assert!(low < key && key < high, "{key:?}");
    }

    #[test]
    fn a_key_goes_between_a_key_and_one_that_continues_it() {
        let low = PositionKey(vec![5]);
        let high = PositionKey(vec![5, 0, 0, 7]);
        let key = one(Some(&low), Some(&high), ANA);
        assert!(low < key && key < high, "{key:?}");
    }

    #[test]
    fn a_key_after_a_key_that_only_zeros_continue_goes_after_both() {
        let low = PositionKey(vec![5]);
        let high = PositionKey(vec![5, 0]);
        let key = one(Some(&low), Some(&high), ANA);
        assert!(key > high, "{key:?}");
    }

    #[test]
    fn an_upper_key_not_above_the_lower_one_is_passed_over() {
        let low = PositionKey(vec![9]);
        let key = one(Some(&low), Some(&PositionKey(vec![3])), ANA);
        assert!(key > low);
        assert_eq!(key, one(Some(&low), None, ANA));
    }

    #[test]
    fn moves_of_two_devices_to_one_place_at_once_never_interleave() {
        let first = one(None, None, ANA);
        let last = one(Some(&first), None, ANA);
        let mut keys: Vec<(PositionKey, OpeningId)> = PositionKey::between(Some(&first), Some(&last), ANA, 3)
            .into_iter()
            .map(|key| (key, ANA))
            .chain(
                PositionKey::between(Some(&first), Some(&last), BEN, 3)
                    .into_iter()
                    .map(|key| (key, BEN)),
            )
            .collect();
        keys.sort();
        let openings: Vec<OpeningId> = keys.into_iter().map(|(_, opening)| opening).collect();
        assert_eq!(openings, [ANA, ANA, ANA, BEN, BEN, BEN]);
    }

    fn key() -> impl Strategy<Value = PositionKey> {
        proptest::collection::vec(any::<u8>(), 0..6).prop_map(PositionKey)
    }

    proptest! {
        #[test]
        fn a_key_made_between_two_keys_stands_between_them(
            mut low in key(),
            mut high in key(),
            opening in any::<u64>(),
            count in 1..4_u32,
        ) {
            // Keys made here end in a byte other than 0; nothing stands between [5] and [5, 0].
            low.0.push(1);
            high.0.push(1);
            prop_assume!(low != high);
            if high < low {
                std::mem::swap(&mut low, &mut high);
            }
            let keys = PositionKey::between(Some(&low), Some(&high), OpeningId::from_random(opening.into()), count);
            prop_assert!(low < keys[0]);
            prop_assert!(keys.windows(2).all(|pair| pair[0] < pair[1]));
            prop_assert!(keys[keys.len() - 1] < high);
        }
    }
}
