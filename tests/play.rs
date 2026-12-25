//! Plays every example with keys and clicks at random, for much longer than
//! `make examples` can wait, to reach the menus and battles that lie further in.
//! `SEEDS` and `FRAMES` make it play for longer.

mod common;

use std::path::Path;

#[test]
fn examples_can_be_played() {
    // What they save goes where it is thrown away.
    let home = std::env::temp_dir().join(format!("lumen-play-{}", std::process::id()));
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "every_example", "--nocapture"])
        .env("HOME", &home)
        .env("APPDATA", &home)
        .env("XDG_DATA_HOME", &home)
        .status()
        .unwrap();
    _ = std::fs::remove_dir_all(home);
    assert!(status.success());
}

#[test]
#[ignore = "examples_can_be_played runs it, with a home of its own"]
fn every_example() {
    let frames = std::env::var("FRAMES").map_or(3000, |frames| frames.parse().unwrap());
    let seeds = std::env::var("SEEDS").map_or(2, |seeds| seeds.parse().unwrap());
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    std::thread::scope(|threads| {
        for example in std::fs::read_dir(examples).unwrap() {
            let folder = example.unwrap().path();
            threads.spawn(move || {
                (1..=seeds).for_each(|seed| common::play(&folder.join("main.gs"), seed, frames))
            });
        }
    });
}
