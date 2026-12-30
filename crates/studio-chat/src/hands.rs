//! What a model can do in the chat: everything that `lumen mcp` offers, and reading and changing
//! the files of the game.
//!
//! Before a file is changed, [`Edits`] keeps what was in it, so that every change can be undone.

use crate::speak::Told;
use crate::talk::Picture;
use lumen_tools::values::{text, whole};
use lumen_tools::{Block, Player, TOOLS, Tools};
use rune_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use studio_core::{Project, pack, write_file};

/// How many lines and letters of a file are read at once, and how many places a search finds.
const LINES: usize = 1500;
const LETTERS: usize = 60_000;
const FOUND: usize = 100;
/// The longest line that a search shows.
const WIDEST: usize = 200;

/// What somebody wants from the chat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// It does things.
    #[default]
    Agent,
    /// It says how it would do them.
    Plan,
    /// It answers questions.
    Ask,
}

impl Mode {
    /// Every one, in the order they are offered.
    pub const ALL: [Mode; 3] = [Mode::Agent, Mode::Plan, Mode::Ask];

    /// What it is called.
    pub fn title(self) -> &'static str {
        match self {
            Mode::Agent => "Agent",
            Mode::Plan => "Plan",
            Mode::Ask => "Ask",
        }
    }

    /// What a model is told of it.
    pub fn told(self) -> &'static str {
        match self {
            Mode::Agent => "Agent: make the changes that are asked for, and try them.",
            Mode::Plan => {
                "Plan: look at the game and write a short plan of what you would change, without \
                 changing anything. Ask if something important is open."
            }
            Mode::Ask => "Ask: answer the question. Don't change anything.",
        }
    }
}

/// The tools of the chat that `lumen mcp` hasn't, because its users have such already.
const FILES: &[lumen_tools::Tool] = &[
    lumen_tools::Tool {
        name: "list_files",
        title: "List Files",
        about: "List the files of the game, with their sizes.",
        takes: r#"{"type": "object", "properties": {
            "folder": {"type": "string", "description": "Only those in this folder"}
        }}"#,
        only_reads: true,
    },
    lumen_tools::Tool {
        name: "read_file",
        title: "Read File",
        about: "Read a text file of the game, such as a program. Each line has its number before \
                it. Use `view_file` for sprites, pictures and maps.",
        takes: r#"{"type": "object", "properties": {
            "path": {"type": "string", "description": "The file, such as `main.gs`"},
            "from": {"type": "integer", "description": "The first line, counted from 1"},
            "to": {"type": "integer", "description": "The last line"}
        }, "required": ["path"]}"#,
        only_reads: true,
    },
    lumen_tools::Tool {
        name: "search_files",
        title: "Search Files",
        about: "Find a text in all text files of the game. Answers the lines that have it.",
        takes: r#"{"type": "object", "properties": {
            "text": {"type": "string", "description": "What to look for. Uppercase and lowercase are the same"},
            "folder": {"type": "string", "description": "Only in this folder"}
        }, "required": ["text"]}"#,
        only_reads: true,
    },
    lumen_tools::Tool {
        name: "edit_file",
        title: "Edit File",
        about: "Replace a part of a text file. `old` has to be in the file exactly once, with the \
                same spaces and without line numbers, so give enough lines around it. Read the \
                file first.",
        takes: r#"{"type": "object", "properties": {
            "path": {"type": "string"},
            "old": {"type": "string", "description": "What is there now"},
            "new": {"type": "string", "description": "What is to be there instead"},
            "all": {"type": "boolean", "description": "Replace every place that has `old`"}
        }, "required": ["path", "old", "new"]}"#,
        only_reads: false,
    },
    lumen_tools::Tool {
        name: "write_file",
        title: "Write File",
        about: "Write a whole text file, a new one or one that is there. Use `edit_file` for a \
                change to a part of a file.",
        takes: r#"{"type": "object", "properties": {
            "path": {"type": "string"},
            "text": {"type": "string", "description": "All that is to be in it"}
        }, "required": ["path", "text"]}"#,
        only_reads: false,
    },
    lumen_tools::Tool {
        name: "delete_file",
        title: "Delete File",
        about: "Delete a file of the game.",
        takes: r#"{"type": "object", "properties": {
            "path": {"type": "string"}
        }, "required": ["path"]}"#,
        only_reads: false,
    },
];

/// All tools of the chat.
pub fn tools() -> impl Iterator<Item = &'static lumen_tools::Tool> {
    // The game is there already.
    FILES.iter().chain(TOOLS.iter().filter(|it| it.name != "create_game"))
}

/// The one with this name.
pub fn tool(name: &str) -> Option<&'static lumen_tools::Tool> {
    tools().find(|it| it.name == name)
}

/// Whether a tool changes nothing. Claude Code has some that aren't here, and those of others that
/// nobody here knows may do anything.
pub fn only_reads(name: &str) -> bool {
    match tool(name) {
        Some(tool) => tool.only_reads,
        None => {
            matches!(name, "fetch_page" | "search_web" | "use_skill" | "find_tools" | "note_steps")
        }
    }
}

/// The tools as a model is told of them.
pub fn told() -> Vec<Told> {
    tools()
        .map(|it| Told {
            name: it.name.to_owned(),
            about: it.about.to_owned(),
            takes: rune_json::parse_owned(it.takes).unwrap_or(Value::Null),
        })
        .collect()
}

/// Whether somebody has to allow a tool. A change to a file can be undone, but nobody knows what a
/// game does before it runs, and a file that is gone may be missed.
pub fn needs_leave(name: &str) -> bool {
    matches!(name, "play_game" | "delete_file")
}

/// What was in a file, or nothing if there was no file.
type Before = Option<Vec<u8>>;

/// What was changed in a conversation, and what was there before.
#[derive(Debug, Default)]
pub struct Edits {
    /// The files that somebody hasn't looked at yet, as they were.
    open: BTreeMap<String, Before>,
    /// Every change, with the number of the message that asked for it.
    all: Vec<(usize, String, Before)>,
    /// The number of the message that is answered.
    turn: usize,
}

impl Edits {
    /// Begins to answer a message.
    pub fn begin(&mut self, turn: usize) {
        self.turn = turn;
    }

    /// Notes what was in a file that is about to be changed.
    pub(crate) fn note(&mut self, path: &str, before: Before) {
        self.open.entry(path.to_owned()).or_insert_with(|| before.clone());
        // The first one is what is gone back to.
        if !self.all.iter().any(|it| it.0 == self.turn && it.1 == path) {
            self.all.push((self.turn, path.to_owned(), before));
        }
    }

    /// The files that were changed and not kept yet, with what was in them.
    pub fn open(&self) -> impl Iterator<Item = (&str, Option<&[u8]>)> {
        self.open.iter().map(|(path, before)| (path.as_str(), before.as_deref()))
    }

    /// Takes a change as it is.
    pub fn keep(&mut self, path: &str) {
        self.open.remove(path);
    }

    /// Puts what was there before into a file, and forgets the change.
    pub fn undo(&mut self, folder: &Path, path: &str) -> Result<(), String> {
        let Some(before) = self.open.get(path) else { return Ok(()) };
        put(folder, path, before.as_deref())?;
        self.open.remove(path);
        Ok(())
    }

    /// Makes all files what they were before a message was answered.
    pub fn restore(&mut self, folder: &Path, turn: usize) -> Result<(), String> {
        while let Some((_, path, before)) = self.all.last().filter(|it| it.0 >= turn) {
            put(folder, path, before.as_deref())?;
            // It may be what it was at the very beginning.
            if self.open.get(path).is_some_and(|it| it == before) {
                self.open.remove(path);
            }
            self.all.pop();
        }
        Ok(())
    }
}

fn put(folder: &Path, path: &str, before: Option<&[u8]>) -> Result<(), String> {
    let place = folder.join(path);
    let done = match before {
        Some(bytes) => {
            _ = place.parent().map(fs::create_dir_all);
            write_file(&place, bytes)
        }
        None if place.exists() => fs::remove_file(&place),
        None => Ok(()),
    };
    done.map_err(|why| format!("can't restore `{path}`: {why}"))
}

/// Uses the tools for a model.
pub struct Hands {
    tools: Tools,
    folder: PathBuf,
    /// What they changed.
    edits: Arc<Mutex<Edits>>,
}

/// What a tool says and shows.
pub type Shown = Result<(String, Vec<Picture>), String>;

impl Hands {
    /// The tools for a game.
    pub fn new(folder: &Path, player: Player, edits: Arc<Mutex<Edits>>) -> Result<Hands, String> {
        let tools = Tools::new(folder, player)?;
        let folder = folder.canonicalize().map_err(|why| why.to_string())?;
        Ok(Hands { tools, folder, edits })
    }

    fn edits(&self) -> MutexGuard<'_, Edits> {
        self.edits.lock().unwrap_or_else(|it| it.into_inner())
    }

    /// Uses a tool, if one can in this mode.
    pub fn call(&mut self, name: &str, given: &Value, mode: Mode) -> Shown {
        let tool = tools().find(|it| it.name == name);
        let Some(tool) = tool else { return Err(format!("there is no tool `{name}`")) };
        if !tool.only_reads && mode != Mode::Agent {
            return Err(format!(
                "`{name}` can't be used in the mode `{}`, in which nothing is changed. Say what \
                 you would do; the person can choose `Agent` to have it done",
                mode.title()
            ));
        }
        check(tool, given)?;
        let words = |it: String| (it, Vec::new());
        match name {
            "list_files" => self.list(given).map(words),
            "read_file" => self.read(given).map(words),
            "search_files" => self.search(given).map(words),
            "edit_file" => self.edit(given).map(words),
            "write_file" => self.write(given).map(words),
            "delete_file" => self.delete(given).map(words),
            _ => self.others(tool, given),
        }
    }

    fn others(&mut self, tool: &lumen_tools::Tool, given: &Value) -> Shown {
        // Those that write say in which file.
        let changes = matches!(tool.name, "format_code" | "write_sprite" | "write_resource");
        let place = if changes { Some(self.place(given)?) } else { None };
        let before = place.as_ref().map(|it| fs::read(it).ok());
        let answer = self.tools.call(tool.name, given);
        if let (Some(place), Some(before)) = (place, before)
            && fs::read(&place).ok() != before
        {
            self.edits().note(&self.tools.named(&place), before);
        }
        let (mut said, mut pictures) = (Vec::new(), Vec::new());
        for block in answer? {
            match block {
                Block::Text(text) => said.push(text),
                Block::Picture(data) => {
                    pictures.push(Picture { mime: "image/png".to_owned(), data });
                }
            }
        }
        Ok((said.join("\n\n"), pictures))
    }

    /// The file that is meant. What begins with a dot isn't a part of the game, and may be
    /// somebody's secret.
    fn place(&self, given: &Value) -> Result<PathBuf, String> {
        let place = self.tools.file(given)?;
        let name = self.tools.named(&place);
        if name.split('/').any(|it| it.starts_with('.')) {
            return Err(format!("`{name}` is hidden, and not a file of the game"));
        }
        Ok(place)
    }

    fn list(&self, given: &Value) -> Result<String, String> {
        let project = Project::open(&self.folder)?;
        let inside = inside(given);
        let files = project.files.iter().filter(|it| it.path.starts_with(&inside));
        let lines: Vec<String> = files.map(|it| format!("{} ({})", it.path, it.size())).collect();
        if lines.is_empty() {
            return Err(format!("there are no files in `{}`", inside.trim_end_matches('/')));
        }
        Ok(lines.join("\n"))
    }

    /// The file that is meant, how it is called and what is in it.
    fn open(&self, given: &Value) -> Result<(PathBuf, String, String), String> {
        let place = self.place(given)?;
        let name = self.tools.named(&place);
        if place.is_dir() {
            return Err(format!("`{name}` is a folder; `list_files` says what is in it"));
        }
        let bytes = fs::read(&place).map_err(|why| match why.kind() {
            std::io::ErrorKind::NotFound => format!("there is no file `{name}`"),
            _ => format!("can't read `{name}`: {why}"),
        })?;
        match pack::text_of(&name, bytes) {
            Ok(text) => Ok((place, name, text)),
            Err(_) => Err(format!("`{name}` isn't text; try `view_file`")),
        }
    }

    fn read(&self, given: &Value) -> Result<String, String> {
        let (_, name, text) = self.open(given)?;
        let most = i64::from(i32::MAX);
        let from = whole(given, "from", 1, most)?.unwrap_or(1) as usize;
        let to = whole(given, "to", 1, most)?.map_or(usize::MAX, |it| it as usize);
        let lines: Vec<&str> = text.lines().collect();
        if lines.is_empty() {
            return Ok(format!("`{name}` is empty."));
        }
        if from > lines.len() || to < from {
            return Err(format!("`{name}` has the lines 1 to {}", lines.len()));
        }
        let (mut out, mut last) = (String::new(), from - 1);
        for (at, line) in lines.iter().enumerate().take(to).skip(from - 1).take(LINES) {
            if out.len() + line.len() > LETTERS && !out.is_empty() {
                break;
            }
            out += &format!("{}\t{line}\n", at + 1);
            last = at + 1;
        }
        if last < lines.len().min(to) {
            out += &format!("\n(The file has {} lines. Go on with `from`.)", lines.len());
        }
        Ok(out)
    }

    fn search(&self, given: &Value) -> Result<String, String> {
        let wanted = text(given, "text").ok_or("`text` is missing")?.to_lowercase();
        let (project, inside) = (Project::open(&self.folder)?, inside(given));
        let (mut found, mut count) = (Vec::new(), 0);
        for file in project.files.iter().filter(|it| it.path.starts_with(&inside)) {
            let Ok(bytes) = fs::read(project.place(file)) else { continue };
            let Ok(text) = pack::text_of(&file.path, bytes) else { continue };
            for (at, line) in text.lines().enumerate() {
                if !line.to_lowercase().contains(&wanted) {
                    continue;
                }
                count += 1;
                if found.len() < FOUND {
                    let line: String = line.trim().chars().take(WIDEST).collect();
                    found.push(format!("{}:{}: {line}", file.path, at + 1));
                }
            }
        }
        if found.is_empty() {
            return Ok("Nothing was found.".to_owned());
        }
        if count > found.len() {
            found.push(format!("{} more that aren't shown.", count - found.len()));
        }
        Ok(found.join("\n"))
    }

    fn edit(&self, given: &Value) -> Result<String, String> {
        let (place, name, all) = self.open(given)?;
        let word = |name: &str| given.get(name).and_then(Value::as_str).unwrap_or_default();
        let (mut old, mut new) = (word("old").to_owned(), word("new").to_owned());
        // Files of Windows have other ends of lines, which nobody sees.
        if all.contains("\r\n") && !old.contains("\r\n") {
            old = old.replace('\n', "\r\n");
            new = new.replace('\n', "\r\n");
        }
        if old.is_empty() {
            return Err("`old` is empty; use `write_file` to write a whole file".to_owned());
        }
        if old == new {
            return Err("`old` and `new` are the same".to_owned());
        }
        let count = all.matches(&old).count();
        let is_all = given.get("all").and_then(Value::as_bool).unwrap_or(false);
        match count {
            0 => {
                return Err(format!(
                    "`old` isn't in `{name}`. Read the file again, and copy it with its spaces"
                ));
            }
            1 => {}
            _ if is_all => {}
            _ => {
                return Err(format!(
                    "`old` is in `{name}` {count} times. Give more lines around it, or set `all`"
                ));
            }
        }
        let first = all.find(&old).map_or(1, |at| all[..at].matches('\n').count() + 1);
        let before = fs::read(&place).ok();
        self.put(&place, &name, before, &all.replace(&old, &new))?;
        Ok(match count {
            1 => format!("Edited `{name}` at line {first}."),
            _ => format!("Edited `{name}` in {count} places."),
        })
    }

    fn write(&self, given: &Value) -> Result<String, String> {
        let place = self.place(given)?;
        let name = self.tools.named(&place);
        if place.is_dir() {
            return Err(format!("`{name}` is a folder"));
        }
        let text = given.get("text").and_then(Value::as_str).unwrap_or_default();
        let before = fs::read(&place).ok();
        // A picture that is overwritten with words is a mistake.
        if before.as_ref().is_some_and(|it| pack::text_of(&name, it.clone()).is_err()) {
            return Err(format!("`{name}` isn't a text file"));
        }
        let is_new = before.is_none();
        self.put(&place, &name, before, text)?;
        Ok(format!("{} `{name}`.", if is_new { "Created" } else { "Wrote" }))
    }

    fn put(&self, place: &Path, name: &str, before: Before, text: &str) -> Result<(), String> {
        let wrong = |why: String| format!("can't write `{name}`: {why}");
        // What is inside of a map or a tileset stays there.
        let bytes = pack::with_text(name, before.as_deref().unwrap_or_default(), text);
        let bytes = bytes.map_err(wrong)?;
        let folder = place.parent().map_or(Ok(()), fs::create_dir_all);
        let done = folder.and_then(|()| write_file(place, &bytes));
        done.map_err(|why| wrong(why.to_string()))?;
        if before.as_ref() != Some(&bytes) {
            self.edits().note(name, before);
        }
        Ok(())
    }

    fn delete(&self, given: &Value) -> Result<String, String> {
        let place = self.place(given)?;
        let name = self.tools.named(&place);
        if !place.is_file() {
            return Err(format!("there is no file `{name}`"));
        }
        let before = fs::read(&place).map_err(|why| format!("can't read `{name}`: {why}"))?;
        fs::remove_file(&place).map_err(|why| format!("can't delete `{name}`: {why}"))?;
        self.edits().note(&name, Some(before));
        Ok(format!("Deleted `{name}`."))
    }
}

/// The folder that is asked for, as files in it begin.
fn inside(given: &Value) -> String {
    let folder = text(given, "folder").unwrap_or_default();
    let folder = folder.trim_start_matches("./").trim_matches('/');
    if folder.is_empty() || folder == "." { String::new() } else { format!("{folder}/") }
}

/// Whether a tool is given what it takes. Models are only asked to keep to that.
fn check(tool: &lumen_tools::Tool, given: &Value) -> Result<(), String> {
    let takes = rune_json::parse_owned(tool.takes).unwrap_or(Value::Null);
    for name in lumen_tools::values::list(&takes, "required").iter().filter_map(Value::as_str) {
        if given.get(name).is_none_or(|it| matches!(it, Value::Null)) {
            return Err(format!("`{name}` is missing"));
        }
    }
    let known = takes.get("properties");
    for (name, value) in given.as_object().unwrap_or_default() {
        let Some(kind) = known.and_then(|it| it.get(name)) else { continue };
        let fits = match text(kind, "type") {
            Some("string") => value.as_str().is_some(),
            Some("boolean") => value.as_bool().is_some(),
            Some("integer") => value.as_i64().is_some(),
            Some("number") => value.as_f64().is_some(),
            Some("array") => value.as_array().is_some(),
            Some("object") => value.as_object().is_some(),
            _ => true,
        };
        if !fits && !matches!(value, Value::Null) {
            let kind = text(kind, "type").unwrap_or_default();
            return Err(format!("`{name}` has to be of the type `{kind}`"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(text: &str) -> Value {
        rune_json::parse_owned(text).unwrap()
    }

    /// A game in a folder of its own, and what works on it.
    fn game(name: &str) -> (PathBuf, Arc<Mutex<Edits>>, Hands) {
        let folder =
            std::env::temp_dir().join(format!("lumen-hands-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("main.gs"), "let a = 1;\nlet b = 1;\nlet c = 2;\n").unwrap();
        fs::write(folder.join(".env"), "KEY=1").unwrap();
        let edits = Arc::new(Mutex::new(Edits::default()));
        let player = Player { program: PathBuf::from("lumen"), flag: None };
        let hands = Hands::new(&folder, player, edits.clone()).unwrap();
        (folder, edits, hands)
    }

    #[test]
    fn files_are_changed_and_changed_back() {
        let (folder, edits, mut hands) = game("edits");
        let main = || fs::read_to_string(folder.join("main.gs")).unwrap();
        let first = main();
        let mut call =
            |name: &str, given: &str| hands.call(name, &json(given), Mode::Agent).map(|it| it.0);
        edits.lock().unwrap().begin(0);
        let edit = r#"{"path": "main.gs", "old": "let a = 1;", "new": "let a = 5;"}"#;
        assert_eq!(call("edit_file", edit).unwrap(), "Edited `main.gs` at line 1.");
        let second = main();
        assert!(second.starts_with("let a = 5;"));
        assert!(call("edit_file", edit).unwrap_err().contains("isn't in"));
        let twice = r#"{"path": "main.gs", "old": "let ", "new": "const "}"#;
        assert!(call("edit_file", twice).unwrap_err().contains("3 times"));

        edits.lock().unwrap().begin(1);
        let new = r#"{"path": "scenes/menu.gs", "text": "let x = 1;\n"}"#;
        assert_eq!(call("write_file", new).unwrap(), "Created `scenes/menu.gs`.");
        let all = r#"{"path": "main.gs", "old": "let ", "new": "const ", "all": true}"#;
        assert_eq!(call("edit_file", all).unwrap(), "Edited `main.gs` in 3 places.");
        assert_eq!(call("delete_file", r#"{"path": "main.gs"}"#).unwrap(), "Deleted `main.gs`.");

        let mut edits = edits.lock().unwrap();
        assert_eq!(edits.open().map(|it| it.0).collect::<Vec<_>>(), ["main.gs", "scenes/menu.gs"]);
        // Before the second message there was one change, which is still to be looked at.
        edits.restore(&folder, 1).unwrap();
        assert_eq!(main(), second);
        assert!(!folder.join("scenes/menu.gs").exists());
        assert_eq!(edits.open().map(|it| it.0).collect::<Vec<_>>(), ["main.gs"]);
        edits.undo(&folder, "main.gs").unwrap();
        assert_eq!(main(), first);
        assert_eq!(edits.open().count(), 0);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn only_the_game_is_read_and_only_an_agent_writes() {
        let (folder, _, mut hands) = game("reads");
        let mut call = |name: &str, given: &str, mode| hands.call(name, &json(given), mode);
        let read = call("read_file", r#"{"path": "main.gs", "from": 2, "to": 2}"#, Mode::Ask);
        assert_eq!(read.unwrap().0, "2\tlet b = 1;\n");
        for path in ["../secret", "/etc/passwd", ".env", "none.gs"] {
            let given = format!(r#"{{"path": "{path}"}}"#);
            assert!(call("read_file", &given, Mode::Agent).is_err(), "{path}");
        }
        let found = call("search_files", r#"{"text": "= 1"}"#, Mode::Plan).unwrap().0;
        assert_eq!(found, "main.gs:1: let a = 1;\nmain.gs:2: let b = 1;");
        let write = r#"{"path": "a.gs", "text": ""}"#;
        for mode in [Mode::Ask, Mode::Plan] {
            assert!(call("write_file", write, mode).unwrap_err().contains("mode"));
        }
        assert!(call("write_file", r#"{"path": "a.gs"}"#, Mode::Agent).is_err());
        assert!(call("write_file", r#"{"path": "a.gs", "text": 1}"#, Mode::Agent).is_err());
        assert!(!folder.join("a.gs").exists());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn what_tools_take_is_known() {
        let told = told();
        assert!(told.iter().all(|it| it.takes.get("properties").is_some()));
        assert!(told.iter().any(|it| it.name == "play_game"));
        assert!(!told.iter().any(|it| it.name == "create_game"));
    }
}
