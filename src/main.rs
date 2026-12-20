use clap::Parser;
use catpass::cli::Cli;

fn main() {
    let cli = Cli::parse();
    if let Err(e) = catpass::cli::run(&cli) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
