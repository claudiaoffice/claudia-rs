//! The order peers of the convergence harness receive steps in: drawn from a seed, the same on every run.

/// A small seeded generator (xorshift): a deal drawn from a seed is the same on every run.
pub(crate) struct Shuffler(u64);

impl Shuffler {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    pub(crate) fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(bound).unwrap_or(u64::MAX)).unwrap_or_default()
    }

    /// About `share` quarters of `items`, in a random order, about a third of them twice.
    pub(crate) fn share<T: Clone>(&mut self, items: &[T], share: u8) -> Vec<T> {
        let shared: Vec<T> = items
            .iter()
            .filter(|_| self.below(4) < usize::from(share))
            .cloned()
            .collect();
        self.deal(&shared, 3)
    }

    /// `items` in a random order; with `twice` above 0, about one in `twice` of them a second time.
    pub(crate) fn deal<T: Clone>(&mut self, items: &[T], twice: usize) -> Vec<T> {
        let mut dealt: Vec<T> = items.to_vec();
        if twice > 0 {
            dealt.extend(items.iter().filter(|_| self.below(twice) == 0).cloned());
        }
        for index in (1..dealt.len()).rev() {
            let other = self.below(index + 1);
            dealt.swap(index, other);
        }
        dealt
    }
}
