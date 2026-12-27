//! Puts what Claude Code does in the words of the chat. Its own tools for files do the same as
//! those that other models get here, so they are called the same: a conversation looks alike
//! whoever was talked to, and another model can go on with it.

use super::SERVER;
use crate::talk::Call;
use lumen_tools::values::text;
use rune_json::Value;
use std::path::{Component, Path};

/// Its tools, what they are called here, and the names of what they are given: there and here.
type Same = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const SAME: &[Same] = &[
    ("Read", "read_file", &[("file_path", "path"), ("offset", "from")]),
    ("Write", "write_file", &[("file_path", "path"), ("content", "text")]),
    (
        "Edit",
        "edit_file",
        &[
            ("file_path", "path"),
            ("old_string", "old"),
            ("new_string", "new"),
            ("replace_all", "all"),
        ],
    ),
    ("NotebookEdit", "edit_file", &[("notebook_path", "path"), ("new_source", "new")]),
    ("Grep", "search_files", &[("pattern", "text")]),
    ("Glob", "list_files", &[("pattern", "text")]),
    ("Bash", "run_command", &[("command", "command"), ("description", "about")]),
    ("PowerShell", "run_command", &[("command", "command"), ("description", "about")]),
    ("WebFetch", "fetch_page", &[("url", "url")]),
    ("WebSearch", "search_web", &[("query", "query")]),
    ("Agent", "ask_agent", &[("description", "text")]),
    ("Task", "ask_agent", &[("description", "text")]),
    ("Skill", "use_skill", &[("skill", "name")]),
    ("ToolSearch", "find_tools", &[]),
    ("TodoWrite", "note_steps", &[]),
    ("TaskCreate", "note_steps", &[("subject", "text")]),
    ("TaskUpdate", "note_steps", &[]),
];

/// The name that a tool of Lumen has, if it is one.
pub fn own(name: &str) -> Option<&str> {
    name.strip_prefix("mcp__")?.strip_prefix(SERVER)?.strip_prefix("__")
}

/// How a file of the game is called, or nothing if it is outside of it, also when a link leads
/// there. The game has to be written as the system knows it.
pub fn inside(game: &Path, path: &str) -> Option<String> {
    let path = game.join(path);
    if path.components().any(|it| it == Component::ParentDir) {
        return None;
    }
    // What isn't there yet has a folder that may be.
    let (there, known) = path.ancestors().find_map(|it| Some((it, it.canonicalize().ok()?)))?;
    let rest = path.strip_prefix(there).ok()?;
    let whole = if rest.as_os_str().is_empty() { known } else { known.join(rest) };
    let parts: Vec<_> =
        whole.strip_prefix(game).ok()?.iter().map(|it| it.to_string_lossy().into_owned()).collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Something that it wants to do.
pub fn call(id: &str, name: &str, given: &Value, game: &Path) -> Call {
    let id = id.to_owned();
    if let Some(name) = own(name) {
        return Call { id, name: name.to_owned(), given: Ok(given.clone()) };
    }
    let Some((_, own, fields)) = SAME.iter().find(|it| it.0 == name) else {
        // It may be of another server that somebody has added to their Claude Code.
        let name = name.rsplit("__").next().unwrap_or(name);
        return Call { id, name: name.to_owned(), given: Ok(given.clone()) };
    };
    let fields = fields.iter().filter_map(|(there, here)| {
        let value = given.get(there)?.clone();
        let value = match value.as_str().filter(|_| *here == "path") {
            Some(path) => inside(game, path).map_or(value, Value::from),
            None => value,
        };
        Some(((*here).to_owned(), value))
    });
    let fields: Vec<(String, Value)> = fields.collect();
    Call { id, name: (*own).to_owned(), given: Ok(fields.into()) }
}

/// The file that something is done to, if it is one of the game that isn't hidden.
pub fn file(call: &Call, game: &Path) -> Option<String> {
    let path = inside(game, text(call.given.as_ref().ok()?, "path")?)?;
    path.split('/').all(|it| !it.starts_with('.')).then_some(path)
}

/// What a tool said, without what is only meant for the model.
pub fn bare(said: &str) -> String {
    let mut said = said.to_owned();
    for (from, to) in [("<system-reminder>", "</system-reminder>")] {
        while let Some(start) = said.find(from) {
            let end = said[start..].find(to).map_or(said.len(), |it| start + it + to.len());
            said.replace_range(start..end, "");
        }
    }
    for tag in ["tool_use_error", "local-command-stdout", "local-command-stderr"] {
        said = said.replace(&format!("<{tag}>"), "").replace(&format!("</{tag}>"), "");
    }
    // A picture is there itself, and where a copy of it lies is nobody's concern.
    let lines = said.lines().filter(|it| !it.starts_with("[Image: source: "));
    lines.collect::<Vec<_>>().join("\n").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_tools_are_called_as_ours() {
        let game = std::env::temp_dir().join(format!("lumen-words-{}", std::process::id()));
        std::fs::create_dir_all(game.join("src")).unwrap();
        let game = game.canonicalize().unwrap();
        let of = |name: &str, given: &str| {
            let given = given.replace("GAME", &game.to_string_lossy().replace('\\', "/"));
            call("1", name, &rune_json::parse_owned(&given).unwrap(), &game)
        };
        let edit =
            of("Edit", r#"{"file_path": "GAME/src/new.gs", "old_string": "a", "new_string": "b"}"#);
        assert_eq!(edit.name, "edit_file");
        let given = edit.given.as_ref().unwrap();
        assert_eq!(text(given, "path"), Some("src/new.gs"));
        assert_eq!((text(given, "old"), text(given, "new")), (Some("a"), Some("b")));
        assert_eq!(file(&edit, &game).as_deref(), Some("src/new.gs"));

        assert_eq!(of("mcp__lumen__play_game", "{}").name, "play_game");
        assert_eq!(of("mcp__notes__find_note", "{}").name, "find_note");
        // Nothing of these is a file of the game.
        for path in ["GAME/../other.gs", "GAME/.git/config", "/etc/hosts", "GAME"] {
            let read = of("Read", &format!(r#"{{"file_path": "{path}"}}"#));
            assert_eq!(file(&read, &game), None, "{path}");
        }
        std::fs::remove_dir_all(&game).unwrap();
    }

    #[test]
    fn what_is_only_for_the_model_is_left_out() {
        assert_eq!(bare("<tool_use_error>No.</tool_use_error>"), "No.");
        assert_eq!(bare("a\n<system-reminder>x</system-reminder>\n"), "a");
        assert_eq!(bare("a <system-reminder>x"), "a");
        assert_eq!(bare("Done.\n\n[Image: source: /tmp/a.png]"), "Done.");
    }
}
