//! Small deterministic random number generator (SplitMix64).
//!
//! The same algorithm is shipped inside generated arcade projects, so this file
//! must stay dependency free and only refer to `super::*` in its tests.

/// Deterministic pseudo random generator. Not suitable for cryptography.
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// Create a generator from a seed.
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Create an independent stream from a seed and a stream index.
    pub fn from_parts(seed: u64, stream: u64) -> Self {
        let mut mixer = Self::new(seed ^ stream.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let state = mixer.next_u64();
        Self { state }
    }

    /// Next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform value in `0..bound`. Returns `0` when `bound` is `0`.
    pub fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            return 0;
        }
        self.next_u64() % bound
    }

    /// Uniform value in `low..=high`. The bounds may be given in either order.
    pub fn range(&mut self, low: i64, high: i64) -> i64 {
        let (low, high) = if low <= high {
            (low, high)
        } else {
            (high, low)
        };
        let span = (high as i128 - low as i128 + 1) as u64;
        low + self.below(span) as i64
    }

    /// `true` with the given probability (clamped to `0.0..=1.0`).
    pub fn chance(&mut self, probability: f64) -> bool {
        let unit = (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
        unit < probability.clamp(0.0, 1.0)
    }

    /// Pick one element, or `None` for an empty slice.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() {
            None
        } else {
            items.get(self.below(items.len() as u64) as usize)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_gives_same_sequence() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        for _ in 0..32 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn streams_differ() {
        let mut a = Rng::from_parts(7, 1);
        let mut b = Rng::from_parts(7, 2);
        assert_ne!(a.next_u64(), b.next_u64());
    }

    #[test]
    fn range_stays_inside_bounds() {
        let mut rng = Rng::new(1);
        for _ in 0..1000 {
            let value = rng.range(-3, 5);
            assert!((-3..=5).contains(&value));
        }
        assert_eq!(rng.range(4, 4), 4);
    }

    #[test]
    fn pick_handles_empty_slices() {
        let mut rng = Rng::new(1);
        assert!(rng.pick::<u8>(&[]).is_none());
        assert_eq!(rng.pick(&[9]), Some(&9));
        assert_eq!(rng.below(0), 0);
    }

    #[test]
    fn chance_respects_extremes() {
        let mut rng = Rng::new(3);
        assert!((0..100).all(|_| !rng.chance(0.0)));
        assert!((0..100).all(|_| rng.chance(1.0)));
    }
}
