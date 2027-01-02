//! Puts files and folders somewhere else, or gives them another name, and finds what names them:
//! an import in a program, the tiles of a map, the picture of a tileset. A game that is laid out in the
//! folders of Lumen names most of it without a path, and a class like its file, so those change too.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::ops::Range;
use std::path::Path;

use ghost_lang::token::TokenKind;
use lumen::folders::{self, FONTS, MAPS, PARTICLES, SCENES, SHADERS, SOUNDS, SPRITES, Sought};

use crate::library::CREDITS;
use crate::objects::{self, tokens};
use crate::pack::{self, Pack};
use crate::{Edit, File, Kind, Project};

/// Files larger than this aren't looked through.
const MOST_READ: u64 = 4_000_000;

/// A file or a folder that gets another path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    /// Where it is, in the game's folder.
    pub from: String,
    /// Where it is to be.
    pub to: String,
}

impl Move {
    /// Where a file or a folder is after this, if it is another place.
    pub fn of(&self, path: &str) -> Option<String> {
        let rest = path.strip_prefix(&self.from)?;
        (rest.is_empty() || rest.starts_with('/')).then(|| format!("{}{rest}", self.to))
    }

    /// What puts it back.
    pub fn back(&self) -> Move {
        Move { from: self.to.clone(), to: self.from.clone() }
    }
}

/// What moves at the same time, so that each file is only written once. Nothing in it is inside of
/// something else in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moves {
    all: Vec<Move>,
    /// Where each is among them, by its path.
    places: HashMap<String, usize>,
    /// Names of `lumen:scene` that are others afterwards, each with the new one.
    names: Vec<[&'static str; 2]>,
}

/// What 2.0.0-beta.1 had other names for: a class, and a member of a scene.
const SINCE_BETA: [[&str; 2]; 2] = [["Entity", "Object"], ["entities", "objects"]];

impl From<Move> for Moves {
    fn from(it: Move) -> Moves {
        vec![it].into()
    }
}

impl From<Vec<Move>> for Moves {
    fn from(all: Vec<Move>) -> Moves {
        let places = all.iter().enumerate().map(|(at, it)| (it.from.clone(), at)).collect();
        Moves { all, places, names: Vec::new() }
    }
}

impl Moves {
    /// Each of them.
    pub fn all(&self) -> &[Move] {
        &self.all
    }

    /// Where a file or a folder is afterwards, if it is another place.
    pub fn of(&self, path: &str) -> Option<String> {
        let folders = path.match_indices('/').map(|(at, _)| &path[..at]);
        let at = folders.chain([path]).find_map(|it| self.places.get(it))?;
        self.all[*at].of(path)
    }

    /// What puts all of it back.
    pub fn back(&self) -> Moves {
        let back: Moves = self.all.iter().rev().map(Move::back).collect::<Vec<_>>().into();
        Moves { names: self.names.iter().map(|[old, new]| [*new, *old]).collect(), ..back }
    }

    /// The same, and programs that were written for 2.0.0-beta.1 get the names that are right now.
    pub fn from_beta(self) -> Moves {
        Moves { names: SINCE_BETA.to_vec(), ..self }
    }

    fn after(&self, path: &str) -> String {
        self.of(path).unwrap_or_else(|| path.to_owned())
    }
}

/// The credits name what came from a pack, each on a line that starts with it.
fn edits_of_credits(text: &str, it: &Moves, there: &HashSet<String>) -> Vec<Edit> {
    let (mut edits, mut at) = (Vec::new(), 0);
    for line in text.split_inclusive('\n') {
        let named = line.strip_prefix("- `").and_then(|it| it.split_once('`')).map(|it| it.0);
        if let Some(old) = named.filter(|old| there.contains(*old))
            && let Some(new) = it.of(old)
        {
            let range = at + 3..at + 3 + old.len();
            edits.push(Edit { file: it.after(CREDITS), range, old: old.to_owned(), new });
        }
        at += line.len();
    }
    edits
}

/// How the parts of a file name others.
#[derive(Clone, Copy, PartialEq)]
enum Names {
    /// A program names what it loads from the game's folder on, and what it imports beside itself
    /// as well.
    Program,
    /// A map, a tileset and particles name what is beside them.
    Beside,
    /// Data is read by a program, which takes a path in it from the game's folder on.
    Data,
    /// A page of Markdown links to what is beside it.
    Page,
}

fn names_of(path: &str) -> Option<Names> {
    let file = File { path: path.to_owned(), kind: Kind::of(path), size: 0, changed: None };
    if file.kind == Kind::Code {
        return Some(Names::Program);
    }
    if path.to_ascii_lowercase().ends_with(".json") {
        return Some(Names::Data);
    }
    if file.is_page() {
        return Some(Names::Page);
    }
    (file.is_map() || file.is_tiles() || file.is_particles()).then_some(Names::Beside)
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |it| it.0)
}

/// Where a path leads that is counted from a folder, if it stays in the game.
pub(crate) fn leads_to(folder: &str, words: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in words.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()?),
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// The file that a path is of, which can lead on into it, as in `town.tiles/sheet.png`.
fn file_at(path: &str) -> &str {
    let inside = pack::ENDINGS.iter().find_map(|it| {
        let at = path.find(&format!(".{it}/"))?;
        Some(&path[..at + 1 + it.len()])
    });
    inside.unwrap_or(path)
}

/// How a path is written that is counted from a folder.
pub fn written_from(folder: &str, path: &str) -> String {
    let folder: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    let path: Vec<&str> = path.split('/').collect();
    let last = path.len() - 1;
    let same = folder.iter().zip(&path[..last]).take_while(|(one, other)| one == other).count();
    let up = std::iter::repeat_n("..", folder.len() - same);
    up.chain(path[same..].iter().copied()).collect::<Vec<_>>().join("/")
}

/// The texts between quotes, without the quotes, and whether each is the path of an import.
/// What is in a comment is none.
fn texts(text: &str) -> Vec<(Range<usize>, bool)> {
    let bytes = text.as_bytes();
    let (mut all, mut at, mut code) = (Vec::new(), 0, 0);
    while at < bytes.len() {
        let rest = &text.as_bytes()[at..];
        if rest.starts_with(b"//") {
            at += rest.iter().position(|it| *it == b'\n').unwrap_or(rest.len());
            code = at;
            continue;
        }
        if rest.starts_with(b"/*") {
            at = text[at..].find("*/").map_or(bytes.len(), |it| at + it + 2);
            code = at;
            continue;
        }
        let quote = bytes[at];
        if !matches!(quote, b'"' | b'\'' | b'`') {
            at += 1;
            continue;
        }
        let from = at + 1;
        let mut to = from;
        while to < bytes.len() && bytes[to] != quote && (quote == b'`' || bytes[to] != b'\n') {
            to += if bytes[to] == b'\\' { 2 } else { 1 };
        }
        let to = to.min(bytes.len());
        let before = text[code..at].trim_end();
        let word = before.rsplit(|it: char| !it.is_alphanumeric()).next().unwrap_or_default();
        if text.get(from..to).is_some() {
            all.push((from..to, matches!(word, "import" | "from")));
        }
        at = to + 1;
        code = at.min(bytes.len());
    }
    all
}

/// The words between backticks in the comments of a program.
fn told(text: &str) -> Vec<Range<usize>> {
    let mut all = Vec::new();
    let quoted = texts(text).into_iter().map(|it| it.0);
    let mut from = 0;
    let end = text.len() + 1;
    for next in quoted.chain(std::iter::once(end..end)) {
        let to = next.start - 1;
        let mut line_at = from;
        for line in text[from..to].split_inclusive('\n') {
            if let Some(at) = line.find("//") {
                let mut ticks = line.match_indices('`').map(|it| it.0).filter(|it| *it > at);
                while let (Some(start), Some(end)) = (ticks.next(), ticks.next()) {
                    all.push(line_at + start + 1..line_at + end);
                }
            }
            line_at += line.len();
        }
        from = (next.end + 1).min(text.len());
    }
    all
}

/// Where the links and pictures of a page of Markdown lead, without the place in a page after `#`.
fn links(text: &str) -> Vec<(Range<usize>, bool)> {
    let starts = ["](", "src=\"", "href=\""].into_iter().flat_map(|it| {
        text.match_indices(it)
            .map(move |(at, _)| (at + it.len(), if it == "](" { ')' } else { '"' }))
    });
    let link = |(from, end): (usize, char)| {
        let words = text[from..].split(['\n', end]).next()?;
        let words = words.split(['#', ' ']).next()?;
        (!words.is_empty()).then(|| (from..from + words.len(), false))
    };
    let mut all: Vec<_> = starts.filter_map(link).collect();
    all.sort_by_key(|it| it.0.start);
    all
}

/// The files that a program imports, by their paths in the game. Each can be counted from the folder of
/// the program or from that of the game, so both are here, whether they are there or not.
pub(crate) fn imports_of(text: &str, path: &str) -> Vec<String> {
    let imports = texts(text).into_iter().filter(|it| it.1).map(|it| &text[it.0]);
    let files = imports.filter(|it| !it.contains(':'));
    files
        .flat_map(|it| [folder_of(path), ""].map(|from| leads_to(from, &format!("{it}.gs"))))
        .flatten()
        .collect()
}

/// What has to be written differently in the text of a file once something has moved, which may be
/// the file itself. `file` is where it was, and `there` all files that there were.
pub fn edits_of(text: &str, file: &str, it: &Moves, there: &HashSet<String>) -> Vec<Edit> {
    if file == CREDITS {
        return edits_of_credits(text, it, there);
    }
    let Some(names) = names_of(file) else { return Vec::new() };
    let now = it.after(file);
    let [own, own_now] = [folder_of(file), folder_of(&now)];
    let ending = if names == Names::Program { ".gs" } else { "" };
    let named = if names == Names::Page { links(text) } else { texts(text) };
    let edit = |(range, is_import): (Range<usize>, bool)| {
        let old = &text[range.clone()];
        let is_path = !old.is_empty() && !old.starts_with('/') && !old.contains([':', '\\', '\n']);
        // A word of data that is called like a file needn't mean it.
        if !is_path || names == Names::Data && !old.contains('/') {
            return None;
        }
        let ending = if is_import { ending } else { "" };
        // Which folders it can be counted from, and which those are afterwards.
        let folders: &[(&str, &str)] = match (names, is_import) {
            (Names::Beside | Names::Page, _) => &[(own, own_now)],
            (Names::Program, true) => &[(own, own_now), ("", "")],
            (Names::Program, false) | (Names::Data, _) => &[("", "")],
        };
        let found = folders.iter().find_map(|(was, is)| {
            let path = leads_to(was, &format!("{old}{ending}"));
            let path = path.filter(|path| there.contains(file_at(path)))?;
            Some((written_from(is, &it.after(&path)), it.of(&path).is_some() || was != is))
        });
        let (path, _) = found.filter(|it| it.1)?;
        let path = path.strip_suffix(ending).unwrap_or(&path);
        let is_dotted = old.starts_with("./") && !path.starts_with("../");
        let new = if is_dotted { format!("./{path}") } else { path.to_owned() };
        // What only leads there in another way, such as `a/../b`, stays as somebody wrote it.
        let same = leads_to(own_now, &new) == leads_to(own_now, old) && own == own_now;
        (new != old && !same).then(|| Edit { file: now.clone(), range, old: old.to_owned(), new })
    };
    let mut all: Vec<Edit> = named.into_iter().filter_map(edit).collect();
    let mut add = |range: Range<usize>, new: String| {
        let old = text[range.clone()].to_owned();
        if old != new && all.iter().all(|it| it.range != range) {
            all.push(Edit { file: now.clone(), range, old, new });
        }
    };
    let asked = if names == Names::Program { texts(text) } else { Vec::new() };
    for (range, is_import) in asked {
        let old = &text[range.clone()];
        let before = text[..range.start - 1].trim_end();
        if !is_import {
            let new = named_by(before).and_then(|sought| name_after(old, sought, it, there));
            new.into_iter().for_each(|new| add(range.clone(), new));
        }
    }
    if names == Names::Program {
        let built = built_in(text).into_iter();
        let new = built.filter_map(|one| one.after(text, it, there)?.ok());
        new.for_each(|(range, new)| add(range, new));
        // What is told about the files is to stay true, too.
        for range in told(text) {
            let words = &text[range.clone()];
            let new = if !words.contains('/') {
                None
            } else if there.contains(file_at(words)) {
                it.of(words).map(|new| (range, new))
            } else {
                Built::folder(words, &range).after(text, it, there).and_then(Result::ok)
            };
            new.into_iter().for_each(|(range, new)| add(range, new));
        }
    }
    if names == Names::Program {
        for [old, new] in &it.names {
            of_scene(text, old).into_iter().for_each(|it| add(it, (*new).to_owned()));
        }
    }
    for it in it.all() {
        let Some([old, new]) = classes_of(it) else { continue };
        if names == Names::Beside {
            // The kind of an object is the name of its class.
            let is_kind = |range: &Range<usize>| {
                let before = text[..range.start - 1].trim_end();
                text[range.clone()] == old && before.ends_with("\"kind\":")
            };
            if it.from.starts_with("objects/") {
                let kinds = texts(text).into_iter().map(|it| it.0).filter(is_kind);
                kinds.for_each(|it| add(it, new.clone()));
            }
        } else if names == Names::Program
            && (file == it.from || imports_of(text, file).contains(&it.from))
        {
            names_in(text, &old).into_iter().for_each(|it| add(it, new.clone()));
        }
    }
    all.sort_by_key(|it| it.range.start);
    all
}

/// A path that a program puts together while it runs, or the folder it does so with, such as
/// `resources/foes/${name}.sprite`.
struct Built {
    /// The folder that it begins with, without the last `/`. It is empty if there is none.
    folder: Range<usize>,
    /// What the path begins with.
    begin: String,
    /// What it ends with, if that is known.
    end: String,
}

/// Where a path that is put together is in a program, which can't be written anew.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    /// The program, as it is called afterwards.
    pub file: String,
    /// The line in it, from 1.
    pub line: usize,
    /// What is written there.
    pub words: String,
}

impl Built {
    /// A folder that is named as a whole.
    fn folder(words: &str, range: &Range<usize>) -> Built {
        let words = words.trim_end_matches('/');
        let folder = range.start..range.start + words.len();
        Built { folder, begin: format!("{words}/"), end: String::new() }
    }

    /// Which files it can mean.
    fn means(&self, path: &str) -> bool {
        let end = file_at(&self.end);
        path.len() >= self.begin.len() + end.len()
            && path.starts_with(&self.begin)
            && path.to_ascii_lowercase().ends_with(&end.to_ascii_lowercase())
    }

    /// What its folder is called once something has moved. `None` if that is as before, and an error if
    /// not all that it can mean went to the same folder.
    fn after(
        &self,
        text: &str,
        it: &Moves,
        there: &HashSet<String>,
    ) -> Option<Result<(Range<usize>, String), ()>> {
        let folder = &text[self.folder.clone()];
        let own = if folder.is_empty() { 0 } else { folder.len() + 1 };
        let all: Vec<&String> = there.iter().filter(|it| self.means(it)).collect();
        // A name rarely has a `/` in it, so what is right in the folder counts first.
        let near: Vec<&String> =
            all.iter().copied().filter(|it| !it[self.begin.len()..].contains('/')).collect();
        let all = if near.is_empty() { all } else { near };
        if all.iter().all(|path| it.of(path).is_none()) {
            return None;
        }
        let of = |path: &&String| {
            let now = it.of(path).unwrap_or_else(|| (*path).clone());
            now.strip_suffix(&path[own..]).map(|it| it.trim_end_matches('/').to_owned())
        };
        let folders: HashSet<Option<String>> = all.iter().map(of).collect();
        let [Some(new)] = &folders.iter().collect::<Vec<_>>()[..] else { return Some(Err(())) };
        let Range { start, end } = self.folder;
        let has_end = text[end..].starts_with('/');
        Some(match (folder.is_empty(), new.is_empty()) {
            (true, false) => Ok((start..end, format!("{new}/"))),
            (false, true) if has_end => Ok((start..end + 1, String::new())),
            (false, true) => Err(()),
            _ => Ok((start..end, new.clone())),
        })
    }
}

/// The paths in a program that are only whole while it runs.
fn built_in(text: &str) -> Vec<Built> {
    let all: Vec<Range<usize>> =
        texts(text).into_iter().filter(|it| !it.1).map(|it| it.0).collect();
    let mut built = Vec::new();
    for (at, range) in all.iter().enumerate() {
        let words = &text[range.clone()];
        let before = text[..range.start - 1].trim_end();
        let is_template = text[..range.start].ends_with('`');
        let (begin, end) = match words.find("${").filter(|_| is_template) {
            Some(to) => (&words[..to], words.rsplit_once('}').map_or("", |it| it.1)),
            None if before.ends_with('+') => continue,
            None => (words, ending_after(text, &all[at..])),
        };
        if begin.starts_with(['/', '.']) || begin.contains([':', '\\', '\n', ' ', '"', '<']) {
            continue;
        }
        let is_added = text.get(range.end + 1..).unwrap_or_default().trim_start().starts_with('+');
        let is_whole = !is_added && begin.len() == words.len();
        if !begin.contains('/') && (is_whole || named_by(before).is_none()) {
            continue;
        }
        if is_whole {
            built.push(Built::folder(begin, range));
            continue;
        }
        let to = begin.rfind('/').unwrap_or(0);
        let folder = range.start..range.start + to;
        built.push(Built { folder, begin: begin.to_owned(), end: end.to_owned() });
    }
    built
}

/// What a path ends with that is put together with `+`, given its first text and those after it.
fn ending_after<'a>(text: &'a str, all: &[Range<usize>]) -> &'a str {
    let mut end = "";
    for pair in all.windows(2) {
        let between = text[pair[0].end + 1..pair[1].start - 1].trim();
        let is_added = between.starts_with('+') && between.ends_with('+');
        if !is_added || between.contains([';', ',', '{', '\n']) {
            break;
        }
        end = &text[pair[1].clone()];
    }
    let is_last = all.len() < 2 || !end.is_empty();
    if is_last { end } else { "" }
}

/// What a program means with a string that comes after this: the name of a sprite or of a scene, as
/// the classes of Lumen take it.
fn named_by(before: &str) -> Option<&'static [&'static Sought]> {
    let is_word = |it: char| it.is_alphanumeric() || it == '_';
    if let Some(call) = before.strip_suffix('(') {
        let name = call.rsplit(|it| !is_word(it)).next()?;
        let before = call[..call.len() - name.len()].trim_end();
        return match name {
            "go" if before.ends_with('.') => Some(SCENE),
            _ if !before.ends_with("new") => None,
            "Sprite" | "Image" => Some(&[&SPRITES]),
            "Source" => Some(&[&SOUNDS]),
            "Particles" => Some(&[&PARTICLES]),
            "Shader" => Some(&[&SHADERS]),
            "Font" => Some(&[&FONTS]),
            "Tilemap" => Some(&[&MAPS]),
            _ => None,
        };
    }
    let line = before.strip_suffix('=')?.rsplit(['\n', ';', '{']).next()?.trim();
    if line.ends_with("game.first") {
        return Some(SCENE);
    }
    let field = line.strip_prefix("static ")?.split(':').next()?.trim();
    (field == "sprite").then_some(&[&SPRITES])
}

/// A scene is a map, a class, or both.
const SCENE: &[&Sought] = &[&MAPS, &SCENES];

/// How something is named once it has moved that a program names without its folder and its ending.
fn name_after(
    name: &str,
    sought: &[&Sought],
    it: &Moves,
    there: &HashSet<String>,
) -> Option<String> {
    // Those that it can be, by their paths without the endings, and how early each ending counts.
    let mut found: BTreeMap<&str, (usize, &str)> = BTreeMap::new();
    let endings = sought.iter().flat_map(|of| of.endings.iter().map(move |ending| (of, ending)));
    for (rank, (of, ending)) in endings.enumerate() {
        for path in there {
            let Some((stem, own)) = path.rsplit_once('.') else { continue };
            let is_in = of.folders.iter().any(|it| stem.starts_with(&format!("{it}/")));
            let is_it = is_in && own.eq_ignore_ascii_case(ending);
            if is_it && (stem == name || stem.ends_with(&format!("/{name}"))) {
                let first = found.entry(stem).or_insert((rank, path));
                *first = (*first).min((rank, path));
            }
        }
    }
    let whole = |stem: &str| stem == name || stem.split_once('/').is_some_and(|it| it.1 == name);
    if found.len() > 1 {
        found.retain(|stem, _| whole(stem));
    }
    let [(_, path)] = found.into_values().collect::<Vec<_>>()[..] else { return None };
    let now = it.of(path)?;
    let (stem, _) = now.rsplit_once('.')?;
    let parts: Vec<&str> = stem.split('/').skip(1).collect();
    // As many folders as before, as those told it apart.
    let count = name.split('/').count().min(parts.len());
    Some(parts[parts.len() - count..].join("/"))
}

/// The class that is called like a file, before and after that has another name.
fn classes_of(it: &Move) -> Option<[String; 2]> {
    let is_class = |path: &str| {
        ["objects/", "scenes/", "scripts/"].iter().any(|folder| path.starts_with(folder))
    };
    let class = |path: &str| {
        let stem = path.rsplit('/').next()?.strip_suffix(".gs")?;
        is_class(path).then(|| folders::class_name(stem))
    };
    let [old, new] = [class(&it.from)?, class(&it.to)?];
    (old != new && !new.is_empty()).then_some([old, new])
}

/// The paths of a program that nobody can write anew for it, as what they can mean went to several folders.
fn left_in(text: &str, file: &str, it: &Moves, there: &HashSet<String>) -> Vec<Left> {
    let of = |one: Built| {
        one.after(text, it, there)?.err()?;
        let line = text[..one.folder.start].matches('\n').count();
        let words = text.lines().nth(line)?.trim().to_owned();
        Some(Left { file: it.of(file).unwrap_or_else(|| file.to_owned()), line: line + 1, words })
    };
    built_in(text).into_iter().filter_map(of).collect()
}

/// Where a program has a name, and not that of a member.
fn names_in(text: &str, name: &str) -> Vec<Range<usize>> {
    let mut is_member = false;
    let mut all = Vec::new();
    for token in tokens(text) {
        if token.kind == TokenKind::Name && token.words == name && !is_member {
            all.push(token.at.clone());
        }
        is_member = token.kind == TokenKind::Dot;
    }
    all
}

/// Where a program has a name that it got from `lumen:scene`: a class that it imports there, or a member
/// of a scene. One that somebody gave to something of their own is another.
fn of_scene(text: &str, name: &str) -> Vec<Range<usize>> {
    let all = tokens(text);
    let is = |at: usize, word: &str| all.get(at).is_some_and(|it| it.words == word);
    if name.starts_with(char::is_uppercase) {
        let from =
            all.iter().position(|it| it.kind == TokenKind::String && it.words == objects::SCENE);
        let imported = all[..from.unwrap_or(0)].rsplit(|it| it.words == "import").next();
        let is_imported = imported.is_some_and(|it| it.iter().any(|it| it.words == name));
        return if is_imported { names_in(text, name) } else { Vec::new() };
    }
    let is_scene = (0..all.len()).any(|at| is(at, "extends") && is(at + 1, "Scene"));
    let is_member = |at: &usize| {
        let Some(owner) = at.checked_sub(2) else { return false };
        is(*at, name)
            && matches!(&*all[at - 1].words, "." | "?.")
            && (is(owner, "scene") || is_scene && is(owner, "this"))
    };
    (0..all.len()).filter(is_member).map(|at| all[at].at.clone()).collect()
}

impl Project {
    /// What has to be written differently in the files of the game once something has moved. The
    /// edits are for afterwards.
    pub fn edits_after(&self, it: &Moves) -> Vec<Edit> {
        self.look_for(it).0
    }

    /// The same, and the places that somebody has to look at.
    pub fn look_for(&self, it: &Moves) -> (Vec<Edit>, Vec<Left>) {
        let mut left = Vec::new();
        let paths: HashSet<String> = self.files.iter().map(|it| it.path.clone()).collect();
        let has_names = |path: &str| names_of(path).is_some() || path == CREDITS;
        let read = |file: &&File| has_names(&file.path) && file.size <= MOST_READ;
        let mut edits = |file: &File| {
            let bytes = fs::read(self.place(file)).unwrap_or_default();
            let text = pack::text_of(&file.path, bytes.clone()).unwrap_or_default();
            let mut edits = edits_of(&text, &file.path, it, &paths);
            if names_of(&file.path) == Some(Names::Program) {
                left.extend(left_in(&text, &file.path, it, &paths));
            }
            // What a file has inside goes with it, whatever else has that name.
            if pack::is_pack(&file.path) {
                let pack = Pack::read(&bytes).unwrap_or_default();
                edits.retain(|it| pack.get(&it.old).is_none());
            }
            edits
        };
        let edits = self.files.iter().filter(read).flat_map(&mut edits).collect();
        (edits, left)
    }

    /// Whether something is at a path, a file or a folder.
    pub fn has(&self, path: &str) -> bool {
        self.folder.join(path).symlink_metadata().is_ok()
    }

    /// A path that nothing has yet: this one, or the same with a number, such as `hero-2.png`.
    pub fn free_path(&self, path: &str) -> String {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        // A name that begins with a dot is all name.
        let (stem, ending) = match name.rsplit_once('.').filter(|it| !it.0.is_empty()) {
            Some((stem, ending)) => (stem, format!(".{ending}")),
            None => (name, String::new()),
        };
        // The copy of `hero-2` is `hero-3`.
        let counted = stem.rsplit_once('-').and_then(|it| Some((it.0, it.1.parse::<u32>().ok()?)));
        let (own, first) = counted.unwrap_or((stem, 1));
        let folder = if folder.is_empty() { String::new() } else { format!("{folder}/") };
        let next = (first + 1..).map(|at| format!("{folder}{own}-{at}{ending}"));
        std::iter::once(path.to_owned()).chain(next).find(|it| !self.has(it)).unwrap_or_default()
    }

    /// Moves a file or a folder. What names it is another matter.
    pub fn put_elsewhere(&self, it: &Move) -> Result<(), String> {
        let [from, to] = [&it.from, &it.to].map(|path| self.folder.join(path));
        if it.to.starts_with(&format!("{}/", it.from)) {
            return Err(format!("`{}` can't go into itself", it.from));
        }
        // Where big and small letters are the same, a name can change only in those.
        let is_same =
            || from.canonicalize().ok().is_some_and(|it| to.canonicalize().ok() == Some(it));
        if self.has(&it.to) && !is_same() {
            return Err(format!("`{}` already exists", it.to));
        }
        let why = |why| format!("can't move `{}`: {why}", it.from);
        if let Some(folder) = to.parent() {
            fs::create_dir_all(folder).map_err(why)?;
        }
        fs::rename(&from, &to).map_err(why)
    }

    /// Moves all of them, or none if one can't be. Folders that have nothing left in them go, too.
    pub fn put_all_elsewhere(&self, moves: &Moves) -> Result<(), String> {
        for (at, it) in moves.all().iter().enumerate() {
            if let Err(why) = self.put_elsewhere(it) {
                let done = moves.all()[..at].iter().rev();
                done.for_each(|it| _ = self.put_elsewhere(&it.back()));
                return Err(why);
            }
        }
        if let [_] = moves.all() {
            return Ok(());
        }
        for it in moves.all() {
            let mut folder = folder_of(&it.from);
            // The system refuses to remove one that has something in it.
            while !folder.is_empty() && fs::remove_dir(self.folder.join(folder)).is_ok() {
                folder = folder_of(folder);
            }
        }
        Ok(())
    }

    /// Copies a file or a folder to a path that is free.
    pub fn copy(&self, from: &str, to: &str) -> Result<(), String> {
        copy(&self.folder.join(from), &self.folder.join(to))
            .map_err(|why| format!("can't copy `{from}`: {why}"))
    }

    /// Takes a file or a folder from anywhere into one of the game's, under a name that is free.
    /// Answers its path.
    pub fn take_in(&self, from: &Path, folder: &str) -> Result<String, String> {
        let name = from.file_name().map(|it| it.to_string_lossy().into_owned());
        let name = name.ok_or_else(|| format!("`{}` can't be copied", from.display()))?;
        let path = if folder.is_empty() { name } else { format!("{folder}/{name}") };
        let path = self.free_path(&path);
        fs::create_dir_all(self.folder.join(folder))
            .map_err(|why| format!("can't create `{folder}`: {why}"))?;
        let to = self.folder.join(&path);
        if to.starts_with(from) {
            return Err(format!("`{}` can't go into itself", from.display()));
        }
        copy(from, &to).map_err(|why| format!("can't copy `{}`: {why}", from.display()))?;
        Ok(path)
    }

    /// Puts something back that was kept, at a path that is free. It isn't kept afterwards.
    pub fn put_back(&self, kept: &Path, path: &str) -> Result<(), String> {
        if self.has(path) {
            return Err(format!("`{path}` already exists"));
        }
        let place = self.folder.join(path);
        let why = |why| format!("can't restore `{path}`: {why}");
        if let Some(folder) = place.parent() {
            fs::create_dir_all(folder).map_err(why)?;
        }
        if fs::rename(kept, &place).is_ok() {
            return Ok(());
        }
        // It is on another disk. What is left of it there does no harm.
        keep(kept, &place).map_err(why)?;
        _ = if kept.is_dir() { fs::remove_dir_all(kept) } else { fs::remove_file(kept) };
        Ok(())
    }

    /// Makes a file, and the folders that it is in. There is none at that path yet.
    pub fn make_file(&self, path: &str, text: &str) -> Result<(), String> {
        let place = self.folder.join(path);
        let why = |why| format!("can't create `{path}`: {why}");
        if self.has(path) {
            return Err(format!("`{path}` already exists"));
        }
        if let Some(folder) = place.parent() {
            fs::create_dir_all(folder).map_err(why)?;
        }
        fs::write(place, text).map_err(why)
    }

    /// Makes a folder, and those that it is in.
    pub fn make_folder(&self, path: &str) -> Result<(), String> {
        if self.has(path) {
            return Err(format!("`{path}` already exists"));
        }
        fs::create_dir_all(self.folder.join(path))
            .map_err(|why| format!("can't create `{path}`: {why}"))
    }
}

/// Keeps a file or a folder in another place, with everything in it, or fails. On the same disk that
/// takes no room and no time, as it is the same file under a second name.
pub fn keep(from: &Path, to: &Path) -> std::io::Result<()> {
    let kind = from.symlink_metadata()?.file_type();
    if kind.is_symlink() {
        return link(from, to);
    }
    if !kind.is_dir() {
        return fs::hard_link(from, to).or_else(|_| fs::copy(from, to).map(drop));
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        keep(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}

#[cfg(unix)]
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(fs::read_link(from)?, to)
}

/// On Windows only an administrator makes links.
#[cfg(not(unix))]
fn link(_: &Path, _: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "it is a link"))
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    if !from.is_dir() {
        return fs::copy(from, to).map(drop);
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        // A link isn't followed, as it may lead back to where it is.
        if !entry.file_type()?.is_symlink() {
            copy(&entry.path(), &to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_credits_know_where_something_went() {
        let text =
            "# Credits\n\n- `sprites/axe.sprite` from `Axe.png`\n- `sprites/b.png` from `b`\n";
        let it = Move { from: "sprites/axe.sprite".into(), to: "sprites/tools/ax.sprite".into() };
        let [from, to] = [it.from.clone(), it.to.clone()];
        let it = Moves::from(it);
        let there = ["sprites/axe.sprite", "sprites/b.png"].map(str::to_owned).into();
        let edits = edits_of(text, CREDITS, &it, &there);
        assert_eq!(edits.len(), 1);
        assert_eq!((&text[edits[0].range.clone()], &*edits[0].new), (&*from, &*to));
    }
    use crate::pack::Pack;

    const THERE: [&str; 8] = [
        "main.gs",
        "player.gs",
        "enemies/bat.gs",
        "enemies/wing.gs",
        "art/hero.png",
        "maps/town.map",
        "maps/ground.tiles",
        "maps/ground.png",
    ];

    /// The text of a file after something has moved.
    fn after(text: &str, file: &str, from: &str, to: &str) -> String {
        edited(text, file, moved(&[(from, to)]), &THERE)
    }

    fn moved(all: &[(&str, &str)]) -> Moves {
        let it = |(from, to): &(&str, &str)| Move { from: (*from).into(), to: (*to).into() };
        all.iter().map(it).collect::<Vec<_>>().into()
    }

    fn edited(text: &str, file: &str, it: Moves, there: &[&str]) -> String {
        let there = there.iter().map(|it| (*it).to_owned()).collect();
        let mut text = text.to_owned();
        for edit in edits_of(&text.clone(), file, &it, &there).iter().rev() {
            assert_eq!(text[edit.range.clone()], edit.old);
            text.replace_range(edit.range.clone(), &edit.new);
        }
        text
    }

    #[test]
    fn a_program_goes_on_naming_what_has_moved() {
        let main = "import { P } from \"./player\"; // \"player\"\nimport \"lumen:canvas\";\n\
                    let it = new Sprite('art/hero.png'); let words = \"player\";";
        assert_eq!(
            after(main, "main.gs", "player.gs", "hero.gs"),
            main.replacen("./player", "./hero", 1)
        );
        assert_eq!(
            after(main, "main.gs", "player.gs", "who/hero.gs"),
            main.replacen("./player", "./who/hero", 1)
        );
        let art = main.replace("art/hero.png", "pictures/hero.png");
        assert_eq!(after(main, "main.gs", "art", "pictures"), art);
        assert_eq!(after(main, "main.gs", "ar", "pictures"), main);
    }

    #[test]
    fn a_path_that_is_put_together_goes_where_its_files_do() {
        let there = [
            "main.gs",
            "res/foes/bat.sprite",
            "res/foes/orc.sprite",
            "res/foes/orc.sound",
            "res/hit.wav",
            "res/town.map",
            "res/home.tiles",
            "hat.sprite",
        ];
        let main = "new Sprite(`res/foes/${name.or(\"x\")}.sprite`); new Source(\"res/\" + name + \".wav\");\n\
            new Image(`res/${SHEETS[it]}.tiles/sheet.png`); new Sprite(`${name}.sprite`);\n\
            new Tilemap('res/' + name); const ALL = \"res/foes\"; `res/${a} b`; `${res}/foes`;\n\
            print(\"res/ \" + name); `gone/${name}.sprite`; \"foes\";\n\
            // All in `res/foes`, `res/hit.wav` and `foes/x`, as \"foes\".\n\
            new Image(\"res/home.tiles/sheet.png\"); // `res/town.map`, `\n`";
        let all = [
            ("res/foes/bat.sprite", "sprites/foes/bat.sprite"),
            ("res/foes/orc.sprite", "sprites/foes/orc.sprite"),
            ("res/foes/orc.sound", "sounds/foes/orc.sound"),
            ("res/hit.wav", "sounds/hit.wav"),
            ("res/town.map", "scenes/town.map"),
            ("res/home.tiles", "tilesets/home.tiles"),
            ("hat.sprite", "sprites/hat.sprite"),
        ];
        let now = main
            .replace("res/foes/${", "sprites/foes/${")
            .replacen("\"res/\" + name", "\"sounds/\" + name", 1)
            .replace("res/${SHEETS", "tilesets/${SHEETS")
            .replace("res/hit.wav", "sounds/hit.wav")
            .replace("res/home", "tilesets/home")
            .replace("res/town", "scenes/town")
            .replace("`${name}.sprite", "`sprites/${name}.sprite");
        assert_eq!(edited(main, "main.gs", moved(&all), &there), now);
        let back = moved(&all).back();
        let after: Vec<&str> = ["main.gs"].into_iter().chain(all.iter().map(|it| it.1)).collect();
        assert_eq!(edited(&now, "main.gs", back, &after), main);
        // What can't be written for somebody is where they have to look.
        let there = there.iter().map(|it| (*it).to_owned()).collect();
        let left = left_in(main, "main.gs", &moved(&all), &there);
        let lines: Vec<usize> = left.iter().map(|it| it.line).collect();
        assert_eq!(lines, [3, 3]);
        assert_eq!(left[0].words, main.lines().nth(2).unwrap());
        // A folder that moves as a whole takes them all with it.
        let one = after_folder(main);
        assert_eq!(one, main.replace("res/foes", "res/enemies"));
    }

    fn after_folder(text: &str) -> String {
        let there = ["main.gs", "res/foes/bat.sprite", "res/foes/orc.sound"];
        edited(text, "main.gs", moved(&[("res/foes", "res/enemies")]), &there)
    }

    #[test]
    fn a_page_goes_on_linking_to_what_has_moved() {
        let page = "[a](b.md#top) ![c](../art/hero.png \"Hero\") <img src=\"x.png\"> [d](https://b.md) `b.md`";
        let there = ["docs/a.md", "docs/b.md", "docs/x.png", "art/hero.png"];
        let all = moved(&[("docs", "documents"), ("art/hero.png", "sprites/hero.png")]);
        let now = page.replace("art/", "sprites/");
        assert_eq!(edited(page, "docs/a.md", all, &there), now);
        let all = moved(&[("docs/b.md", "b.md"), ("docs/x.png", "docs/y.png")]);
        let now = page.replace("(b.md", "(../b.md").replace("x.png", "y.png");
        assert_eq!(edited(page, "docs/a.md", all, &there), now);
    }

    #[test]
    fn data_goes_on_naming_what_has_moved() {
        let text =
            "{\"image\": \"art/hero.png\", \"word\": \"player.gs\", \"other\": \"art/x.png\"}";
        let now = text.replace("art/hero", "sprites/hero");
        assert_eq!(after(text, "data/a.json", "art/hero.png", "sprites/hero.png"), now);
        assert_eq!(after(text, "data/a.json", "player.gs", "hero.gs"), text);
    }

    #[test]
    fn what_a_file_names_is_right_when_it_moves_itself() {
        let bat = "import { Wing } from \"wing\";\nimport { P } from \"../player\";\n\
                   import { M } from \"main\";\nnew Sprite(\"art/hero.png\");";
        assert_eq!(
            after(bat, "enemies/bat.gs", "enemies/bat.gs", "bat.gs"),
            bat.replace("\"wing", "\"enemies/wing").replace("../player", "player")
        );
        // They go together.
        assert_eq!(after(bat, "enemies/bat.gs", "enemies", "foes"), bat);
        assert_eq!(
            after(bat, "enemies/bat.gs", "enemies", "all/foes"),
            bat.replace("../player", "../../player")
        );
        let tiles = "{\"image\": \"ground.png\"}";
        let file = "maps/ground.tiles";
        assert_eq!(after(tiles, file, "maps", "places"), tiles);
        assert_eq!(
            after(tiles, file, file, "ground.tiles"),
            tiles.replace("ground", "maps/ground")
        );
        assert_eq!(
            after(tiles, file, "maps/ground.png", "art/ground.png"),
            tiles.replace("ground.png", "../art/ground.png")
        );
    }

    #[test]
    fn what_is_named_without_a_path_gets_the_new_name() {
        let there = [
            "main.gs",
            "objects/orc.gs",
            "scenes/harbor.gs",
            "scenes/harbor.map",
            "scripts/patrol.gs",
            "sprites/orc.png",
            "sprites/orc.sprite",
            "sprites/old/orc.sprite",
            "sprites/old/hat.png",
            "sounds/orc.wav",
        ];
        let after = |text: &str, file: &str, from: &str, to: &str| {
            edited(text, file, moved(&[(from, to)]), &there)
        };
        let main = "import { Orc } from \"./objects/orc\";\ngame.first = \"harbor\";\n\
            new Sprite(\"orc\"); new Sprite(\"old/orc\"); new Source(\"orc\"); new Orc(); // Orc\n\
            game.go(\"harbor\"); let hat = new Sprite(\"hat\"); scene.find(\"orc\"); it.Orc;\n";
        // The string that an object is found by isn't the name of a sprite.
        let sprite = main.replace("Sprite(\"orc\")", "Sprite(\"ogre\")");
        assert_eq!(after(main, "main.gs", "sprites/orc.sprite", "sprites/ogre.sprite"), sprite);
        // The picture that a sprite writes isn't what is found by that name.
        assert_eq!(after(main, "main.gs", "sprites/orc.png", "sprites/ogre.png"), main);
        let old = main.replace("old/orc", "foes/orc");
        assert_eq!(after(main, "main.gs", "sprites/old", "sprites/foes"), old);
        let scene = main.replace("harbor", "port");
        assert_eq!(after(main, "main.gs", "scenes/harbor.map", "scenes/port.map"), scene);
        assert_eq!(after(main, "main.gs", "scenes/harbor.gs", "scenes/port.gs"), main);
        let class = main
            .replace("{ Orc }", "{ BigOrc }")
            .replace("objects/orc", "objects/big-orc")
            .replace("new Orc", "new BigOrc");
        assert_eq!(after(main, "main.gs", "objects/orc.gs", "objects/big-orc.gs"), class);

        let orc = "import { Patrol } from \"../scripts/patrol\";\nexport class Orc extends Object {\n  \
            static sprite: string = \"orc\";\n  static of = Orc;\n  sprite = \"orc\";\n}\n";
        let own = orc.replace("Orc", "Ogre");
        assert_eq!(after(orc, "objects/orc.gs", "objects/orc.gs", "objects/ogre.gs"), own);
        let sprite = orc.replacen("= \"orc\"", "= \"ogre\"", 1);
        let moved = after(orc, "objects/orc.gs", "sprites/orc.sprite", "sprites/ogre.sprite");
        assert_eq!(moved, sprite);
        let script = orc.replace("Patrol", "Walk").replace("patrol", "walk");
        assert_eq!(after(orc, "objects/orc.gs", "scripts/patrol.gs", "scripts/walk.gs"), script);
        // Another class of that name is none of it.
        let other = "class Orc {}\n";
        assert_eq!(after(other, "main.gs", "objects/orc.gs", "objects/ogre.gs"), other);

        let map = "{\"objects\": [{\"name\": \"Orc\", \"kind\": \"Orc\"}, {\"kind\": \"Orca\"}]}";
        let moved = after(map, "scenes/harbor.map", "objects/orc.gs", "objects/ogre.gs");
        assert_eq!(moved, map.replace("\"kind\": \"Orc\"", "\"kind\": \"Ogre\""));
    }

    #[test]
    fn paths_are_written_from_a_folder() {
        assert_eq!(written_from("", "a/b.gs"), "a/b.gs");
        assert_eq!(written_from("a", "a/b.gs"), "b.gs");
        assert_eq!(written_from("a/c", "a/b.gs"), "../b.gs");
        assert_eq!(written_from("a/c", "d.gs"), "../../d.gs");
        // A folder with the name of the file itself is no way to it.
        assert_eq!(written_from("a/b.gs", "a/b.gs"), "../b.gs");
    }

    #[test]
    fn files_are_made_copied_and_moved() {
        let folder = std::env::temp_dir().join(format!("lumen-moves-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("art/old")).unwrap();
        fs::write(folder.join("main.gs"), "import \"enemies/bat\";").unwrap();
        fs::write(folder.join("art/hero.png"), "h").unwrap();
        fs::write(folder.join("art/old/hero.png"), "o").unwrap();
        // It has one tileset inside, and names another.
        let layers = |tiles: &str| format!("{{\"layers\": [{{\"tileset\": \"{tiles}\"}}]}}");
        let inside = vec![("tilesets/own.tiles".to_owned(), b"own".to_vec())];
        let packed = Pack { text: layers("../art/ground.tiles"), inside };
        fs::create_dir(folder.join("maps")).unwrap();
        fs::write(folder.join("maps/town.map"), packed.write().unwrap()).unwrap();
        fs::write(folder.join("art/ground.tiles"), "{}").unwrap();
        let game = Project::open(&folder).unwrap();
        game.make_file("enemies/bat.gs", "").unwrap();
        assert_eq!(
            game.make_file("enemies/bat.gs", "").unwrap_err(),
            "`enemies/bat.gs` already exists"
        );
        assert_eq!(game.free_path("art/hero.png"), "art/hero-2.png");
        assert_eq!(game.free_path("art/new.png"), "art/new.png");
        game.copy("art", "art-2").unwrap();
        assert_eq!(game.free_path("art-2"), "art-3");
        assert_eq!(fs::read_to_string(folder.join("art-2/old/hero.png")).unwrap(), "o");
        assert_eq!(
            game.take_in(&folder.join("art/hero.png"), "art-2").unwrap(),
            "art-2/hero-2.png"
        );

        let game = Project::open(&folder).unwrap();
        let it = Move { from: "enemies".to_owned(), to: "foes".to_owned() };
        let edits = game.edits_after(&it.clone().into());
        game.put_elsewhere(&it).unwrap();
        crate::write_edits(&folder, &edits).unwrap();
        assert_eq!(fs::read_to_string(folder.join("main.gs")).unwrap(), "import \"foes/bat\";");
        assert!(folder.join("foes/bat.gs").is_file() && !folder.join("enemies").exists());

        let it = Move { from: "art/ground.tiles".to_owned(), to: "maps/ground.tiles".to_owned() };
        crate::write_edits(&folder, &game.edits_after(&it.into())).unwrap();
        let bytes = fs::read(folder.join("maps/town.map")).unwrap();
        let packed = Pack::read(&bytes).unwrap();
        assert_eq!(packed.text, layers("ground.tiles"));
        assert_eq!(packed.get("tilesets/own.tiles"), Some(&b"own"[..]));
        let into = |from: &str, to: &str| Move { from: from.to_owned(), to: to.to_owned() };
        assert!(game.put_elsewhere(&into("art", "art/old/art")).is_err());
        assert!(game.put_elsewhere(&into("art", "foes")).is_err());
        assert_eq!(game.free_path(".gitignore"), ".gitignore");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn what_is_kept_is_put_back_whole() {
        let folder = std::env::temp_dir().join(format!("lumen-kept-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("game/art/deep")).unwrap();
        fs::write(folder.join("game/main.gs"), "").unwrap();
        fs::write(folder.join("game/art/deep/hero.png"), "hero").unwrap();
        let game = Project::open(&folder.join("game")).unwrap();
        let (art, kept) = (folder.join("game/art"), folder.join("kept"));
        keep(&art, &kept).unwrap();
        assert_eq!(game.put_back(&kept, "art").unwrap_err(), "`art` already exists");
        fs::remove_dir_all(&art).unwrap();
        game.put_back(&kept, "art").unwrap();
        assert_eq!(fs::read_to_string(art.join("deep/hero.png")).unwrap(), "hero");
        assert!(!kept.exists() && keep(&folder.join("none"), &kept).is_err());
        fs::remove_dir_all(&folder).unwrap();
    }
}
