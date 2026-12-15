//! A replica: a history and the content its steps make.

use super::{AuthorId, DeviceId, Dot, History, Primitive, Primitives, Rights, Sequence, Step};

/// One device's replica of a document (glossary: replica), as far as M1 has built it: its history and the text its
/// applied steps make. Every step is applied when it is delivered, and applying always succeeds and gives the same
/// result on every replica (D3023): a character a step names that is not here is passed over.
#[derive(Debug, Clone)]
pub struct Replica {
    history: History<Primitives>,
    text: Sequence<char>,
}

impl Replica {
    /// An empty replica on `device`.
    #[must_use]
    pub fn new(device: DeviceId) -> Self {
        Self {
            history: History::new(device),
            text: Sequence::default(),
        }
    }

    /// Makes a step of `primitives`, checked before (D3023), delivers it as [`History::make`] does and applies it
    /// unless `rights` refuses it. Returns the step, to be sent to the others.
    pub fn make(
        &mut self,
        author: AuthorId,
        time: u64,
        primitives: Primitives,
        rights: &impl Rights<Primitives>,
    ) -> &Step<Primitives> {
        let delivered = self.history.steps().len();
        self.history.make(author, time, primitives, rights);
        self.apply_from(delivered);
        &self.history.steps()[delivered]
    }

    /// Takes in a step from another replica as [`History::receive`] does, and applies every step it delivers that
    /// `rights` allows, in the order delivered. Returns the ids of the steps delivered.
    pub fn receive(&mut self, step: Step<Primitives>, rights: &impl Rights<Primitives>) -> Vec<Dot> {
        let delivered = self.history.steps().len();
        let ids = self.history.receive(step, rights);
        self.apply_from(delivered);
        ids
    }

    /// The history of the replica.
    #[must_use]
    pub fn history(&self) -> &History<Primitives> {
        &self.history
    }

    /// The text the applied steps make.
    #[must_use]
    pub fn text(&self) -> &Sequence<char> {
        &self.text
    }

    /// Applies the steps delivered from number `first` on that were not refused.
    fn apply_from(&mut self, first: usize) {
        for step in &self.history.steps()[first..] {
            if !self.history.is_refused(step.id) {
                apply(&mut self.text, step);
            }
        }
    }
}

/// Applies the primitives of `step` to `text`, in order. The inserts take the step's dots one after the other.
fn apply(text: &mut Sequence<char>, step: &Step<Primitives>) {
    let mut next = step.id.counter;
    for primitive in &step.payload.0 {
        match primitive {
            Primitive::Insert { after, text: inserted } => {
                let characters: Vec<char> = inserted.chars().collect();
                let first = Dot {
                    device: step.id.device,
                    counter: next,
                };
                text.insert(*after, first, step.lamport, &characters);
                next = next.saturating_add(u64::try_from(characters.len()).unwrap_or(u64::MAX));
            }
            Primitive::Delete(ranges) => {
                for &range in ranges {
                    text.delete(range);
                }
            }
        }
    }
}
