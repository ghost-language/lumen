//! The rules that are about one text by itself: its capitals, its signs, its words, and how it says that something can't
//! be done.

use std::collections::BTreeMap;

use super::super::{Finding, hold};
use super::commands;
use super::guide::{self, Avoided, Where};
use super::names::{self, has_sentences, has_word, is_ended};
use super::texts::{Kind, Text, texts};

/// What is wrong with the capitals of a text.
fn capitals(words: &str, kinds: &[Kind], small: &[String], known: &[String]) -> Option<String> {
    let is_name = kinds.iter().any(|it| matches!(it, Kind::Name | Kind::Step));
    let is_label = kinds.contains(&Kind::Label);
    // A text that is used as both is one name for two things, which has no right capitals.
    let right = match (is_name, is_label) {
        // What is asked, or said in a whole sentence, is no name, also on a button: "Add a title screen".
        (true, false) if !is_ended(words) || words.ends_with('…') => {
            names::title_case(words, small)
        }
        (false, true) => names::sentence_case(words, known),
        _ => None,
    }?;
    let what = if is_name { "a name is in Title Case" } else { "this is in sentence case" };
    Some(format!("`{words}`: {what}: `{right}`"))
}

/// What is wrong with the signs of a text.
fn punctuation(words: &str, kinds: &[Kind], place: &str) -> Vec<String> {
    // The title of a window is the only place for a dash.
    let outside = if place == "windows.rs, name_of_window" {
        words.replace('—', "")
    } else {
        words.to_owned()
    };
    let mut wrong: Vec<String> = names::signs(&outside).into_iter().map(str::to_owned).collect();
    let mut say = |is: bool, what: &str| wrong.extend(is.then(|| what.to_owned()));
    say(words.contains("  "), "there are two spaces in it");
    let is_name = kinds.iter().any(|it| matches!(it, Kind::Name | Kind::Step | Kind::Label));
    let is_stopped = words.ends_with('.') && !words.ends_with("..");
    say(is_name && is_stopped && !has_sentences(words), "a name has no full stop");
    say(is_name && words.ends_with(':'), "a label has no colon");
    // A reason begins small, and `parts::told` gives it its end.
    let is_reason = words.starts_with(|it: char| it.is_lowercase() || it == '`')
        && !kinds.contains(&Kind::Line);
    let is_line = !is_reason && (kinds.contains(&Kind::Line) || has_sentences(words));
    say(
        is_line && !is_ended(words) && !words.ends_with(['}', '`']),
        "a sentence ends with a full stop",
    );
    wrong.into_iter().map(|it| format!("`{}`: {it}", words.trim())).collect()
}

/// Words that the guide says not to use, but that stand here for something else, in the names or sentences beside them.
/// Each has the reason. A word that the guide no longer avoids has to go from here as well.
const ELSEWHERE: &[(&str, &[&str], &str)] = &[
    ("document", &["Format Document"], "what VS Code calls it, and people look for"),
    ("group", &["*"], "of layers, and of files by their type"),
    ("column", &["*"], "of a text, and of tiles"),
    ("view", &["View", "View as Tree", "in view"], "the menu, and the way that files are listed"),
    ("side", &["*"], "of a tile, a map or the page, and no sidebar"),
    ("level", &["*"], "of a sound, of a heading and of an indentation"),
    ("step", &["*"], "of a chat, of a song and of a wheel"),
    ("skin", &["Onion Skin"], "what every sprite editor calls it"),
    ("swatches", &["Color swatches"], "the small squares beside the colors in code"),
    ("magic", &["Magic", "Magic Wand"], "a tool, and an effect"),
    ("channel", &["*"], "of a color"),
    ("cell", &["*"], "of a table"),
    ("tag", &["*"], "of a page of HTML"),
    ("solid", &["*"], "a color without another"),
    ("scene", &["*"], "of a game"),
    ("Run", &["Run "], "code and commands, where nothing is played"),
    ("No", &["*"], "*No results*, *No Changes*: only a button may not say it alone"),
    ("OK", &["*"], "a dialog without anything to decide"),
    ("I", &["*"], "the key of a tool"),
    ("Empty", &["=Empty"], "a game with nothing in it yet"),
    ("Unlock", &["Unlock Layer"], "the other way of *Lock Layer*, and nothing is sold with it"),
    ("designer", &["=Designer"], "who drew a font, as its file says"),
    ("property", &["=Property"], "of a class in code"),
    ("hover", &["Documentation on hover"], "the guide itself allows this one"),
    ("just", &["*"], "as in *has just begun*"),
];

/// Words as they are written in Britain, which the guide has two of.
const BRITISH: &[(&str, &str)] = &[
    ("colour", "color"),
    ("grey", "gray"),
    ("centre", "center"),
    ("favourite", "favorite"),
    ("behaviour", "behavior"),
    ("neighbour", "neighbor"),
    ("cancelled", "canceled"),
    ("labelled", "labeled"),
    ("customise", "customize"),
    ("randomise", "randomize"),
    ("organise", "organize"),
    ("initialise", "initialize"),
    ("synchronise", "synchronize"),
    ("licence", "license"),
    ("dialogue", "dialog"),
    ("catalogue", "catalog"),
    ("metre", "meter"),
    ("analyse", "analyze"),
];

/// The words in a text that the guide says not to use.
fn avoided(words: &str, is_name: bool, all: &[Avoided]) -> Vec<String> {
    // Code and names of files are what they are.
    let outside: String = words.split('`').step_by(2).collect::<Vec<_>>().join("`");
    let outside: String = outside
        .split('{')
        .map(|it| it.split_once('}').map_or(it, |it| it.1))
        .collect::<Vec<_>>()
        .join("{}");
    let mut wrong = Vec::new();
    for it in all {
        let is_there = match it.place {
            Where::Anywhere => has_word(&outside, &it.word, true),
            Where::First => {
                is_name
                    && outside
                        .strip_prefix(&it.word)
                        .is_some_and(|it| !it.starts_with(char::is_alphanumeric))
            }
        };
        let is_right = |(word, beside, _): &&(&str, &[&str], &str)| {
            word.eq_ignore_ascii_case(&it.word)
                && beside.iter().any(|it| match it.strip_prefix('=') {
                    Some(whole) => outside == whole,
                    None => *it == "*" || outside.contains(it),
                })
        };
        if is_there && !ELSEWHERE.iter().any(|it| is_right(&it)) {
            let instead = it.instead.replace("**", "`").replace('*', "`");
            let instead = if instead.is_empty() {
                "leave it out".to_owned()
            } else {
                format!("the guide has {instead}")
            };
            wrong.push(format!("`{words}`: not `{}`: {instead}", it.word));
        }
    }
    for (word, right) in BRITISH {
        if has_word(&outside, word, true) {
            wrong.push(format!("`{words}`: not `{word}`: `{right}`"));
        }
    }
    wrong
}

/// How a text says that something can't be done, if that isn't the guide's way.
fn error(words: &str, kinds: &[Kind]) -> Option<String> {
    const BEGINS: [&str; 9] = [
        "Couldn't ",
        "couldn't ",
        "Could not ",
        "could not ",
        "Failed ",
        "failed to ",
        "Unable ",
        "unable to ",
        "Error: ",
    ];
    let say = |what: &str| Some(format!("`{words}`: {what}"));
    if BEGINS.iter().any(|it| words.starts_with(it))
        || words.ends_with(" failed") && !words.contains('{')
    {
        return say("begins with `Can't` and the verb, then a colon and why");
    }
    let letters: Vec<char> = words.chars().take(2).collect();
    // `PNG`, `GIF`: written so wherever it stands.
    let is_capital = matches!(letters[..], [it, next] if it.is_uppercase() && !next.is_uppercase());
    if kinds.contains(&Kind::Why) && (is_capital || words.ends_with('.')) {
        return say(
            "a reason in code begins small and has no full stop. `parts::told` makes a sentence of it",
        );
    }
    None
}

/// What each text is judged as, with who says it.
struct Judged {
    words: String,
    kinds: Vec<Kind>,
    place: String,
    scene: String,
}

/// The texts of the source, and the names of the commands, which are in tables there.
fn judged() -> Vec<Judged> {
    let of_text = |it: &Text| Judged {
        words: it.words.clone(),
        kinds: it.kinds.iter().copied().collect(),
        place: it.place.clone(),
        scene: it.scenes.iter().next().map_or("the source", |it| it).to_owned(),
    };
    let mut all: Vec<_> = texts().iter().map(of_text).collect();
    for it in commands::all() {
        let names = it
            .names
            .iter()
            .chain(it.in_menus.iter().map(|it| &it.0))
            .map(|it| (it.to_string(), Kind::Name));
        for (words, kind) in names.chain(it.steps.iter().map(|it| (it.clone(), Kind::Step))) {
            let place = format!("command {:?}", it.command);
            all.push(Judged { words, kinds: vec![kind], place, scene: "the menu bar".to_owned() });
        }
    }
    all
}

/// The names that are written the same in a sentence.
fn known_names() -> Vec<String> {
    let commands = commands::all().iter().flat_map(|it| it.names.iter().map(ToString::to_string));
    let names =
        texts().iter().filter(|it| it.kinds.contains(&Kind::Name)).map(|it| it.words.clone());
    // One word alone is a word: "Tile size" isn't about a tool that is called *Size*.
    commands
        .chain(names)
        .map(|it| it.trim_end_matches('…').to_owned())
        .filter(|it| it.contains(' '))
        .collect()
}

#[test]
fn every_text_is_written_as_the_guide_says() {
    let small: Vec<_> = guide::small_words(guide::PAGE)
        .into_iter()
        // These are missing there: its own example is *New Layer via Copy*.
        .chain(["an", "via", "into"].map(str::to_owned))
        .collect();
    let (known, words) = (known_names(), guide::avoided(guide::PAGE));
    let mut found = BTreeMap::new();
    for it in judged() {
        let is_name = it.kinds.iter().any(|it| matches!(it, Kind::Name | Kind::Step));
        let mut say = |rule, what| {
            found.insert(
                Finding { rule, place: it.place.clone(), what, ..Finding::default() },
                it.scene.clone(),
            );
        };
        capitals(&it.words, &it.kinds, &small, &known)
            .into_iter()
            .for_each(|it| say("capitals", it));
        punctuation(&it.words, &it.kinds, &it.place)
            .into_iter()
            .for_each(|it| say("punctuation", it));
        avoided(&it.words, is_name, &words).into_iter().for_each(|it| say("words", it));
        error(&it.words, &it.kinds).into_iter().for_each(|it| say("error", it));
    }
    hold(&["capitals", "punctuation", "words", "error"], found);
}

#[test]
fn capitals_say_what_something_is() {
    let small = ["to", "an"].map(str::to_owned);
    let known = ["Go to File".to_owned()];
    let is_wrong = |words, kind| capitals(words, &[kind], &small, &known).is_some();
    assert!(is_wrong("New tileset", Kind::Name) && !is_wrong("New Tileset", Kind::Name));
    assert!(is_wrong("Tab Size", Kind::Label) && !is_wrong("Tab size", Kind::Label));
    assert!(!is_wrong("What Go to File shows", Kind::Label), "a name stays as it is");
}

#[test]
fn signs_and_ends_are_those_of_the_guide() {
    let is_wrong = |words, kind| !punctuation(words, &[kind], "files.rs, open").is_empty();
    assert!(is_wrong("Can't open it. Try again", Kind::Line));
    assert!(!is_wrong("Can't open it. Try again.", Kind::Line));
    assert!(is_wrong("Loading...", Kind::Name) && !is_wrong("Loading…", Kind::Name));
    assert!(is_wrong("Saved — for now", Kind::Name));
    assert!(punctuation("{} — {game}", &[Kind::Name], "windows.rs, name_of_window").is_empty());
}

#[test]
fn words_that_the_guide_avoids_are_found() {
    let all = guide::avoided(guide::PAGE);
    let is_wrong = |words, is_name| !avoided(words, is_name, &all).is_empty();
    assert!(is_wrong("New Asset", true) && !is_wrong("New File", true));
    assert!(!is_wrong("`asset` can't be found", false), "code is what it is");
    assert!(!is_wrong("Can't open {asset}", false), "nobody reads what a hole is called");
    assert!(is_wrong("The colour of a tile", false) && !is_wrong("The color of a tile", false));
}

/// An exception for a word that the guide allows again would hide nothing, and stay for ever.
#[test]
fn every_exception_is_about_a_word_of_the_guide() {
    let all = guide::avoided(guide::PAGE);
    let gone = ELSEWHERE
        .iter()
        .map(|it| it.0)
        .filter(|word| all.iter().all(|it| !it.word.eq_ignore_ascii_case(word)));
    assert_eq!(gone.collect::<Vec<_>>(), [""; 0], "the guide allows these again");
}

#[test]
fn a_failure_is_told_in_the_form_of_the_guide() {
    let is_wrong = |words| error(words, &[Kind::Why]).is_some();
    assert!(is_wrong("Couldn't open the file") && is_wrong("Saving failed"));
    assert!(is_wrong("Can't open the file."), "`told` gives it its capital and its end");
    assert!(!is_wrong("can't open the file"));
}
