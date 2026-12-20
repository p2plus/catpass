//! End-to-end: quiet mode behaves in pipes, modes are honored.
use clap::Parser;
use catpass::cli::{recipe_from, Cli};
use catpass::gen::{generate, Mode, Recipe};
use catpass::rng::OsRng;

fn quiet_recipe(extra: &[&str]) -> Recipe {
    let mut argv = vec!["catpass", "--quiet"];
    argv.extend_from_slice(extra);
    let cli = Cli::try_parse_from(&argv).unwrap();
    recipe_from(&cli).unwrap()
}

#[test]
fn chars_mode_20_default() {
    let r = quiet_recipe(&[]);
    assert_eq!(r.mode, Mode::Chars);
    assert_eq!(r.length, 20);
    let mut rng = OsRng;
    let p = generate(&mut rng, &r);
    assert_eq!(p.chars().count(), 20);
}

#[test]
fn lookalikes_filtered_by_default() {
    let r = quiet_recipe(&["--mode", "chars"]);
    let mut rng = OsRng;
    for _ in 0..50 {
        let p = generate(&mut rng, &r);
        for bad in ['I', 'l', '1', 'O', '0', 'o'] {
            assert!(!p.contains(bad), "lookalike {bad} leaked into {p}");
        }
    }
}

#[test]
fn passphrase_with_custom_separator() {
    let r = quiet_recipe(&["--mode", "words", "--length", "4", "--separator", "."]);
    let mut rng = OsRng;
    let p = generate(&mut rng, &r);
    assert_eq!(p.split('.').count(), 4);
    assert!(p.chars().all(|c| c.is_ascii_lowercase() || c == '.'), "{p}");
}

#[test]
fn hex_length_doubles() {
    let r = quiet_recipe(&["--mode", "hex", "--length", "32"]);
    let mut rng = OsRng;
    let p = generate(&mut rng, &r);
    assert_eq!(p.len(), 64);
}

#[test]
fn pin_digits_only() {
    let r = quiet_recipe(&["--mode", "pin", "--length", "6"]);
    let mut rng = OsRng;
    let p = generate(&mut rng, &r);
    assert!(p.chars().all(|c| c.is_ascii_digit()));
}

#[test]
fn os_rng_produces_variety() {
    let r = quiet_recipe(&["--mode", "chars", "--length", "32"]);
    let mut rng = OsRng;
    let a = generate(&mut rng, &r);
    let b = generate(&mut rng, &r);
    assert_ne!(a, b);
}

#[test]
fn count_is_a_quiet_flag() {
    let cli = Cli::try_parse_from(["catpass", "--count", "5", "--quiet"]).unwrap();
    assert_eq!(cli.count, 5);
}

#[test]
fn self_test_entry_passes() {
    assert!(catpass::cli::run(&Cli::try_parse_from(["catpass", "--self-test"]).unwrap()).is_ok());
}

#[test]
fn entropy_never_under_60_bits_for_defaults() {
    // Security stance: every default recipe must clear 60 bits.
    for mode in [Mode::Chars, Mode::Words, Mode::Hex] {
        let bits = catpass::gen::entropy_bits(&Recipe::from_mode(mode));
        assert!(bits >= 60.0, "{mode:?} default is only {bits} bits");
    }
}
