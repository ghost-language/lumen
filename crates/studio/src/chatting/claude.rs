//! What the app does for Claude Code besides talking to it: looks whether it is there, and offers
//! it the tools of Lumen, which it starts this app once more for.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{TryRecvError, channel};
use std::thread;

use lumen_tools::{Player, mcp};
use studio_chat::{Chosen, claude};

use crate::app::{App, Over};

/// What this program is told when it is to offer the tools: after it come the folder of the game,
/// the program that plays it, and what that is told first.
pub const TOOLS: &str = "--tools";

/// The command that offers the tools for a game.
pub fn tools(folder: &Path, player: &Player) -> Result<Vec<String>, String> {
    let own = std::env::current_exe().map_err(|why| format!("can't find Lumen: {why}"))?;
    let mut all = vec![own.into_os_string(), TOOLS.into(), folder.into()];
    all.push(player.program.clone().into_os_string());
    all.extend(player.flag.as_ref().map(OsString::from));
    let texts = all.into_iter().map(|it| it.into_string());
    let texts: Result<_, _> = texts.collect();
    texts.map_err(|it| format!("`{}` isn't text", it.to_string_lossy()))
}

/// Is that command.
pub fn offer_tools(mut arguments: impl Iterator<Item = OsString>) -> i32 {
    let (folder, program) = (arguments.next(), arguments.next());
    let Some((folder, program)) = folder.zip(program) else {
        eprintln!("the folder of a game is missing, or what plays it");
        return 2;
    };
    let player = Player { program: PathBuf::from(program), flag: arguments.next() };
    mcp::serve(Path::new(&folder), player).unwrap_or_else(|why| {
        eprintln!("{why}");
        1
    })
}

impl App {
    /// Looks once whether it is on this computer, when somebody sees who can be added.
    pub fn find_claude(&mut self) -> bool {
        if let Some(heard) = &self.chatting.finding {
            return match heard.try_recv() {
                Ok(is_there) => {
                    (self.chatting.has_claude, self.chatting.finding) = (Some(is_there), None);
                    true
                }
                Err(TryRecvError::Empty) => false,
                Err(TryRecvError::Disconnected) => {
                    (self.chatting.has_claude, self.chatting.finding) = (Some(false), None);
                    false
                }
            };
        }
        let is_seen = self.chatting.is_there() || self.over == Some(Over::Settings);
        if self.chatting.has_claude.is_some() || !is_seen {
            return false;
        }
        let ((tell, heard), waker) = (channel(), self.waker());
        self.chatting.finding = Some(heard);
        thread::spawn(move || {
            _ = tell.send(claude::find().is_some());
            if let Some(waker) = waker {
                waker();
            }
        });
        false
    }

    /// Notes how much a model can read, which some only say once they have answered.
    pub fn learn_room(&mut self, chosen: Option<&Chosen>, room: u64) {
        let Some(chosen) = chosen else { return };
        let mut all = self.chatting.choices.added.iter_mut();
        let models = all.find(|it| it.provider.id == chosen.provider).map(|it| &mut it.models);
        let model = models.into_iter().flatten().find(|it| it.id == chosen.model);
        if let Some(model) = model.filter(|it| it.room != Some(room)) {
            model.room = Some(room);
            self.keep_choices();
        }
    }
}
