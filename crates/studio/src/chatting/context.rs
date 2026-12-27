//! What goes with a message besides its words: the mode, the file that is open and what is
//! selected in it, and whatever was added. It is written for the model, and what a message shows
//! of it is read from that again.

use std::fmt::Write;
use std::path::Path;

use studio_chat::{Mode, Picture};
use studio_core::code::text_in;

use crate::app::App;
use crate::new_tab;
use crate::view::panels::problems::place_of;

/// How much of a file goes with a message. A model can read the rest by itself.
const MOST: usize = 60_000;
/// How many problems do.
const PROBLEMS: usize = 30;

/// Something that was added to a message.
#[derive(Clone, Debug, PartialEq)]
pub enum Attached {
    /// A file of the game.
    File(String),
    /// Some lines of a program, as they were then.
    Lines {
        path: String,
        from: usize,
        to: usize,
        text: String,
    },
    /// Everything that is wrong in the programs.
    Problems,
    /// Something that went wrong, as its report says it.
    Report(String),
    Picture(String, Picture),
}

impl Attached {
    /// What it is called.
    pub fn name(&self) -> String {
        match self {
            Attached::File(path) => name_of(path).to_owned(),
            Attached::Lines { path, from, to, .. } => lines(name_of(path), *from, *to),
            Attached::Problems => "Problems".to_owned(),
            Attached::Report(_) => "Error".to_owned(),
            Attached::Picture(name, _) => name.clone(),
        }
    }
}

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Some lines of a file, as in `main.gs:3-9`.
fn lines(name: &str, from: usize, to: usize) -> String {
    if from == to { format!("{name}:{from}") } else { format!("{name}:{from}-{to}") }
}

/// What is open, and which lines of it are selected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub path: String,
    pub lines: Option<(usize, usize)>,
}

impl Open {
    pub fn name(&self) -> String {
        match self.lines {
            Some((from, to)) => lines(name_of(&self.path), from, to),
            None => name_of(&self.path).to_owned(),
        }
    }
}

impl App {
    /// The file that a message tells of by itself.
    pub fn open_for_chat(&self) -> Option<Open> {
        let path = self.opened()?.file.path.clone();
        if new_tab::is_own(&path) {
            return None;
        }
        let lines = self.selected_lines().map(|(from, to, _)| (from, to));
        Some(Open { path, lines })
    }

    /// The lines of the program that are selected, counted from one, and what they say.
    pub fn selected_lines(&self) -> Option<(usize, usize, String)> {
        let editor = self.text()?;
        let (from, to) = editor.edit.range();
        let chosen = editor.text().get(from..to).filter(|it| !it.trim().is_empty())?;
        // One that ends where a line begins has nothing of that line.
        let end = to - chosen.len() + chosen.trim_end_matches('\n').len();
        let known = editor.known();
        Some((known.line_of(from) + 1, known.line_of(end) + 1, chosen.to_owned()))
    }

    /// What a model is told with a message.
    pub fn chat_context(&self, attached: &[Attached], has_open: bool, mode: Mode) -> String {
        let mut said = format!("<mode>{}</mode>\n", mode.told());
        if let Some(open) = self.open_for_chat().filter(|_| has_open) {
            match self.selected_lines() {
                Some((from, to, text)) => {
                    _ = writeln!(
                        said,
                        "<open path=\"{}\" selected=\"{from}-{to}\">\n{}\n</open>",
                        open.path,
                        text.trim_end()
                    );
                }
                None => _ = writeln!(said, "<open path=\"{}\"/>", open.path),
            }
            if let Some(problems) = self.problems.get(&open.path).filter(|it| !it.is_empty()) {
                let all = problems.iter().filter(|it| !it.is_idle).map(|it| (&*open.path, it));
                said += &told(all.collect());
            }
        }
        let folder = self.project.as_ref().map(|it| it.folder.clone()).unwrap_or_default();
        for it in attached {
            match it {
                Attached::File(path) => said += &file(&folder, path),
                Attached::Lines { path, from, to, text } => {
                    _ = writeln!(
                        said,
                        "<file path=\"{path}\" lines=\"{from}-{to}\">\n{}\n</file>",
                        text.trim_end()
                    );
                }
                Attached::Problems => {
                    let all = self.problems.iter();
                    let all = all.flat_map(|(path, all)| all.iter().map(move |it| (&**path, it)));
                    said += "<attached name=\"Problems\"/>\n";
                    said += &told(all.collect());
                }
                Attached::Report(text) => {
                    _ = writeln!(said, "<error>\n{}\n</error>", text.trim_end());
                }
                Attached::Picture(..) => {}
            }
        }
        said
    }
}

/// A file with its text, if it has one.
fn file(folder: &Path, path: &str) -> String {
    match text_in(&folder.join(path)) {
        Some(text) if text.len() <= MOST => {
            format!("<file path=\"{path}\">\n{}\n</file>\n", text.trim_end())
        }
        _ => format!("<file path=\"{path}\">Look at it with a tool.</file>\n"),
    }
}

/// What is wrong, one line for each.
fn told(all: Vec<(&str, &studio_core::code::Problem)>) -> String {
    if all.is_empty() {
        return "<problems>There are none.</problems>\n".to_owned();
    }
    let mut said = "<problems>\n".to_owned();
    for (path, it) in all.iter().take(PROBLEMS) {
        let line = place_of(it).map_or(1, |it| it.line);
        _ = writeln!(said, "{path}:{line}: {}", it.said);
    }
    if all.len() > PROBLEMS {
        _ = writeln!(said, "and {} more", all.len() - PROBLEMS);
    }
    said + "</problems>\n"
}

/// What a message shows of what went with it.
pub fn named(context: &str) -> Vec<String> {
    let value = |line: &str, name: &str| {
        let from = line.find(&format!("{name}=\""))? + name.len() + 2;
        Some(line[from..].split('"').next()?.to_owned())
    };
    let mut names = Vec::new();
    // What is in a file can look like this too, but nothing in it is read.
    let mut within: Option<&str> = None;
    for line in context.lines() {
        if let Some(end) = within {
            if line.starts_with(end) {
                within = None;
            }
            continue;
        }
        let path = value(line, "path").unwrap_or_default();
        let name = name_of(&path);
        let ranged = |range: Option<String>| match range {
            Some(it) => match it.split_once('-') {
                Some((from, to)) if from == to => format!("{name}:{from}"),
                _ => format!("{name}:{it}"),
            },
            None => name.to_owned(),
        };
        if line.starts_with("<open ") {
            names.push(ranged(value(line, "selected")));
            within = (!line.ends_with("/>")).then_some("</open>");
        } else if line.starts_with("<file ") {
            names.push(ranged(value(line, "lines")));
            within = (!line.ends_with("</file>")).then_some("</file>");
        } else if line.starts_with("<attached ") {
            names.extend(value(line, "name"));
        } else if line.starts_with("<error>") {
            names.push("Error".to_owned());
            within = Some("</error>");
        } else if line.starts_with("<problems>") {
            within = (!line.ends_with("</problems>")).then_some("</problems>");
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::named;

    #[test]
    fn a_message_shows_what_went_with_it() {
        let context = "<mode>Agent: do it.</mode>\n\
                       <open path=\"src/player.gs\" selected=\"3-9\">\n<file path=\"no.gs\">\n</open>\n\
                       <problems>\nmain.gs:3: no\n</problems>\n\
                       <file path=\"hero.sprite\">Look at it with a tool.</file>\n\
                       <file path=\"main.gs\" lines=\"4-4\">\nlet a = 1;\n</file>\n\
                       <attached name=\"Problems\"/>\n<problems>There are none.</problems>\n\
                       <error>\nno\n</error>\n";
        assert_eq!(
            named(context),
            ["player.gs:3-9", "hero.sprite", "main.gs:4", "Problems", "Error"]
        );
        assert!(named("<mode>Ask</mode>\n<open path=\"main.gs\"/>\n") == ["main.gs"]);
    }
}
