//! What is around a place in a program: words, strings, and what stands in brackets.

use std::ops::Range;

use super::{Caret, Part, starts};

/// Two brackets that belong together, and where they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    /// Where the one is that opens.
    pub open: usize,
    /// Where the other is.
    pub close: usize,
    /// How many are around them.
    pub depth: usize,
}

/// The brackets of a text, in the order they open. Those in strings and comments, which `parts`
/// tells, are only letters.
pub fn pairs(text: &str, parts: &[(Range<usize>, Part)]) -> Vec<Pair> {
    let mut skipped = parts.iter().filter(|it| matches!(it.1, Part::Text | Part::Comment));
    let mut skip = skipped.next();
    let (mut open, mut pairs): (Vec<(usize, u8)>, Vec<Pair>) = (Vec::new(), Vec::new());
    for (at, letter) in text.bytes().enumerate() {
        while skip.is_some_and(|it| it.0.end <= at) {
            skip = skipped.next();
        }
        if skip.is_some_and(|it| it.0.start <= at) {
            continue;
        }
        let closed = match letter {
            b'(' | b'[' | b'{' => {
                open.push((at, letter));
                continue;
            }
            b')' => b'(',
            b']' => b'[',
            b'}' => b'{',
            _ => continue,
        };
        // One that nothing closes is left out, and what is around it still fits.
        if let Some(place) = open.iter().rposition(|it| it.1 == closed) {
            open.truncate(place + 1);
            if let Some((from, _)) = open.pop() {
                pairs.push(Pair { open: from, close: at, depth: open.len() });
            }
        }
    }
    pairs.sort_unstable_by_key(|it| it.open);
    pairs
}

fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

/// The word that a place is in or beside.
pub(super) fn word_at(text: &str, at: usize) -> Option<Range<usize>> {
    let (before, after) = text.split_at_checked(at)?;
    let start = before.trim_end_matches(is_word).len();
    let end = text.len() - after.trim_start_matches(is_word).len();
    (start < end).then_some(start..end)
}

/// The next larger thing around a choice: from a word to what is in the brackets around it, and
/// then those too, up to all of the text.
pub fn larger(text: &str, parts: &[(Range<usize>, Part)], [a, b]: Caret) -> Option<Caret> {
    let (from, to) = (a.min(b), a.max(b));
    let word = word_at(text, from).filter(|_| from == to || word_at(text, to).is_some());
    let mut all: Vec<Range<usize>> =
        word.into_iter().chain(std::iter::once(0..text.len())).collect();
    for (range, _) in parts.iter().filter(|it| it.1 == Part::Text) {
        all.push(range.clone());
        let word = &text[range.clone()];
        let is_quoted = word.len() > 1 && word.starts_with(['"', '\'', '`']);
        if is_quoted && word.ends_with(&word[..1]) {
            all.push(range.start + 1..range.end - 1);
        }
    }
    for pair in pairs(text, parts) {
        all.push(pair.open..pair.close + 1);
        let inside = &text[pair.open + 1..pair.close];
        let start = pair.open + 1 + inside.len() - inside.trim_start().len();
        all.push(start..start.max(pair.close - (inside.len() - inside.trim_end().len())));
        all.push(pair.open + 1..pair.close);
    }
    // The lines that it is in, without the blanks before them and then with them.
    let starts = starts(text);
    let first = starts[super::line_at(&starts, from)];
    let end = text[to..].find('\n').map_or(text.len(), |it| to + it);
    let inside = &text[first..end];
    all.push(first + inside.len() - inside.trim_start().len()..end);
    all.push(first..(end + 1).min(text.len()));
    let is_larger = |it: &Range<usize>| {
        it.start <= from && it.end >= to && it.len() > to - from && !it.is_empty()
    };
    all.into_iter().filter(is_larger).min_by_key(Range::len).map(|it| [it.start, it.end])
}

/// The other way: the largest thing inside a choice that a caret at `from` would come to.
pub fn smaller(
    text: &str,
    parts: &[(Range<usize>, Part)],
    [a, b]: Caret,
    from: usize,
) -> Option<Caret> {
    let (start, end) = (a.min(b), a.max(b));
    if start == end || !(start..=end).contains(&from) {
        return None;
    }
    let mut now = [from; 2];
    while let Some(next) = larger(text, parts, now) {
        if next[1] - next[0] >= end - start || next[0] < start || next[1] > end {
            break;
        }
        now = next;
    }
    Some(now)
}

/// Every other place that has the same name as the one that the caret is in, or as what is
/// chosen if that is a whole one, in that part of the text. Strings and comments aren't looked into.
pub fn words_like(
    text: &str,
    parts: &[(Range<usize>, Part)],
    [a, b]: Caret,
    within: Range<usize>,
) -> Vec<Range<usize>> {
    let (from, to) = (a.min(b), a.max(b));
    let Some(word) = word_at(text, to).filter(|it| from == to || *it == (from..to)) else {
        return Vec::new();
    };
    let name = &text[word.clone()];
    let part_at = |at: usize| {
        let place = parts.partition_point(|it| it.0.end <= at);
        parts.get(place).filter(|it| it.0.contains(&at)).map(|it| it.1)
    };
    let is_name = |at: usize| matches!(part_at(at), None | Some(Part::Called | Part::Class));
    if name.starts_with(|it: char| it.is_ascii_digit()) || !is_name(word.start) {
        return Vec::new();
    }
    let found = text[within.clone()].match_indices(name);
    let found = found.map(|(at, it)| within.start + at..within.start + at + it.len());
    let is_whole = |it: &Range<usize>| {
        !text[..it.start].ends_with(is_word) && !text[it.end..].starts_with(is_word)
    };
    found.filter(|it| is_whole(it) && is_name(it.start)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code::parts;

    #[test]
    fn brackets_are_found_outside_of_strings() {
        let text = "f(a[1], \"(\", `x ${ {a: 1} } )`); // {\n}";
        let found = pairs(text, &parts(text));
        let told: Vec<(&str, usize)> =
            found.iter().map(|it| (&text[it.open..=it.close], it.depth)).collect();
        assert_eq!(told, [(&text[1..31], 0), ("[1]", 1), ("{a: 1}", 1)]);
        assert_eq!(pairs("( [ )", &[]), [Pair { open: 0, close: 4, depth: 0 }]);
    }

    #[test]
    fn a_choice_grows_and_shrinks_by_what_things_are() {
        let text = "a();\ndraw(hero.x, \"a b\");\n";
        let parts = parts(text);
        let mut now = [16, 16];
        let mut told = Vec::new();
        while let Some(next) = larger(text, &parts, now) {
            now = next;
            told.push(&text[now[0]..now[1]]);
        }
        let line = "draw(hero.x, \"a b\");";
        assert_eq!(
            told,
            [
                "hero",
                "hero.x, \"a b\"",
                "(hero.x, \"a b\")",
                line,
                "draw(hero.x, \"a b\");\n",
                text
            ]
            .map(|it| if it == "hero" { "x" } else { it })
        );
        let all = [5, 5 + line.len()];
        assert_eq!(smaller(text, &parts, all, 16), Some([9, 24]));
        assert_eq!(smaller(text, &parts, [15, 16], 16), Some([16, 16]));
        assert_eq!(smaller(text, &parts, [16, 16], 16), None);
        assert_eq!(larger(text, &parts, [19, 19]).map(|it| &text[it[0]..it[1]]), Some("a"));
        assert_eq!(larger(text, &parts, [19, 20]).map(|it| &text[it[0]..it[1]]), Some("a b"));
        assert_eq!(larger("", &[], [0, 0]), None);
    }

    #[test]
    fn the_same_names_are_found() {
        let text = "let hero = 1; // hero\nheroes(hero, \"hero\"); let if1 = 11;";
        let parts = parts(text);
        assert_eq!(words_like(text, &parts, [6, 6], 0..text.len()), [4..8, 29..33]);
        assert_eq!(words_like(text, &parts, [4, 8], 0..text.len()), [4..8, 29..33]);
        assert_eq!(words_like(text, &parts, [6, 6], 20..text.len()), vec![29..33]);
        assert!(words_like(text, &parts, [4, 6], 0..text.len()).is_empty());
        assert!(
            words_like(text, &parts, [1, 1], 0..text.len()).is_empty(),
            "a word of the language"
        );
        assert!(words_like(text, &parts, [11, 12], 0..text.len()).is_empty(), "a number");
    }
}
