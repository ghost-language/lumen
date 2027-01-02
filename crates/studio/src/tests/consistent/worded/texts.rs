//! Every text of ours, and what kind of text it is: a name, a setting, a sentence. The source says who a text is given to,
//! and the scenes say what it is drawn as.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::OnceLock;

use super::super::drawn;
use super::source::{self, Literal};

/// What a text is, as the guide tells them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A command, a button, a tool, a tab, a panel, a choice, or what a dialog makes: Title Case, and no full stop.
    Name,
    /// What *Undo* undoes: a name as well.
    Step,
    /// A setting, the label of a field, a heading: sentence case, and no full stop.
    Label,
    /// A line that explains: a sentence.
    Line,
    /// Why something can't be done, as code says it.
    Why,
}

/// Who takes which text: what is called, which argument, or which field of it, and the kind. Each one has to be there, so
/// that none goes on being asked for after it was renamed.
const TAKERS: &[(&str, &str, Kind)] = &[
    ("Button::new", "0", Kind::Name),
    ("MenuItem::new", "0", Kind::Name),
    ("Line::More", "0", Kind::Name),
    ("Dialog::new", "1", Kind::Name),
    ("Making", "title", Kind::Name),
    ("FileDialogOptions", "title", Kind::Name),
    ("ask_for_folder", "0", Kind::Name),
    ("ask_for_image", "0", Kind::Name),
    ("hero", "2", Kind::Name),
    ("icon_button", "2", Kind::Name),
    ("small", "2", Kind::Name),
    ("small", "3", Kind::Name),
    ("either", "1", Kind::Name),
    ("either", "2", Kind::Name),
    ("adds", "2", Kind::Name),
    ("mode", "0", Kind::Name),
    ("to", "0", Kind::Name),
    ("Page", "0", Kind::Name),
    ("Preset", "name", Kind::Name),
    ("Preset", "group", Kind::Name),
    ("edit", "0", Kind::Step),
    ("edit_layer", "0", Kind::Step),
    ("change_notes", "0", Kind::Step),
    ("change_song", "0", Kind::Step),
    ("change_patch", "0", Kind::Step),
    ("keep", "0", Kind::Step),
    ("transform", "0", Kind::Step),
    ("pull", "0", Kind::Step),
    ("change", "1", Kind::Step),
    ("note_made", "1", Kind::Step),
    ("note_moved", "1", Kind::Step),
    ("begin", "0", Kind::Step),
    ("setting", "0", Kind::Label),
    ("one", "0", Kind::Label),
    ("switch", "1", Kind::Label),
    ("part", "0", Kind::Label),
    ("Number", "name", Kind::Label),
    ("Value", "name", Kind::Label),
    ("measure", "1", Kind::Label),
    ("section", "1", Kind::Label),
    ("field", "3", Kind::Label),
    ("build", "1", Kind::Label),
    ("turn", "1", Kind::Label),
    ("setting", "1", Kind::Line),
    ("one", "1", Kind::Line),
    ("hero", "3", Kind::Line),
    ("Making", "about", Kind::Line),
    ("nothing", "0", Kind::Line),
    ("empty", "2", Kind::Line),
    ("Err", "0", Kind::Why),
    ("map_err", "0", Kind::Why),
    ("ok_or", "0", Kind::Why),
];

/// What takes texts that nobody reads: keys, roles, files, and what a model or a terminal is told.
const NOT_READ: &[&str] = &[
    "key",
    "role",
    "expect",
    "assert!",
    "eprintln!",
    "println!",
    "write!",
    "writeln!",
    "include_str!",
    "include_bytes!",
    "env!",
    "env::var_os",
    "env::var",
    "cfg!",
    "join",
    "ends_with",
    "starts_with",
    "strip_prefix",
    "strip_suffix",
    "trim_start_matches",
    "trim_end_matches",
    "push_str",
    "contains",
    "find",
    "split",
    "split_once",
    "focus_when_shown",
    "scroll_into_view_in",
    "layout_size_in",
    "Message::user",
    "Dialog::new#0",
    "Menu::new",
    "Popover::new",
    "SegmentedControl::new",
    "Slider::new",
    "Dial::new#0",
];

/// What is pressed and is no name, but a sentence: what is sent as it stands, and what a step of the chat did.
const NO_NAMES: &[(&str, &str)] =
    &[("view/panels/chat/talk.rs", "beginning"), ("chatting/blocks.rs", "")];

/// What is no text of the app itself: what a search finds something by, what a picture of the app has in it, and the names
/// that the code of an older game has.
fn is_apart(it: &Literal) -> bool {
    let is_item = |name: &str| it.item == name;
    is_item("known_as")
        || it.file == "view/settings.rs" && is_item("words")
        || is_item("SCENES")
        || is_item("SINCE_BETA")
        || it.item.starts_with("sample")
        || ["chatting/sample.rs", "chatting/context.rs", "song/demo.rs", "main.rs", "icons.rs"]
            .contains(&&*it.file)
}

/// A text of ours, once for each place it is written at.
pub struct Text {
    pub words: String,
    pub place: String,
    pub kinds: BTreeSet<Kind>,
    /// The scenes it is seen in, or only the source.
    pub scenes: BTreeSet<&'static str>,
}

pub fn kind_of(it: &Literal) -> Option<Kind> {
    let taker = it.taker()?;
    // What the page of builds has beside a system that can't be built for: a line without an end, as beside the others.
    if it.item == "player_for" {
        return None;
    }
    let is_it = |of: &&(&str, &str, Kind)| {
        of.0 == taker.to
            && (of.1 == taker.field || taker.field.is_empty() && of.1 == taker.at.to_string())
    };
    TAKERS.iter().find(is_it).map(|it| it.2)
}

fn is_read(it: &Literal) -> bool {
    let taker = it.taker();
    let is_told = |name: &&str| match name.split_once('#') {
        Some((name, at)) => taker.is_some_and(|it| it.to == name && it.at.to_string() == at),
        None => taker.is_some_and(|it| it.to == **name),
    };
    // A key for a thing, such as `new-layer` or `color {at}`, has no capital and no end. Neither has why something can't be
    // done, but that is given to what makes a mistake.
    let has_capital = it.words.starts_with(|it: char| it.is_uppercase() || "{`".contains(it));
    let has_look = has_capital
        || it.words.ends_with(['.', '…'])
        || it.words.contains(' ') && kind_of(it).is_some();
    let is_text = it.words.contains(char::is_alphabetic) && (has_look || is_why(&it.words));
    is_text && !it.is_compared && !is_apart(it) && !NOT_READ.iter().any(is_told)
}

/// Whether it says what is wrong: "can't …", "no game is open", "`x` already exists".
fn is_why(words: &str) -> bool {
    words.starts_with("can't ")
        || words.contains(' ')
            && words
                .split(' ')
                .any(|it| ["is", "isn't", "has", "exists", "are", "aren't"].contains(&it))
}

/// The two folders whose words are read: the app, and what it is made of.
pub fn folders() -> [(&'static str, &'static Path); 2] {
    [
        ("", Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))),
        ("studio-core/", Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../studio-core/src"))),
    ]
}

/// Every text between quotes in both, but for the tests.
pub fn literals() -> &'static [Literal] {
    static ALL: OnceLock<Vec<Literal>> = OnceLock::new();
    ALL.get_or_init(|| {
        let of = |(name, folder): (&str, &Path)| {
            let files = source::files(folder).into_iter();
            let files =
                files.filter(|it| !it.0.starts_with("tests") && !it.0.ends_with("tests.rs"));
            files
                .flat_map(|(file, code)| source::literals(&format!("{name}{file}"), &code))
                .collect::<Vec<_>>()
        };
        folders().into_iter().flat_map(of).collect()
    })
}

/// Every text of ours that somebody reads.
pub fn texts() -> &'static [Text] {
    static ALL: OnceLock<Vec<Text>> = OnceLock::new();
    ALL.get_or_init(|| {
        let seen = names_drawn();
        let mut all: BTreeMap<(String, String), Text> = BTreeMap::new();
        for it in literals().iter().filter(|it| is_read(it)) {
            let place = it.place();
            let text = all.entry((place.clone(), it.words.clone())).or_insert_with(|| Text {
                words: it.words.clone(),
                place,
                kinds: BTreeSet::new(),
                scenes: BTreeSet::new(),
            });
            text.kinds.extend(kind_of(it));
            let is_name = !NO_NAMES
                .iter()
                .any(|(file, item)| it.file == *file && (item.is_empty() || it.item == *item));
            if let Some(scenes) = seen.get(it.words.as_str()).filter(|_| is_name) {
                text.kinds.insert(Kind::Name);
                text.scenes.extend(scenes);
            }
        }
        all.into_values().collect()
    })
}

/// What is pressed and says its name.
pub const PRESSED: [&str; 7] =
    ["button", "tab", "radio", "option", "menuitem", "menuitemradio", "menuitemcheckbox"];

/// Every text that is drawn as the name of something that is pressed, with the scenes that have it. What a game or a
/// person has named is among them, and is told apart by not being in the source.
fn names_drawn() -> BTreeMap<&'static str, BTreeSet<&'static str>> {
    let mut all: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for it in drawn() {
        let mut inside: Option<(&str, bool)> = None;
        for part in &it.all {
            if inside.is_some_and(|(path, _)| !part.path.starts_with(path)) {
                inside = None;
            }
            if PRESSED.contains(&part.role) {
                inside = Some((&part.path, false));
            }
            // The first text in it is its name. What comes after that says more about it.
            if let (Some((_, has_name)), Some(text)) = (&mut inside, &part.text)
                && !std::mem::replace(has_name, true)
            {
                all.entry(text).or_default().insert(it.scene);
            }
        }
    }
    all
}

#[test]
fn whoever_takes_a_text_is_still_there() {
    let taken: BTreeSet<_> = literals().iter().filter_map(kind_of_row).collect();
    let gone: Vec<_> =
        (0..TAKERS.len()).filter(|it| !taken.contains(it)).map(|it| TAKERS[it]).collect();
    assert!(
        gone.is_empty(),
        "Nothing is given to these any more. Name what took their place: {gone:?}"
    );
}

fn kind_of_row(it: &Literal) -> Option<usize> {
    let taker = it.taker()?;
    TAKERS.iter().position(|of| {
        of.0 == taker.to
            && (of.1 == taker.field || taker.field.is_empty() && of.1 == taker.at.to_string())
    })
}

/// What a text has around what is put in later.
pub fn parts_of(words: &str) -> Vec<&str> {
    words.split('{').map(|it| it.split_once('}').map_or(it, |it| it.1)).collect()
}

/// Whether a text begins with the first part, ends with the last, and has the others in between.
pub fn fits(words: &str, parts: &[&str]) -> bool {
    let Some(mut rest) = words.strip_prefix(parts[0]) else { return false };
    let last = parts[parts.len() - 1];
    for part in &parts[1..parts.len() - 1] {
        let Some(at) = rest.find(part) else { return false };
        rest = &rest[at + part.len()..];
    }
    rest.len() >= last.len() && rest.ends_with(last)
}

#[test]
fn a_text_with_a_hole_is_known_again() {
    assert!(fits("Close main.gs", &["Close ", ""]) && fits("a and b", &["", " and ", ""]));
    assert!(!fits("Open main.gs", &["Close ", ""]) && !fits("a or b", &["", " and ", ""]));
}
