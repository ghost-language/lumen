//! Runs a game with Lumen, in a process of its own, and reads what it prints.
//!
//! A game that never ends or that crashes takes nothing of the editor with it, and one that
//! prints all the time can't fill the memory: only the last lines are kept.

use std::collections::VecDeque;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use crate::print::{MOST_LINES, Said};

/// The most bytes of a line. What is longer goes on in the next one.
const LONGEST: usize = 4_000;

/// How a run ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// The game was closed or quit by itself.
    Well,
    /// Lumen says that something went wrong.
    Failed,
    /// It was stopped from here.
    Stopped,
}

/// What runs games: a program, and what it is told before the folder of the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    /// The program.
    pub program: PathBuf,
    /// What says to the editor that it is to play a game, as Lumen is a part of it.
    pub flag: Option<&'static str>,
}

/// A game that runs. It ends when this is dropped.
pub struct Run {
    child: Child,
    heard: Arc<Mutex<Heard>>,
    is_stopped: bool,
}

#[derive(Default)]
struct Heard {
    lines: VecDeque<Said>,
    /// How many of the two pipes are closed.
    closed: usize,
}

impl Run {
    /// Starts a game, with some more in its environment. `wake` is called from another thread
    /// when there is something to read.
    pub fn start(
        player: &Player,
        folder: &Path,
        environment: &[(&str, &str)],
        wake: impl Fn() + Clone + Send + 'static,
    ) -> Result<Run, String> {
        let mut command = Command::new(&player.program);
        command.args(player.flag).arg(folder).current_dir(folder);
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        // Its reports are drawn as they are for a terminal, which `print.rs` takes apart.
        command.env("FORCE_COLOR", "1").env_remove("NO_COLOR").env("TERM", "xterm-256color");
        command.envs(environment.iter().copied());
        hide_terminal(&mut command);
        let name = player.program.display();
        let mut child = command.spawn().map_err(|why| format!("can't start `{name}`: {why}"))?;
        let heard = Arc::new(Mutex::new(Heard::default()));
        let (out, err) = (child.stdout.take(), child.stderr.take());
        if let Some(out) = out {
            listen(out, false, &heard, wake.clone());
        }
        if let Some(err) = err {
            listen(err, true, &heard, wake);
        }
        Ok(Run { child, heard, is_stopped: false })
    }

    /// What was printed since this was asked last.
    pub fn take_lines(&self) -> VecDeque<Said> {
        std::mem::take(&mut lock(&self.heard).lines)
    }

    /// Whether everything it printed has been read. It has ended then, or will in a moment.
    pub fn is_silent(&self) -> bool {
        lock(&self.heard).closed == 2
    }

    /// How it ended, once it has.
    pub fn end(&mut self) -> Option<End> {
        match self.child.try_wait() {
            Ok(None) => None,
            _ if self.is_stopped => Some(End::Stopped),
            Ok(Some(status)) if status.success() => Some(End::Well),
            _ => Some(End::Failed),
        }
    }

    /// Ends it at once.
    pub fn stop(&mut self) {
        self.is_stopped = true;
        // It can only fail if the game has ended by itself.
        let _ = self.child.kill();
    }
}

/// Has Windows open no terminal beside the window.
pub(crate) fn hide_terminal(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

impl Drop for Run {
    fn drop(&mut self) {
        self.stop();
        let _ = self.child.wait();
    }
}

fn lock(heard: &Mutex<Heard>) -> MutexGuard<'_, Heard> {
    // Nothing in it can be left half done.
    heard.lock().unwrap_or_else(PoisonError::into_inner)
}

fn listen(
    pipe: impl Read + Send + 'static,
    is_error: bool,
    heard: &Arc<Mutex<Heard>>,
    wake: impl Fn() + Send + 'static,
) {
    let heard = Arc::clone(heard);
    thread::spawn(move || {
        let mut pipe = pipe;
        let mut bytes = vec![0; 64 * 1024];
        // The start of a line that isn't all there yet.
        let mut rest = Vec::new();
        loop {
            let read = match pipe.read(&mut bytes) {
                Ok(0) | Err(_) => break,
                Ok(read) => read,
            };
            // What was written at once is told at once, so that nothing comes between two lines
            // of a report.
            let mut lines = Vec::new();
            let parts = bytes[..read].split_inclusive(|&byte| byte == b'\n');
            for part in parts.flat_map(|part| part.chunks(LONGEST)) {
                rest.extend_from_slice(part);
                if part.ends_with(b"\n") || rest.len() >= LONGEST {
                    lines.push(said(&rest, is_error));
                    rest.clear();
                }
            }
            tell(&heard, lines, &wake);
        }
        if !rest.is_empty() {
            tell(&heard, vec![said(&rest, is_error)], &wake);
        }
        lock(&heard).closed += 1;
        wake();
    });
}

fn said(line: &[u8], is_error: bool) -> Said {
    Said::read(&String::from_utf8_lossy(line), is_error)
}

fn tell(heard: &Mutex<Heard>, lines: Vec<Said>, wake: &impl Fn()) {
    if lines.is_empty() {
        return;
    }
    let mut heard = lock(heard);
    // Whoever reads was told already if there was something.
    let is_first = heard.lines.is_empty();
    heard.lines.extend(lines);
    let more = heard.lines.len().saturating_sub(MOST_LINES);
    heard.lines.drain(..more);
    drop(heard);
    if is_first {
        wake();
    }
}

/// A path as it is shown: `~` is somebody's own folder.
pub fn shown(path: &Path) -> String {
    let own = home().and_then(|home| Some(path.strip_prefix(home).ok()?.to_owned()));
    match own {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => Path::new("~").join(rest).display().to_string(),
        None => path.display().to_string(),
    }
}

/// The folder that somebody's own files are in.
pub fn home() -> Option<PathBuf> {
    let folder = |name| std::env::var_os(name).map(PathBuf::from).filter(|it| it.is_absolute());
    folder("HOME").or_else(|| folder("USERPROFILE"))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{Duration, Instant};

    /// A program that stands in for Lumen, in a folder that is there for one test.
    struct Pretend(PathBuf);

    impl Pretend {
        fn new(name: &str, script: &str) -> Pretend {
            let folder = std::env::temp_dir().join(format!("lumen-{name}-{}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            // Another program writes it. If this one did, a program that another test starts at the
            // same time would have the file open for a moment, and then Linux doesn't start it.
            let write = "printf '#!/bin/sh\\n%s\\n' \"$1\" > \"$0\" && chmod 755 \"$0\"";
            let mut shell = Command::new("/bin/sh");
            shell.args(["-c", write]).arg(folder.join("lumen")).arg(script);
            assert!(shell.status().unwrap().success());
            Pretend(folder)
        }

        fn run(&self) -> Run {
            let player = Player { program: self.0.join("lumen"), flag: None };
            Run::start(&player, &self.0, &[("HEARD", "it")], || {}).unwrap()
        }
    }

    impl Drop for Pretend {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn wait(run: &mut Run) -> End {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            if run.is_silent()
                && let Some(end) = run.end()
            {
                return end;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("it hasn't ended");
    }

    #[test]
    fn reads_what_a_game_prints_and_how_it_ends() {
        let lumen = Pretend::new(
            "prints",
            "pwd; printf 'a\\tb\\033[31mred\\033[0m '; echo $HEARD; echo no >&2; exit 1",
        );
        let mut run = lumen.run();
        assert_eq!(wait(&mut run), End::Failed);
        let lines = run.take_lines();
        let (bad, good): (Vec<Said>, Vec<Said>) = lines.into_iter().partition(|it| it.is_error);
        assert_eq!(bad, [Said::read("no", true)]);
        assert_eq!(good[0].line.words, lumen.0.canonicalize().unwrap().to_str().unwrap());
        assert_eq!(good[1].line.words, "a    bred it");
        assert!(run.take_lines().is_empty());
    }

    #[test]
    fn keeps_only_the_last_lines() {
        let lumen =
            Pretend::new("much", "i=0; while [ $i -lt 6000 ]; do echo $i; i=$((i+1)); done");
        let mut run = lumen.run();
        assert_eq!(wait(&mut run), End::Well);
        let lines = run.take_lines();
        assert_eq!((lines.len(), &*lines[MOST_LINES - 1].line.words), (MOST_LINES, "5999"));
    }

    #[test]
    fn stops_a_game_that_never_ends() {
        let lumen = Pretend::new("never", "echo here; exec sleep 60");
        let mut run = lumen.run();
        assert_eq!(run.end(), None);
        run.stop();
        assert_eq!(wait(&mut run), End::Stopped);
    }

    #[test]
    fn says_why_it_cannot_start() {
        let missing = Player { program: "/there/is/no/lumen".into(), flag: None };
        let why = Run::start(&missing, &std::env::temp_dir(), &[], || {}).err().unwrap();
        assert!(why.starts_with("can't start `/there/is/no/lumen`: "), "{why}");
    }
}
