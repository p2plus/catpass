/// Password recipes and the entropy math behind them. One place so the UI,
/// the quiet mode, and --self-test all agree on what a password costs to crack.
use std::sync::OnceLock;

use crate::rng::RngGen;

pub const EFF_WORDLIST: &str = include_str!("../assets/eff_large_wordlist.txt");
pub const BITS_PER_WORD: f64 = 12.9248; // log2(7776) of the EFF large list

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Chars,
    Words,
    Hex,
    Pin,
}

#[derive(Clone, Debug)]
pub struct Recipe {
    pub mode: Mode,
    /// chars: alphabet length target; words: word count; hex: byte count; pin: digits
    pub length: usize,
    pub separator: char,
    pub no_lookalikes: bool,
}

impl Default for Recipe {
    fn default() -> Self {
        Recipe {
            mode: Mode::Chars,
            length: 20,
            separator: '-',
            no_lookalikes: true,
        }
    }
}

/// Characters users confuse at 2 a.m.
const LOOKALIKES: &[char] = &['I', 'l', '1', 'O', '0', 'o', '`', '\'', '|', '.'];

pub fn char_alphabet(no_lookalikes: bool) -> Vec<char> {
    let full: Vec<char> = "abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789!@#$%^&*()-_=+[]{};:,.?/"
        .chars()
        .collect();
    if no_lookalikes {
        full.into_iter().filter(|c| !LOOKALIKES.contains(c)).collect()
    } else {
        full
    }
}

pub fn generate(rng: &mut impl RngGen, recipe: &Recipe) -> String {
    match recipe.mode {
        Mode::Chars => {
            let alpha = char_alphabet(recipe.no_lookalikes);
            (0..recipe.length)
                .map(|_| *rng.choose(&alpha))
                .collect()
        }
        Mode::Words => {
            let list = Wordlist::global();
            (0..recipe.length)
                .map(|i| {
                    if i == 0 {
                        list.pick(rng).to_string()
                    } else {
                        format!("{}{}", recipe.separator, list.pick(rng))
                    }
                })
                .collect()
        }
        Mode::Hex => {
            const HEX: &[char] = &['0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f'];
            (0..recipe.length * 2)
                .map(|_| *rng.choose(HEX))
                .collect()
        }
        Mode::Pin => {
            const DIGITS: &[char] = &['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];
            (0..recipe.length)
                .map(|_| *rng.choose(DIGITS))
                .collect()
        }
    }
}

/// Parse the embedded EFF list once. Format: "11111\tabacus".
pub struct Wordlist {
    pub words: Vec<&'static str>,
}

static WORDLIST: OnceLock<Wordlist> = OnceLock::new();

impl Wordlist {
    pub fn global() -> &'static Wordlist {
        WORDLIST.get_or_init(|| Wordlist::parse(EFF_WORDLIST))
    }

    pub fn parse(raw: &'static str) -> Wordlist {
        let words: Vec<&'static str> = raw
            .lines()
            .filter_map(|l| l.split('\t').next_back())
            .filter(|w| !w.is_empty())
            .collect();
        Wordlist { words }
    }

    pub fn pick(&self, rng: &mut impl RngGen) -> &'static str {
        self.words[rng.below(self.words.len() as u64) as usize]
    }
}

pub fn entropy_bits(recipe: &Recipe) -> f64 {
    match recipe.mode {
        Mode::Chars => {
            let a = char_alphabet(recipe.no_lookalikes).len() as f64;
            recipe.length as f64 * a.log2()
        }
        Mode::Words => recipe.length as f64 * BITS_PER_WORD,
        Mode::Hex => recipe.length as f64 * 2.0 * 4.0,
        Mode::Pin => recipe.length as f64 * (10f64).log2(),
    }
}

/// Median offline crack time at 1e11 guesses/sec, formatted honestly.
pub fn crack_time(bits: f64) -> String {
    let seconds = 2f64.powf(bits - 1.0) / 1e11;
    const MINUTE: f64 = 60.0;
    const HOUR: f64 = 3600.0;
    const DAY: f64 = 86400.0;
    const YEAR: f64 = 31_557_600.0;
    match seconds {
        s if s < 1e-6 => "instant".to_string(),
        s if s < 0.001 => format!("{:.0} µs", s * 1e6),
        s if s < 1.0 => format!("{:.0} ms", s * 1000.0),
        s if s < MINUTE => format!("{:.0} s", s),
        s if s < HOUR => format!("{:.0} min", s / MINUTE),
        s if s < DAY => format!("{:.1} h", s / HOUR),
        s if s < YEAR => format!("{:.1} days", s / DAY),
        s if s < YEAR * 1000.0 => format!("{:.1} years", s / YEAR),
        s if s < YEAR * 1e6 => format!("{:.0}k years", s / YEAR / 1000.0),
        s if s < YEAR * 1e9 => format!("{:.0}M years", s / YEAR / 1e6),
        _ => "beyond heat death".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::FakeRng;

    #[test]
    fn wordlist_is_complete_eff_large() {
        let wl = Wordlist::global();
        assert_eq!(wl.words.len(), 7776);
        assert_eq!(wl.words[0], "abacus");
        // EFF large list is all lowercase; four entries carry hyphens
        // (drop-down, felt-tip, t-shirt, yo-yo).
        assert!(wl.words.iter().all(|w| !w.is_empty()
            && w.chars().all(|c| c.is_ascii_lowercase() || c == '-')));
    }

    #[test]
    fn chars_mode_respects_length_and_alphabet() {
        let mut rng = FakeRng(42);
        let r = Recipe { mode: Mode::Chars, length: 24, no_lookalikes: true, ..Default::default() };
        let p = generate(&mut rng, &r);
        assert_eq!(p.chars().count(), 24);
        let alpha = char_alphabet(true);
        assert!(p.chars().all(|c| alpha.contains(&c)));
        for bad in LOOKALIKES {
            assert!(!p.contains(*bad), "lookalike {bad} leaked");
        }
    }

    #[test]
    fn words_mode_has_count_and_separator() {
        let mut rng = FakeRng(7);
        let r = Recipe { mode: Mode::Words, length: 5, separator: '_', ..Default::default() };
        let p = generate(&mut rng, &r);
        assert_eq!(p.split('_').count(), 5);
        // Hyphenated list entries (t-shirt, yo-yo, ...) are allowed.
        assert!(p.chars().all(|c| c.is_ascii_lowercase() || c == '_' || c == '-'), "{p}");
    }

    #[test]
    fn hex_and_pin_match_lengths() {
        let mut rng = FakeRng(99);
        let hex = generate(&mut rng, &Recipe { mode: Mode::Hex, length: 16, ..Default::default() });
        assert_eq!(hex.len(), 32);
        assert!(hex.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        let pin = generate(&mut rng, &Recipe { mode: Mode::Pin, length: 6, ..Default::default() });
        assert_eq!(pin.len(), 6);
        assert!(pin.chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn entropy_math_is_exact() {
        // 7776 words: log2(7776) per word.
        assert!((entropy_bits(&Recipe { mode: Mode::Words, length: 6, ..Default::default() })
            - 6.0 * BITS_PER_WORD).abs() < 1e-9);
        // Hex length is in BYTES: 16 bytes = 32 hex chars = 128 bits.
        assert!((entropy_bits(&Recipe { mode: Mode::Hex, length: 16, ..Default::default() }) - 128.0).abs() < 1e-9);
        // 6-digit PIN: ~19.93 bits.
        assert!((entropy_bits(&Recipe { mode: Mode::Pin, length: 6, ..Default::default() }) - 6.0 * (10f64).log2()).abs() < 1e-9);
        // Chars: 94-symbol alphabet, 20 chars ≈ 130.9 bits.
        let chars_bits = entropy_bits(&Recipe { mode: Mode::Chars, length: 20, no_lookalikes: false, ..Default::default() });
        assert!(chars_bits > 125.0 && chars_bits < 135.0, "{chars_bits}");
    }

    #[test]
    fn crack_time_monotone_and_bounded() {
        assert_eq!(crack_time(10.0), "instant");
        assert_eq!(crack_time(40.0), "5 s");
        assert_eq!(crack_time(300.0), "beyond heat death");
        let t = crack_time(80.0);
        assert!(t.ends_with("years") || t.ends_with("k years"), "{t}");
    }

    #[test]
    fn lookalike_filter_thins_the_alphabet() {
        let full = char_alphabet(false).len();
        let filtered = char_alphabet(true).len();
        assert!(filtered < full);
        assert!(filtered > 50, "filtered alphabet too small: {filtered}");
    }

    #[test]
    fn two_recipes_usually_differ() {
        let mut rng = FakeRng(31337);
        let r = Recipe { mode: Mode::Chars, length: 20, ..Default::default() };
        let a = generate(&mut rng, &r);
        let b = generate(&mut rng, &r);
        assert_ne!(a, b);
    }
}
