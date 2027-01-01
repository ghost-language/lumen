//! Which classes of a game can stand on a map: its entities. They are read from the programs
//! without running them, also while there is a mistake in one.
//!
//! An entity is a class that says how it looks, or what an object can set about it:
//!
//! ```ghost
//! class Snail extends Foe {
//!   static sprite = "resources/sprites/snail.sprite";
//!   static values = { health: 3, isAsleep: false, guards: null };
//! }
//! ```
//!
//! The kind of an object is the name of the class. Both can be inherited, and a value that is
//! `null` is another object of the map, or none.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;

use ghost_lang::host::nearest;
use ghost_lang::names::Names;
use ghost_lang::scanner::Scanner;
use ghost_lang::source::Sources;
use ghost_lang::token::TokenKind;

use crate::map::{Map, MapObject, MapValue};
use crate::pack;
use crate::sprite::{Image, SpriteFile, from_png};

/// How many names are followed to what they stand for.
const MOST_STEPS: usize = 16;

/// A class that an object of a map can be made of.
#[derive(Clone, Debug, PartialEq)]
pub struct Entity {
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
    /// What an object can set. `None` if the class doesn't say, and anything can be set.
    pub values: Option<Vec<Declared>>,
}

/// A value that an entity has, and that an object can set to another.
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
    /// What only the game can work out, as it is written there.
    Written(String),
}

impl Usual {
    /// As it is shown.
    pub fn text(&self) -> String {
        match self {
            Usual::Is(it) => it.text(),
            Usual::Link => String::new(),
            Usual::Written(it) => it.clone(),
        }
    }

    /// Whether an object can have a value in its place.
    pub fn fits(&self, value: &MapValue) -> bool {
        match (self, value) {
            (Usual::Is(MapValue::Number(_)), MapValue::Number(_))
            | (Usual::Is(MapValue::Is(_)), MapValue::Is(_))
            | (Usual::Is(MapValue::Text(_)), MapValue::Text(_))
            | (Usual::Link, MapValue::Object(_))
            | (Usual::Written(_), _) => true,
            (Usual::Is(_) | Usual::Link, _) => false,
        }
    }

    /// What it takes, as a sentence needs it.
    pub fn sort(&self) -> &'static str {
        match self {
            Usual::Is(MapValue::Number(_)) => "a number",
            Usual::Is(MapValue::Is(_)) => "`true` or `false`",
            Usual::Is(MapValue::Text(_)) => "a string",
            Usual::Is(MapValue::Object(_)) | Usual::Link => "a link to another object",
            Usual::Written(_) => "a value",
        }
    }
}

impl Entity {
    /// What it says of a value.
    pub fn value(&self, name: &str) -> Option<&Declared> {
        self.values.iter().flatten().find(|it| it.name == name)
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
    statics: BTreeMap<String, Written>,
}

struct Token {
    kind: TokenKind,
    at: Range<usize>,
    /// A name, or what a string says.
    words: String,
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
}

fn tokens(program: &str) -> Vec<Token> {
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
        if matches!(simple, Some(Written::Map(_))) && matches!(self.kind(0), Some(Name)) {
            // A `;` is missing, and the next member begins.
            return simple.unwrap_or(Written::Null);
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
        let mut program = Program::default();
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
        use TokenKind::{Class, Equal, Export, Extends, LeftBrace, Name, RightBrace, Semicolon};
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
        let mut statics = BTreeMap::new();
        let mut depth = 0_usize;
        while let Some(kind) = self.kind(0) {
            let is_static = depth == 0 && self.is_word(0, "static");
            match kind {
                LeftBrace => depth += 1,
                RightBrace if depth == 0 => {
                    self.at += 1;
                    break;
                }
                RightBrace => depth -= 1,
                Name if is_static => {
                    let skipped = if self.is_word(1, "readonly") { 2 } else { 1 };
                    let name = self.tokens.get(self.at + skipped).map(|it| it.words.clone());
                    self.at += skipped + 1;
                    // What kind it is can stand between its name and what it is.
                    while !matches!(
                        self.kind(0),
                        None | Some(Equal | Semicolon | LeftBrace | RightBrace)
                    ) {
                        self.at += 1;
                    }
                    if self.take(Equal).is_some() {
                        let value = self.value();
                        statics.extend(name.map(|it| (it, value)));
                    }
                    continue;
                }
                _ => {}
            }
            self.at += 1;
        }
        Some(ClassIs { name, at, about, is_abstract, extends, statics })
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

    /// What a class has under a name, or the one that it extends.
    fn of_class(&self, path: &str, name: &str, field: &str) -> Option<(&str, Written)> {
        let (mut path, mut class) = self.class(path, name)?;
        for _ in 0..MOST_STEPS {
            if let Some(it) = class.statics.get(field) {
                return Some((path, it.clone()));
            }
            // One that extends a class with its own name means that of another program.
            let parent = class.extends.as_ref()?;
            let (next, found) = self.class(path, parent)?;
            if std::ptr::eq(found, class) {
                return None;
            }
            (path, class) = (next, found);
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
            [of, field] => {
                let of_class = self.of_class(path, of, field);
                of_class.map(|(path, it)| (path.to_owned(), it)).or_else(|| {
                    let (path, it) = constant(of)?;
                    let Written::Map(parts) = self.follow(&path, it, steps) else { return None };
                    let part = parts.into_iter().rev().find(|it| it.0.as_deref() == Some(field));
                    Some((path, part?.1))
                })
            }
            _ => None,
        };
        match found {
            Some((path, it)) => self.follow(&path, it, steps),
            None => Written::Other(names.join(".")),
        }
    }

    /// The parts of a map, with those of the ones that are spread into it.
    fn parts(&self, path: &str, value: Written, steps: usize) -> Option<Vec<Declared>> {
        let steps = steps.checked_sub(1)?;
        let Written::Map(parts) = self.follow(path, value, steps) else { return None };
        let mut all: Vec<Declared> = Vec::new();
        let mut add = |it: Declared| match all.iter_mut().find(|other| other.name == it.name) {
            Some(other) => {
                let about = std::mem::take(&mut other.about);
                *other = it;
                if other.about.is_empty() {
                    other.about = about;
                }
            }
            None => all.push(it),
        };
        for (name, value, about) in parts {
            let Some(name) = name else {
                self.parts(path, value, steps).into_iter().flatten().for_each(&mut add);
                continue;
            };
            let usual = match self.follow(path, value, steps) {
                Written::Is(it) => Usual::Is(it),
                Written::Null => Usual::Link,
                Written::Other(it) => Usual::Written(it),
                Written::Map(_) => Usual::Written("{ … }".to_owned()),
                Written::Name(it) => Usual::Written(it.join(".")),
            };
            add(Declared { name, usual, about });
        }
        Some(all)
    }
}

/// The entities of a game, whose programs are there by their paths, in the order of their names.
pub fn entities(programs: &BTreeMap<String, String>) -> Vec<Entity> {
    let read = |text| Reading { text, tokens: tokens(text), at: 0 }.program();
    // Most programs of a game have no class that stands on a map, but any can have a constant.
    let known = Known(programs.iter().map(|(path, text)| (path.as_str(), read(text))).collect());
    let mut all = Vec::new();
    for (path, program) in &known.0 {
        for class in program.classes.iter().filter(|it| !it.is_abstract) {
            let field = |field| known.of_class(path, &class.name, field);
            let (sprite, values) = (field("sprite"), field("values"));
            let sprite = sprite.map(|(path, it)| known.follow(path, it, MOST_STEPS));
            let values = values.map(|(path, it)| known.parts(path, it, MOST_STEPS));
            let is_one = matches!(
                sprite,
                Some(Written::Null | Written::Is(MapValue::Text(_)) | Written::Other(_))
            ) || matches!(values, Some(Some(_)));
            if !is_one || all.iter().any(|it: &Entity| it.name == class.name) {
                continue;
            }
            all.push(Entity {
                name: class.name.clone(),
                path: (*path).to_owned(),
                at: class.at.clone(),
                about: class.about.clone(),
                sprite: match sprite {
                    Some(Written::Is(MapValue::Text(it))) if !it.is_empty() => Some(it),
                    _ => None,
                },
                values: values.flatten(),
            });
        }
    }
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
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

/// What the objects of a map say that the entities of the game don't know. A kind that isn't one
/// is fine if the code names it somewhere, and a game without entities says nothing of its kinds.
pub fn problems(
    map: &Map,
    entities: &[Entity],
    programs: &BTreeMap<String, String>,
) -> Vec<String> {
    let mut found = Vec::new();
    if entities.is_empty() {
        return found;
    }
    let mut words: Option<BTreeSet<String>> = None;
    for it in map.layers.iter().flat_map(|it| it.objects()) {
        let Some(entity) = entities.iter().find(|entity| entity.name == it.kind) else {
            let words = words.get_or_insert_with(|| {
                programs.values().flat_map(|it| tokens(it)).map(|it| it.words).collect()
            });
            if !it.kind.is_empty() && !words.contains(&it.kind) {
                let more = did_you_mean(&it.kind, entities.iter().map(|it| it.name.as_str()));
                found.push(format!(
                    "{} has the kind `{}`, but there is no such entity{more}",
                    called(it),
                    it.kind
                ));
            }
            continue;
        };
        let Some(values) = &entity.values else { continue };
        for (name, value) in &it.values {
            let Some(declared) = entity.value(name) else {
                let more = did_you_mean(name, values.iter().map(|it| it.name.as_str()));
                found.push(format!(
                    "{} has a value `{name}`, but `{}` doesn't{more}",
                    called(it),
                    entity.name
                ));
                continue;
            };
            if !declared.usual.fits(value) {
                found.push(format!(
                    "`{name}` of {} is `{}`, but `{}` wants {}",
                    called(it),
                    value.text(),
                    entity.name,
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

    fn usual(entity: &Entity) -> Vec<(&str, String)> {
        entity.values.iter().flatten().map(|it| (it.name.as_str(), it.usual.text())).collect()
    }

    const FOES: &str = "import { FOE } from \"data/foe\";\n\
        // Whoever bites.\nexport abstract class Foe extends Entity {\n  \
        static values = {\n    // How often it can be hit.\n    health: FOE.health, // in hearts\n    \
        speed: -1.5,\n  };\n}\n\n\
        /// It takes its house\n/// along.\nexport class Snail extends Foe {\n  \
        static sprite: string = \"resources/snail.sprite\";\n  \
        hurt(by) { let values = { a: 1 }; this.health -= by; }\n}\n\
        class Boss extends Snail {\n  \
        static readonly values = { ...Foe.values, health: 30, says: \"Hm\", isAsleep: true, \
        opens: null, at: 2 * 3, FOE };\n}\n";

    #[test]
    fn classes_are_entities_if_they_say_how_they_look_or_what_can_be_set() {
        let entities = entities(&game(&[
            ("data/foe.gs", "export const FOE = { health: 3, loot: [1, 2] };"),
            ("entities/foes.gs", FOES),
            ("main.gs", "class Camera { static best = 1; static make() { return {}; } x = 0; }"),
            ("sign.gs", "class Sign { static sprite = null; }"),
        ]));
        let names: Vec<&str> = entities.iter().map(|it| it.name.as_str()).collect();
        assert_eq!(names, ["Boss", "Sign", "Snail"]);
        let [boss, sign, snail] = entities.as_slice() else { unreachable!() };
        assert_eq!(snail.about, "It takes its house along.");
        assert_eq!(&FOES[snail.at.clone()], "Snail");
        assert_eq!(snail.sprite.as_deref(), Some("resources/snail.sprite"));
        assert_eq!(usual(snail), [("health", "3".to_owned()), ("speed", "-1.5".to_owned())]);
        let about = |it: &Entity, name| it.value(name).unwrap().about.clone();
        assert_eq!(about(snail, "health"), "How often it can be hit.");
        assert_eq!(about(snail, "speed"), "");
        // What a class inherits is its own.
        assert_eq!((&boss.sprite, boss.path.as_str()), (&snail.sprite, "entities/foes.gs"));
        let shown = [
            ("health", "30"),
            ("speed", "-1.5"),
            ("says", "Hm"),
            ("isAsleep", "true"),
            ("opens", ""),
            ("at", "2 * 3"),
            ("FOE", "{ … }"),
        ];
        assert_eq!(usual(boss), shown.map(|(name, usual)| (name, usual.to_owned())));
        assert_eq!(about(boss, "health"), "How often it can be hit.");
        assert_eq!(boss.value("opens").unwrap().usual, Usual::Link);
        assert_eq!((&sign.sprite, &sign.values), (&None, &None));
    }

    #[test]
    fn a_program_with_mistakes_still_has_its_entities() {
        for text in [
            "class Foe { static values = { health: 3 } walk( { let",
            "class Foe { static values = { health: 3, ; }; }",
            "let a = ; class Foe { static values = { health: 3 ",
            "class Foe extends Foe { static values = { ...Foe.values, health: 3 }; }",
            "class Foe extends Gone { static values = { health: 3 }; static",
        ] {
            let all = entities(&game(&[("main.gs", text)]));
            assert_eq!(all.len(), 1, "{text}");
            assert_eq!(usual(&all[0])[0], ("health", "3".to_owned()), "{text}");
        }
        for text in ["class", "class A", "class A {", "class A { static", "static values = {", "}}"]
        {
            assert_eq!(entities(&game(&[("main.gs", text)])), [], "{text}");
        }
        let round = "const A = B; const B = A; class C extends D { static values = A; } \
            class D extends C {}";
        assert_eq!(entities(&game(&[("main.gs", round)])), []);
    }

    #[test]
    fn what_a_map_says_is_held_to_the_entities() {
        let programs = game(&[
            ("data/foe.gs", "export const FOE = { health: 3 };"),
            ("foes.gs", FOES),
            ("main.gs", "for (let it in town.getObjects(\"door\")) {}"),
        ]);
        let all = entities(&programs);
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
        let fine = map(vec![
            object("Anna", "Snail", &[("health", MapValue::Number(9.0))]),
            object(
                "",
                "Boss",
                &[("opens", MapValue::Object("gate".to_owned())), ("at", text("x"))],
            ),
            object("gate", "door", &[("anything", text("goes"))]),
            object("somewhere", "", &[]),
        ]);
        assert_eq!(problems(&fine, &all, &programs), [""; 0]);
        let wrong = map(vec![
            object("Anna", "Snial", &[]),
            object("", "snail", &[]),
            object("", "Snail", &[("helth", MapValue::Number(9.0))]),
            object("Ben", "Snail", &[("health", text("many"))]),
            object("Cid", "Boss", &[("opens", text("gate"))]),
        ]);
        assert_eq!(
            problems(&wrong, &all, &programs),
            [
                "`Anna` has the kind `Snial`, but there is no such entity. Did you mean `Snail`?",
                "the `snail` at 8, 16 has the kind `snail`, but there is no such entity. Did you \
                 mean `Snail`?",
                "the `Snail` at 8, 16 has a value `helth`, but `Snail` doesn't. Did you mean \
                 `health`?",
                "`health` of `Ben` is `many`, but `Snail` wants a number",
                "`opens` of `Cid` is `gate`, but `Boss` wants a link to another object",
            ]
        );
        assert_eq!(problems(&wrong, &[], &programs), [""; 0]);
    }
}
