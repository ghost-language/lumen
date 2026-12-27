//! The `lumen` command, which runs a game, makes one file of it, and offers its tools to an AI.

use lumen::cli::Extra;

fn main() {
    let extras = [Extra { name: "mcp", run: lumen_tools::mcp::run }];
    std::process::exit(lumen::cli::run_with(std::env::args_os().skip(1).collect(), &extras));
}
