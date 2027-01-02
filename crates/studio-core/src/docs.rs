//! The documentation: which pages there are, what each one says, what is found in them, and
//! where a name that one of them mentions leads.
//!
//! The pages are the Markdown files in `docs` of Ghost, Lumen and this program. How they are
//! written is told in [`ghost_lang::reference`].

use std::collections::HashMap;
use std::sync::Arc;

use ghost_lang::reference::{Page, Part};

use crate::code::{Meaning, Sort, fit};
use crate::game_docs::{self, Made, Written};

/// What a page is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    /// Where somebody begins.
    Start,
    /// What `lumen:` has.
    LumenModules,
    /// The classes and functions of the game that is open.
    Game,
    /// The classes in its modules.
    LumenClasses,
    /// The language, one thing after the other.
    Ghost,
    /// What `ghost:` has.
    GhostModules,
    /// What strings, lists and everything else can do.
    GhostValues,
    /// How to use this program.
    Editor,
}

impl Shelf {
    /// Every one, in the order they are listed.
    pub const ALL: [Shelf; 8] = [
        Shelf::Start,
        Shelf::LumenModules,
        Shelf::LumenClasses,
        Shelf::Game,
        Shelf::Editor,
        Shelf::Ghost,
        Shelf::GhostModules,
        Shelf::GhostValues,
    ];

    /// What it is called.
    pub fn title(self) -> &'static str {
        match self {
            Shelf::Start => "Getting Started",
            Shelf::Game => "This Game",
            Shelf::LumenModules => "Lumen Modules",
            Shelf::LumenClasses => "Lumen Classes",
            Shelf::Ghost => "Ghost Language",
            Shelf::GhostModules => "Ghost Modules",
            Shelf::GhostValues => "Ghost Values",
            Shelf::Editor => "Editor",
        }
    }

    /// What one of its pages is.
    pub fn one(self) -> &'static str {
        match self {
            Shelf::Start => "Guide",
            Shelf::Game => "This Game",
            Shelf::LumenModules => "Lumen module",
            Shelf::LumenClasses => "Lumen class",
            Shelf::Ghost => "Ghost Language",
            Shelf::GhostModules => "Ghost module",
            Shelf::GhostValues => "Ghost value",
            Shelf::Editor => "Editor",
        }
    }

    /// Whether its pages list what something has, and aren't read from the start to the end.
    pub fn is_reference(self) -> bool {
        !matches!(self, Shelf::Start | Shelf::Ghost | Shelf::Editor)
    }
}

/// A page of the documentation.
#[derive(Clone, Debug)]
pub struct Doc {
    /// What it is known by, such as `lumen/reference/modules/canvas.md`.
    pub key: String,
    /// What it is about.
    pub shelf: Shelf,
    /// What it says, taken apart.
    pub page: Page,
    /// All of it, as it was written.
    pub text: Arc<str>,
    /// Where that is made, if it is in a game.
    pub made: Option<Made>,
}

impl Doc {
    /// What it says before its first heading, without its title and its first paragraph.
    pub fn lead(&self) -> &str {
        let end = self.page.parts.first().map_or(self.text.len(), |it| it.at);
        let text = self.text[..end].split_once('\n').map_or("", |it| it.1).trim_start();
        // The first paragraph is the brief, which has a look of its own.
        let is_brief = !self.page.brief.is_empty();
        if is_brief { text.split_once("\n\n").map_or("", |it| it.1).trim() } else { text.trim() }
    }

    /// What it says under one of its headings.
    pub fn under(&self, part: usize) -> &str {
        let from = self.page.parts[part].at;
        let to = self.page.parts.get(part + 1).map_or(self.text.len(), |it| it.at);
        self.text[from..to].split_once('\n').map_or("", |it| it.1).trim()
    }

    /// Whether nothing is said of a member but how it is declared. Those that come with Lumen
    /// always have something, and what somebody writes often doesn't.
    pub fn is_bare(&self, part: usize) -> bool {
        self.made.is_some() && self.page.parts[part].name.is_some() && self.under(part).is_empty()
    }

    /// What it says first, or what it has if that is nothing.
    pub fn brief(&self) -> String {
        if !self.page.brief.is_empty() {
            return self.page.brief.clone();
        }
        let names: Vec<&str> = self.page.parts.iter().filter_map(|it| it.name.as_deref()).collect();
        names.join(", ")
    }

    /// Whether one of its headings is about what comes after it too, and not one of several under
    /// another.
    pub fn is_wide(&self, part: usize) -> bool {
        self.text[self.page.parts[part].at..].starts_with("## ")
    }

    /// The number of the part about a member.
    pub fn part(&self, name: &str) -> Option<usize> {
        self.page.parts.iter().position(|it| it.name.as_deref() == Some(name))
    }

    /// What its members are written after: `canvas` for `lumen:canvas`.
    pub fn short(&self) -> &str {
        self.page.title.rsplit(':').next().unwrap_or_default()
    }

    /// How a member is written where it is used, such as `canvas.push`.
    pub fn whole(&self, part: &Part) -> String {
        match part.name.as_deref() {
            Some("new") => format!("new {}", self.page.title),
            // What is in a file is used without it.
            Some(name) if self.made.as_ref().is_some_and(|it| it.sort == Sort::File) => {
                name.to_owned()
            }
            Some(name) if self.shelf.is_reference() && self.page.title != ALWAYS => {
                format!("{}.{name}", self.short())
            }
            Some(name) => name.to_owned(),
            None => part.written.clone(),
        }
    }
}

/// The page about what needs no import.
const ALWAYS: &str = "Global";

/// Something that was found: a page, or one of its parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    /// The number of the page.
    pub doc: usize,
    /// The number of the part.
    pub part: Option<usize>,
}

/// All pages.
#[derive(Debug, Default)]
pub struct Docs {
    /// Every one, shelf by shelf.
    pub all: Vec<Arc<Doc>>,
    /// The pages by their titles.
    titles: HashMap<String, usize>,
    /// Members that only one page has.
    alone: HashMap<String, Spot>,
}

impl Docs {
    /// Takes pages apart. Each has its key, its shelf and its text.
    pub fn new<T: AsRef<str>>(pages: impl IntoIterator<Item = (String, Shelf, T)>) -> Docs {
        let read = |(key, shelf, text): (String, Shelf, T)| {
            let text = text.as_ref();
            let page = Page::read(&key, text);
            Arc::new(Doc { key, shelf, page, text: text.into(), made: None })
        };
        let mut all: Vec<Arc<Doc>> = pages.into_iter().map(read).collect();
        all.sort_by_key(|it| Shelf::ALL.iter().position(|shelf| *shelf == it.shelf));
        Docs::of(all)
    }

    /// The same with other pages about a game.
    pub fn with_game(&self, pages: Vec<Written>) -> Docs {
        let mut all: Vec<Arc<Doc>> =
            self.all.iter().filter(|it| it.shelf != Shelf::Game).cloned().collect();
        let mut own: Vec<Arc<Doc>> = Vec::new();
        for Written { key, text, made } in pages {
            let was = self.find(&key).map(|it| &self.all[it]);
            if let Some(was) = was.filter(|it| *it.text == *text && it.made.as_ref() == Some(&made))
            {
                own.push(Arc::clone(was));
                continue;
            }
            let page = Page::read(&key, &text);
            let (text, made) = (text.into(), Some(made));
            own.push(Arc::new(Doc { key, shelf: Shelf::Game, page, text, made }));
        }
        // Classes by their names, and then the files.
        own.sort_by_key(|it| (it.page.title.contains('.'), it.page.title.to_lowercase()));
        all.extend(own);
        Docs::of(all)
    }

    fn of(all: Vec<Arc<Doc>>) -> Docs {
        let mut docs = Docs { all, ..Docs::default() };
        let mut members: HashMap<String, Vec<Spot>> = HashMap::new();
        for (doc, it) in docs.all.iter().enumerate() {
            // What comes with Lumen has its name first, as the others are after it.
            docs.titles.entry(it.page.title.clone()).or_insert(doc);
            if it.shelf == Shelf::Game {
                continue;
            }
            for (part, about) in it.page.parts.iter().enumerate() {
                let spots = members.entry(about.name.clone().unwrap_or_default()).or_default();
                spots.push(Spot { doc, part: Some(part) });
            }
        }
        members.remove("");
        members.remove("new");
        let alone = members.into_iter().filter(|(_, spots)| spots.len() == 1);
        docs.alone = alone.map(|(name, spots)| (name, spots[0])).collect();
        docs
    }

    /// The pages of a shelf, with their numbers.
    pub fn on(&self, shelf: Shelf) -> impl Iterator<Item = (usize, &Arc<Doc>)> {
        self.all.iter().enumerate().filter(move |(_, it)| it.shelf == shelf)
    }

    /// The pages before and after one on its shelf.
    pub fn beside(&self, doc: usize) -> [Option<usize>; 2] {
        let is_same =
            |it: &usize| self.all.get(*it).is_some_and(|it| it.shelf == self.all[doc].shelf);
        [doc.checked_sub(1).filter(is_same), Some(doc + 1).filter(is_same)]
    }

    /// The number of the page with a key.
    pub fn find(&self, key: &str) -> Option<usize> {
        self.all.iter().position(|it| it.key == key)
    }

    fn page_called(&self, title: &str) -> Option<usize> {
        self.titles.get(title).copied()
    }

    /// The page about something that a program uses, if there is one.
    pub fn about(&self, meaning: &Meaning) -> Option<Spot> {
        if let Some((path, _)) = &meaning.at {
            return self.about_own(path, meaning);
        }
        let whole = |doc| Spot { doc, part: None };
        let member = |of: &str| {
            let doc = self.page_called(of)?;
            Some(Spot { doc, part: self.all[doc].part(&meaning.name) })
        };
        match meaning.sort {
            Sort::Module => {
                let written = self.page_called(&meaning.written);
                written.or_else(|| self.page_called(&meaning.name)).map(whole)
            }
            Sort::Class => self.page_called(&meaning.name).map(whole),
            _ if meaning.of.is_empty() => member(ALWAYS).filter(|it| it.part.is_some()),
            _ => member(&meaning.of),
        }
    }

    /// The page about something that a game makes.
    fn about_own(&self, path: &str, meaning: &Meaning) -> Option<Spot> {
        let page = |name: Option<&str>| self.find(&game_docs::key(path, name));
        if meaning.sort == Sort::File {
            return page(None).map(|doc| Spot { doc, part: None });
        }
        let of = Some(meaning.of.as_str()).filter(|it| !it.is_empty());
        if of.is_none()
            && let Some(doc) = page(Some(&meaning.name))
        {
            return Some(Spot { doc, part: None });
        }
        let doc = page(of)?;
        let name = if meaning.name == "constructor" { "new" } else { &meaning.name };
        Some(Spot { doc, part: Some(self.all[doc].part(name)?) })
    }

    /// The page about what a name holds, such as that of `Sprite` for a variable with one, and what
    /// that is called.
    pub fn about_held(&self, meaning: &Meaning) -> Option<(&str, Spot)> {
        // It may be null as well, and a list is said with what is in it.
        let holds = meaning.holds.split(['?', '<', '|', ' ', '(']).next().unwrap_or_default();
        let doc = self.page_called(holds).filter(|_| holds != meaning.name)?;
        Some((&self.all[doc].page.title, Spot { doc, part: None }))
    }

    /// Where a name in the text of a page leads, such as `canvas.push()` or `Image`. In the page
    /// about something, its own members can stand alone.
    pub fn named(&self, from: &Doc, words: &str) -> Option<Spot> {
        let name = words.split('(').next().unwrap_or_default();
        let is_name = |it: &str| {
            !it.is_empty() && it.chars().all(|it| it.is_alphanumeric() || it == '_' || it == ':')
        };
        if let Some((of, name)) = name.split_once('.') {
            if !is_name(of) || !is_name(name) {
                return None;
            }
            let schemes = ["lumen:", "ghost:", ""].map(|it| format!("{it}{of}"));
            return schemes.iter().find_map(|title| {
                let doc = self.page_called(title)?;
                Some(Spot { doc, part: Some(self.all[doc].part(name)?) })
            });
        }
        if !is_name(name) {
            return None;
        }
        // A word alone is a page, and one with brackets a function.
        if name.len() == words.len() {
            let doc = self.page_called(name).filter(|it| self.all[*it].shelf.is_reference())?;
            return (self.all[doc].key != from.key).then_some(Spot { doc, part: None });
        }
        let own = from.part(name).zip(self.find(&from.key));
        own.map(|(part, doc)| Spot { doc, part: Some(part) })
            .or_else(|| self.alone.get(name).copied())
    }

    /// How a link to a place is written.
    pub fn link(&self, Spot { doc, part }: Spot) -> String {
        let key = &self.all[doc].key;
        part.map_or_else(|| format!("{PLACE}{key}"), |part| format!("{PLACE}{key}#{part}"))
    }

    /// Where a link leads: to a page here, or to another one of the same documentation.
    pub fn follow(&self, from: &str, link: &str) -> Option<Spot> {
        if let Some(link) = link.strip_prefix(PLACE) {
            let (key, part) = link.split_once('#').unwrap_or((link, ""));
            return Some(Spot { doc: self.find(key)?, part: part.parse().ok() });
        }
        let link = link.split('#').next()?;
        let mut path: Vec<&str> = from.rsplit_once('/').map_or("", |it| it.0).split('/').collect();
        for step in link.split('/') {
            match step {
                "" | "." => {}
                ".." => _ = path.pop(),
                step => path.push(step),
            }
        }
        let path = path.join("/");
        // Those about the app and those about the engine are in one folder where they are written.
        let beside = || self.find(&format!("lumen/{}", path.strip_prefix("editor/")?));
        Some(Spot { doc: self.find(&path).or_else(beside)?, part: None })
    }

    /// What fits some words, the best first: pages and what is in them by their names, and then
    /// those whose text has every one of the words.
    pub fn search(&self, words: &str) -> Vec<Spot> {
        let words = words.trim().trim_end_matches("()");
        if words.is_empty() {
            return (0..self.all.len()).map(|doc| Spot { doc, part: None }).collect();
        }
        let lower = words.to_lowercase();
        let all_of = |text: &str| {
            let text = text.to_lowercase();
            lower.split_whitespace().all(|word| text.contains(word))
        };
        let mut found: Vec<(u32, Spot)> = Vec::new();
        for (at, doc) in self.all.iter().enumerate() {
            let title = &doc.page.title;
            let names = [fit(words, title), fit(words, doc.short())];
            let name = names.into_iter().flatten().map(|it| it.0).min().filter(|it| *it < 200);
            let said = || (all_of(&doc.page.brief) || all_of(title)).then_some(400);
            if let Some(rank) = name.or_else(said) {
                found.push((rank, Spot { doc: at, part: None }));
            }
            for (part, about) in doc.page.parts.iter().enumerate() {
                let spot = Spot { doc: at, part: Some(part) };
                let name = about.name.as_ref().and_then(|name| {
                    let whole = words.contains(['.', ' ']).then(|| doc.whole(about));
                    let rank = fit(words, whole.as_ref().unwrap_or(name))?.0;
                    // A page comes before what is called the same in another.
                    (rank < 200).then_some(rank + 5 + (name.len() as u32).min(40))
                });
                let heading = || {
                    let is_it = about.name.is_none() && all_of(&about.written);
                    is_it.then_some(300)
                };
                let said = || all_of(&format!("{} {}", about.written, about.about)).then_some(500);
                if let Some(rank) = name.or_else(heading).or_else(said) {
                    found.push((rank, spot));
                }
            }
        }
        found.sort_by_key(|it| it.0);
        found.into_iter().map(|it| it.1).collect()
    }
}

/// What a link to a page begins with, and the path of one that is open.
pub const PLACE: &str = "docs:";

#[cfg(test)]
mod tests {
    use super::*;

    const CANVAS: &str = "# lumen:canvas\n\nWhat is\ndrawn.\n\nUse `Image` and `push()`, or \
        `math.sin()`.\n\n```ghost\nlet a = `Image`;\n```\n\n## Moving\n\nIt adds up.\n\n### \
        `push(what = \"all\")`\n\nRemembers it, until `canvas.pop()`.\n\n### `pop()`\n\nGoes \
        back.\n";
    const IMAGE: &str = "# Image\n\nA picture.\n\n### `new Image(path: string)`\n\nLoads \
        one.\n\n### `getWidth(): number`\n\nHow wide it is.\n";

    fn docs() -> Docs {
        Docs::new([
            ("lumen/classes/image.md".to_owned(), Shelf::LumenClasses, IMAGE),
            ("lumen/modules/canvas.md".to_owned(), Shelf::LumenModules, CANVAS),
            ("lumen/guides/a.md".to_owned(), Shelf::Start, "# Your first game\n\nBegin here."),
        ])
    }

    #[test]
    fn a_page_is_taken_apart() {
        let docs = docs();
        let canvas = &docs.all[docs.find("lumen/modules/canvas.md").unwrap()];
        assert_eq!(canvas.page.brief, "What is drawn.");
        assert!(canvas.lead().starts_with("Use `Image`"), "{}", canvas.lead());
        assert_eq!(canvas.under(0), "It adds up.");
        assert_eq!(canvas.under(canvas.part("pop").unwrap()), "Goes back.");
        assert_eq!(canvas.whole(&canvas.page.parts[1]), "canvas.push");
        assert_eq!(docs.all[0].lead(), "");
    }

    #[test]
    fn names_lead_to_their_pages() {
        let docs = docs();
        let canvas = &docs.all[1];
        let link = |words| docs.named(canvas, words).map(|it| docs.link(it));
        assert_eq!(link("Image").as_deref(), Some("docs:lumen/classes/image.md"));
        assert_eq!(link("push()").as_deref(), Some("docs:lumen/modules/canvas.md#1"));
        assert_eq!(link("canvas.pop()").as_deref(), Some("docs:lumen/modules/canvas.md#2"));
        for other in ["math.sin()", "lumen:canvas", "push", "a b", "1.5", "getWidth"] {
            assert_eq!(link(other), None, "{other}");
        }
        let spot = |doc, part| Some(Spot { doc, part });
        assert_eq!(docs.follow("", "docs:lumen/modules/canvas.md#1"), spot(1, Some(1)));
        assert_eq!(docs.follow("lumen/guides/a.md", "../modules/canvas.md"), spot(1, None));
        assert_eq!(docs.follow("lumen/guides/a.md", "b.md"), None);
        let meaning = |sort, name: &str, of: &str| Meaning {
            sort,
            name: name.to_owned(),
            of: of.to_owned(),
            ..Meaning::default()
        };
        assert_eq!(docs.about(&meaning(Sort::Function, "pop", "lumen:canvas")), spot(1, Some(2)));
        assert_eq!(docs.about(&meaning(Sort::Class, "Image", "lumen:image")), spot(2, None));
    }

    #[test]
    fn searching_puts_names_before_words() {
        let docs = docs();
        let found = |words: &str| {
            let name = |it: &Spot| {
                let doc = &docs.all[it.doc];
                it.part.map_or(doc.page.title.clone(), |part| doc.whole(&doc.page.parts[part]))
            };
            docs.search(words).iter().map(name).collect::<Vec<_>>()
        };
        assert_eq!(found("push")[0], "canvas.push");
        assert_eq!(found("canvas.po")[0], "canvas.pop");
        assert_eq!(found("image")[0], "Image");
        assert_eq!(found("how wide"), ["Image.getWidth"]);
        assert_eq!(found("first game"), ["Your first game"]);
        assert_eq!(found("").len(), 3);
        assert!(found("xyzzy").is_empty());
    }
}
