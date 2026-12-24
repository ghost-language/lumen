//! The `lumen` command, which runs a game and makes one file of it.

fn main() {
    std::process::exit(lumen::cli::run(std::env::args_os().skip(1).collect()));
}
