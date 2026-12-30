//! What the editor for code knows: which part of a Ghost program is what, for showing it in
//! colour, and what can be done to a text. It never holds a text itself. What it is asked comes
//! with one, and what it answers is a list of changes.

mod around;
mod asking;
mod colors;
mod fixes;
mod folds;
mod indent;
mod lines;
mod looking;
mod problems;
mod search;
mod style;
mod uses;

pub use around::{Pair, larger, pairs, smaller, words_like};
pub use asking::{
    Answer, Ask, Entry, Meaning, Question, Sort, accept, answer, fit, is_code, outline, parameters,
    path_before, to_import, word_before,
};
pub use colors::{Colored, colors};
pub use fixes::Fix;
pub use folds::folds;
pub use indent::Indent;
pub use lines::{Caret, LineAct, act, indent_of, is_commented, line_at, starts};
pub use looking::{Looked, Match, is_written, look_through, replaced, text_in};
pub use problems::{Problem, check};
pub use search::{Finder, Search};
pub use style::{after_format, formatted};
pub use uses::{Programs, Use, Uses, renamed, uses, why_no_name};

use std::ops::Range;

use ghost_lang::names::Names;
use ghost_lang::scanner::Scanner;
use ghost_lang::source::Sources;
use ghost_lang::token::TokenKind;

/// What a part of a program is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// A word of the language or an operator.
    Word,
    /// A string, or the text of a template.
    Text,
    /// A number, `true`, `false` or `null`.
    Value,
    /// The name of what is called, or of a method where it is declared.
    Called,
    /// The name of a class.
    Class,
    /// A comment.
    Comment,
    /// What only keeps other things apart.
    Mark,
}

/// Names that are words where another name, a class or `...` follows, as in `private size`.
/// Ghost's own `highlight.rs` has the same list.
const WORDS: [&str; 12] = [
    "abstract",
    "enum",
    "get",
    "implements",
    "interface",
    "is",
    "private",
    "public",
    "readonly",
    "set",
    "static",
    "type",
];

/// The parts of a program that are not plain names, in order. It is Ghost's own scanner that
/// tells them, so a program that has mistakes in it is shown as Ghost reads it.
pub fn parts(program: &str) -> Vec<(Range<usize>, Part)> {
    use TokenKind::*;
    let mut sources = Sources::default();
    let source = sources.add("", program);
    // A mark at the start of a file is left out by Ghost, which moves everything.
    let skipped = program.len() - sources.text(source).len();
    let text = sources.text(source);
    let mut names = Names::default();
    let mut scanner = Scanner::new(&sources, source, &mut names);
    let mut parts: Vec<(Range<usize>, Part)> = Vec::new();
    // The name that was read last, until it is clear what it is.
    let mut name: Option<Range<usize>> = None;
    let (mut before, mut end) = (EndOfFile, 0);
    // Whether the name of a tag comes next, or a dot in it.
    let mut in_tag = false;
    loop {
        let token = scanner.token();
        let here = token.span.start as usize..token.span.end as usize;
        if let Some(it) = name.take() {
            let word = &text[it.clone()];
            let is_word = WORDS.contains(&word) && matches!(token.kind, Name | Class | Ellipsis)
                || word == "from" && token.kind == String;
            // Classes are the only names that people start with a capital.
            let is_class =
                word.starts_with(char::is_uppercase) && word.contains(char::is_lowercase);
            if is_word {
                parts.push((it, Part::Word));
            } else if is_class || matches!(before, Class | Trait | Extends | New) {
                parts.push((it, Part::Class));
            } else if token.kind == LeftParen {
                parts.push((it, Part::Called));
            }
        }
        // Between tokens there are only blanks and comments.
        let between = &text[end..here.start.max(end)];
        if !between.trim().is_empty() {
            let from = end + between.len() - between.trim_start().len();
            parts.push((from..from + between.trim().len(), Part::Comment));
        }
        end = here.end.max(end);
        let part = match token.kind {
            EndOfFile => break,
            Name if in_tag && before != Name => Some(Part::Class),
            Name => {
                name = Some(here);
                // What came before the name decides, so it is kept until the next token.
                continue;
            }
            String | TemplateText | TemplateEnd => Some(Part::Text),
            Number | True | False | Null => Some(Part::Value),
            Semicolon | Comma | Colon | TagStart | TagEnd | TagDone | TagClose => Some(Part::Mark),
            Dot | QuestionDot | LeftBrace | RightBrace | LeftBracket | RightBracket | LeftParen
            | RightParen | TagText => None,
            _ => Some(Part::Word),
        };
        parts.extend(part.map(|part| (here, part)));
        in_tag = matches!(token.kind, TagStart | TagClose)
            || in_tag && (token.kind == Dot || token.kind == Name && before != Name);
        before = token.kind;
    }
    for (range, _) in &mut parts {
        *range = range.start + skipped..range.end + skipped;
    }
    parts
}

/// A piece of a text that becomes another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// Where the piece is, in bytes.
    pub range: Range<usize>,
    /// What is there afterwards.
    pub text: String,
}

/// A text with changes made to it, which are in order and don't touch each other.
pub fn changed(text: &str, changes: &[Change]) -> String {
    let (mut made, mut at) = (String::with_capacity(text.len()), 0);
    for Change { range, text: new } in changes {
        made.push_str(&text[at..range.start]);
        made.push_str(new);
        at = range.end;
    }
    made + &text[at..]
}

/// How many bytes are looked at together. Nearly all of a long text is the same after a change,
/// and one by one that would take longer than to type a letter.
const TOGETHER: usize = 1024;

/// How many bytes two texts begin with that are the same.
fn same(a: &[u8], b: &[u8]) -> usize {
    let blocks = a.as_chunks::<TOGETHER>().0.iter().zip(b.as_chunks::<TOGETHER>().0);
    let at = blocks.take_while(|(a, b)| a == b).count() * TOGETHER;
    at + a[at..].iter().zip(&b[at..]).take_while(|(a, b)| a == b).count()
}

/// How many bytes two texts end with that are the same.
fn same_at_end(a: &[u8], b: &[u8]) -> usize {
    let blocks = a.rchunks_exact(TOGETHER).zip(b.rchunks_exact(TOGETHER));
    let at = blocks.take_while(|(a, b)| a == b).count() * TOGETHER;
    let (a, b) = (&a[..a.len() - at], &b[..b.len() - at]);
    at + a.iter().rev().zip(b.iter().rev()).take_while(|(a, b)| a == b).count()
}

/// The one change that makes a text into another. What is the same at both ends isn't in it.
pub fn difference(text: &str, new: &str) -> Option<Change> {
    if text == new {
        return None;
    }
    let (old, now) = (text.as_bytes(), new.as_bytes());
    let mut start = same(old, now);
    while !text.is_char_boundary(start) || !new.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = same_at_end(&old[start..], &now[start..]);
    while !text.is_char_boundary(old.len() - end) || !new.is_char_boundary(now.len() - end) {
        end -= 1;
    }
    Some(Change { range: start..text.len() - end, text: new[start..new.len() - end].to_owned() })
}

/// Where a place in a text is after changes. One that is where something is put in is after it.
pub fn moved(changes: &[Change], at: usize) -> usize {
    let mut by = 0_isize;
    for Change { range, text } in changes {
        if at < range.start {
            break;
        }
        if at < range.end {
            // It was in what is no more.
            let inside = (at - range.start).min(text.len());
            return range.start.saturating_add_signed(by) + inside;
        }
        by += text.len() as isize - range.len() as isize;
    }
    at.saturating_add_signed(by)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_made_and_places_go_with_them() {
        let change = |range, text: &str| Change { range, text: text.to_owned() };
        let all = [change(0..1, "xy"), change(3..3, "-"), change(4..6, "")];
        assert_eq!(changed("abcdefg", &all), "xybc-dg");
        assert_eq!([0, 1, 2, 3, 4, 5, 6].map(|at| moved(&all, at)), [0, 2, 3, 5, 6, 6, 6]);
        assert_eq!(difference("one two", "one two"), None);
        assert_eq!(difference("a é b", "a è b"), Some(change(2..4, "è")));
        assert_eq!(difference("aa", "aaa"), Some(change(2..2, "a")));
        assert_eq!(difference("", "a"), Some(change(0..0, "a")));
        assert_eq!(difference("aé", "aéé"), Some(change(3..3, "é")));
        // Letters that begin or end with the same byte are still not the same.
        assert_eq!(difference("éx", "ê"), Some(change(0..3, "ê")));
        assert_eq!(difference("¢", "â"), Some(change(0..2, "â")));
        assert_eq!(difference("â", "Ģ"), Some(change(0..2, "Ģ")));
    }

    #[test]
    fn a_change_is_found_wherever_it_is_in_a_long_text() {
        let long = "é and so on, ".repeat(400);
        for at in [0, 2, 1023, 1024, 1026, 2048, 3000, long.len() - 2, long.len()] {
            let at = long.floor_char_boundary(at);
            for (more, gone) in [("ü", 0), ("", 2), ("new\n", 5)] {
                let gone = long.ceil_char_boundary((at + gone).min(long.len()));
                let new = format!("{}{more}{}", &long[..at], &long[gone..]);
                if let Some(found) = difference(&long, &new) {
                    assert!(found.range.len() <= gone - at && found.text.len() <= more.len());
                    assert_eq!(changed(&long, &[found]), new, "{at}");
                } else {
                    assert_eq!(long, new);
                }
            }
        }
    }

    fn told(program: &str) -> Vec<(&str, Part)> {
        parts(program).into_iter().map(|(range, part)| (&program[range], part)).collect()
    }

    #[test]
    fn tells_what_every_part_of_a_program_is() {
        use Part::*;
        let program = "// a hero\nclass Hero extends Being {\n  jump(by) { this.y -= 2; draw(\"up\"); }\n}\nlet hero = new Hero();";
        assert_eq!(
            told(program),
            [
                ("// a hero", Comment),
                ("class", Word),
                ("Hero", Class),
                ("extends", Word),
                ("Being", Class),
                ("jump", Called),
                ("this", Word),
                ("-=", Word),
                ("2", Value),
                (";", Mark),
                ("draw", Called),
                ("\"up\"", Text),
                (";", Mark),
                ("let", Word),
                ("=", Word),
                ("new", Word),
                ("Hero", Class),
                (";", Mark),
            ]
        );
    }

    #[test]
    fn a_word_is_one_only_before_a_name() {
        let words = |program| -> Vec<&str> {
            told(program).into_iter().filter(|it| it.1 == Part::Word).map(|it| it.0).collect()
        };
        assert_eq!(words("private size; get;"), ["private"]);
        assert_eq!(words("type Id = number; type(id);"), ["type", "="]);
        assert_eq!(words("let set = set;"), ["let", "="]);
    }

    #[test]
    fn the_names_of_tags_are_told_from_what_they_are_given() {
        let program = "let a = <ui.Box wide={2}>from here</ui.Box>;\nimport { b } from \"c\";";
        let of = |part| told(program).into_iter().filter(move |it| it.1 == part).map(|it| it.0);
        assert_eq!(of(Part::Class).collect::<Vec<_>>(), ["ui", "Box", "ui", "Box"]);
        assert_eq!(of(Part::Word).collect::<Vec<_>>(), ["let", "=", "=", "import", "from"]);
        assert_eq!(of(Part::Text).collect::<Vec<_>>(), ["\"c\""]);
    }

    #[test]
    fn a_mark_before_the_program_and_mistakes_in_it_move_nothing() {
        assert_eq!(
            told("\u{feff}let é = 1"),
            [("let", Part::Word), ("=", Part::Word), ("1", Part::Value)]
        );
        assert_eq!(told("let a = \"open").first(), Some(&("let", Part::Word)));
        assert!(told("").is_empty());
    }
}
