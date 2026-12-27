//! Plays a game that somebody can't see, step by step, and tells what it printed and what it looks
//! like. How a game follows the steps is in [`lumen::steps`].

use lumen::steps::{LONGEST, STEPS, Step};
use rune_json::Value;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant, SystemTime};

use crate::Block;
use crate::values::{list, object, text};

/// How long a game may be busy with one list of steps.
const PATIENCE: Duration = Duration::from_secs(50);
/// How many pictures one list of steps can take.
const PICTURES: usize = 8;
/// How much of what a game prints is told: its beginning and its end.
const PRINTED: usize = 8_000;

/// The program that runs a game.
#[derive(Clone, Debug)]
pub struct Player {
    /// Where it is.
    pub program: PathBuf,
    /// What it is told before the folder of the game, if anything.
    pub flag: Option<OsString>,
}

/// Reads the list of steps that somebody asks for.
pub fn steps(given: &Value) -> Result<Vec<Value>, String> {
    let steps = list(given, "steps");
    if steps.is_empty() {
        // Without any, somebody wants to see whether it starts, and as what.
        let wait = object([("action", "wait".into()), ("seconds", 1.0.into())]);
        return Ok(vec![wait, object([("action", "picture".into())])]);
    }
    let (mut time, mut pictures) = (0.0, 0);
    for (at, step) in steps.iter().enumerate() {
        let step = Step::read(step).map_err(|why| format!("step {}: {why}", at + 1))?;
        time += step.time();
        pictures += usize::from(step == Step::Picture);
    }
    if time > LONGEST {
        return Err(format!(
            "the steps take {time:.0} seconds, and {LONGEST} is the most; go on with `continue`"
        ));
    }
    if pictures > PICTURES {
        return Err(format!("{PICTURES} pictures are the most at once; go on with `continue`"));
    }
    Ok(steps.to_vec())
}

/// Something that a game says.
enum Heard {
    /// A line that it printed.
    Line(String),
    /// An answer to a step.
    Answer(Value),
    /// A line that it wrote as an error or a warning.
    Trouble(String),
    /// That is all of its errors up to here.
    NoMoreTrouble,
    /// One of the two has ended.
    End,
}

/// A game that runs.
pub struct Session {
    game: Child,
    say: ChildStdin,
    heard: Receiver<Heard>,
}

impl Drop for Session {
    fn drop(&mut self) {
        // It may have ended already, and that is as well.
        _ = self.game.kill();
        _ = self.game.wait();
    }
}

impl Session {
    /// Starts a game from its beginning.
    pub fn start(player: &Player, folder: &Path) -> Result<Session, String> {
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
        let word = format!("lumen-{:x}-{:x}", std::process::id(), now.as_nanos());
        let mut command = Command::new(&player.program);
        command
            .args(&player.flag)
            .arg(folder)
            .env(STEPS, &word)
            .env("NO_COLOR", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut game = command.spawn().map_err(|why| format!("can't start the game: {why}"))?;
        let missing = || "can't talk to the game".to_owned();
        let say = game.stdin.take().ok_or_else(missing)?;
        let (tell, heard) = channel();
        let (out, trouble) = (game.stdout.take(), game.stderr.take());
        let (own, its) = (tell.clone(), word.clone());
        listen(out.ok_or_else(missing)?, move |line| {
            let Some(line) = line else { return own.send(Heard::End).is_ok() };
            // A game can have printed something without ending the line.
            let Some((before, answer)) = line.split_once(&its) else {
                return own.send(Heard::Line(line)).is_ok();
            };
            if !before.is_empty() {
                _ = own.send(Heard::Line(before.to_owned()));
            }
            let answer = rune_json::parse_owned(answer.trim()).unwrap_or(Value::Null);
            own.send(Heard::Answer(answer)).is_ok()
        });
        listen(trouble.ok_or_else(missing)?, move |line| {
            let said = match line {
                Some(line) if line == word => Heard::NoMoreTrouble,
                Some(line) => Heard::Trouble(line),
                None => Heard::End,
            };
            tell.send(said).is_ok()
        });
        Ok(Session { game, say, heard })
    }

    /// Does some steps. Answers what came of them, and whether the game still runs.
    pub fn play(&mut self, steps: &[Value]) -> Result<(Vec<Block>, bool), String> {
        let list = rune_json::to_string(&Value::from(steps.to_vec()));
        let list = list.map_err(|why| format!("can't write the steps: {why}"))?;
        // If it has ended, what it said before that is still to be read.
        _ = writeln!(self.say, "{list}").and_then(|()| self.say.flush());
        let until = Instant::now() + PATIENCE;
        let (mut printed, mut trouble) = (Vec::new(), Vec::new());
        let mut pictures = Vec::new();
        let (mut time, mut ends) = (None, 0);
        // Every answer comes both ways, so that nothing that was said before it is missed.
        let (mut answers, mut caught) = (0, 0);
        while (time.is_none() || caught < answers) && ends < 2 {
            let left = until.saturating_duration_since(Instant::now());
            match self.heard.recv_timeout(left) {
                Ok(Heard::Line(line)) => printed.push(line),
                Ok(Heard::Trouble(line)) => trouble.push(line),
                Ok(Heard::NoMoreTrouble) => caught += 1,
                Ok(Heard::Answer(answer)) => {
                    answers += 1;
                    time = answer.get("time").and_then(Value::as_f64);
                    pictures.extend(text(&answer, "picture").and_then(from_figures));
                }
                Ok(Heard::End) => ends += 1,
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {
                    let said = told(&printed, &trouble);
                    return Err(format!(
                        "the game was stopped, because it was still busy after {} seconds. It may \
                         have a loop that never ends.{said}",
                        PATIENCE.as_secs()
                    ));
                }
            }
        }
        let state = match time {
            Some(time) => format!("The game is running, {time:.1} seconds in."),
            None => match self.game.wait().ok().and_then(|it| it.code()) {
                Some(0) => "The game has ended.".to_owned(),
                _ => "The game stopped with an error.".to_owned(),
            },
        };
        let mut blocks = vec![Block::Text(state + &told(&printed, &trouble))];
        blocks.extend(pictures.into_iter().map(Block::Picture));
        Ok((blocks, time.is_some()))
    }
}

/// Reads lines in a thread, and nothing at last when there are no more.
fn listen(
    from: impl Read + Send + 'static,
    mut tell: impl FnMut(Option<String>) -> bool + Send + 'static,
) {
    std::thread::spawn(move || {
        let mut from = BufReader::new(from);
        let mut line = Vec::new();
        while from.read_until(b'\n', &mut line).is_ok_and(|count| count > 0) {
            let text = String::from_utf8_lossy(&line);
            if !tell(Some(text.trim_end_matches(['\r', '\n']).to_owned())) {
                return;
            }
            line.clear();
        }
        tell(None);
    });
}

fn from_figures(text: &str) -> Option<Vec<u8>> {
    let figures = text.as_bytes().chunks(2);
    figures.map(|it| u8::from_str_radix(std::str::from_utf8(it).ok()?, 16).ok()).collect()
}

/// What a game has printed, with its beginning and its end if that is a lot.
fn told(printed: &[String], trouble: &[String]) -> String {
    let part = |title: &str, lines: &[String]| {
        let text = lines.join("\n");
        let text = text.trim_matches('\n');
        if text.trim().is_empty() {
            return String::new();
        }
        let count = text.chars().count();
        let text = if count > PRINTED {
            let first: String = text.chars().take(PRINTED / 2).collect();
            let last: String = text.chars().skip(count - PRINTED / 2).collect();
            format!("{first}\n… {} characters left out …\n{last}", count - PRINTED)
        } else {
            text.to_owned()
        };
        format!("\n\n{title}:\n\n{text}")
    };
    part("Errors and warnings", trouble) + &part("Printed", printed)
}
