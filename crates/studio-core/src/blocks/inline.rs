//! What is bold, a link and so on in the words of a block. The words are as they are written, with the signs around them.

use std::ops::Range;

/// What some words are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// It matters.
    Bold,
    /// It is said in another way.
    Italic,
    /// It isn't true any more.
    Strike,
    /// It is from a program.
    Code,
    /// It leads somewhere.
    Link,
}

impl Mark {
    /// What stands on both sides of it.
    fn sign(self) -> &'static str {
        match self {
            Mark::Bold => "**",
            Mark::Italic => "*",
            Mark::Strike => "~~",
            Mark::Code => "`",
            Mark::Link => "",
        }
    }
}

/// Some words that are more than words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// What they are.
    pub mark: Mark,
    /// It with its signs, and what is between them.
    pub whole: Range<usize>,
    /// Where they are, without the signs.
    pub inside: Range<usize>,
    /// Where a link leads.
    pub link: String,
}

impl Run {
    /// Where its signs are, which aren't shown while nobody is in it.
    pub fn signs(&self) -> [Range<usize>; 2] {
        [self.whole.start..self.inside.start, self.inside.end..self.whole.end]
    }
}

/// A sign that may begin something.
struct Open {
    sign: u8,
    long: usize,
    at: usize,
}

/// What is more than words in the words of a block, in the order that it begins. What was begun and never
/// ended isn't anything.
pub fn runs(words: &str) -> Vec<Run> {
    let bytes = words.as_bytes();
    let (mut found, mut open): (Vec<Run>, Vec<Open>) = (Vec::new(), Vec::new());
    let long_at = |at: usize| bytes[at..].iter().take_while(|it| **it == bytes[at]).count();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 1,
            b'`' => {
                let long = long_at(at);
                let from = at + long;
                let mut end = from;
                while end < bytes.len() && !(bytes[end] == b'`' && long_at(end) == long) {
                    end += if bytes[end] == b'`' { long_at(end) } else { 1 };
                }
                at = from - 1;
                if end < bytes.len() {
                    let whole = at + 1 - long..end + long;
                    found.push(Run {
                        mark: Mark::Code,
                        whole,
                        inside: from..end,
                        link: String::new(),
                    });
                    at = end + long - 1;
                }
            }
            sign @ (b'*' | b'_' | b'~') => {
                let long = long_at(at);
                let before = words[..at].chars().next_back();
                let after = words[at + long..].chars().next();
                let is_word = |it: Option<char>| it.is_some_and(char::is_alphanumeric);
                let is_space = |it: Option<char>| it.is_none_or(char::is_whitespace);
                // Between two letters an underscore is a part of a name.
                let (mut ends, mut begins) = (!is_space(before), !is_space(after));
                if sign == b'_' {
                    (ends, begins) = (ends && !is_word(after), begins && !is_word(before));
                }
                if sign == b'~' && long != 2 || long > 3 {
                    (ends, begins) = (false, false);
                }
                let mut left = long;
                while ends && left > 0 {
                    let fits =
                        |it: &Open| it.sign == sign && it.long <= left && it.at + it.long < at;
                    let Some(place) = open.iter().rposition(fits) else { break };
                    let it = &open[place];
                    let end = at + long - left;
                    let mark = match (sign, it.long) {
                        (b'~', _) => Mark::Strike,
                        (_, 1) => Mark::Italic,
                        _ => Mark::Bold,
                    };
                    let (whole, inside) = (it.at..end + it.long, it.at + it.long..end);
                    found.push(Run { mark, whole, inside, link: String::new() });
                    left -= it.long;
                    open.truncate(place);
                }
                if begins && left > 0 {
                    let from = at + long - left;
                    // Three of them are two and one, as what ends first began last.
                    let parts: &[usize] = match left {
                        3 => &[2, 1],
                        2 => &[2],
                        _ => &[1],
                    };
                    let mut at = from;
                    for long in parts {
                        open.push(Open { sign, long: *long, at });
                        at += long;
                    }
                }
                at += long - 1;
            }
            b'[' => open.push(Open { sign: b'[', long: 1, at }),
            b']' => {
                let place = open.iter().rposition(|it| it.sign == b'[');
                if let Some(place) = place
                    && let Some((link, end)) = target(words, at + 1)
                {
                    let from = open[place].at;
                    let (whole, inside) = (from..end, from + 1..at);
                    found.push(Run { mark: Mark::Link, whole, inside, link });
                    open.truncate(place);
                    at = end - 1;
                } else if let Some(place) = place {
                    open.remove(place);
                }
            }
            b'<' => {
                let end = words[at..].find('>').map(|it| at + it);
                let is_link = |it: &&str| {
                    (it.contains("://") || it.starts_with("mailto:"))
                        && !it.contains(char::is_whitespace)
                };
                if let Some(end) = end
                    && let Some(link) = words.get(at + 1..end).filter(is_link)
                {
                    let (whole, inside) = (at..end + 1, at + 1..end);
                    found.push(Run { mark: Mark::Link, whole, inside, link: link.to_owned() });
                    at = end;
                }
            }
            _ => {}
        }
        at += 1;
    }
    found.sort_by_key(|it| (it.whole.start, std::cmp::Reverse(it.whole.end)));
    found
}

/// Where a link leads, which begins at its bracket, and where that ends.
fn target(words: &str, at: usize) -> Option<(String, usize)> {
    let rest = words.get(at..)?.strip_prefix('(')?;
    let mut deep = 0;
    for (place, sign) in rest.char_indices() {
        match sign {
            '(' => deep += 1,
            ')' if deep > 0 => deep -= 1,
            ')' => {
                // A title can follow it.
                let link = rest[..place].split_whitespace().next().unwrap_or_default();
                let link = link.trim_start_matches('<').trim_end_matches('>');
                return Some((link.to_owned(), at + 1 + place + 1));
            }
            '\n' => return None,
            _ => {}
        }
    }
    None
}

/// The word at a place.
fn word(words: &str, at: usize) -> Range<usize> {
    let is_in = |it: &char| it.is_alphanumeric() || matches!(it, '_' | '\'');
    let before: usize = words[..at].chars().rev().take_while(is_in).map(char::len_utf8).sum();
    let after: usize = words[at..].chars().take_while(is_in).map(char::len_utf8).sum();
    at - before..at + after
}

/// Makes what is selected bold and so on, or takes that away. Answers the words, and what is selected in them then.
pub fn marked(words: &str, [from, to]: [usize; 2], mark: Mark) -> (String, [usize; 2]) {
    let (from, to) = (from.min(to), from.max(to));
    let is_around = |it: &&Run| it.mark == mark && it.whole.start <= from && to <= it.whole.end;
    if let Some(it) = runs(words).iter().rfind(is_around) {
        let [first, last] = it.signs();
        let inside = &words[it.inside.clone()];
        let all = format!("{}{inside}{}", &words[..first.start], &words[last.end..]);
        let place = |at: usize| at.clamp(it.inside.start, it.inside.end) - first.len();
        return (all, [place(from), place(to)]);
    }
    let chosen = if from == to { word(words, from) } else { from..to };
    // A sign beside a space is only a sign.
    let inside = &words[chosen.clone()];
    let begin = chosen.start + inside.len() - inside.trim_start().len();
    let end = begin + inside.trim().len();
    let (begin, end) = if inside.trim().is_empty() { (from, from) } else { (begin, end) };
    let sign = mark.sign();
    let all = format!("{}{sign}{}{sign}{}", &words[..begin], &words[begin..end], &words[end..]);
    let place = |at: usize| at.clamp(begin, end) + sign.len();
    (all, [place(from), place(to)])
}

/// Makes what is selected lead somewhere, or nowhere if `link` is empty. A link that is there leads there then.
pub fn linked(words: &str, [from, to]: [usize; 2], link: &str) -> (String, [usize; 2]) {
    let (from, to) = (from.min(to), from.max(to));
    let is_around =
        |it: &&Run| it.mark == Mark::Link && it.whole.start <= from && to <= it.whole.end;
    let found = runs(words);
    let (whole, inside) = match found.iter().rfind(is_around) {
        Some(it) => (it.whole.clone(), it.inside.clone()),
        None => {
            let chosen = if from == to { word(words, from) } else { from..to };
            (chosen.clone(), chosen)
        }
    };
    let said = &words[inside];
    let said = if said.is_empty() { link } else { said };
    let new = if link.is_empty() { said.to_owned() } else { format!("[{said}]({link})") };
    let begin = whole.start + usize::from(!link.is_empty());
    let all = format!("{}{new}{}", &words[..whole.start], &words[whole.end..]);
    (all, [begin, begin + said.len()])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words with what is found in them in angles: what it is, and what it says.
    fn found(words: &str) -> String {
        let one = |it: &Run| {
            let name = match it.mark {
                Mark::Bold => "b",
                Mark::Italic => "i",
                Mark::Strike => "s",
                Mark::Code => "c",
                Mark::Link => "a",
            };
            let link = if it.link.is_empty() { String::new() } else { format!(" {}", it.link) };
            format!("{name}<{}>{link}", &words[it.inside.clone()])
        };
        runs(words).iter().map(one).collect::<Vec<_>>().join(", ")
    }

    #[test]
    fn what_is_marked_is_found() {
        assert_eq!(found("a **b** *c* _d_ ~~e~~ `f`"), "b<b>, i<c>, i<d>, s<e>, c<f>");
        assert_eq!(
            found("***a*** **a *b*** *a **b***"),
            "b<*a*>, i<a>, b<a *b*>, i<b>, i<a **b**>, b<b>"
        );
        assert_eq!(
            found("[a **b**](c.md \"D\") <https://e.f> [g](h_(i))"),
            "a<a **b**> c.md, b<b>, a<https://e.f> https://e.f, a<g> h_(i)"
        );
        assert_eq!(found("`` a ` b `` `*c*`"), "c< a ` b >, c<*c*>");
        assert_eq!(found("**\u{e9}\u{1f431}**"), "b<\u{e9}\u{1f431}>");
    }

    #[test]
    fn what_only_looks_like_it_is_not() {
        for words in [
            "**bold",
            "**bold*",
            "a * b * c",
            "snake_case_name",
            "\\*a\\*",
            "****",
            "`a",
            "[a]",
            "[a] (b)",
            "~a~",
            "2 * 3*",
            "~~a~",
            "**",
            "a < b > c",
            "[a](b",
        ] {
            assert_eq!(found(words), "", "{words}");
        }
    }

    #[test]
    fn marks_are_put_around_and_taken_away() {
        let bold = |words: &str, from, to| marked(words, [from, to], Mark::Bold);
        assert_eq!(bold("a b c", 2, 3), ("a **b** c".into(), [4, 5]));
        assert_eq!(bold("a **b** c", 4, 5), ("a b c".into(), [2, 3]));
        assert_eq!(bold("a **b** c", 2, 2), ("a b c".into(), [2, 2]));
        assert_eq!(bold("a b c", 1, 4), ("a **b** c".into(), [4, 5]));
        assert_eq!(bold("word", 2, 2), ("**word**".into(), [4, 4]));
        assert_eq!(bold("a ", 2, 2), ("a ****".into(), [4, 4]));
        assert_eq!(marked("**a**", [2, 3], Mark::Italic), ("***a***".into(), [3, 4]));
        assert_eq!(marked("***a***", [3, 4], Mark::Italic), ("**a**".into(), [2, 3]));
    }

    #[test]
    fn links_are_made_and_taken_away() {
        assert_eq!(linked("a b c", [2, 3], "d.md"), ("a [b](d.md) c".into(), [3, 4]));
        assert_eq!(linked("a [b](d.md) c", [3, 3], "e.md"), ("a [b](e.md) c".into(), [3, 4]));
        assert_eq!(linked("a [b](d.md) c", [3, 3], ""), ("a b c".into(), [2, 3]));
        assert_eq!(linked("", [0, 0], "d.md"), ("[d.md](d.md)".into(), [1, 5]));
    }
}
