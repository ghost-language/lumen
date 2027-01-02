//! The chat with a language model: what is said, what the model does meanwhile, and which of its
//! changes were kept. `studio-chat` talks to the models, in a thread for each conversation that
//! is being answered, so several can be.

mod adding;
pub mod blocks;
mod claude;
mod context;
mod offers;
mod safe;
pub mod sample;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rune::{PointerPress, TextEdit, Tx};
use rune_kit::diff::{DiffState, FileDiff, FileStatus};
use studio_chat::agent::{self, End, Event, Work};
use studio_chat::claude::Errand;
use studio_chat::hands::Edits;
use studio_chat::speak::{Piece, Used};
use studio_chat::{
    Call, Choices, Chosen, Conversation, Done, Hands, Kind, Listed, Message, Mode, Model, Net,
    Picture, Session, Shelf, Trouble, kept,
};
use studio_core::Panel;
use studio_core::print::Place;

pub use adding::{Adding, FIRST};
use blocks::{Block, Step};
pub use claude::{TOOLS, offer_tools};
pub use context::Attached;
pub use offers::Offer;
pub use safe::{STORE, Safe};

use crate::app::App;
use crate::{files, new_tab};

/// The field that a message is typed in.
pub const FIELD: &str = "chat-field";
/// What is scrolled.
pub const TALK: &str = "chat-talk";
/// What stands for a path in the tab with the changes. No file has a space at its end.
pub const CHANGES: &str = "chat changes ";
/// How wide the side with the chat is at least when it is opened.
const WIDE: f32 = 340.0;
/// The most that a picture can have.
const MOST_PICTURE: u64 = 5_000_000;

/// How long Claude Code may take to stop when nobody can wait for it.
const FAREWELL: Duration = Duration::from_secs(1);

/// A menu of the panel that is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Add,
    Mode,
    Models,
    More,
    Leave,
}

/// The chat.
pub struct Chatting {
    shelf: Option<Shelf>,
    pub choices: Choices,
    pub safe: Safe,
    net: Option<Result<Net, Trouble>>,
    /// Whether somebody wants to see the panel, although no provider was added yet.
    pub is_open: bool,
    /// The conversations that were seen since the game was opened.
    talks: Vec<Talk>,
    /// The one that is seen. Without one, the next message begins one.
    shown: Option<String>,
    /// All about this game, and whether they are listed.
    pub listed: Vec<Listed>,
    pub has_list: bool,
    /// The one whose menu is open, and where.
    pub asked: Option<(String, PointerPress)>,
    /// The one whose name is changed.
    pub renaming: Option<(String, TextEdit)>,
    /// The one that is to be deleted, until somebody has said that it may.
    pub deleting: Option<String>,
    pub typed: TextEdit,
    /// What goes with the next message.
    pub attached: Vec<Attached>,
    /// Whether the file that is open doesn't.
    pub leaves_open_out: bool,
    /// The message that is written anew, by its number.
    pub editing: Option<usize>,
    pub menu: Option<Menu>,
    /// What is typed to find a model.
    pub sought: TextEdit,
    /// The steps that are open, by the number of their block and their own.
    pub unfolded: HashSet<(usize, Option<usize>)>,
    /// Which of what is offered for a word is chosen, and the word that nothing is wanted for.
    pub offered: usize,
    pub refused: Option<usize>,
    pub adding: Option<Adding>,
    /// Whether it is said that the plan of ChatGPT is used from now on.
    pub has_plan: bool,
    /// Whether Claude Code is on this computer, once somebody has looked.
    pub has_claude: Option<bool>,
    finding: Option<Receiver<bool>>,
    renewing: Option<Receiver<(String, Vec<Model>)>>,
    is_renewed: bool,
    /// The changes of the conversation that is seen.
    pub diff: DiffState,
    /// Whether the end of the conversation is to be seen next.
    to_end: bool,
}

/// A conversation.
pub struct Talk {
    pub session: Session,
    edits: Arc<Mutex<Edits>>,
    pub running: Option<Running>,
    /// Why it couldn't be answered.
    pub trouble: Option<Trouble>,
    /// Whether the answer ended before its end.
    pub is_cut: bool,
    pub used: Option<Used>,
    pub blocks: Vec<Block>,
    /// The files that were changed, as long as nobody has kept that.
    pub changes: Vec<FileDiff>,
    /// What may be done without asking, until the app is closed.
    allowed: HashSet<String>,
    /// Whether something was said that nobody has seen.
    pub is_new: bool,
}

/// An answer that is being written.
pub struct Running {
    events: Receiver<Event>,
    more: Sender<Message>,
    stop: Arc<AtomicBool>,
    /// What was written of it.
    pub text: Arc<str>,
    pub thoughts: String,
    /// The steps of the last message, until all of them are done.
    pub steps: Vec<Step>,
    /// What is done now.
    pub doing: Option<String>,
    /// What has to be allowed.
    pub leave: Option<(Call, Sender<bool>)>,
    /// What was said meanwhile, and the model hasn't read yet.
    pub waiting: Vec<Message>,
    calls: Vec<Call>,
    /// Whether Claude Code writes it.
    is_claude: bool,
}

impl Talk {
    fn new(session: Session) -> Talk {
        let blocks = blocks::blocks(&session.talk);
        Talk {
            session,
            edits: Arc::default(),
            running: None,
            trouble: None,
            is_cut: false,
            used: None,
            blocks,
            changes: Vec::new(),
            allowed: HashSet::new(),
            is_new: false,
        }
    }

    pub fn id(&self) -> &str {
        &self.session.listed.id
    }

    fn edits(&self) -> MutexGuard<'_, Edits> {
        self.edits.lock().unwrap_or_else(|it| it.into_inner())
    }

    fn add(&mut self, message: Message) {
        self.session.talk.all.push(message);
        self.session.listed.changed = now();
        self.blocks = blocks::blocks(&self.session.talk);
    }

    /// Compares what was changed with what was there before.
    fn look_at_changes(&mut self, folder: &Path) {
        let mut same = Vec::new();
        let mut changes = Vec::new();
        for (path, before) in self.edits().open() {
            let after = std::fs::read(folder.join(path)).ok();
            if after.as_deref() == before {
                same.push(path.to_owned());
            } else {
                changes.push(compared(path, before, after.as_deref()));
            }
        }
        // What is as it was needs nobody to look at it, unless it may still change.
        if self.running.is_none() {
            let mut edits = self.edits();
            same.iter().for_each(|it| edits.keep(it));
        }
        self.changes = changes;
    }

    /// How many lines came and went in all files.
    pub fn counts(&self) -> (usize, usize) {
        let of = |it: &FileDiff| (it.additions(), it.deletions());
        self.changes.iter().map(of).fold((0, 0), |all, it| (all.0 + it.0, all.1 + it.1))
    }

    /// How full the conversation is, in percent of what the model can read.
    pub fn full(&self, model: &Model) -> Option<u64> {
        let (used, room) = (self.used?, model.room.filter(|it| *it > 0)?);
        Some(((used.read + used.written) * 100 / room).min(100))
    }
}

/// A file that was changed. One that isn't text only has its name.
fn compared(path: &str, before: Option<&[u8]>, after: Option<&[u8]>) -> FileDiff {
    let text = |bytes: Option<&[u8]>| match bytes {
        Some(bytes) => std::str::from_utf8(bytes).ok().map(str::to_owned),
        None => Some(String::new()),
    };
    let texts = text(before).zip(text(after));
    let is_text = texts.is_some();
    let (old, new) = texts.unwrap_or_default();
    let mut diff = FileDiff::from_texts(path, &old, &new);
    diff.binary = !is_text;
    diff.status = match (before, after) {
        (None, _) => FileStatus::Added,
        (_, None) => FileStatus::Deleted,
        _ => FileStatus::Modified,
    };
    diff
}

/// The path of a file that was changed.
pub fn path_of(diff: &FileDiff) -> &str {
    diff.new_path.as_deref().or(diff.old_path.as_deref()).unwrap_or_default()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |it| it.as_secs())
}

/// Why nothing goes on that nobody has stopped.
fn lost() -> Trouble {
    Trouble::new(Kind::Request, "the answer ended without a reason")
}

impl Chatting {
    /// The chat with what is kept in the folder of the settings, if they are kept.
    pub fn new(settings_file: Option<&Path>) -> Chatting {
        let folder = settings_file.and_then(Path::parent).map(Path::to_owned);
        let shelf = folder.map(Shelf::new);
        Chatting {
            choices: shelf.as_ref().map(Shelf::choices).unwrap_or_default(),
            shelf,
            safe: Safe::new(),
            net: None,
            is_open: false,
            talks: Vec::new(),
            shown: None,
            listed: Vec::new(),
            has_list: false,
            asked: None,
            renaming: None,
            deleting: None,
            typed: TextEdit::new(""),
            attached: Vec::new(),
            leaves_open_out: false,
            editing: None,
            menu: None,
            sought: TextEdit::new(""),
            unfolded: HashSet::new(),
            offered: 0,
            refused: None,
            adding: None,
            has_plan: false,
            has_claude: None,
            finding: None,
            renewing: None,
            is_renewed: false,
            diff: DiffState::new(Vec::new()),
            to_end: false,
        }
    }

    /// Whether the panel has a tab. It is out of the way until somebody wants it.
    pub fn is_there(&self) -> bool {
        self.is_open || !self.choices.added.is_empty()
    }

    /// What makes connections. It is made once it is needed.
    pub fn net(&mut self) -> Result<Net, Trouble> {
        let make = || Net::new().map_err(|why| Trouble::new(Kind::Offline, why));
        self.net.get_or_insert_with(make).clone()
    }

    /// The conversation that is seen.
    pub fn talk(&self) -> Option<&Talk> {
        let id = self.shown.as_ref()?;
        self.talks.iter().find(|it| it.id() == id)
    }

    fn talk_mut(&mut self) -> Option<&mut Talk> {
        let id = self.shown.as_ref()?;
        self.talks.iter_mut().find(|it| it.id() == id)
    }

    /// One that was seen since the game was opened.
    pub fn talk_of(&self, id: &str) -> Option<&Talk> {
        self.talks.iter().find(|it| it.id() == id)
    }

    /// The model that is talked to here.
    pub fn chosen(&self) -> Option<&Chosen> {
        let own = self.talk().and_then(|it| it.session.chosen.as_ref());
        own.filter(|it| self.choices.model(Some(it)).is_some()).or(self.choices.chosen.as_ref())
    }

    /// Whether some conversation is being answered.
    pub fn is_busy(&self) -> bool {
        self.talk().is_some_and(|it| it.running.is_some())
    }

    /// Whether another one than the one that is seen has something new.
    pub fn has_news(&self) -> bool {
        self.talks.iter().any(|it| it.is_new)
    }

    /// Whether there is something to send.
    pub fn can_send(&self) -> bool {
        !self.typed.text.trim().is_empty() || !self.attached.is_empty()
    }
}

impl App {
    /// Shows the chat, and has its field be typed in.
    pub fn show_chat(&mut self, tx: &mut Tx) {
        self.chatting.is_open = true;
        self.make_room_for_chat();
        self.reveal(Panel::Chat);
        self.keep_settings();
        self.write_to_chat(tx);
    }

    /// Has the field of the chat be typed in.
    pub fn write_to_chat(&self, tx: &mut Tx) {
        let home = self.home(Panel::Chat);
        if let Some(home) = home {
            tx.focus_window(home.key());
        }
        self.in_window(home, tx, |tx| tx.focus_when_shown(FIELD, false));
    }

    /// Widens the side of the chat, if nothing could be read there.
    pub fn make_room_for_chat(&mut self) {
        self.chatting.is_open = true;
        if self.home(Panel::Chat).is_some() {
            return;
        }
        let side = match self.panels().find(Panel::Chat) {
            Some((studio_core::Dock::Left, ..)) => &mut self.sidebar,
            Some((studio_core::Dock::Bottom, ..)) => return,
            _ => &mut self.panel,
        };
        if side.width() < WIDE {
            side.set_width(WIDE);
        }
    }

    /// Reads which conversations there are about the game that was opened.
    pub fn read_chats(&mut self) {
        let chat = &mut self.chatting;
        for talk in &mut chat.talks {
            if let Some(running) = &talk.running {
                running.stop.store(true, Ordering::Relaxed);
            }
        }
        chat.talks.clear();
        chat.shown = None;
        chat.has_list = false;
        chat.attached.clear();
        chat.editing = None;
        chat.unfolded.clear();
        chat.diff = DiffState::new(Vec::new());
        self.list_chats();
    }

    fn list_chats(&mut self) {
        let Some(folder) = self.project.as_ref().map(|it| &it.folder) else { return };
        if let Some(shelf) = &self.chatting.shelf {
            self.chatting.listed = shelf.list(folder);
        }
    }

    /// Ends what is answered, and keeps what was said. The window is closing, or the game.
    pub fn end_chats(&mut self) {
        for at in 0..self.chatting.talks.len() {
            if self.chatting.talks[at].running.is_some() {
                self.end_running(at);
                self.keep_chat(at);
            }
        }
    }

    /// Stops an answer, and hears no more of it. Claude Code is a program of its own, which would
    /// go on without the app, so it gets a moment to end.
    fn end_running(&mut self, at: usize) {
        let until = Instant::now() + FAREWELL;
        if let Some(running) = &mut self.chatting.talks[at].running {
            running.stop.store(true, Ordering::Relaxed);
            running.leave = None;
            running.waiting.clear();
        }
        while let Some(running) = self.chatting.talks[at].running.as_ref().filter(|it| it.is_claude)
            && let Ok(event) = running.events.recv_timeout(until - Instant::now().min(until))
        {
            self.hear(at, event);
        }
        self.chatting.talks[at].running = None;
    }

    /// Keeps what was chosen in the chat.
    pub fn keep_choices(&mut self) {
        let Some(shelf) = &self.chatting.shelf else { return };
        if let Err(why) = shelf.keep_choices(&self.chatting.choices) {
            self.problem = Some(why);
        }
    }

    fn keep_chat(&mut self, at: usize) {
        let chat = &mut self.chatting;
        let session = &chat.talks[at].session;
        match chat.listed.iter_mut().find(|it| it.id == session.listed.id) {
            Some(it) => it.clone_from(&session.listed),
            None => chat.listed.push(session.listed.clone()),
        }
        chat.listed.sort_by_key(|it| std::cmp::Reverse(it.changed));
        if let Some(Err(why)) = chat.shelf.as_ref().map(|it| it.keep(session)) {
            self.problem = Some(why);
        }
    }

    /// Begins a new conversation. What is typed stays.
    pub fn new_chat(&mut self, tx: &mut Tx) {
        self.turn_to_chat(None);
        self.show_chat(tx);
    }

    /// Shows another conversation, or a new one.
    fn turn_to_chat(&mut self, id: Option<String>) {
        let chat = &mut self.chatting;
        if chat.editing.take().is_some() {
            chat.typed = TextEdit::new("");
        }
        (chat.shown, chat.has_list, chat.renaming, chat.menu) = (id, false, None, None);
        chat.unfolded.clear();
        chat.to_end = true;
        if let Some(talk) = chat.talk_mut() {
            talk.is_new = false;
        }
        self.show_diffs();
    }

    /// Shows a conversation of the list.
    pub fn open_chat(&mut self, id: &str, tx: &mut Tx) {
        if self.chatting.talk_of(id).is_none() {
            let session = self.chatting.shelf.as_ref().and_then(|it| it.session(id));
            let Some(session) = session else {
                return self.problem = Some("can't read this chat".to_owned());
            };
            self.chatting.talks.push(Talk::new(session));
        }
        self.turn_to_chat(Some(id.to_owned()));
        self.write_to_chat(tx);
    }

    /// Deletes a conversation. One that is being answered stops.
    pub fn delete_chat(&mut self, id: &str) {
        let chat = &mut self.chatting;
        if let Some(at) = chat.talks.iter().position(|it| it.id() == id) {
            let talk = chat.talks.remove(at);
            if let Some(running) = talk.running {
                running.stop.store(true, Ordering::Relaxed);
            }
        }
        chat.listed.retain(|it| it.id != id);
        if let Some(Err(why)) = chat.shelf.as_ref().map(|it| it.delete(id)) {
            self.problem = Some(why);
        }
        if self.chatting.shown.as_deref() == Some(id) {
            let has_list = self.chatting.has_list;
            self.turn_to_chat(None);
            self.chatting.has_list = has_list;
        }
    }

    /// Asks first, as a chat can't be brought back.
    pub fn ask_to_delete_chat(&mut self, id: &str) {
        (self.chatting.menu, self.chatting.asked) = (None, None);
        self.chatting.deleting = Some(id.to_owned());
    }

    /// What somebody said to that.
    pub fn answer_deleting(&mut self, is_sure: bool) {
        if let Some(id) = self.chatting.deleting.take().filter(|_| is_sure) {
            self.delete_chat(&id);
        }
    }

    /// Begins to change what a conversation is called.
    pub fn begin_renaming_chat(&mut self, id: &str, tx: &mut Tx) {
        self.chatting.asked = None;
        let Some(listed) = self.chatting.listed.iter().find(|it| it.id == id) else { return };
        let mut edit = TextEdit::new(&*listed.title);
        edit.set_selection(0, listed.title.len());
        self.chatting.renaming = Some((id.to_owned(), edit));
        tx.focus_when_shown("chat-title", false);
    }

    /// Takes the new name.
    pub fn rename_chat(&mut self) {
        let Some((id, edit)) = self.chatting.renaming.take() else { return };
        let title = edit.text.trim();
        let chat = &mut self.chatting;
        let Some(listed) = chat.listed.iter_mut().find(|it| it.id == id) else { return };
        if title.is_empty() || listed.title == title {
            return;
        }
        title.clone_into(&mut listed.title);
        if let Some(at) = chat.talks.iter().position(|it| it.id() == id) {
            title.clone_into(&mut chat.talks[at].session.listed.title);
            self.keep_chat(at);
        } else if let Some(shelf) = &chat.shelf
            && let Some(mut session) = shelf.session(&id)
        {
            title.clone_into(&mut session.listed.title);
            if let Err(why) = shelf.keep(&session) {
                self.problem = Some(why);
            }
        }
    }

    /// Talks to another model from now on, or to the same with another effort.
    pub fn choose_model(&mut self, chosen: Chosen) {
        if let Some(talk) = self.chatting.talk_mut() {
            talk.session.chosen = Some(chosen.clone());
        }
        self.chatting.choices.chosen = Some(chosen);
        self.keep_choices();
    }

    pub fn choose_mode(&mut self, mode: Mode) {
        self.chatting.choices.mode = mode;
        self.keep_choices();
    }

    /// Adds something to the next message.
    pub fn attach(&mut self, it: Attached) {
        if let Attached::Picture(name, picture) = &it
            && picture.data.len() as u64 > MOST_PICTURE
        {
            return self.problem =
                Some(format!("`{name}` is too large. An image can have up to 5 MB"));
        }
        let attached = &mut self.chatting.attached;
        if !attached.contains(&it) {
            attached.push(it);
        }
    }

    /// Adds files: a picture so that the model sees it, and any other by its path in the game.
    pub fn attach_files(&mut self, paths: &[PathBuf]) {
        let folder = self.project.as_ref().map(|it| it.folder.clone()).unwrap_or_default();
        for path in paths {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let end = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
            let mime = match &*end {
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "gif" => "image/gif",
                "webp" => "image/webp",
                _ => match path.strip_prefix(&folder) {
                    Ok(inside) => {
                        let path = inside.to_string_lossy().replace('\\', "/");
                        self.attach(Attached::File(path));
                        continue;
                    }
                    Err(_) => {
                        self.problem = Some(format!("`{name}` isn't in this game"));
                        continue;
                    }
                },
            };
            match std::fs::read(path) {
                Ok(data) => {
                    let picture = Picture { mime: mime.to_owned(), data };
                    self.attach(Attached::Picture(name, picture));
                }
                Err(why) => self.problem = Some(format!("can't read `{name}`: {why}")),
            }
        }
    }

    /// Adds files of the game to the next message, and shows the chat.
    pub fn add_to_chat(&mut self, paths: &[String], tx: &mut Tx) {
        let folder = self.project.as_ref().map(|it| it.folder.clone()).unwrap_or_default();
        let paths: Vec<PathBuf> = paths.iter().map(|it| folder.join(it)).collect();
        self.attach_files(&paths);
        self.show_chat(tx);
    }

    /// Adds what is selected, or the file that is open.
    pub fn add_selection_to_chat(&mut self, tx: &mut Tx) {
        let Some(path) = self.open_for_chat().map(|it| it.path) else { return };
        match self.selected_lines() {
            Some((from, to, text)) => {
                self.attach(Attached::Lines { path, from, to, text });
                self.show_chat(tx);
            }
            None => self.add_to_chat(&[path], tx),
        }
    }

    /// Asks to have an error fixed.
    pub fn fix_in_chat(&mut self, report: String, tx: &mut Tx) {
        self.turn_to_chat(None);
        self.show_chat(tx);
        self.attach(Attached::Report(report));
        self.chatting.typed = TextEdit::new("Fix this error.");
        if self.chatting.choices.model(self.chatting.chosen()).is_some() {
            self.chatting.choices.mode = Mode::Agent;
            self.send_chat(tx);
        }
    }

    /// Sends what is typed. While a model still answers, it reads that before its next step.
    pub fn send_chat(&mut self, tx: &mut Tx) {
        if !self.chatting.can_send() || self.project.is_none() {
            return;
        }
        match self.chatting.typed.text.trim() {
            "/clear" => {
                self.chatting.typed = TextEdit::new("");
                return self.new_chat(tx);
            }
            "/compact" => {
                self.chatting.typed = TextEdit::new("");
                return self.shorten_chat();
            }
            _ => {}
        }
        if self.chatting.choices.model(self.chatting.chosen()).is_none() {
            return self.chatting.menu = Some(Menu::Models);
        }
        // A model works with what is in the files.
        self.save_all();
        let has_open = !self.chatting.leaves_open_out;
        let context =
            self.chat_context(&self.chatting.attached, has_open, self.chatting.choices.mode);
        let chat = &mut self.chatting;
        let text = chat.typed.text.trim().to_owned();
        let pictures = std::mem::take(&mut chat.attached).into_iter().filter_map(|it| match it {
            Attached::Picture(_, picture) => Some(picture),
            _ => None,
        });
        let message = Message::User { text: text.clone(), context, pictures: pictures.collect() };
        chat.typed = TextEdit::new("");
        chat.to_end = true;
        chat.has_plan = false;
        if let Some(at) = chat.editing.take() {
            self.go_back_in_chat(at);
        }
        let game = self.project.as_ref().map(|it| it.folder.clone()).unwrap_or_default();
        let chat = &mut self.chatting;
        if let Some(running) = chat.talk_mut().and_then(|it| it.running.as_mut()) {
            running.waiting.push(message.clone());
            // If it ends just now, what waits is sent then.
            _ = running.more.send(message);
            return;
        }
        if chat.talk().is_none() {
            let id = new_id(&chat.listed);
            let title = if text.is_empty() { "New Chat".to_owned() } else { kept::title(&text) };
            let listed = Listed { id: id.clone(), title, changed: now() };
            let (chosen, talk) = (chat.choices.chosen.clone(), Conversation::default());
            chat.talks.push(Talk::new(Session { listed, game, chosen, talk, thread: None }));
            chat.shown = Some(id);
        }
        let Some(talk) = chat.talk_mut() else { return };
        talk.add(message);
        self.answer(false);
    }

    /// Has the model go on where it stopped, or try again.
    pub fn go_on_with_chat(&mut self) {
        let Some(talk) = self.chatting.talk_mut().filter(|it| it.running.is_none()) else { return };
        if std::mem::take(&mut talk.is_cut) && talk.trouble.is_none() {
            talk.add(Message::user("Continue."));
        }
        self.answer(false);
    }

    /// Has the model write a summary that is in the place of the conversation from then on.
    pub fn shorten_chat(&mut self) {
        let is_ready =
            self.chatting.talk().is_some_and(|it| it.running.is_none() && !it.blocks.is_empty());
        if is_ready {
            self.answer(true);
        }
    }

    /// Has the conversation that is seen be answered, in a thread of its own.
    fn answer(&mut self, only_shortens: bool) {
        self.chatting.to_end = true;
        let Some(id) = self.chatting.shown.clone() else { return };
        let Some(at) = self.chatting.talks.iter().position(|it| it.id() == id) else { return };
        let Some(project) = &self.project else { return };
        let (folder, name) = (project.folder.clone(), project.name.clone());
        let chosen = self.chatting.chosen().cloned();
        let choice = self.chatting.choices.model(chosen.as_ref());
        let Some((added, model)) = choice.map(|it| (it.0.clone(), it.1.clone())) else {
            return self.chatting.menu = Some(Menu::Models);
        };
        let (player, waker) = (self.chat_player(), self.waker());
        let is_claude = added.provider.is_claude_code();
        // Whoever talks to a program on this computer needs no connections.
        let net = (!is_claude).then(|| self.chatting.net());
        let (safe, mode) = (self.chatting.safe.clone(), self.chatting.choices.mode);
        let talk = &mut self.chatting.talks[at];
        talk.session.chosen.clone_from(&chosen);
        (talk.trouble, talk.is_cut) = (None, false);
        let messages = talk.session.talk.sent();
        let (count, thread) = (talk.session.talk.all.len(), talk.session.thread.clone());
        talk.edits().begin(talk.session.talk.all.len().saturating_sub(1));
        let (tell_app, events) = channel();
        let (more, asked) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let edits = Arc::clone(&talk.edits);
        talk.running = Some(Running {
            events,
            more,
            stop: Arc::clone(&stop),
            text: "".into(),
            thoughts: String::new(),
            steps: Vec::new(),
            doing: only_shortens.then(|| "Compacting chat".to_owned()),
            leave: None,
            waiting: Vec::new(),
            calls: Vec::new(),
            is_claude,
        });
        self.keep_chat(at);
        thread::spawn(move || {
            let (tell, heard) = channel();
            // The window is only woken by what it is told, so somebody passes that on.
            let pass_on = thread::spawn(move || {
                for event in heard {
                    if tell_app.send(event).is_err() {
                        return;
                    }
                    if let Some(waker) = &waker {
                        waker();
                    }
                }
            });
            let why = |why: String| Trouble::new(Kind::Request, why);
            let Some(net) = net else {
                let errand = || -> Result<Errand, Trouble> {
                    Ok(Errand {
                        program: studio_chat::claude::program(&added.provider.url)?,
                        tools: claude::tools(&folder, &player.map_err(why)?).map_err(why)?,
                        folder,
                        game: name,
                        model: model.id,
                        effort: chosen.and_then(|it| it.effort),
                        messages,
                        count,
                        thread,
                        mode,
                        edits,
                        only_shortens,
                    })
                };
                match errand() {
                    Ok(errand) => studio_chat::claude::run(errand, &asked, &stop, &tell),
                    Err(why) => _ = tell.send(Event::Ended(Err(why))),
                }
                drop(tell);
                _ = pass_on.join();
                return;
            };
            let prepare = || -> Result<Work, Trouble> {
                let own = std::fs::read_to_string(folder.join("AGENTS.md")).ok();
                Ok(Work {
                    net: net?,
                    keeper: safe.keeper(&added)?,
                    provider: added.provider,
                    model,
                    effort: chosen.and_then(|it| it.effort),
                    system: agent::instructions(&name, own.as_deref()),
                    messages,
                    mode,
                    hands: Hands::new(&folder, player.map_err(why)?, edits).map_err(why)?,
                })
            };
            match prepare() {
                Ok(work) if only_shortens => agent::shorten(work, &stop, &tell),
                Ok(work) => agent::run(work, &asked, &stop, &tell),
                Err(why) => _ = tell.send(Event::Ended(Err(why))),
            }
            drop(tell);
            _ = pass_on.join();
        });
    }

    /// Stops the answer that is being written.
    pub fn stop_chat(&mut self) {
        let Some(talk) = self.chatting.talk_mut() else { return };
        if let Some(running) = &mut talk.running {
            running.stop.store(true, Ordering::Relaxed);
            running.leave = None;
            running.doing = Some("Stopping".to_owned());
        }
    }

    /// Allows what a model asked for, or doesn't. It can be allowed for this conversation or for
    /// all of them.
    pub fn answer_leave(&mut self, is_allowed: bool, how_long: HowLong) {
        let Some(talk) = self.chatting.talk_mut() else { return };
        let Some((call, answer)) = talk.running.as_mut().and_then(|it| it.leave.take()) else {
            return;
        };
        _ = answer.send(is_allowed);
        match how_long {
            HowLong::Once => {}
            HowLong::Here => _ = talk.allowed.insert(call.name),
            HowLong::Always => {
                match &*call.name {
                    "play_game" => self.chatting.choices.plays = true,
                    "delete_file" => self.chatting.choices.deletes = true,
                    // Nobody can want everything else forever.
                    _ => return,
                }
                self.keep_choices();
            }
        }
    }

    /// Takes everything that happened since.
    pub fn follow_chat(&mut self, tx: &mut Tx) -> bool {
        let mut is_new = self.follow_adding(tx) | self.follow_models() | self.find_claude();
        for at in 0..self.chatting.talks.len() {
            while let Some(running) = &self.chatting.talks[at].running {
                let event = match running.events.try_recv() {
                    Ok(event) => event,
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => Event::Ended(Err(lost())),
                };
                is_new = true;
                self.hear(at, event);
            }
        }
        if std::mem::take(&mut self.chatting.to_end) {
            let home = self.home(Panel::Chat);
            self.in_window(home, tx, |tx| tx.scroll_to_instant(TALK, 0.0, f32::MAX));
            tx.wake_after(std::time::Duration::ZERO);
            is_new = true;
        }
        is_new
    }

    fn hear(&mut self, at: usize, event: Event) {
        let choices = &self.chatting.choices;
        let is_shown = self.chatting.shown.as_deref() == Some(self.chatting.talks[at].id());
        let talk = &mut self.chatting.talks[at];
        let Some(running) = &mut talk.running else { return };
        match event {
            Event::Piece(Piece::Text(more)) => {
                running.doing = None;
                running.text = format!("{}{more}", running.text).into();
            }
            Event::Piece(Piece::Thought(more)) => {
                running.doing = Some("Thinking".to_owned());
                running.thoughts += &more;
            }
            Event::Piece(Piece::Call(name)) => {
                running.doing = Some(blocks::preparing(&name).to_owned());
            }
            Event::Piece(Piece::Again(why)) => {
                running.doing = Some(format!("Trying again: {}", why.text));
            }
            Event::Message(message) => {
                match &message {
                    Message::User { .. } => {
                        if !running.waiting.is_empty() {
                            running.waiting.remove(0);
                        }
                        let number = talk.session.talk.all.len();
                        talk.edits().begin(number);
                    }
                    Message::Model { calls, .. } => {
                        running.text = "".into();
                        running.thoughts.clear();
                        running.calls.clone_from(calls);
                        running.doing = None;
                    }
                    Message::Done(_) => {
                        running.steps.clear();
                        running.calls.clear();
                    }
                }
                let has_calls =
                    matches!(&message, Message::Model { calls, .. } if !calls.is_empty());
                talk.add(message);
                // Its steps are seen while they are done, and not yet as what was stopped.
                if has_calls && let Some(Block::Steps(steps)) = talk.blocks.last_mut() {
                    let count = talk.running.as_ref().map_or(0, |it| it.calls.len());
                    steps.truncate(steps.len() - count.min(steps.len()));
                    if steps.is_empty() {
                        talk.blocks.pop();
                    }
                }
            }
            Event::Leave(call, answer) => {
                if choices.allows(&call.name) || talk.allowed.contains(&call.name) {
                    _ = answer.send(true);
                } else {
                    running.leave = Some((call, answer));
                    talk.is_new = !is_shown;
                }
            }
            Event::Using(call) => running.doing = Some(blocks::doing(&call)),
            Event::Done(done) => {
                running.doing = None;
                self.take_done(at, &done);
            }
            Event::Shortened(summary) => {
                talk.session.talk.shorten(summary);
                talk.used = None;
                talk.blocks = blocks::blocks(&talk.session.talk);
            }
            Event::Used(used) => talk.used = Some(used),
            Event::Heard { thread, at: message } => {
                let count = talk.session.talk.all.len();
                talk.session.thread.get_or_insert_default().mark(thread, count, message);
            }
            Event::Room(room) => {
                let chosen = talk.session.chosen.clone();
                self.learn_room(chosen.as_ref(), room);
            }
            Event::Ended(end) => {
                talk.is_new = !is_shown;
                self.end_answer(at, end);
            }
        }
    }

    /// A tool was used, which may have changed files.
    fn take_done(&mut self, at: usize, done: &Done) {
        let talk = &mut self.chatting.talks[at];
        if let Some(running) = &mut talk.running
            && let Some(call) = running.calls.iter().find(|it| it.id == done.id)
        {
            running.steps.push(blocks::used(call, Some(done)));
        }
        if !studio_chat::hands::only_reads(&done.name) {
            self.after_changes(at);
        }
    }

    /// Shows what was changed in files everywhere.
    fn after_changes(&mut self, at: usize) {
        self.after_writing(None);
        let folder = self.project.as_ref().map(|it| it.folder.clone()).unwrap_or_default();
        self.chatting.talks[at].look_at_changes(&folder);
        self.show_diffs();
    }

    /// Gives the tab with the changes those of the conversation that is seen.
    fn show_diffs(&mut self) {
        let changes = self.chatting.talk().map(|it| it.changes.clone()).unwrap_or_default();
        if self.chatting.diff.files() != changes {
            self.chatting.diff.set_files(changes);
        }
    }

    fn end_answer(&mut self, at: usize, end: Result<End, Trouble>) {
        let talk = &mut self.chatting.talks[at];
        let Some(running) = talk.running.take() else { return };
        // What was written of an answer that was stopped is still worth something.
        if !running.text.trim().is_empty() {
            let (text, thoughts) = (running.text.to_string(), String::new());
            talk.add(Message::Model { text, thoughts, calls: Vec::new(), raw: None });
        }
        talk.blocks = blocks::blocks(&talk.session.talk);
        let mut goes_on = false;
        match end {
            Ok(end) => {
                talk.is_cut = end != End::Done;
                goes_on = !running.waiting.is_empty();
                running.waiting.into_iter().for_each(|it| talk.add(it));
            }
            Err(why) => {
                // It goes back to where it was typed.
                let is_seen = self.chatting.shown.as_deref() == Some(self.chatting.talks[at].id());
                let texts = running.waiting.iter().filter_map(|it| match it {
                    Message::User { text, .. } => Some(text.as_str()),
                    _ => None,
                });
                let text = texts.collect::<Vec<_>>().join("\n");
                if is_seen && !text.is_empty() && self.chatting.typed.text.trim().is_empty() {
                    self.chatting.typed = TextEdit::new(text);
                }
                if why.kind != Kind::Stopped {
                    self.chatting.talks[at].trouble = Some(why);
                }
            }
        }
        self.after_changes(at);
        self.keep_chat(at);
        if goes_on && self.chatting.shown.as_deref() == Some(self.chatting.talks[at].id()) {
            self.answer(false);
        }
    }

    /// Begins to write a message anew. What came after it is gone once that is sent.
    pub fn edit_message(&mut self, at: usize, tx: &mut Tx) {
        let chat = &mut self.chatting;
        let message = chat.talk().and_then(|it| it.session.talk.all.get(at));
        let Some(Message::User { text, pictures, .. }) = message.cloned() else { return };
        let end = text.len();
        chat.typed = TextEdit::new(text);
        chat.typed.set_selection(end, end);
        chat.attached =
            pictures.into_iter().map(|it| Attached::Picture("Image".to_owned(), it)).collect();
        chat.editing = Some(at);
        self.write_to_chat(tx);
    }

    /// Leaves a message as it was.
    pub fn end_editing_message(&mut self) {
        if self.chatting.editing.take().is_some() {
            self.chatting.typed = TextEdit::new("");
            self.chatting.attached.clear();
        }
    }

    /// Goes back to before a message was sent: its answer is gone, and so are its changes. The
    /// message is typed again.
    pub fn restore_chat(&mut self, at: usize, tx: &mut Tx) {
        self.edit_message(at, tx);
        self.chatting.editing = None;
        self.go_back_in_chat(at);
    }

    fn go_back_in_chat(&mut self, message: usize) {
        self.save_all();
        let folder = self.project.as_ref().map(|it| it.folder.clone()).unwrap_or_default();
        let Some(id) = self.chatting.shown.clone() else { return };
        let Some(at) = self.chatting.talks.iter().position(|it| it.id() == id) else { return };
        // What still runs would go on with what is gone.
        self.end_running(at);
        let talk = &mut self.chatting.talks[at];
        let restored = talk.edits().restore(&folder, message);
        talk.session.talk.go_back(message);
        if let Some(thread) = &mut talk.session.thread {
            thread.go_back(message);
        }
        (talk.trouble, talk.is_cut, talk.used) = (None, false, None);
        talk.blocks = blocks::blocks(&talk.session.talk);
        self.after_changes(at);
        self.keep_chat(at);
        if let Err(why) = restored {
            self.problem = Some(why);
        }
    }

    /// Keeps the changes to a file, or to all.
    pub fn keep_changes(&mut self, path: Option<&str>) {
        self.settle_changes(path, |edits, _, path| {
            edits.keep(path);
            Ok(())
        });
    }

    /// Makes a file what it was before the changes, or all.
    pub fn undo_changes(&mut self, path: Option<&str>) {
        self.save_all();
        self.settle_changes(path, |edits, folder, path| edits.undo(folder, path));
    }

    fn settle_changes(
        &mut self,
        path: Option<&str>,
        settle: impl Fn(&mut Edits, &Path, &str) -> Result<(), String>,
    ) {
        let folder = self.project.as_ref().map(|it| it.folder.clone()).unwrap_or_default();
        let Some(id) = self.chatting.shown.clone() else { return };
        let Some(at) = self.chatting.talks.iter().position(|it| it.id() == id) else { return };
        let mut failed = None;
        {
            let mut edits = self.chatting.talks[at].edits();
            let paths: Vec<String> = edits.open().map(|it| it.0.to_owned()).collect();
            for it in paths.iter().filter(|it| path.is_none_or(|path| *it == path)) {
                failed = failed.or(settle(&mut edits, &folder, it).err());
            }
        }
        self.after_changes(at);
        if failed.is_some() {
            self.problem = failed;
        }
    }

    /// Shows the tab with the changes, at one of the files.
    pub fn show_changes(&mut self, path: Option<&str>, tx: &mut Tx) {
        self.show_diffs();
        if let Some(shown) = new_tab::open_own(&self.docs, CHANGES) {
            self.show_tab(shown);
        }
        if let Some(at) = path.and_then(|path| self.chatting.diff.file_index(path)) {
            self.chatting.diff.scroll_to_file(at, tx);
        }
    }

    /// Follows a link in an answer: to a page, or to a file of the game.
    pub fn follow_from_chat(&mut self, link: &str, tx: &mut Tx) {
        let (path, line) = match link.rsplit_once([':', '#']) {
            Some((path, line)) => (path, line.trim_start_matches('L').parse::<usize>().ok()),
            None => (link, None),
        };
        let path = if line.is_some() { path } else { link };
        let mut files = self.project.iter().flat_map(|it| &it.files);
        if !files.any(|it| it.path == path) {
            return self.follow(link, tx);
        }
        match line.filter(|it| *it > 0) {
            Some(line) => self.go_to(&Place { words: 0..0, path: path.to_owned(), line }, tx),
            None => self.open_and_keep(path),
        }
    }

    /// Adds a picture that was pasted. Answers whether there was one.
    pub fn paste_to_chat(&mut self, png: &[u8]) -> bool {
        let is_picture = files::decode(png).is_ok();
        if is_picture {
            let picture = Picture { mime: "image/png".to_owned(), data: png.to_vec() };
            self.attach(Attached::Picture("Pasted Image".to_owned(), picture));
        }
        is_picture
    }
}

/// For how long something is allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HowLong {
    Once,
    /// Until the app is closed, in this conversation.
    Here,
    Always,
}

/// An id that no conversation has yet.
fn new_id(listed: &[Listed]) -> String {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |it| it.as_millis());
    let mut ids = (0..).map(|more| format!("{:x}", since + more));
    ids.find(|id| listed.iter().all(|it| it.id != *id)).unwrap_or_default()
}
