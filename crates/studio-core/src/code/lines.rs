//! What can be done to whole lines, wherever in them the carets are.

use std::borrow::Cow;
use std::ops::Range;

use super::{Change, moved};

/// Where a choice in a text begins, and where the caret is, which is at its other end. Both are
/// the same if nothing is chosen.
pub type Caret = [usize; 2];

/// Something that is done to the lines that carets are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineAct {
    /// They change places with the line above.
    Up,
    /// They change places with the line below.
    Down,
    /// They are there twice, and the carets are in the upper ones.
    CopyUp,
    /// They are there twice, and the carets are in the lower ones.
    CopyDown,
    /// They are gone.
    Delete,
    /// They become comments, or are none any more.
    Comment,
    /// There is a new line under them.
    Below,
    /// There is a new line above them.
    Above,
    /// The next line goes on in theirs.
    Join,
}

/// Where each line of a text begins.
pub fn starts(text: &str) -> Vec<usize> {
    std::iter::once(0).chain(text.match_indices('\n').map(|it| it.0 + 1)).collect()
}

/// The line that a place is in, from 0.
pub fn line_at(starts: &[usize], at: usize) -> usize {
    starts.partition_point(|start| *start <= at).saturating_sub(1)
}

/// The blanks that a line begins with.
pub fn indent_of(line: &str) -> &str {
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

/// A text with its lines.
struct Lines<'a> {
    text: &'a str,
    starts: Cow<'a, [usize]>,
}

impl Lines<'_> {
    fn count(&self) -> usize {
        self.starts.len()
    }

    /// Where a line is, without what ends it.
    fn range(&self, line: usize) -> Range<usize> {
        let end = self.starts.get(line + 1).map_or(self.text.len(), |it| it - 1);
        self.starts[line]..end
    }

    fn line(&self, line: usize) -> &str {
        &self.text[self.range(line)]
    }

    /// The lines that carets are in, those beside each other together: the first and the last.
    /// One that a choice only just reaches isn't in it.
    fn blocks(&self, carets: &[Caret]) -> Vec<[usize; 2]> {
        let mut blocks: Vec<[usize; 2]> = carets
            .iter()
            .map(|[a, b]| {
                let (from, to) = (*a.min(b), *a.max(b));
                let (first, last) = (line_at(&self.starts, from), line_at(&self.starts, to));
                let is_past = last > first && self.starts[last] == to;
                [first, last - usize::from(is_past)]
            })
            .collect();
        blocks.sort_unstable();
        let mut all: Vec<[usize; 2]> = Vec::new();
        for block in blocks {
            match all.last_mut() {
                Some(last) if block[0] <= last[1] + 1 => last[1] = last[1].max(block[1]),
                _ => all.push(block),
            }
        }
        all
    }

    /// Where some lines are, from the start of the first to the end of the last.
    fn whole(&self, [first, last]: [usize; 2]) -> Range<usize> {
        self.starts[first]..self.range(last).end
    }
}

/// Does something to the lines that the carets are in. Answers what changes and where the carets
/// are then, or nothing if there is nothing to do. `mark` is what begins a comment, and `unit`
/// how far a line is in that is inside another.
pub fn act(
    text: &str,
    carets: &[Caret],
    act: LineAct,
    mark: Option<&str>,
    unit: &str,
) -> Option<(Vec<Change>, Vec<Caret>)> {
    let lines = Lines { text, starts: starts(text).into() };
    let blocks = lines.blocks(carets);
    let mut changes = Vec::new();
    // How far the carets of each block go, for what isn't told by the changes alone.
    let mut shifts = Vec::new();
    let of_block = |at: usize| {
        let line = line_at(&lines.starts, at);
        blocks.iter().rposition(|it| it[0] <= line).unwrap_or(0)
    };
    match act {
        LineAct::Up | LineAct::Down => {
            for block @ [first, last] in blocks.iter().copied() {
                let is_up = act == LineAct::Up;
                let other = if is_up { first.checked_sub(1)? } else { last + 1 };
                if other >= lines.count() {
                    return None;
                }
                let (one, other) = (&text[lines.whole(block)], lines.line(other));
                let (range, new, by) = if is_up {
                    let range = lines.starts[first - 1]..lines.range(last).end;
                    (range, format!("{one}\n{other}"), -(other.len() as isize + 1))
                } else {
                    let range = lines.starts[first]..lines.range(last + 1).end;
                    (range, format!("{other}\n{one}"), other.len() as isize + 1)
                };
                changes.push(Change { range, text: new });
                shifts.push(by);
            }
            let carets = carets.iter().map(|it| {
                let by = shifts[of_block(it[0].min(it[1]))];
                it.map(|it| it.saturating_add_signed(by).min(text.len()))
            });
            let carets = carets.collect();
            return Some((changes, carets));
        }
        LineAct::CopyUp | LineAct::CopyDown => {
            for block in blocks.iter().copied() {
                let range = lines.whole(block);
                let new = format!("{}\n", &text[range.clone()]);
                changes.push(Change { range: range.start..range.start, text: new });
            }
            let carets = carets.iter().map(|it| {
                let block = of_block(it[0].min(it[1]));
                let upto = block + usize::from(act == LineAct::CopyDown);
                let by: usize = changes[..upto].iter().map(|it| it.text.len()).sum();
                it.map(|it| it + by)
            });
            let carets = carets.collect();
            return Some((changes, carets));
        }
        LineAct::Delete => {
            for block @ [first, last] in blocks.iter().copied() {
                let mut range = lines.whole(block);
                if last + 1 < lines.count() {
                    range.end += 1;
                } else if first > 0 {
                    range.start -= 1;
                }
                if !range.is_empty() {
                    changes.push(Change { range, text: String::new() });
                }
            }
            let after = super::changed(text, &changes);
            let after = Lines { text: &after, starts: starts(&after).into() };
            let mut gone = 0;
            let carets = blocks.iter().map(|[first, last]| {
                // The caret stays as far in as it was, in the line that is there now.
                let of = |it: &&Caret| {
                    let line = line_at(&lines.starts, it[1]);
                    (first..=last).contains(&&line)
                };
                let column = carets
                    .iter()
                    .find(of)
                    .map_or(0, |it| it[1] - lines.starts[line_at(&lines.starts, it[1])]);
                let line = (first - gone).min(after.count() - 1);
                gone += last + 1 - first;
                let range = after.range(line);
                let at = after.text.floor_char_boundary(range.start + column.min(range.len()));
                [at, at]
            });
            let carets = carets.collect();
            return (!changes.is_empty()).then_some((changes, carets));
        }
        LineAct::Comment => comment(&lines, &blocks, mark?, &mut changes),
        LineAct::Below | LineAct::Above => {
            let mut made = Vec::new();
            let mut by = 0;
            for [first, last] in blocks {
                let is_below = act == LineAct::Below;
                let line = lines.line(if is_below { last } else { first });
                let mut indent = indent_of(line).to_owned();
                if is_below && line.trim_end().ends_with(['{', '[', '(']) {
                    indent.push_str(unit);
                }
                let (at, new, caret) = if is_below {
                    let at = lines.range(last).end;
                    (at, format!("\n{indent}"), at + 1 + indent.len())
                } else {
                    let at = lines.starts[first];
                    (at, format!("{indent}\n"), at + indent.len())
                };
                made.push([caret + by; 2]);
                by += new.len();
                changes.push(Change { range: at..at, text: new });
            }
            return Some((changes, made));
        }
        LineAct::Join => {
            for [first, last] in blocks {
                for line in first..last.max(first + 1) {
                    if line + 1 >= lines.count() {
                        break;
                    }
                    let here = lines.range(line);
                    let next = lines.line(line + 1);
                    let from = here.start + text[here.clone()].trim_end().len();
                    let to = lines.starts[line + 1] + next.len() - next.trim_start().len();
                    let has_more = !text[lines.starts[first]..from].trim().is_empty();
                    let is_apart = has_more && !next.trim().is_empty();
                    let new = if is_apart { " " } else { "" }.to_owned();
                    changes.push(Change { range: from..to.max(here.end + 1), text: new });
                }
            }
        }
    }
    let carets = carets.iter().map(|it| it.map(|it| moved(&changes, it))).collect();
    (!changes.is_empty()).then_some((changes, carets))
}

/// Whether the lines that the carets are in are all comments. `starts` is where each line begins,
/// as this is asked often and a text can be long.
pub fn is_commented(text: &str, starts: &[usize], carets: &[Caret], mark: &str) -> bool {
    let lines = Lines { text, starts: starts.into() };
    commented(&lines, &lines.blocks(carets), mark).1
}

/// The lines that a mark is put before, and whether all of them have one.
fn commented(lines: &Lines, blocks: &[[usize; 2]], mark: &str) -> (Vec<usize>, bool) {
    let all = || blocks.iter().flat_map(|[first, last]| *first..=*last);
    let is_blank = |line: usize| lines.line(line).trim().is_empty();
    // A single empty line can become a comment that is yet to be written.
    let only_blank = all().all(is_blank);
    let those: Vec<usize> = all().filter(|it| only_blank || !is_blank(*it)).collect();
    let are_comments = those.iter().all(|it| lines.line(*it).trim_start().starts_with(mark));
    (those, are_comments)
}

/// Makes comments of lines, or lines of comments if all of them are some.
fn comment(lines: &Lines, blocks: &[[usize; 2]], mark: &str, changes: &mut Vec<Change>) {
    let (those, are_comments) = commented(lines, blocks, mark);
    if are_comments {
        for line in those {
            let start = lines.starts[line] + indent_of(lines.line(line)).len();
            let rest = &lines.text[start + mark.len()..lines.range(line).end];
            let end = start + mark.len() + usize::from(rest.starts_with(' '));
            changes.push(Change { range: start..end, text: String::new() });
        }
        return;
    }
    // The marks stand under each other.
    let column = those.iter().map(|it| indent_of(lines.line(*it)).len()).min().unwrap_or(0);
    for line in those {
        let at = lines.starts[line] + column;
        changes.push(Change { range: at..at, text: format!("{mark} ") });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code::changed;

    /// Does something to a text in which `|` is a caret and `[` and `]` are around a choice.
    fn done(marked: &str, it: LineAct) -> String {
        let (mut text, mut carets, mut open) = (String::new(), Vec::new(), None);
        for letter in marked.chars() {
            match letter {
                '|' => carets.push([text.len(); 2]),
                '[' => open = Some(text.len()),
                ']' => carets.extend(open.take().map(|from| [from, text.len()])),
                it => text.push(it),
            }
        }
        let Some((changes, carets)) = act(&text, &carets, it, Some("//"), "  ") else {
            return "nothing".to_owned();
        };
        let mut new = changed(&text, &changes);
        let mut marks: Vec<(usize, char)> = Vec::new();
        for [from, to] in carets {
            if from == to {
                marks.push((from, '|'));
            } else {
                marks.extend([(from, '['), (to, ']')]);
            }
        }
        marks.sort_unstable();
        marks.iter().rev().for_each(|(at, mark)| new.insert(*at, *mark));
        new
    }

    #[test]
    fn lines_change_places() {
        use LineAct::*;
        assert_eq!(done("one\nt|wo\nthree", Up), "t|wo\none\nthree");
        assert_eq!(done("one\nt|wo\nthree", Down), "one\nthree\nt|wo");
        assert_eq!(done("o|ne\ntwo", Up), "nothing");
        assert_eq!(done("one\ntwo|", Down), "nothing");
        assert_eq!(done("a\n[b\nc\n]d\ne", Down), "a\nd\n[b\nc\n]e");
        assert_eq!(done("a\nb|\nc\nd|\ne", Up), "b|\na\nd|\nc\ne");
        assert_eq!(done("a|\nb|\nc", Down), "c\na|\nb|");
    }

    #[test]
    fn lines_are_copied_and_deleted() {
        use LineAct::*;
        assert_eq!(done("o|ne\ntwo", CopyDown), "one\no|ne\ntwo");
        assert_eq!(done("o|ne\ntwo", CopyUp), "o|ne\none\ntwo");
        assert_eq!(done("a|\nb\nc|", CopyDown), "a\na|\nb\nc\nc|");
        assert_eq!(done("one\nt|wo\nthree", Delete), "one\nt|hree");
        assert_eq!(done("one\nthr|ee", Delete), "one|");
        assert_eq!(done("a|\nb\nc|\nd", Delete), "b|\nd|");
        assert_eq!(done("on|e", Delete), "|");
        assert_eq!(done("|", Delete), "nothing");
        // The caret is never within a letter.
        assert_eq!(done("a|b\né", Delete), "|é");
    }

    #[test]
    fn lines_become_comments_and_back() {
        use LineAct::Comment;
        assert_eq!(done("  let a|;", Comment), "  // let a|;");
        assert_eq!(done("  // let a|;", Comment), "  let a|;");
        assert_eq!(done("[if a {\n\n  b;\n}]", Comment), "// [if a {\n\n//   b;\n// }]");
        assert_eq!(done("[//a\n// b]", Comment), "[a\nb]");
        assert_eq!(done("[// a\nb]", Comment), "// [// a\n// b]");
        assert_eq!(done("|", Comment), "// |");
        assert_eq!(act("a", &[[0, 0]], Comment, None, ""), None);
    }

    #[test]
    fn new_lines_are_as_far_in_as_they_should_be() {
        use LineAct::*;
        assert_eq!(done("  if a| {\n  }", Below), "  if a {\n    |\n  }");
        assert_eq!(done("  a|;", Below), "  a;\n  |");
        assert_eq!(done("a\n  b|", Above), "a\n  |\n  b");
        assert_eq!(done("a|\nb|", Below), "a\nb\n|");
        assert_eq!(done("a|\n  b", Join), "a| b");
        assert_eq!(done("[a\n\n b]\nc", Join), "[a b]\nc");
        assert_eq!(done("a|", Join), "nothing");
    }
}
