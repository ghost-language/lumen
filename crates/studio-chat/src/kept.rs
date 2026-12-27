//! What the chat remembers between two starts: who was added, what was chosen, and every
//! conversation. It is all in one folder of the app, never in a game's, and has no secrets in it.

use crate::claude::Thread;
use crate::hands::Mode;
use crate::provider::{Model, Provider, Speaks};
use crate::sign_in::Known;
use crate::talk::Conversation;
use lumen_tools::values::{list, object, text};
use rune_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use studio_core::write_file;

/// How long the name of a conversation is at most.
const NAME: usize = 48;

/// What a provider is opened with. The secret itself is in the Keychain.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Opened {
    /// It needs nothing.
    #[default]
    Free,
    /// An API key.
    Key,
    /// Somebody signed in, with this account.
    Account(String),
}

/// A provider that was added, with the models it had when it was asked last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Added {
    /// Who it is.
    pub provider: Provider,
    /// What opens it.
    pub opened: Opened,
    /// Its models.
    pub models: Vec<Model>,
}

/// Which model is talked to, and how.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    /// The provider, by its id.
    pub provider: String,
    /// The model, by its id.
    pub model: String,
    /// How much it is to think, if not as much as it likes.
    pub effort: Option<String>,
}

/// Everything that was set.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choices {
    /// Who was added, in that order.
    pub added: Vec<Added>,
    /// The model that new conversations begin with.
    pub chosen: Option<Chosen>,
    /// What it is asked to do.
    pub mode: Mode,
    /// Whether the game may be played without asking.
    pub plays: bool,
    /// Whether files may be deleted without asking.
    pub deletes: bool,
    /// What this copy of the app is known by at ChatGPT.
    pub known: Option<Known>,
}

impl Choices {
    /// A provider that was added.
    pub fn added(&self, id: &str) -> Option<&Added> {
        self.added.iter().find(|it| it.provider.id == id)
    }

    /// The model that was chosen, with who has it. There is none once its provider was removed.
    pub fn model(&self, chosen: Option<&Chosen>) -> Option<(&Added, &Model)> {
        let chosen = chosen?;
        let added = self.added(&chosen.provider)?;
        Some((added, added.models.iter().find(|it| it.id == chosen.model)?))
    }

    /// Whether a tool may be used without asking.
    pub fn allows(&self, tool: &str) -> bool {
        match tool {
            "play_game" => self.plays,
            "delete_file" => self.deletes,
            _ => false,
        }
    }

    /// Adds a provider, or puts it in the place of the one with its id. One is chosen if none is.
    pub fn add(&mut self, new: Added) {
        let id = new.provider.id.clone();
        match self.added.iter_mut().find(|it| it.provider.id == id) {
            Some(old) => *old = new,
            None => self.added.push(new),
        }
        if self.model(self.chosen.as_ref()).is_none() {
            self.choose_first(&id);
        }
    }

    fn choose_first(&mut self, provider: &str) {
        let first = self.added(provider).and_then(|it| it.models.first());
        self.chosen = first.map(|it| Chosen {
            provider: provider.to_owned(),
            model: it.id.clone(),
            effort: None,
        });
    }

    /// Forgets a provider.
    pub fn remove(&mut self, id: &str) {
        self.added.retain(|it| it.provider.id != id);
        if self.model(self.chosen.as_ref()).is_none() {
            let next = self.added.iter().find(|it| !it.models.is_empty());
            match next.map(|it| it.provider.id.clone()) {
                Some(next) => self.choose_first(&next),
                None => self.chosen = None,
            }
        }
    }

    /// An id that no provider has yet.
    pub fn free_id(&self, maker: &str) -> String {
        let ids = (1..).map(|at| if at == 1 { maker.to_owned() } else { format!("{maker}-{at}") });
        ids.into_iter().find(|it| self.added(it).is_none()).unwrap_or_default()
    }

    fn to_json(&self) -> Value {
        let added: Vec<Value> = self
            .added
            .iter()
            .map(|it| {
                let who = &it.provider;
                let models: Vec<Value> = it.models.iter().map(Model::to_json).collect();
                let opened: Value = match &it.opened {
                    Opened::Free => Value::Null,
                    Opened::Key => object([("key", true.into())]),
                    Opened::Account(name) => object([("account", name.as_str().into())]),
                };
                object([
                    ("id", who.id.as_str().into()),
                    ("maker", who.maker.as_str().into()),
                    ("name", who.name.as_str().into()),
                    ("speaks", who.speaks.word().into()),
                    ("url", who.url.as_str().into()),
                    ("opened", opened),
                    ("models", models.into()),
                ])
            })
            .collect();
        let known = self.known.as_ref().map_or(Value::Null, |it| {
            let client = it.client.as_deref().map_or(Value::Null, Value::from);
            object([("host", it.host.as_str().into()), ("client", client)])
        });
        object([
            ("providers", added.into()),
            ("chosen", chosen_json(self.chosen.as_ref())),
            ("mode", self.mode.title().into()),
            ("plays", self.plays.into()),
            ("deletes", self.deletes.into()),
            ("known", known),
        ])
    }

    fn of_json(from: &Value) -> Choices {
        let word = |of: &Value, name: &str| text(of, name).map(str::to_owned);
        let is = |name: &str| from.get(name).and_then(Value::as_bool).unwrap_or(false);
        let added = list(from, "providers").iter().filter_map(|it| {
            let opened = it.get("opened");
            let account = opened.and_then(|it| word(it, "account"));
            let has_key = opened.is_some_and(|it| it.get("key").is_some());
            Some(Added {
                provider: Provider {
                    id: word(it, "id")?,
                    maker: word(it, "maker")?,
                    name: word(it, "name")?,
                    speaks: Speaks::of(text(it, "speaks")?)?,
                    url: word(it, "url")?,
                },
                opened: match account {
                    Some(name) => Opened::Account(name),
                    None if has_key => Opened::Key,
                    None => Opened::Free,
                },
                models: list(it, "models").iter().filter_map(Model::of_json).collect(),
            })
        });
        let known = from
            .get("known")
            .and_then(|it| Some(Known { host: word(it, "host")?, client: word(it, "client") }));
        Choices {
            added: added.collect(),
            chosen: from.get("chosen").and_then(of_chosen),
            mode: text(from, "mode").map(mode).unwrap_or_default(),
            plays: is("plays"),
            deletes: is("deletes"),
            known,
        }
    }
}

fn mode(title: &str) -> Mode {
    Mode::ALL.into_iter().find(|it| it.title() == title).unwrap_or_default()
}

fn chosen_json(chosen: Option<&Chosen>) -> Value {
    chosen.map_or(Value::Null, |it| {
        object([
            ("provider", it.provider.as_str().into()),
            ("model", it.model.as_str().into()),
            ("effort", it.effort.as_deref().map_or(Value::Null, Value::from)),
        ])
    })
}

fn of_chosen(from: &Value) -> Option<Chosen> {
    Some(Chosen {
        provider: text(from, "provider")?.to_owned(),
        model: text(from, "model")?.to_owned(),
        effort: text(from, "effort").map(str::to_owned),
    })
}

/// A conversation as it is listed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    /// What it is known by.
    pub id: String,
    /// What it is called.
    pub title: String,
    /// When something was said last, in seconds since 1970.
    pub changed: u64,
}

/// A conversation as it is kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    /// How it is listed.
    pub listed: Listed,
    /// The folder of the game that it is about.
    pub game: PathBuf,
    /// The model that was talked to last.
    pub chosen: Option<Chosen>,
    /// What was said.
    pub talk: Conversation,
    /// The same conversation as Claude Code keeps it, if it was talked to.
    pub thread: Option<Thread>,
}

/// What a conversation is called until somebody says otherwise: how it begins.
pub fn title(first: &str) -> String {
    let line = first.lines().map(str::trim).find(|it| !it.is_empty()).unwrap_or("New Chat");
    if line.chars().count() <= NAME {
        return line.to_owned();
    }
    let short: String = line.chars().take(NAME).collect();
    let end = short.rfind(' ').filter(|it| *it > NAME / 2).unwrap_or(short.len());
    format!("{}…", short[..end].trim_end())
}

/// The folder where it all is.
#[derive(Clone, Debug)]
pub struct Shelf {
    folder: PathBuf,
}

impl Shelf {
    /// One in a folder, which is made once something is put there.
    pub fn new(folder: PathBuf) -> Shelf {
        Shelf { folder }
    }

    fn choices_file(&self) -> PathBuf {
        self.folder.join("chat.json")
    }

    fn sessions(&self) -> PathBuf {
        self.folder.join("chats")
    }

    fn session_file(&self, id: &str) -> PathBuf {
        self.sessions().join(format!("{id}.json"))
    }

    /// What was set. What can't be read is as it is at the first start.
    pub fn choices(&self) -> Choices {
        read(&self.choices_file()).map(|it| Choices::of_json(&it)).unwrap_or_default()
    }

    /// Keeps what was set.
    pub fn keep_choices(&self, choices: &Choices) -> Result<(), String> {
        write(&self.choices_file(), &choices.to_json())
    }

    /// The conversations about a game, the last one first.
    pub fn list(&self, game: &Path) -> Vec<Listed> {
        let files = fs::read_dir(self.sessions()).into_iter().flatten().flatten();
        let mut all: Vec<Listed> = files
            .filter_map(|it| {
                let from = read(&it.path())?;
                (Path::new(text(&from, "game")?) == game).then(|| listed(&from))?
            })
            .collect();
        all.sort_by(|one, other| other.changed.cmp(&one.changed).then(one.id.cmp(&other.id)));
        all
    }

    /// Reads a conversation.
    pub fn session(&self, id: &str) -> Option<Session> {
        let from = read(&self.session_file(id))?;
        Some(Session {
            listed: listed(&from)?,
            game: PathBuf::from(text(&from, "game")?),
            chosen: from.get("chosen").and_then(of_chosen),
            talk: Conversation::of_json(from.get("talk")?),
            thread: from.get("thread").and_then(Thread::of_json),
        })
    }

    /// Keeps a conversation.
    pub fn keep(&self, session: &Session) -> Result<(), String> {
        let game = session.game.to_str().ok_or("the path of the game isn't text")?;
        let json = object([
            ("id", session.listed.id.as_str().into()),
            ("title", session.listed.title.as_str().into()),
            ("changed", session.listed.changed.into()),
            ("game", game.into()),
            ("chosen", chosen_json(session.chosen.as_ref())),
            ("talk", session.talk.to_json()),
            ("thread", session.thread.as_ref().map_or(Value::Null, Thread::to_json)),
        ]);
        write(&self.session_file(&session.listed.id), &json)
    }

    /// Deletes a conversation.
    pub fn delete(&self, id: &str) -> Result<(), String> {
        match fs::remove_file(self.session_file(id)) {
            Err(why) if why.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("can't delete the chat: {why}"))
            }
            _ => Ok(()),
        }
    }
}

fn listed(from: &Value) -> Option<Listed> {
    Some(Listed {
        id: text(from, "id")?.to_owned(),
        title: text(from, "title")?.to_owned(),
        changed: from.get("changed").and_then(Value::as_u64).unwrap_or(0),
    })
}

fn read(file: &Path) -> Option<Value> {
    rune_json::parse_owned(&fs::read_to_string(file).ok()?).ok()
}

fn write(file: &Path, json: &Value) -> Result<(), String> {
    let told = |why: String| format!("can't keep the chat: {why}");
    let text = rune_json::to_string(json).map_err(|why| told(why.to_string()))?;
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(|why| told(why.to_string()))?;
    }
    write_file(file, text.as_bytes()).map_err(|why| told(why.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::maker;
    use crate::talk::Message;

    struct Folder(PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.0);
        }
    }

    fn shelf(name: &str) -> (Folder, Shelf) {
        let folder = std::env::temp_dir().join(format!("lumen-kept-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        (Folder(folder.clone()), Shelf::new(folder))
    }

    fn added(id: &str, models: &[&str]) -> Added {
        Added {
            provider: Provider { id: id.to_owned(), ..Provider::of(maker("openai").unwrap()) },
            opened: Opened::Key,
            models: models.iter().map(|it| Model::named(it)).collect(),
        }
    }

    #[test]
    fn what_was_set_is_there_again() {
        let (_folder, shelf) = shelf("choices");
        assert_eq!(shelf.choices(), Choices::default());
        let mut choices = Choices { mode: Mode::Plan, plays: true, ..Choices::default() };
        choices.add(added("openai", &["one", "two"]));
        let account = Opened::Account("ada@example.com".to_owned());
        choices.add(Added { opened: account, ..added("openai-2", &["three"]) });
        choices.known = Some(Known { host: "lumen-1".to_owned(), client: None });
        shelf.keep_choices(&choices).unwrap();
        assert_eq!(shelf.choices(), choices);
    }

    #[test]
    fn there_is_a_model_as_long_as_there_is_a_provider() {
        let mut choices = Choices::default();
        choices.add(added("one", &["a", "b"]));
        choices.add(added("two", &["c"]));
        assert_eq!(choices.chosen.as_ref().unwrap().model, "a");
        // It has other models now, and what was chosen is one of them.
        choices.add(added("one", &["b", "a"]));
        assert_eq!(choices.chosen.as_ref().unwrap().model, "a");
        assert_eq!(choices.free_id("one"), "one-2");
        assert_eq!(choices.free_id("three"), "three");
        choices.remove("one");
        assert_eq!(choices.chosen.as_ref().unwrap().model, "c");
        choices.remove("two");
        assert_eq!(choices.chosen, None);
    }

    #[test]
    fn conversations_belong_to_their_game() {
        let (_folder, shelf) = shelf("sessions");
        let mut talk = Conversation::default();
        talk.all.push(Message::user("Jump higher"));
        let session = |id: &str, game: &str, changed| Session {
            listed: Listed { id: id.to_owned(), title: "Jump higher".to_owned(), changed },
            game: PathBuf::from(game),
            chosen: None,
            talk: talk.clone(),
            thread: None,
        };
        for it in [session("a", "/games/one", 5), session("b", "/games/one", 9)] {
            shelf.keep(&it).unwrap();
        }
        shelf.keep(&session("c", "/games/two", 7)).unwrap();
        let ids = |game: &str| -> Vec<String> {
            shelf.list(Path::new(game)).into_iter().map(|it| it.id).collect()
        };
        assert_eq!(ids("/games/one"), ["b", "a"]);
        assert_eq!(shelf.session("a").unwrap(), session("a", "/games/one", 5));
        shelf.delete("b").unwrap();
        shelf.delete("b").unwrap();
        assert_eq!(ids("/games/one"), ["a"]);
    }

    #[test]
    fn a_conversation_is_called_how_it_begins() {
        assert_eq!(title("\n  Fix the jump  \nplease"), "Fix the jump");
        assert_eq!(title(" "), "New Chat");
        let long = "Make the player jump higher when the button is held for a longer time";
        assert_eq!(title(long), "Make the player jump higher when the button is…");
    }
}
