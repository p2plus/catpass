# catpass

A cat generates your passwords. Honest entropy, zero network, one Rust
binary.

![catpass TUI: the cat, a diceware passphrase, real entropy numbers](docs/hero.png)

The web has a cat that generates passwords. The terminal didn't. Now it does,
open source, and it takes the security part seriously:

- **OS CSPRNG only** (`getrandom`), rejection sampling — no modulo bias, no
  userspace PRNG, no seeds.
- **Entropy shown, not vibes.** Bits and median offline crack time (at 10¹¹
  guesses/s) come from the actual math: log2 of the alphabet size, or
  log2(7776) per diceware word.
- **Lookalike filtering** by default — no `I l 1 O 0 o` in your copy-paste
  life. One flag brings them back.
- **The EFF large diceware wordlist** (7776 words) is embedded, so passphrases
  work offline on any machine.
- **Nothing leaves the terminal.** Copying uses OSC52; the binary makes zero
  network calls.

## Install

```sh
cargo install --path .    # from a clone of this repo
```

Rust 1.75+. No other prerequisites.

## Usage

In a terminal, `catpass` opens the animated cat. It types the password,
wags its tail, and shows you what the password costs to crack:

```
   /\_/\
  ( o.o )
   > ^ <

modify satiable zap frigidly campsite

passphrase (EFF diceware) · 64.6 bits · crack time: 4.5 years
```

Keys: `r` new · `m` cycle mode · `l`/`s` longer/shorter · `w` toggle
lookalikes · `y` copy (OSC52) · `q` quit.

Modes, cycled with `m` or set via flag:

| Mode | Length means | Default | Entropy at default |
| --- | --- | --- | --- |
| `chars` | character count | 20 | 126.1 bits |
| `words` | diceware word count | 6 | 77.5 bits |
| `hex` | **byte** count (output is 2× hex chars) | 16 | 128 bits |
| `pin` | digit count | 8 | 26.6 bits |

In scripts it behaves: piped output is plain lines, one per password.

```sh
catpass --quiet --mode words --length 5
unpaired-undated-dose-subwoofer

catpass --quiet --mode pin --length 6 --verbose -n 3
060942
094056
771003
# mode=Pin length=6 bits=19.9 crack=5 µs (offline, 1e11 guesses/s)
```

Verbose stats go to stderr, passwords to stdout — compose away.

```sh
catpass --quiet -n 5 | pbcopy          # five fresh ones on the clipboard
catpass --quiet --mode hex --length 32 # 64 hex chars, 256 bits
```

## Sanity check

```sh
catpass --self-test
```

Verifies the embedded wordlist (7776 entries), RNG coverage, the entropy
math anchors, and that generation actually generates. Exits non-zero on any
failure. CI runs it on every push.

## Development

```sh
cargo test                    # 30 tests
cargo clippy --all-targets
```

The RNG sits behind a trait, so tests inject a deterministic fake while the
binary path stays on the OS CSPRNG — the security code is exercised as-is.

## License

MIT for the code. The embedded wordlist is the
[EFF large wordlist](https://www.eff.org/diceware) ( EFF, CC-BY 3.0 ), kept
verbatim in `assets/eff_large_wordlist.txt`.
