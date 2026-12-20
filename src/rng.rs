/// Randomness. One trait so tests can inject a deterministic fake; the real
/// implementation is the OS CSPRNG via getrandom with rejection sampling —
/// no modulo bias, no userspace PRNG, no seeds.
use getrandom;

pub trait RngGen {
    /// Uniform integer in 0..n. Panics on n == 0.
    fn below(&mut self, n: u64) -> u64;

    fn choose<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }
}

pub struct OsRng;

impl RngGen for OsRng {
    fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0, "below(0) is undefined");
        // Rejection sampling: draw 32 bits, retry while >= floor(2^32 / n) * n.
        let zone = (u32::MAX as u64 + 1) / n * n;
        loop {
            let mut buf = [0u8; 4];
            getrandom::fill(&mut buf).expect("OS RNG unavailable");
            let v = u32::from_ne_bytes(buf) as u64;
            if v < zone {
                return v % n;
            }
        }
    }
}

/// Deterministic LCG for tests only — never used in the binary's security path.
pub struct FakeRng(pub u64);

impl RngGen for FakeRng {
    fn below(&mut self, n: u64) -> u64 {
        // xorshift for variety, then mod
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 16) % n.max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_rng_stays_in_bounds_and_covers() {
        let mut rng = OsRng;
        let mut buckets = [0usize; 7];
        for _ in 0..7000 {
            let v = rng.below(7);
            assert!(v < 7);
            buckets[v as usize] += 1;
        }
        // With 7000 draws every bucket must be hit; a broken sampler
        // (e.g. modulo bias collapse) would leave buckets near zero.
        for (i, b) in buckets.iter().enumerate() {
            assert!(*b > 500, "bucket {i} starved: {b}");
        }
    }

    #[test]
    fn fake_rng_is_deterministic() {
        let mut a = FakeRng(12345);
        let mut b = FakeRng(12345);
        for _ in 0..50 {
            assert_eq!(a.below(1000), b.below(1000));
        }
    }
}
