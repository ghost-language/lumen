//! Which classes of a game an object of a map can be made from. They are read from the programs
//! without running them, also while there is a mistake in one.
//!
//! Such a class is in `objects`, extends `Object` and is named like its file. It looks
//! like the sprite with its name, or the one it names itself, and what an object can set are its
//! public fields:
//!
//! ```ghost
//! export class Snail extends Foe {
//!   static sprite = "animals/snail";
//!   // How fast it is, in pixels a second.
//!   speed = 8;
//!   guards: Chest? = null;
//!   private way = 1;
//! }
//! ```
//!
//! The kind of an object is the name of the class. All of it can be inherited.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;

use ghost_lang::host::nearest;
use ghost_lang::names::Names;
use ghost_lang::scanner::Scanner;
use ghost_lang::source::Sources;
use ghost_lang::token::TokenKind;
use lumen::folders::{self, OBJECTS, SPRITES};

use crate::map::{Map, MapObject, MapValue};
use crate::pack;
use crate::sprite::{Image, SpriteFile, from_png};

/// How many names are followed to what they stand for.
const MOST_STEPS: usize = 16;
/// The module that a game of scenes and objects is made with, and the class of all objects there.
pub(crate) const SCENE: &str = "lumen:scene";
const OBJECT: &str = "Object";
/// What each of them has from there, which an object of a map says in other ways.
const OWN: [&str; 6] = ["name", "x", "y", "width", "height", "sprite"];

/// A class that an object of a map can be made of.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectClass {
    /// Its name, which is the kind of its objects.
    pub name: String,
    /// The program it is in.
    pub path: String,
    /// Where its name is there, in bytes.
    pub at: Range<usize>,
    /// The comment over it.
    pub about: String,
    /// The file with what it looks like, from the folder of the game.
    pub sprite: Option<String>,
    /// What it says that it looks like, if that is nowhere.
    pub missing: Option<String>,
    /// What an object can set.
    pub values: Vec<Declared>,
}

/// A value that a class has, and that an object of a map can set to another.
#[derive(Clone, Debug, PartialEq)]
pub struct Declared {
    /// What it is called.
    pub name: String,
    /// What it is as long as no object says otherwise.
    pub usual: Usual,
    /// The comment over it.
    pub about: String,
}

/// What a value is by itself.
#[derive(Clone, Debug, PartialEq)]
pub enum Usual {
    /// A number, a text, or `true` or `false`. An object can only set the same kind of value.
    Is(MapValue),
    /// `null`: another object of the map, or none.
    Link,
    /// Nothing, until an object says it. This is a value of the kind that it takes.
    Empty(MapValue),
    /// What only the game can work out, as it is written there.
    Written(String),
}

impl Usual {
    /// As it is shown.
    pub fn text(&self) -> String {
        match self {
            Usual::Is(it) => it.text(),
            Usual::Link | Usual::Empty(_) => String::new(),
            Usual::Written(it) => it.clone(),
        }
    }

    /// Whether an object can have a value in its place.
    pub fn fits(&self, value: &MapValue) -> bool {
        match (self, value) {
            (Usual::Is(it) | Usual::Empty(it), value) => {
                std::mem::discriminant(it) == std::mem::discriminant(value)
            }
            (Usual::Link, MapValue::Object(_)) | (Usual::Written(_), _) => true,
            (Usual::Link, _) => false,
        }
    }

    /// What it takes, as a sentence needs it.
    pub fn sort(&self) -> &'static str {
        match self {
            Usual::Is(it) | Usual::Empty(it) => match it {
                MapValue::Number(_) => "a number",
                MapValue::Is(_) => "`true` or `false`",
                MapValue::Text(_) => "a string",
                MapValue::Object(_) => "a link to another object",
            },
            Usual::Link => "a link to another object",
            Usual::Written(_) => "a value",
        }
    }
}

impl ObjectClass {
    /// What it says of a value.
    pub fn value(&self, name: &str) -> Option<&Declared> {
        self.values.iter().find(|it| it.name == name)
    }
}

// What is read of a program.

/// Something that is written where a value is.
#[derive(Clone, Debug)]
enum Written {
    Is(MapValue),
    Null,
    /// A map, with what is written before each of its parts. One without a name is spread.
    Map(Vec<(Option<String>, Written, String)>),
    /// A name, and names after dots.
    Name(Vec<String>),
    Other(String),
}

struct ClassIs {
    name: String,
    at: Range<usize>,
    about: String,
    is_abstract: bool,
    extends: Option<String>,
    /// What it looks like, if it says so.
    sprite: Option<Written>,
    fields: Vec<Field>,
}

/// A field that everybody can see and change.
struct Field {
    name: String,
    about: String,
    /// The words of its type, without what says that it can be `null`.
    type_is: Vec<String>,
    value: Option<Written>,
}

pub(crate) struct Token {
    pub kind: TokenKind,
    pub at: Range<usize>,
    /// A name, or what a string says.
    pub words: String,
}

/// The parts of a program that are about classes, and constants at its top.
struct Reading<'a> {
    text: &'a str,
    tokens: Vec<Token>,
    at: usize,
}

#[derive(Default)]
struct Program {
    classes: Vec<ClassIs>,
    constants: BTreeMap<String, Written>,
    /// Whether it has something of the module with the objects.
    has_scene: bool,
}

/// What a program is made of, without its comments.
pub(crate) fn tokens(program: &str) -> Vec<Token> {
    let mut sources = Sources::default();
    let source = sources.add("", program);
    // A mark at the start of a file is left out by Ghost, which moves everything.
    let skipped = program.len() - sources.text(source).len();
    let mut names = Names::default();
    let mut scanner = Scanner::new(&sources, source, &mut names);
    let mut all = Vec::new();
    loop {
        let token = scanner.token();
        if token.kind == TokenKind::EndOfFile {
            return all;
        }
        let at = token.span.start as usize + skipped..token.span.end as usize + skipped;
        let words = match token.kind {
            TokenKind::String | TokenKind::Name => scanner.names().text(token.text).to_owned(),
            _ => program[at.clone()].to_owned(),
        };
        all.push(Token { kind: token.kind, at, words });
    }
}

impl Reading<'_> {
    fn kind(&self, ahead: usize) -> Option<TokenKind> {
        self.tokens.get(self.at + ahead).map(|it| it.kind)
    }

    fn is_word(&self, ahead: usize, word: &str) -> bool {
        self.tokens
            .get(self.at + ahead)
            .is_some_and(|it| it.kind == TokenKind::Name && it.words == word)
    }

    /// Takes the next token if it is of a kind, and answers its words.
    fn take(&mut self, kind: TokenKind) -> Option<String> {
        if self.kind(0) != Some(kind) {
            return None;
        }
        self.at += 1;
        Some(self.tokens[self.at - 1].words.clone())
    }

    /// The comment in lines of its own right before a token.
    fn about(&self, token: usize) -> String {
        let Some(start) = self.tokens.get(token).map(|it| it.at.start) else {
            return String::new();
        };
        let from = token.checked_sub(1).map_or(0, |it| self.tokens[it].at.end);
        let between = &self.text[from..start];
        // What is beside the last thing is about that one.
        let own = if token == 0 { between } else { between.split_once('\n').map_or("", |it| it.1) };
        // Only what touches it: a blank line ends what belongs to it.
        let mut lines: Vec<&str> = own.lines().map(str::trim).collect();
        if !own.ends_with('\n') {
            lines.pop();
        }
        let near = lines.iter().rev().map_while(|it| it.strip_prefix("//"));
        let mut words: Vec<&str> = near.map(|it| it.trim_start_matches('/').trim()).collect();
        words.reverse();
        words.join(" ")
    }

    /// Goes to the end of something: behind what closes what is open now, or before what ends it.
    fn skip(&mut self) {
        use TokenKind::{
            Comma, LeftBrace, LeftBracket, LeftParen, RightBrace, RightBracket, RightParen,
            Semicolon,
        };
        let mut depth = 0_usize;
        while let Some(kind) = self.kind(0) {
            match kind {
                LeftBrace | LeftBracket | LeftParen => depth += 1,
                RightBrace | RightBracket | RightParen if depth == 0 => return,
                RightBrace | RightBracket | RightParen => depth -= 1,
                Comma | Semicolon if depth == 0 => return,
                _ => {}
            }
            self.at += 1;
        }
    }

    /// Reads a value up to what ends it.
    fn value(&mut self) -> Written {
        use TokenKind::{Dot, False, LeftBrace, Minus, Name, Null, Number, String, True};
        let from = self.at;
        let simple = match self.kind(0) {
            Some(LeftBrace) => {
                self.at += 1;
                Some(Written::Map(self.entries()))
            }
            Some(Name) => {
                let mut names = Vec::from_iter(self.take(Name));
                while self.kind(0) == Some(Dot) && self.kind(1) == Some(Name) {
                    self.at += 1;
                    names.extend(self.take(Name));
                }
                Some(Written::Name(names))
            }
            Some(kind) => {
                let sign = if self.take(Minus).is_some() { -1.0 } else { 1.0 };
                let words = self.tokens.get(self.at).map_or("", |it| &it.words);
                let value = match if sign < 0.0 { self.kind(0) } else { Some(kind) } {
                    Some(Number) => {
                        number(words).map(|it| Written::Is(MapValue::Number(sign * it)))
                    }
                    Some(String) if sign > 0.0 => {
                        Some(Written::Is(MapValue::Text(words.to_owned())))
                    }
                    Some(True) if sign > 0.0 => Some(Written::Is(MapValue::Is(true))),
                    Some(False) if sign > 0.0 => Some(Written::Is(MapValue::Is(false))),
                    Some(Null) if sign > 0.0 => Some(Written::Null),
                    _ => None,
                };
                self.at += 1;
                value
            }
            None => None,
        };
        if !matches!(simple, None | Some(Written::Name(_)))
            && self.kind(0) == Some(Name)
            && let Some(it) = simple
        {
            // A `;` is missing, and the next member begins.
            return it;
        }
        let end = self.at;
        self.skip();
        match simple {
            Some(it) if self.at == end => it,
            // There is more of it, such as a sum.
            _ => {
                let words = match (self.tokens.get(from), self.tokens[..self.at].last()) {
                    (Some(first), Some(last)) if first.at.start < last.at.end => {
                        &self.text[first.at.start..last.at.end]
                    }
                    _ => "",
                };
                Written::Other(words.split_whitespace().collect::<Vec<_>>().join(" "))
            }
        }
    }

    /// Reads what is in a map, behind its first brace, and its last.
    fn entries(&mut self) -> Vec<(Option<String>, Written, String)> {
        use TokenKind::{Colon, Comma, Ellipsis, Name, RightBrace, String};
        let mut all = Vec::new();
        while self.kind(0).is_some() && self.take(RightBrace).is_none() {
            let (about, from) = (self.about(self.at), self.at);
            if self.take(Ellipsis).is_some() {
                let value = self.value();
                all.push((None, value, about));
            } else if let Some(name) = self.take(Name).or_else(|| self.take(String)) {
                let value = if self.take(Colon).is_some() {
                    self.value()
                } else {
                    Written::Name(vec![name.clone()])
                };
                all.push((Some(name), value, about));
            }
            if self.take(Comma).is_none() && self.at == from {
                // Nothing that can be read: a mistake, which isn't for us to tell.
                self.at += 1;
            }
        }
        all
    }

    fn program(mut self) -> Program {
        use TokenKind::{Class, Const, Equal, LeftBrace, Name, RightBrace};
        let has_scene =
            self.tokens.iter().any(|it| it.kind == TokenKind::String && it.words == SCENE);
        let mut program = Program { has_scene, ..Program::default() };
        let mut depth = 0_usize;
        while let Some(kind) = self.kind(0) {
            match kind {
                Class if self.kind(1) == Some(Name) => {
                    program.classes.extend(self.class());
                    continue;
                }
                Const if depth == 0 && self.kind(1) == Some(Name) => {
                    self.at += 1;
                    let name = self.take(Name).unwrap_or_default();
                    while !matches!(self.kind(0), None | Some(Equal | TokenKind::Semicolon)) {
                        self.at += 1;
                    }
                    if self.take(Equal).is_some() {
                        let value = self.value();
                        program.constants.insert(name, value);
                    }
                    continue;
                }
                LeftBrace => depth += 1,
                RightBrace => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.at += 1;
        }
        program
    }

    fn class(&mut self) -> Option<ClassIs> {
        use TokenKind::{
            Class, Colon, Equal, Export, Extends, LeftBrace, Name, RightBrace, Semicolon,
        };
        let mut first = self.at;
        let mut is_abstract = false;
        while let Some(before) = first.checked_sub(1).and_then(|it| self.tokens.get(it)) {
            let is_word = before.kind == Name && before.words == "abstract";
            if before.kind != Export && before.kind != TokenKind::Default && !is_word {
                break;
            }
            is_abstract |= is_word;
            first -= 1;
        }
        let about = self.about(first);
        self.take(Class)?;
        let at = self.tokens.get(self.at)?.at.clone();
        let name = self.take(Name)?;
        let mut extends = None;
        while !matches!(self.kind(0), None | Some(LeftBrace)) {
            if self.take(Extends).is_some() {
                extends = self.take(Name);
                continue;
            }
            self.at += 1;
        }
        self.take(LeftBrace)?;
        let (mut sprite, mut fields) = (None, Vec::new());
        let mut depth = 0_usize;
        let mut is_first = true;
        while let Some(kind) = self.kind(0) {
            // Where a member begins: the rest of a method is gone over.
            if kind == Name && depth == 0 && is_first {
                let (about, words) = (self.about(self.at), self.words_before());
                let name = self.take(Name).unwrap_or_default();
                let is_field = matches!(
                    self.kind(0),
                    None | Some(Colon | Equal | Semicolon | RightBrace | Name)
                );
                if is_field {
                    let type_is = self.type_is();
                    let value = self.take(Equal).is_some().then(|| self.value());
                    if words.is_empty() {
                        fields.push(Field { name, about, type_is, value });
                    } else if name == "sprite" && words.contains(&"static") {
                        sprite = value;
                    }
                }
                is_first = self.take(Semicolon).is_some();
                // One `;` is missing, and the next member begins.
                is_first |= is_field && self.kind(0) == Some(Name);
                continue;
            }
            match kind {
                LeftBrace => depth += 1,
                RightBrace if depth == 0 => {
                    self.at += 1;
                    break;
                }
                RightBrace => depth -= 1,
                _ => {}
            }
            is_first = depth == 0 && matches!(kind, RightBrace | Semicolon);
            self.at += 1;
        }
        Some(ClassIs { name, at, about, is_abstract, extends, sprite, fields })
    }

    /// Takes the words before the name of a member that say who can use it, and how.
    fn words_before(&mut self) -> Vec<&'static str> {
        const WORDS: [&str; 7] =
            ["private", "static", "readonly", "abstract", "get", "set", "async"];
        let mut all = Vec::new();
        while self.kind(1) == Some(TokenKind::Name) {
            let Some(word) = WORDS.into_iter().find(|it| self.is_word(0, it)) else { break };
            all.push(word);
            self.at += 1;
        }
        all
    }

    /// Takes the type behind the name of a field.
    fn type_is(&mut self) -> Vec<String> {
        use TokenKind::{Colon, Equal, LeftBrace, RightBrace, Semicolon};
        let mut words = Vec::new();
        if self.take(Colon).is_none() {
            return words;
        }
        let mut depth = 0_usize;
        while let Some(kind) = self.kind(0) {
            match kind {
                LeftBrace => depth += 1,
                RightBrace if depth == 0 => break,
                RightBrace => depth -= 1,
                Equal | Semicolon if depth == 0 => break,
                _ => {}
            }
            let token = &self.tokens[self.at];
            if kind == TokenKind::String {
                words.push("string".to_owned());
            } else if !matches!(token.words.as_str(), "?" | "|" | "null") {
                words.push(token.words.clone());
            }
            self.at += 1;
        }
        words.dedup();
        words
    }
}

/// A number as Ghost reads it.
fn number(words: &str) -> Option<f64> {
    let words = words.replace('_', "");
    let whole = |from, base| u64::from_str_radix(words.get(from..)?, base).ok().map(|it| it as f64);
    match words.get(..2).map(str::to_ascii_lowercase).as_deref() {
        Some("0x") => whole(2, 16),
        Some("0b") => whole(2, 2),
        Some("0o") => whole(2, 8),
        _ => words.parse().ok(),
    }
}

/// All programs of a game, to look up in one what another says.
struct Known<'a>(BTreeMap<&'a str, Program>);

impl Known<'_> {
    /// Finds something by its name: in the same program, or in another.
    fn find<T>(&self, path: &str, get: impl Fn(&Program) -> Option<T>) -> Option<(&str, T)> {
        let (own, of) = self.0.get_key_value(path)?;
        if let Some(found) = get(of) {
            return Some((own, found));
        }
        self.0.iter().find_map(|(path, of)| Some((*path, get(of)?)))
    }

    fn class(&self, path: &str, name: &str) -> Option<(&str, &ClassIs)> {
        let (own, of) = self.0.get_key_value(path)?;
        let named = |of: &'_ Program| of.classes.iter().position(|it| it.name == name);
        if let Some(at) = named(of) {
            return Some((own, &of.classes[at]));
        }
        self.0.iter().find_map(|(path, of)| Some((*path, &of.classes[named(of)?])))
    }

    /// A class and all that it extends, with the programs they are in. `None` if that isn't `Object` in the end.
    fn family(&self, path: &str, name: &str) -> Option<Vec<(&str, &ClassIs)>> {
        let (mut path, mut class) = self.class(path, name)?;
        let mut all = vec![(path, class)];
        for _ in 0..MOST_STEPS {
            let parent = class.extends.as_ref()?;
            if parent == OBJECT && self.0[path].has_scene {
                return Some(all);
            }
            (path, class) = self.class(path, parent)?;
            all.push((path, class));
        }
        None
    }

    /// What a value is once every name in it is followed.
    fn follow(&self, path: &str, value: Written, steps: usize) -> Written {
        let Written::Name(names) = &value else { return value };
        let Some(steps) = steps.checked_sub(1) else { return value };
        let constant = |name: &str| {
            self.find(path, |it| it.constants.get(name).cloned())
                .map(|(path, it)| (path.to_owned(), it))
        };
        let found = match names.as_slice() {
            [name] => constant(name),
            [of, field] => constant(of).and_then(|(path, it)| {
                let Written::Map(parts) = self.follow(&path, it, steps) else { return None };
                let part = parts.into_iter().rev().find(|it| it.0.as_deref() == Some(field));
                Some((path, part?.1))
            }),
            _ => None,
        };
        match found {
            Some((path, it)) => self.follow(&path, it, steps),
            None => Written::Other(names.join(".")),
        }
    }

    /// What an object can say of a field. `None` if that isn't for a map, such as a list.
    fn usual(&self, path: &str, field: &Field) -> Option<Usual> {
        let value = field.value.clone().map(|it| self.follow(path, it, MOST_STEPS));
        let empty = || match field.type_is.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            ["number"] => Some(Usual::Empty(MapValue::Number(0.0))),
            ["string"] => Some(Usual::Empty(MapValue::Text(String::new()))),
            ["boolean"] => Some(Usual::Is(MapValue::Is(false))),
            [name] if name == OBJECT || self.class(path, name).is_some() => Some(Usual::Link),
            _ => None,
        };
        match value {
            Some(Written::Is(it)) => Some(Usual::Is(it)),
            // A sum of numbers, or what a function answers.
            Some(Written::Other(it)) if empty().is_some() || is_sum(&it) => {
                Some(Usual::Written(it))
            }
            Some(Written::Null) if field.type_is.is_empty() => Some(Usual::Link),
            Some(Written::Null) | None => empty(),
            _ => None,
        }
    }
}

/// Whether a value that is worked out can only be a number.
fn is_sum(words: &str) -> bool {
    words.chars().all(|it| it.is_ascii_digit() || " .+-*/%()".contains(it))
}

/// The classes of objects in a game, whose programs are there by their paths, in the order of their names.
/// `sprite` finds the file of a sprite that is named as in a program.
pub fn objects(
    programs: &BTreeMap<String, String>,
    sprite: impl Fn(&str) -> Option<String>,
) -> Vec<ObjectClass> {
    if !is_of_scenes(programs) {
        return Vec::new();
    }
    let read = |text| Reading { text, tokens: tokens(text), at: 0 }.program();
    // Most programs of a game have no class that stands on a map, but any can have a constant.
    let known = Known(programs.iter().map(|(path, text)| (path.as_str(), read(text))).collect());
    let mut all: Vec<ObjectClass> = Vec::new();
    for (path, program) in &known.0 {
        let Some(class) = program.classes.iter().find(|it| is_its_file(path, &it.name)) else {
            continue;
        };
        let Some(family) = known.family(path, &class.name).filter(|_| !class.is_abstract) else {
            continue;
        };
        let said = family.iter().find_map(|(path, it)| {
            match known.follow(path, it.sprite.clone()?, MOST_STEPS) {
                Written::Is(MapValue::Text(it)) => Some(it),
                _ => None,
            }
        });
        let file = match &said {
            Some(it) => sprite(it),
            None => family.iter().find_map(|(_, it)| sprite(&folders::file_name(&it.name))),
        };
        let missing = said.filter(|_| file.is_none());
        let mut values: Vec<Declared> = Vec::new();
        // What a class says itself counts more than what it has from another, which comes first.
        for (path, class) in family.iter().rev() {
            for field in class.fields.iter().filter(|it| !OWN.contains(&it.name.as_str())) {
                let at = values.iter().position(|it| it.name == field.name);
                let old = at.map(|at| values.remove(at));
                let Some(usual) = known.usual(path, field) else { continue };
                let about = match &old {
                    Some(old) if field.about.is_empty() => old.about.clone(),
                    _ => field.about.clone(),
                };
                let it = Declared { name: field.name.clone(), usual, about };
                values.insert(at.unwrap_or(values.len()), it);
            }
        }
        all.push(ObjectClass {
            name: class.name.clone(),
            path: (*path).to_owned(),
            at: class.at.clone(),
            about: class.about.clone(),
            sprite: file,
            missing,
            values,
        });
    }
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}

/// Whether a game is made of scenes and objects. The folders of any other can have what it likes.
pub fn is_of_scenes(programs: &BTreeMap<String, String>) -> bool {
    programs.values().any(|it| uses_scenes(it))
}

/// Whether a program has something of `lumen:scene`.
pub(crate) fn uses_scenes(program: &str) -> bool {
    program.contains(&format!("\"{SCENE}\""))
}

/// Whether a class can be found by its name there.
fn is_its_file(path: &str, class: &str) -> bool {
    let name = path.strip_suffix(".gs").and_then(|it| it.strip_prefix("objects/"));
    name.and_then(|it| it.rsplit('/').next()) == Some(&folders::file_name(class))
}

/// The classes of objects in the game in a folder.
pub fn in_folder(folder: &Path, programs: &BTreeMap<String, String>) -> Vec<ObjectClass> {
    objects(programs, |name| sprite_named(folder, name))
}

/// The file of a sprite from the folder of a game, which is called by its name or its path there.
pub fn sprite_named(folder: &Path, name: &str) -> Option<String> {
    if let Ok(path) = folders::find_in(folder, &SPRITES, name) {
        return Some(path.strip_prefix(folder).ok()?.to_string_lossy().replace('\\', "/"));
    }
    (!name.is_empty() && folder.join(name).is_file()).then(|| name.to_owned())
}

/// The first frame of a sprite, or a PNG, from a file.
pub fn first_frame(place: &Path) -> Option<Image> {
    let bytes = pack::read(place).ok()?;
    if place.extension().is_some_and(|it| it.eq_ignore_ascii_case("sprite")) {
        let sprite = SpriteFile::read(&bytes).ok()?.sprite;
        return Some(sprite.flatten(0, sprite.area()));
    }
    from_png(&bytes).ok()
}

// What doesn't fit.

/// What an object is called in a sentence.
fn called(it: &MapObject) -> String {
    let [x, y] = it.at;
    match (it.name.as_str(), it.kind.as_str()) {
        ("", "") => format!("the object at {x}, {y}"),
        ("", kind) => format!("the `{kind}` at {x}, {y}"),
        (name, _) => format!("`{name}`"),
    }
}

fn did_you_mean<'a>(name: &str, known: impl Iterator<Item = &'a str> + Clone) -> String {
    let same = known.clone().find(|it| it.eq_ignore_ascii_case(name));
    let found = same.or_else(|| nearest(name, known));
    found.map_or_else(String::new, |it| format!(". Did you mean `{it}`?"))
}

/// What the objects of a map say that their classes don't know.
pub fn problems(map: &Map, folder: &Path, objects: &[ObjectClass]) -> Vec<String> {
    let mut found = Vec::new();
    for it in map.layers.iter().flat_map(|it| it.objects()).filter(|it| !it.kind.is_empty()) {
        let Some(class) = objects.iter().find(|class| class.name == it.kind) else {
            let name = folders::file_name(&it.kind);
            let what = format!("{} is a `{}`", called(it), it.kind);
            found.push(match folders::find_in(folder, &OBJECTS, &name) {
                Err(missing) => {
                    format!("{what}, which has no class; {}", missing.words(&OBJECTS, &name).1)
                }
                Ok(_) => format!("{what}, whose class has to say `extends Object`"),
            });
            continue;
        };
        for (name, value) in it.values.iter().filter(|it| !OWN.contains(&it.0.as_str())) {
            let Some(declared) = class.value(name) else {
                let more = did_you_mean(name, class.values.iter().map(|it| it.name.as_str()));
                let (it, kind) = (called(it), &class.name);
                found.push(format!("{it} has a value `{name}`, but `{kind}` doesn't{more}"));
                continue;
            };
            if !declared.usual.fits(value) {
                found.push(format!(
                    "`{name}` of {} is `{}`, but `{}` wants {}",
                    called(it),
                    value.text(),
                    class.name,
                    declared.usual.sort()
                ));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(files: &[(&str, &str)]) -> BTreeMap<String, String> {
        files.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect()
    }

    fn of(files: &[(&str, &str)]) -> Vec<ObjectClass> {
        objects(&game(files), |name| {
            ["sprites/foe.sprite", "sprites/animals/snail.png"]
                .into_iter()
                .find(|it| it.rsplit('/').next().unwrap().split('.').next() == Some(name))
                .map(str::to_owned)
        })
    }

    fn usual(class: &ObjectClass) -> Vec<(&str, String)> {
        class.values.iter().map(|it| (it.name.as_str(), it.usual.text())).collect()
    }

    const FOE: &str = "import { Object } from \"lumen:scene\";\nimport { FOE } from \"data/foe\";\n\
        // Whoever bites.\nexport abstract class Foe extends Object {\n  \
        // How often it can be hit.\n  health = FOE.health; // in hearts\n  \
        speed: number = -1.5;\n  width = 14;\n  private way = 1;\n  readonly teeth = 2;\n\
        hurt(by, more = { a: 1 }) { let speed = 3; this.health -= by; }\n}\n";
    const SNAIL: &str = "import { Foe } from \"./foe\";\n\
        /// It takes its house\n/// along.\nexport class Snail extends Foe {\n  \
        static best = 3;\n  get house() { return 1; }\n  health = 30;\n  says: \"Hm\" | \"Oh\" = \"Hm\";\n  \
        isAsleep = true;\n  opens = null;\n  guards: Snail? = null;\n  title: string?;\n  \
        area = 2 * 3;\n  path = [];\n  facing = Way.left;\n  foe = FOE;\n}\nclass Shell {}\n";

    #[test]
    fn an_object_is_a_class_named_like_its_file_whose_public_fields_can_be_set() {
        let all = of(&[
            ("data/foe.gs", "export const FOE = { health: 3, loot: [1, 2] };"),
            ("objects/foe.gs", FOE),
            ("objects/garden/snail.gs", SNAIL),
            ("objects/slug.gs", "class Slug extends Foe { static sprite = \"snail\"; }"),
            ("objects/sign.gs", "class Sign extends Foe { static sprite = \"sing\"; }"),
            ("objects/helper.gs", "class Helper { speed = 1; }"),
            ("objects/other.gs", "import \"lumen:scene\"; class Foo extends Object {}"),
            ("scripts/patrol.gs", "class Patrol extends Script { speed = 1; }"),
        ]);
        let names: Vec<&str> = all.iter().map(|it| it.name.as_str()).collect();
        assert_eq!(names, ["Sign", "Slug", "Snail"]);
        let [sign, slug, snail] = all.as_slice() else { unreachable!() };
        assert_eq!(snail.about, "It takes its house along.");
        assert_eq!(&SNAIL[snail.at.clone()], "Snail");
        assert_eq!(snail.sprite.as_deref(), Some("sprites/animals/snail.png"));
        assert_eq!(slug.sprite, snail.sprite);
        assert_eq!((&sign.sprite, sign.missing.as_deref()), (&None, Some("sing")));
        assert_eq!(usual(slug), [("health", "3".to_owned()), ("speed", "-1.5".to_owned())]);
        let shown = [
            ("health", "30"),
            ("speed", "-1.5"),
            ("says", "Hm"),
            ("isAsleep", "true"),
            ("opens", ""),
            ("guards", ""),
            ("title", ""),
            ("area", "2 * 3"),
        ];
        assert_eq!(usual(snail), shown.map(|(name, usual)| (name, usual.to_owned())));
        // What is said of a field is also true of it in a class that has it from there.
        assert_eq!(snail.value("health").unwrap().about, "How often it can be hit.");
        assert_eq!(snail.value("speed").unwrap().about, "");
        for (name, sort) in [("opens", "a link to another object"), ("title", "a string")] {
            assert_eq!(snail.value(name).unwrap().usual.sort(), sort);
        }
        assert!(of(&[("objects/foe.gs", "class Foe extends Object { a = 1; }")]).is_empty());
    }

    #[test]
    fn what_has_no_sprite_looks_like_what_it_extends() {
        let goblin = "class Goblin extends Foe {}";
        let all = of(&[("objects/foe.gs", FOE), ("objects/goblin.gs", goblin)]);
        assert_eq!(all[0].sprite.as_deref(), Some("sprites/foe.sprite"));
    }

    #[test]
    fn a_program_with_mistakes_still_has_its_objects() {
        for text in [
            "class Foe extends Object { health = 3 walk( { let",
            "class Foe extends Object { health = 3; ; }; }",
            "let a = ; class Foe extends Object { health = 3 ",
            "class Foe extends Object { walk() { if ( } } class B { a = 1",
            "class Foe extends Object { health: number = 3; static",
        ] {
            let text = format!("import \"lumen:scene\"; {text}");
            let all = of(&[("objects/foe.gs", &text)]);
            assert_eq!(all.len(), 1, "{text}");
            if text.contains("health") {
                assert_eq!(usual(&all[0])[0], ("health", "3".to_owned()), "{text}");
            }
        }
        for text in ["class", "class Foe", "class Foe {", "class Foe { static", "health = {", "}}"]
        {
            let text = format!("import \"lumen:scene\"; {text}");
            assert_eq!(of(&[("objects/foe.gs", &text)]), [], "{text}");
        }
        let round = "import \"lumen:scene\"; class Foe extends Goblin {}";
        let round =
            [("objects/foe.gs", round), ("objects/goblin.gs", "class Goblin extends Foe {}")];
        assert_eq!(of(&round), []);
    }

    #[test]
    fn what_a_map_says_is_held_to_the_objects() {
        let all = of(&[
            ("data/foe.gs", "export const FOE = { health: 3 };"),
            ("objects/foe.gs", FOE),
            ("objects/garden/snail.gs", SNAIL),
        ]);
        let object = |name: &str, kind: &str, values: &[(&str, MapValue)]| MapObject {
            name: name.to_owned(),
            kind: kind.to_owned(),
            at: [8, 16],
            values: values.iter().map(|it| (it.0.to_owned(), it.1.clone())).collect(),
            ..MapObject::default()
        };
        let text = |it: &str| MapValue::Text(it.to_owned());
        let map = |objects| {
            let mut map = Map::new([4, 4], [16, 16]);
            let mut layer = Map::object_layer("Objects");
            *layer.objects_mut().unwrap() = objects;
            map.layers = vec![layer];
            map
        };
        let folder = std::env::temp_dir().join(format!("lumen-objects-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("objects/garden")).unwrap();
        std::fs::write(folder.join("objects/garden/snail.gs"), SNAIL).unwrap();
        let gate = MapValue::Object("gate".to_owned());
        let fine = map(vec![
            object("Anna", "Snail", &[("health", MapValue::Number(9.0)), ("opens", gate)]),
            object("", "Snail", &[("area", text("x")), ("title", text("x"))]),
            object("somewhere", "", &[("anything", text("goes"))]),
        ]);
        assert_eq!(problems(&fine, &folder, &all), [""; 0]);
        let wrong = map(vec![
            object("Anna", "Snial", &[]),
            object("", "Door", &[]),
            object("", "Snail", &[("helth", MapValue::Number(9.0))]),
            object("Ben", "Snail", &[("health", text("many"))]),
            object("Cid", "Snail", &[("opens", text("gate"))]),
        ]);
        assert_eq!(
            problems(&wrong, &folder, &all),
            [
                "`Anna` is a `Snial`, which has no class; did you mean `snail`?",
                "the `Door` at 8, 16 is a `Door`, which has no class; Lumen looks for `door.gs` in \
                 `objects`",
                "the `Snail` at 8, 16 has a value `helth`, but `Snail` doesn't. Did you mean \
                 `health`?",
                "`health` of `Ben` is `many`, but `Snail` wants a number",
                "`opens` of `Cid` is `gate`, but `Snail` wants a link to another object",
            ]
        );
        _ = std::fs::remove_dir_all(folder);
    }
}
