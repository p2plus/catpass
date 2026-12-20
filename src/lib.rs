//! catpass — a cat generates your passwords.
//!
//! Animated TUI for humans, plain lines for scripts. OS CSPRNG only,
//! EFF diceware wordlist embedded, entropy math shown honestly, zero network.

pub mod cat;
pub mod cli;
pub mod gen;
pub mod rng;
pub mod tui;

pub use gen::{Recipe, Mode};
