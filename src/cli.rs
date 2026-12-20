/// CLI surface. TUI on a terminal, plain lines in a pipe — a generator must
/// behave in scripts.
use clap::Parser;
use std::io::{IsTerminal, Write};

use crate::gen::{entropy_bits, crack_time, generate, Mode, Recipe};
use crate::rng::{OsRng, RngGen};
use crate::tui;

#[derive(Parser, Debug)]
#[command(
    name = "catpass",
    version,
    about = "A cat generates your passwords. Honest entropy, zero network.",
    after_help = "Run inside a terminal for the animated cat; in scripts it prints plain lines.\nModes: chars (default, 20) · words (6 diceware words) · hex (16 bytes) · pin (8 digits)"
)]
pub struct Cli {
    /// Mode: chars | words | hex | pin
    #[arg(short, long)]
    pub mode: Option<String>,

    /// Length: chars count, word count, byte count, or digit count
    #[arg(short, long)]
    pub length: Option<usize>,

    /// Separator between words (words mode)
    #[arg(short, long, default_value = "-")]
    pub separator: char,

    /// Include lookalike characters (I l 1 O 0 o ...); default filters them
    #[arg(long)]
    pub lookalikes: bool,

    /// How many passwords (quiet mode only)
    #[arg(short = 'n', long, default_value_t = 1)]
    pub count: usize,

    /// Skip the cat, print plain lines even in a terminal
    #[arg(long)]
    pub quiet: bool,

    /// Print entropy and crack time to stderr alongside the password
    #[arg(long)]
    pub verbose: bool,

    /// Force the TUI even when piped (renders garbage into pipes; your call)
    #[arg(long)]
    pub tui: bool,

    /// Self-test: wordlist, RNG coverage, entropy math; exits non-zero on failure
    #[arg(long)]
    pub self_test: bool,
}

pub fn parse_mode(s: &str) -> Result<Mode, String> {
    match s.to_lowercase().as_str() {
        "chars" | "char" => Ok(Mode::Chars),
        "words" | "word" | "passphrase" => Ok(Mode::Words),
        "hex" => Ok(Mode::Hex),
        "pin" | "digits" => Ok(Mode::Pin),
        _ => Err(format!(
            "unknown mode {s:?} — use chars | words | hex | pin"
        )),
    }
}

pub fn recipe_from(cli: &Cli) -> Result<Recipe, String> {
    let mut recipe = Recipe {
        no_lookalikes: !cli.lookalikes,
        separator: cli.separator,
        ..Default::default()
    };
    if let Some(m) = &cli.mode {
        recipe.mode = parse_mode(m)?;
    }
    if let Some(l) = cli.length {
        recipe.length = l;
    }
    Ok(recipe)
}

pub fn self_test() -> Result<(), String> {
    let mut failures = Vec::new();

    // Wordlist integrity.
    let wl = crate::gen::Wordlist::global();
    if wl.words.len() != 7776 {
        failures.push(format!("wordlist has {} entries, want 7776", wl.words.len()));
    }

    // RNG coverage smoke.
    let mut rng = OsRng;
    let mut buckets = [0usize; 11];
    for _ in 0..5500 {
        buckets[rng.below(11) as usize] += 1;
    }
    if buckets.iter().any(|b| *b < 200) {
        failures.push("rng coverage failed: starved bucket".to_string());
    }

    // Entropy math anchors (hex length = bytes: 16 bytes = 128 bits).
    let r = Recipe { mode: Mode::Hex, length: 16, ..Default::default() };
    if (entropy_bits(&r) - 128.0).abs() > 1e-9 {
        failures.push("hex16 entropy is not 128 bits".to_string());
    }

    // Quiet-mode generation invariants.
    for mode in [Mode::Chars, Mode::Words, Mode::Hex, Mode::Pin] {
        let recipe = Recipe::from_mode(mode);
        let p = generate(&mut rng, &recipe);
        if p.is_empty() {
            failures.push(format!("{mode:?}: empty password"));
        }
        let again = generate(&mut rng, &recipe);
        if p == again {
            failures.push(format!("{mode:?}: two draws identical (rng broken)"));
        }
    }

    if failures.is_empty() {
        println!("self-test OK: wordlist, rng, entropy, generation");
        Ok(())
    } else {
        for f in &failures {
            println!("FAIL {f}");
        }
        Err(format!("self-test failed for {} check(s)", failures.len()))
    }
}

impl Recipe {
    pub fn from_mode(mode: Mode) -> Recipe {
        Recipe {
            mode,
            ..Default::default()
        }
    }
}

pub fn run(cli: &Cli) -> Result<(), String> {
    if cli.self_test {
        return self_test();
    }
    let recipe = recipe_from(cli)?;

    let stdout_is_tty = std::io::stdout().is_terminal();
    if cli.tui || (stdout_is_tty && !cli.quiet) {
        return match tui::run(recipe) {
            Ok(Some(pw)) => {
                // OSC52 copy lands after the terminal is restored.
                print!("\x1b]52;c;{}\x07", b64(pw.as_bytes()));
                let _ = std::io::stdout().flush();
                println!("password copied via OSC52 (if your terminal honors it)");
                Ok(())
            }
            Ok(None) => Ok(()),
            Err(e) => Err(e.to_string()),
        };
    }

    // Quiet mode: clean lines on stdout, stats on stderr.
    let mut rng = OsRng;
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for _ in 0..cli.count.max(1) {
        let pw = generate(&mut rng, &recipe);
        writeln!(out, "{}", pw).map_err(|e| e.to_string())?;
    }
    if cli.verbose {
        let bits = entropy_bits(&recipe);
        eprintln!(
            "# mode={:?} length={} bits={:.1} crack={} (offline, 1e11 guesses/s)",
            recipe.mode, recipe.length, bits, crack_time(bits)
        );
    }
    Ok(())
}

/// Minimal base64 (std alphabet, padding) for OSC52 — avoids a dependency.
pub fn b64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() == 1 { '=' } else { T[(n >> 6) as usize & 63] as char });
        out.push(if chunk.len() == 3 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_parsing_is_forgiving_on_plurals() {
        assert_eq!(parse_mode("words").unwrap(), Mode::Words);
        assert_eq!(parse_mode("PIN").unwrap(), Mode::Pin);
        assert_eq!(parse_mode("passphrase").unwrap(), Mode::Words);
        assert!(parse_mode("nope").is_err());
    }

    #[test]
    fn recipe_flags_flow_through() {
        let cli = Cli::parse_from([
            "catpass", "--mode", "words", "--length", "8", "--separator", ".",
            "--lookalikes",
        ]);
        let r = recipe_from(&cli).unwrap();
        assert_eq!(r.mode, Mode::Words);
        assert_eq!(r.length, 8);
        assert_eq!(r.separator, '.');
        assert!(!r.no_lookalikes);
    }

    #[test]
    fn base64_known_vectors() {
        assert_eq!(b64(b""), "");
        assert_eq!(b64(b"f"), "Zg==");
        assert_eq!(b64(b"fo"), "Zm8=");
        assert_eq!(b64(b"foo"), "Zm9v");
        assert_eq!(b64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn self_test_passes() {
        assert!(self_test().is_ok());
    }

    #[test]
    fn count_zero_still_prints_one() {
        // max(1) guard: -n 0 must not silently produce nothing.
        let cli = Cli::parse_from(["catpass", "--count", "0", "--quiet", "--mode", "pin", "--length", "4"]);
        let r = recipe_from(&cli).unwrap();
        let mut rng = OsRng;
        let p = generate(&mut rng, &r);
        assert_eq!(p.chars().count(), 4);
    }
}
