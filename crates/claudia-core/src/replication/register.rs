//! Registers (P2P design, decision 11; D3037, D3048): one value per property, set as a whole.

use std::collections::BTreeMap;

use super::{Dot, Stamp, Value};

/// One property's value. Every set names the sets it replaces, the ones its author saw standing; sets that no other
/// set replaced stand together, and the one with the greatest stamp is the value (D3037). The others are the sets
/// that lost: made at once with the winner, without seeing it. They stay until a set that saw them replaces them, so
/// every replica that has the same steps has the same register, in whatever order they came.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Register {
    /// The sets that stand, by the id of their step.
    standing: BTreeMap<Dot, Set>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Set {
    stamp: Stamp,
    value: Option<Value>,
}

impl Register {
    /// The value: that of the standing set with the greatest stamp. `None` when the register was never set or was
    /// cleared.
    #[must_use]
    pub fn value(&self) -> Option<&Value> {
        self.winner().and_then(|(_, set)| set.value.as_ref())
    }

    /// The step of the set that gives the value, with its stamp; `None` when the register was never set.
    #[must_use]
    pub fn winning(&self) -> Option<(Dot, Stamp)> {
        self.winner().map(|(&id, set)| (id, set.stamp))
    }

    /// The steps of the sets that stand: what a new set replaces.
    #[must_use]
    pub fn standing(&self) -> Vec<Dot> {
        self.standing.keys().copied().collect()
    }

    /// The sets that lost to the value (D3037), by the id of their step, with the value each would have set: the
    /// authors to be told. This is state, not an event: a set stays here until a set that saw it replaces it.
    pub fn losers(&self) -> impl Iterator<Item = (Dot, Option<&Value>)> {
        let winner = self.winner().map(|(&id, _)| id);
        self.standing
            .iter()
            .filter(move |&(&id, _)| Some(id) != winner)
            .map(|(&id, set)| (id, set.value.as_ref()))
    }

    /// Takes in the set of step `id`, with `stamp`, to `value`, replacing the sets of `replaces`. A step that sets
    /// one register twice keeps the last. A set named in `replaces` that is not here, refused or a peer's mistake, is
    /// passed over.
    pub(crate) fn set(&mut self, id: Dot, stamp: Stamp, value: Option<Value>, replaces: &[Dot]) {
        for replaced in replaces {
            self.standing.remove(replaced);
        }
        self.standing.insert(id, Set { stamp, value });
    }

    fn winner(&self) -> Option<(&Dot, &Set)> {
        self.standing.iter().max_by_key(|&(&id, set)| (set.stamp, id))
    }
}

#[cfg(test)]
mod tests {
    use super::Register;
    use crate::replication::{Dot, OpeningId, Stamp, Value};

    const ANA: OpeningId = OpeningId::from_random(0xa11a);
    const BEN: OpeningId = OpeningId::from_random(0xbe11);

    fn id(opening: OpeningId, counter: u64) -> Dot {
        Dot { opening, counter }
    }

    fn stamp(lamport: u64, opening: OpeningId) -> Stamp {
        Stamp { lamport, opening }
    }

    fn number(value: i64) -> Value {
        Value::Integer(value)
    }

    #[test]
    fn a_register_never_set_has_no_value_and_no_losers() {
        let register = Register::default();
        assert_eq!(register.value(), None);
        assert_eq!(register.winning(), None);
        assert_eq!(register.losers().count(), 0);
    }

    #[test]
    fn a_set_that_saw_the_value_replaces_it_and_nobody_lost() {
        let mut register = Register::default();
        register.set(id(ANA, 1), stamp(1, ANA), Some(number(1)), &[]);
        register.set(id(BEN, 1), stamp(2, BEN), Some(number(2)), &[id(ANA, 1)]);
        assert_eq!(register.value(), Some(&Value::Integer(2)));
        assert_eq!(register.standing(), [id(BEN, 1)]);
        assert_eq!(register.losers().count(), 0);
    }

    #[test]
    fn of_two_sets_at_once_the_later_stamp_wins_in_either_order_and_the_other_lost() {
        let ana = (id(ANA, 1), stamp(3, ANA), Some(number(1)));
        let ben = (id(BEN, 1), stamp(2, BEN), Some(number(2)));
        let mut one = Register::default();
        let mut other = Register::default();
        for (register, sets) in [(&mut one, [&ana, &ben]), (&mut other, [&ben, &ana])] {
            for (step, at, value) in sets {
                register.set(*step, *at, value.clone(), &[]);
            }
        }
        assert_eq!(one, other);
        assert_eq!(one.value(), Some(&Value::Integer(1)));
        assert_eq!(one.winning(), Some((id(ANA, 1), stamp(3, ANA))));
        let losers: Vec<_> = one.losers().collect();
        assert_eq!(losers, [(id(BEN, 1), Some(&Value::Integer(2)))]);
    }

    #[test]
    fn an_equal_timestamp_is_won_by_the_greater_opening() {
        let mut register = Register::default();
        register.set(id(ANA, 1), stamp(2, ANA), Some(number(1)), &[]);
        register.set(id(BEN, 1), stamp(2, BEN), Some(number(2)), &[]);
        assert_eq!(register.value(), Some(&Value::Integer(2)));
    }

    #[test]
    fn a_clear_that_wins_leaves_no_value() {
        let mut register = Register::default();
        register.set(id(ANA, 1), stamp(1, ANA), Some(number(1)), &[]);
        register.set(id(ANA, 2), stamp(2, ANA), None, &[id(ANA, 1)]);
        assert_eq!(register.value(), None);
        assert_eq!(register.winning(), Some((id(ANA, 2), stamp(2, ANA))));
    }

    #[test]
    fn a_step_that_sets_a_register_twice_keeps_the_last() {
        let mut register = Register::default();
        register.set(id(ANA, 1), stamp(1, ANA), Some(number(1)), &[]);
        register.set(id(ANA, 1), stamp(1, ANA), Some(number(2)), &[]);
        assert_eq!(register.value(), Some(&Value::Integer(2)));
        assert_eq!(register.losers().count(), 0);
    }

    #[test]
    fn replacing_a_set_that_is_not_here_changes_nothing_else() {
        let mut register = Register::default();
        register.set(id(ANA, 1), stamp(1, ANA), Some(number(1)), &[id(BEN, 9)]);
        assert_eq!(register.standing(), [id(ANA, 1)]);
    }
}
