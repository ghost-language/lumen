//! A page of Markdown as blocks: paragraphs, headings, the items of lists and so on, each of which somebody
//! types in by itself. The text stays what counts. What is typed is a change of the text where the block has it,
//! so whatever nobody touched stays as it was written.

use std::ops::Range;

use crate::code::Change;

/// What a block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A paragraph.
    Text,
    /// From 1, the largest, to 6.
    Heading(u8),
    /// An item of a list.
    Bullet,
    /// One with its number.
    Numbered(u32),
    /// Whether it is done.
    Task(bool),
    /// What somebody else said.
    Quote,
    /// A program, or a part of one.
    Code,
    /// A line between two parts of the page.
    Rule,
    /// A table, a picture or HTML. What is typed in is its source.
    Other,
}

impl Kind {
    /// Whether it is in a list.
    pub fn is_item(self) -> bool {
        matches!(self, Kind::Bullet | Kind::Numbered(_) | Kind::Task(_))
    }

    /// Whether they are called the same: a task is one, done or not.
    pub fn is_like(self, other: Kind) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
            && !matches!((self, other), (Kind::Heading(one), Kind::Heading(other)) if one != other)
    }

    /// Whether it is words that can become another kind, be split and be joined.
    pub fn is_words(self) -> bool {
        !matches!(self, Kind::Code | Kind::Rule | Kind::Other)
    }

    /// What stands before its words.
    fn mark(self) -> String {
        match self {
            Kind::Text | Kind::Code | Kind::Rule | Kind::Other => String::new(),
            Kind::Heading(size) => "#".repeat(size.into()) + " ",
            Kind::Bullet => "- ".to_owned(),
            Kind::Numbered(number) => format!("{number}. "),
            Kind::Task(true) => "- [x] ".to_owned(),
            Kind::Task(false) => "- [ ] ".to_owned(),
            Kind::Quote => "> ".to_owned(),
        }
    }
}

/// One line of the words of a block, or a part of one.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Part {
    /// Where it begins in the words.
    at: usize,
    /// Where it is in the text.
    range: Range<usize>,
}

/// A part of a page that is written by itself: a paragraph, a heading, an item of a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// What it is.
    pub kind: Kind,
    /// How many items of lists it is in.
    pub level: usize,
    /// All of its lines, without the end of the last one.
    pub range: Range<usize>,
    /// What is typed in. Lines of a paragraph are one, as they are where it is read.
    pub words: String,
    /// What language its code is in, as it is written there.
    pub language: String,
    /// The columns at which it begins, and at which what is inside of it does.
    indent: usize,
    inner: usize,
    parts: Vec<Part>,
}

impl Block {
    /// Where a place of its words is in the text.
    pub fn in_text(&self, at: usize) -> usize {
        let part = self.parts.iter().rfind(|it| it.at <= at).or(self.parts.first());
        part.map_or(self.range.end, |it| {
            (it.range.start + at.saturating_sub(it.at)).min(it.range.end)
        })
    }

    /// Where a place of the text is in its words, or what comes closest.
    pub fn in_words(&self, at: usize) -> usize {
        let part = self.parts.iter().rfind(|it| it.range.start <= at);
        part.map_or(0, |it| it.at + at.min(it.range.end) - it.range.start)
    }

    /// Whether it is a paragraph without words.
    pub fn is_empty(&self) -> bool {
        self.kind == Kind::Text && self.words.is_empty()
    }

    /// What has to stand where a line of its words begins.
    fn lead(&self) -> String {
        match self.kind {
            Kind::Quote => " ".repeat(self.indent) + "> ",
            _ => " ".repeat(self.inner),
        }
    }
}

/// What a page is after something was done to it, and where somebody is then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done {
    /// The whole text.
    pub text: String,
    /// Which block somebody is in.
    pub block: usize,
    /// A place in the words of that block.
    pub at: usize,
}

impl Done {
    /// What has to be changed in the text for it. `None` if nothing does.
    pub fn change(&self, old: &str) -> Option<Change> {
        difference(old, &self.text).map(|(range, text)| Change { range, text: text.to_owned() })
    }
}

/// Where two texts differ, and what the new one has there.
fn difference<'a>(old: &str, new: &'a str) -> Option<(Range<usize>, &'a str)> {
    if old == new {
        return None;
    }
    let most = old.len().min(new.len());
    let mut from = old.bytes().zip(new.bytes()).take_while(|it| it.0 == it.1).count();
    while !old.is_char_boundary(from) || !new.is_char_boundary(from) {
        from -= 1;
    }
    let ends = old.bytes().rev().zip(new.bytes().rev()).take(most - from);
    let mut end = ends.take_while(|it| it.0 == it.1).count();
    while !old.is_char_boundary(old.len() - end) || !new.is_char_boundary(new.len() - end) {
        end -= 1;
    }
    Some((from..old.len() - end, &new[from..new.len() - end]))
}

// How a page is read.

/// A line, without its end.
#[derive(Clone, Copy)]
struct Line<'a> {
    at: usize,
    text: &'a str,
}

impl<'a> Line<'a> {
    fn is_blank(self) -> bool {
        self.text.trim().is_empty()
    }

    /// At which column its words begin.
    fn indent(self) -> usize {
        let mut column = 0;
        for sign in self.text.chars() {
            match sign {
                ' ' => column += 1,
                '\t' => column = column / 4 * 4 + 4,
                _ => break,
            }
        }
        column
    }

    fn words(self) -> &'a str {
        self.text.trim_start()
    }

    fn end(self) -> usize {
        self.at + self.text.len()
    }

    /// It without so many columns at its beginning.
    fn without(self, columns: usize) -> Line<'a> {
        let mut column = 0;
        for (at, sign) in self.text.char_indices() {
            if column >= columns || !matches!(sign, ' ' | '\t') {
                return Line { at: self.at + at, text: &self.text[at..] };
            }
            column += if sign == ' ' { 1 } else { 4 - column % 4 };
        }
        Line { at: self.end(), text: "" }
    }
}

/// The sign and the length of what fences code in.
fn fence(words: &str) -> Option<(char, usize)> {
    let sign = words.chars().next().filter(|it| matches!(it, '`' | '~'))?;
    let long = words.chars().take_while(|it| *it == sign).count();
    // What has more of them behind it is code in a line.
    (long >= 3 && !(sign == '`' && words[long..].contains('`'))).then_some((sign, long))
}

fn heading(words: &str) -> Option<u8> {
    let size = words.bytes().take_while(|it| *it == b'#').count();
    ((1..=6).contains(&size) && words[size..].starts_with(' ')).then_some(size as u8)
}

fn is_rule(words: &str) -> bool {
    let Some(sign) = words.chars().next().filter(|it| matches!(it, '-' | '*' | '_')) else {
        return false;
    };
    let is_it = |it: char| it == sign || it.is_whitespace();
    words.chars().all(is_it) && words.chars().filter(|it| *it == sign).count() >= 3
}

/// What an item begins with, and how long that is with the space behind it.
fn item(words: &str, is_in_list: bool) -> Option<(Kind, usize)> {
    let (kind, long) = match words.bytes().next()? {
        b'-' | b'*' | b'+' => (Kind::Bullet, 1),
        b'0'..=b'9' => {
            let digits = words.bytes().take_while(u8::is_ascii_digit).count();
            if digits > 9 || !matches!(words.as_bytes().get(digits), Some(b'.' | b')')) {
                return None;
            }
            (Kind::Numbered(words[..digits].parse().ok()?), digits + 1)
        }
        _ => return None,
    };
    let rest = &words[long..];
    if rest.is_empty() {
        // The space was taken out where the line ends. Elsewhere it is still being typed.
        return is_in_list.then_some((kind, long));
    }
    if !rest.starts_with([' ', '\t']) {
        return None;
    }
    let spaces = rest.len() - rest.trim_start().len();
    let spaces = if rest.trim().is_empty() || spaces > 4 { 1 } else { spaces };
    let inside = &rest[spaces..];
    let is_end = |rest: &str| rest.is_empty() || rest.starts_with(' ');
    let task = [("[ ]", false), ("[x]", true), ("[X]", true)].into_iter();
    let mut task = task.filter_map(|(box_, is_done)| {
        let rest = inside.strip_prefix(box_).filter(|it| is_end(it))?;
        Some((is_done, rest))
    });
    if kind == Kind::Bullet
        && let Some((is_done, rest)) = task.next()
    {
        let long = words.len() - rest.len() + usize::from(!rest.is_empty());
        return Some((Kind::Task(is_done), long));
    }
    Some((kind, long + spaces))
}

/// The names that begin a block of HTML. Others are a part of a sentence.
const TAGS: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "body",
    "center",
    "details",
    "dialog",
    "dd",
    "div",
    "dl",
    "dt",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "html",
    "iframe",
    "li",
    "link",
    "main",
    "menu",
    "meta",
    "nav",
    "ol",
    "p",
    "pre",
    "script",
    "section",
    "style",
    "summary",
    "table",
    "tbody",
    "td",
    "textarea",
    "th",
    "thead",
    "tr",
    "ul",
    "video",
    "picture",
    "img",
];

fn is_html(words: &str) -> bool {
    let Some(rest) = words.strip_prefix('<') else { return false };
    if rest.starts_with("!--") {
        return true;
    }
    let rest = rest.strip_prefix('/').unwrap_or(rest);
    let name = &rest[..rest.bytes().take_while(u8::is_ascii_alphanumeric).count()];
    let is_end = rest[name.len()..].chars().next().is_none_or(|it| matches!(it, ' ' | '>' | '/'));
    is_end && TAGS.iter().any(|it| it.eq_ignore_ascii_case(name))
}

/// Whether it is the line under the names of a table.
fn is_under_names(words: &str) -> bool {
    let words = words.trim();
    words.contains('-')
        && words.contains('|')
        && words.chars().all(|it| matches!(it, '|' | '-' | ':' | ' '))
}

/// Whether a line begins something else, and so ends the paragraph over it.
fn interrupts(line: Line, is_in_list: bool) -> bool {
    let words = line.words();
    let is_item = item(words, is_in_list).is_some_and(|(kind, long)| {
        is_in_list || !words[long..].trim().is_empty() && !matches!(kind, Kind::Numbered(2..))
    });
    is_item
        || fence(words).is_some()
        || heading(words).is_some()
        || is_rule(words)
        || words.starts_with('>')
        || is_html(words)
}

struct Reader<'a> {
    text: &'a str,
    lines: Vec<Line<'a>>,
    found: Vec<Block>,
    /// Where the inside of each item begins that is open.
    open: Vec<(usize, usize)>,
}

/// The blocks of a page, in order. There is always one, if only to begin with.
pub fn read(text: &str) -> Vec<Block> {
    let mut lines = Vec::new();
    let mut at = 0;
    for line in text.split('\n') {
        lines.push(Line { at, text: line });
        at += line.len() + 1;
    }
    let mut it = Reader { text, lines, found: Vec::new(), open: Vec::new() };
    it.read();
    it.found
}

impl<'a> Reader<'a> {
    fn read(&mut self) {
        let mut at = 0;
        while at < self.lines.len() {
            let blank = self.lines[at..].iter().take_while(|it| it.is_blank()).count();
            if blank > 0 {
                self.read_blank(at, blank);
                at += blank;
            } else {
                at = self.read_block(at).max(at + 1);
            }
        }
    }

    /// Two paragraphs have one blank line between them. With more there is an empty one.
    fn read_blank(&mut self, from: usize, many: usize) {
        let is_end = from + many == self.lines.len();
        let begin = if self.found.is_empty() { from } else { from + 1 };
        let last = if is_end { from + many } else { from + many - 1 };
        for at in (begin..last).step_by(2) {
            self.open.clear();
            let line = self.lines[at];
            let range = line.at..line.end();
            let parts = vec![Part { at: 0, range: line.at..line.at }];
            self.add(Kind::Text, 0, range, String::new(), parts);
        }
    }

    fn add(
        &mut self,
        kind: Kind,
        indent: usize,
        range: Range<usize>,
        words: String,
        parts: Vec<Part>,
    ) -> &mut Block {
        let (level, language) = (self.open.len(), String::new());
        self.found.push(Block {
            kind,
            level,
            range,
            words,
            language,
            indent,
            inner: indent,
            parts,
        });
        self.found.last_mut().expect("it was put there")
    }

    /// Reads what begins at a line, and answers where the next thing does.
    fn read_block(&mut self, from: usize) -> usize {
        let line = self.lines[from];
        let (indent, words) = (line.indent(), line.words());
        // A line that isn't as far in as the inside of an item isn't in it.
        while self.open.last().is_some_and(|it| indent < it.1) {
            self.open.pop();
        }
        let base = self.open.last().map_or(0, |it| it.1);
        if indent >= base + 4 {
            let is_in = |it: &Line| it.is_blank() || it.indent() >= base + 4;
            let mut end = from + self.lines[from..].iter().take_while(|it| is_in(it)).count();
            while self.lines[end - 1].is_blank() {
                end -= 1;
            }
            return self.add_source(Kind::Other, base, from..end, from..end);
        }
        if let Some(fence) = fence(words) {
            return self.read_code(from, indent, fence);
        }
        if let Some(size) = heading(words) {
            let begin = line.at + (line.text.len() - words.len()) + usize::from(size) + 1;
            self.add_line(Kind::Heading(size), indent, line, begin);
            return from + 1;
        }
        if is_rule(words) {
            self.add(Kind::Rule, indent, line.at..line.end(), String::new(), Vec::new());
            return from + 1;
        }
        if words.starts_with('>') {
            return self.read_quote(from, indent);
        }
        if let Some((kind, long)) = item(words, !self.open.is_empty() || self.is_after_item(from)) {
            return self.read_item(from, indent, kind, long);
        }
        if is_html(words) {
            let is_comment = words.starts_with("<!--");
            let is_last = |it: &Line| if is_comment { it.text.contains("-->") } else { false };
            let mut end = from + 1;
            while !is_last(&self.lines[end - 1])
                && self.lines.get(end).is_some_and(|it| is_comment || !it.is_blank())
            {
                end += 1;
            }
            return self.add_source(Kind::Other, indent, from..end, from..end);
        }
        if words.contains('|') && self.lines.get(from + 1).is_some_and(|it| is_under_names(it.text))
        {
            let rest = &self.lines[from..];
            let end = from + rest.iter().take_while(|it| !it.is_blank()).count();
            return self.add_source(Kind::Other, indent, from..end, from..end);
        }
        self.read_words(from, indent, Kind::Text, 0)
    }

    fn is_after_item(&self, from: usize) -> bool {
        from > 0
            && !self.lines[from - 1].is_blank()
            && self.found.last().is_some_and(|it| it.kind.is_item())
    }

    fn add_line(&mut self, kind: Kind, indent: usize, line: Line, begin: usize) {
        // Spaces before the words are no part of them.
        let words = &self.text[begin..line.end()];
        let words = words.trim_start();
        let begin = line.end() - words.len();
        let parts = vec![Part { at: 0, range: begin..line.end() }];
        self.add(kind, indent, line.at..line.end(), words.to_owned(), parts);
    }

    /// Something of which every line is typed in as it is.
    fn add_source(
        &mut self,
        kind: Kind,
        indent: usize,
        all: Range<usize>,
        inside: Range<usize>,
    ) -> usize {
        let (mut words, mut parts) = (String::new(), Vec::new());
        for line in &self.lines[inside] {
            if !parts.is_empty() {
                words.push('\n');
            }
            let line = line.without(indent);
            parts.push(Part { at: words.len(), range: line.at..line.end() });
            words += line.text;
        }
        let range = self.lines[all.start].at..self.lines[all.end - 1].end();
        self.add(kind, indent, range, words, parts);
        all.end
    }

    fn read_code(&mut self, from: usize, indent: usize, (sign, long): (char, usize)) -> usize {
        let is_last = |it: &&Line| {
            let words = it.text.trim();
            words.len() >= long && words.chars().all(|it| it == sign)
        };
        let rest = &self.lines[from + 1..];
        let inside = rest.iter().take_while(|it| !is_last(it)).count();
        let (begin, mut end) = (from + 1, from + 1 + inside);
        let is_closed = end < self.lines.len();
        if !is_closed && inside > 1 && self.lines[end - 1].text.is_empty() {
            // That is only where the page ends.
            end -= 1;
        }
        let next = self.add_source(
            Kind::Code,
            indent,
            from..if is_closed { end + 1 } else { end },
            begin..end,
        );
        let language = self.lines[from].words().trim_start_matches(sign).trim().to_owned();
        if let Some(it) = self.found.last_mut() {
            it.language = language;
        }
        next
    }

    /// The paragraphs of a quote, or all of it as its source if it has more than these.
    fn read_quote(&mut self, from: usize, indent: usize) -> usize {
        let mut inside: Vec<Line> = Vec::new();
        for line in &self.lines[from..] {
            let (begin, words) = (line.text.len() - line.words().len(), line.words());
            if let Some(rest) = words.strip_prefix('>') {
                let skipped = 1 + usize::from(rest.starts_with(' '));
                let skipped = begin + skipped;
                inside.push(Line { at: line.at + skipped, text: &line.text[skipped..] });
            } else if !line.is_blank()
                && inside.last().is_some_and(|it| !it.is_blank())
                && !interrupts(*line, false)
            {
                inside.push(*line);
            } else {
                break;
            }
        }
        let end = from + inside.len();
        let is_more = |it: &Line| {
            !it.is_blank() && (interrupts(*it, false) || it.indent() >= 4 || it.text.contains("|"))
                || is_picture(it.text)
        };
        if inside.iter().any(is_more) {
            return self.add_source(Kind::Other, indent, from..end, from..end);
        }
        let mut at = 0;
        while at < inside.len() {
            let long = inside[at..].iter().take_while(|it| !it.is_blank()).count();
            if long == 0 && !(inside.len() == 1) {
                at += 1;
                continue;
            }
            let those = at..at + long.max(1);
            let (words, parts) = joined(&inside[those.clone()]);
            let lines = &self.lines[from + those.start..from + those.end];
            let range = lines[0].at..lines[lines.len() - 1].end();
            self.add(Kind::Quote, indent, range, words, parts);
            at = those.end;
        }
        end
    }

    fn read_item(&mut self, from: usize, indent: usize, kind: Kind, long: usize) -> usize {
        let line = self.lines[from];
        let begin = line.text.len() - line.words().len() + long;
        let rest = line.text.get(begin..).unwrap_or_default();
        // The box of a task is a part of what is inside.
        let mark = match kind {
            Kind::Task(_) => 1 + line.words()[1..].find('[').unwrap_or(1),
            _ => long,
        };
        let inner = indent + mark.max(2);
        if let Some(fence) = fence(rest) {
            let next = self.read_code(from, indent, fence);
            if let Some(it) = self.found.last() {
                let to = from..next;
                let _ = it;
                self.found.pop();
                self.add_source(Kind::Other, indent, to.clone(), to);
            }
            return next;
        }
        let next = self.read_words(from, indent, kind, begin);
        if let Some(it) = self.found.last_mut().filter(|it| it.kind == kind) {
            it.inner = inner;
            self.open.push((indent, inner));
        }
        next
    }

    /// A paragraph, or what an item says: lines until something else begins.
    fn read_words(&mut self, from: usize, indent: usize, kind: Kind, skipped: usize) -> usize {
        let first = self.lines[from];
        let text = first.text.get(skipped..).unwrap_or_default();
        let mut inside = vec![Line { at: first.end() - text.len(), text }];
        let is_in_list = kind.is_item() || !self.open.is_empty();
        let mut kind = kind;
        let mut end = from + 1;
        while let Some(line) = self.lines.get(end).filter(|it| !it.is_blank()) {
            let under = line.text.trim();
            let is_under = |sign: char| !under.is_empty() && under.chars().all(|it| it == sign);
            if kind == Kind::Text && line.indent() < 4 && (is_under('=') || is_under('-')) {
                kind = Kind::Heading(if is_under('=') { 1 } else { 2 });
                end += 1;
                break;
            }
            if text.trim().is_empty() || interrupts(*line, is_in_list) {
                break;
            }
            inside.push(*line);
            end += 1;
        }
        if inside.iter().any(|it| is_picture(it.text)) {
            return self.add_source(Kind::Other, indent, from..end, from..end);
        }
        let (words, parts) = joined(&inside);
        let range = first.at..self.lines[end - 1].end();
        self.add(kind, indent, range, words, parts);
        end
    }
}

fn is_picture(text: &str) -> bool {
    text.split("![").skip(1).any(|it| it.contains("]("))
}

/// Whether the backslash at its end ends the line, and isn't one that is meant.
fn breaks(line: &str) -> bool {
    (line.len() - line.trim_end_matches('\\').len()) % 2 == 1
}

/// The words of a paragraph, whose lines are one where it is read.
fn joined(lines: &[Line]) -> (String, Vec<Part>) {
    let (mut words, mut parts) = (String::new(), Vec::new());
    for (at, line) in lines.iter().enumerate() {
        let begin = line.text.len() - line.text.trim_start().len();
        let is_last = at + 1 == lines.len();
        let whole = &line.text[begin..];
        // Two spaces or a backslash where a line ends keep its end. Where nothing follows yet, it is about to.
        let (text, is_kept) = match whole.strip_suffix('\\').filter(|_| breaks(whole)) {
            Some(text) => (text, true),
            _ if !is_last && whole.ends_with("  ") => (whole.trim_end(), true),
            _ => (whole, false),
        };
        let start = line.at + begin;
        parts.push(Part { at: words.len(), range: start..start + text.len() });
        words += text;
        if is_kept {
            words.push('\n');
        } else if !is_last {
            words.push(' ');
        }
        if is_kept && is_last {
            let end = line.at + line.text.len();
            parts.push(Part { at: words.len(), range: end..end });
        }
    }
    (words, parts)
}

/// The block at a place of the text.
pub fn find(blocks: &[Block], at: usize) -> usize {
    let first = blocks.iter().position(|it| it.range.end >= at);
    first.unwrap_or(blocks.len().saturating_sub(1))
}

// What is done to a page. Each answers the whole text, and where somebody is then.

/// A block that is about to be written, with its words as they are in a text.
#[derive(Clone)]
struct New {
    kind: Kind,
    indent: usize,
    words: String,
}

impl New {
    fn is_empty(&self) -> bool {
        self.kind == Kind::Text && self.words.trim().is_empty()
    }

    fn written(&self) -> String {
        let space = " ".repeat(self.indent);
        let words = &self.words;
        match self.kind {
            Kind::Rule => format!("{space}---"),
            Kind::Code => {
                let inside = words.replace('\n', &format!("\n{space}"));
                format!("{space}```ghost\n{space}{inside}\n{space}```")
            }
            Kind::Text if words.is_empty() => String::new(),
            kind => format!("{space}{}{words}", kind.mark()),
        }
    }
}

/// What a block is for what stands beside it.
#[derive(Clone, Copy, PartialEq)]
struct Side {
    kind: Kind,
    is_empty: bool,
}

impl From<&Block> for Side {
    fn from(it: &Block) -> Side {
        Side { kind: it.kind, is_empty: it.is_empty() }
    }
}

impl From<&New> for Side {
    fn from(it: &New) -> Side {
        Side { kind: it.kind, is_empty: it.is_empty() }
    }
}

/// What stands between two blocks: what is there, if that is enough for them.
fn between(before: Side, after: Side, there: &str) -> String {
    let blank = there.matches('\n').count().saturating_sub(1);
    let are_items = before.kind.is_item() && after.kind.is_item();
    let is_enough = !there.is_empty()
        && if before.is_empty || after.is_empty {
            blank == 1
        } else {
            are_items
                || blank == 1
                || matches!(before.kind, Kind::Heading(_) | Kind::Rule | Kind::Code) && blank == 0
        };
    if is_enough && !there.contains('>') {
        there.to_owned()
    } else if are_items {
        "\n".to_owned()
    } else if before.kind == Kind::Quote && after.kind == Kind::Quote {
        "\n>\n".to_owned()
    } else {
        "\n\n".to_owned()
    }
}

/// Whether what stands beside one is right for the other too.
fn is_alike(one: Side, other: Side) -> bool {
    one == other || one.kind.is_item() && other.kind.is_item()
}

/// Puts others in the place of some blocks, with what has to be between them.
fn put(text: &str, blocks: &[Block], those: Range<usize>, new: &[New]) -> String {
    let before = those.start.checked_sub(1).map(|at| &blocks[at]);
    let after = blocks.get(those.end);
    let here = those.start.min(blocks.len().saturating_sub(1));
    let [first, last] = [blocks.get(here), blocks.get(those.end.saturating_sub(1))];
    let begin = before.map_or(0, |it| it.range.end);
    let end = after.map_or(last.map_or(text.len(), |it| it.range.end), |it| it.range.start);
    // What was between them is kept where it does.
    let gap_before = first.map_or("", |it| text.get(begin..it.range.start).unwrap_or_default());
    let gap_after = last.map_or("", |it| text.get(it.range.end..end).unwrap_or_default());
    let mut all = text[..begin].to_owned();
    let mut side = before.map(Side::from);
    for (at, it) in new.iter().enumerate() {
        if let Some(side) = side {
            let is_same =
                !those.is_empty() && first.is_some_and(|old| is_alike(old.into(), it.into()));
            all += &match at {
                0 if is_same => gap_before.to_owned(),
                0 => between(side, it.into(), gap_before),
                _ => between(side, it.into(), ""),
            };
        }
        all += &it.written();
        side = Some(it.into());
    }
    if let (Some(side), Some(after)) = (side, after) {
        let is_same = |it: &New| {
            last.is_some_and(|last| !those.is_empty() && is_alike(last.into(), it.into()))
        };
        let longer = if gap_before.len() > gap_after.len() { gap_before } else { gap_after };
        all += &match new.last() {
            None => between(side, after.into(), longer),
            Some(it) if is_same(it) => gap_after.to_owned(),
            Some(_) => between(side, after.into(), gap_after),
        };
    }
    all + &text[end..]
}

/// Moves the lines of some blocks in or out.
fn shifted(text: &str, blocks: &[Block], those: Range<usize>, by: isize) -> String {
    if by == 0 || those.is_empty() {
        return text.to_owned();
    }
    let range = blocks[those.start].range.start..blocks[those.end - 1].range.end;
    let inside: Vec<String> = text[range.clone()]
        .split('\n')
        .map(|it| {
            if it.trim().is_empty() {
                return it.to_owned();
            }
            let line = Line { at: 0, text: it };
            let space = line.indent().saturating_add_signed(by);
            " ".repeat(space) + line.words()
        })
        .collect();
    format!("{}{}{}", &text[..range.start], inside.join("\n"), &text[range.end..])
}

/// Where the last one ends that is inside of an item.
fn family(blocks: &[Block], block: usize) -> usize {
    let level = blocks[block].level;
    let is_item = blocks[block].kind.is_item();
    let inside = blocks[block + 1..].iter().take_while(|it| is_item && it.level > level).count();
    block + 1 + inside
}

/// Where the words of a block are, as they are written.
fn source<'a>(text: &'a str, block: &Block) -> &'a str {
    match (block.parts.first(), block.parts.last()) {
        (Some(first), Some(last)) => &text[first.range.start..last.range.end],
        _ => "",
    }
}

/// The words of a block for one of another kind.
fn words_for(text: &str, block: &Block, kind: Kind) -> String {
    match kind {
        // All of it has to be on one line.
        Kind::Heading(_) => block.words.replace('\n', " "),
        Kind::Code => block.words.clone(),
        Kind::Rule => String::new(),
        _ if matches!(block.kind, Kind::Code | Kind::Other) => block.words.replace('\n', "\\\n"),
        Kind::Quote => block.words.replace('\n', "\\\n> "),
        _ if block.kind == Kind::Quote => block.words.replace('\n', "\\\n"),
        _ => source(text, block).to_owned(),
    }
}

/// Has the numbers of a list go on by one, if they did before. `new` was just put there.
fn numbered(mut text: String, new: usize) -> String {
    let Some(level) = read(&text).get(new).map(|it| it.level) else { return text };
    for step in 0.. {
        let blocks = read(&text);
        let is_in = |it: &&Block| it.level > level || matches!(it.kind, Kind::Numbered(_));
        let Some(it) = blocks.get(new).filter(|it| matches!(it.kind, Kind::Numbered(_))) else {
            break;
        };
        debug_assert_eq!(it.level, level);
        let first = new
            - blocks[..new].iter().rev().take_while(is_in).filter(|it| it.level >= level).count();
        let end = new + blocks[new..].iter().take_while(is_in).count();
        let those: Vec<(usize, u32)> = (first..end)
            .filter(|at| blocks[*at].level == level)
            .filter_map(|at| match blocks[at].kind {
                Kind::Numbered(number) => Some((at, number)),
                _ => None,
            })
            .collect();
        let others: Vec<u32> = those.iter().filter(|it| it.0 != new).map(|it| it.1).collect();
        let is_same = others.len() > 1 && others.windows(2).all(|it| it[0] == it[1]);
        let begin = if is_same { others[0] } else { those.first().map_or(1, |it| it.1) };
        let right = |place: usize| if is_same { begin } else { begin + place as u32 };
        let wrong = those.iter().enumerate().find(|(place, it)| it.1 != right(*place));
        let Some((place, (at, _))) = wrong else { break };
        text = with_kind(&text, &blocks, *at, Kind::Numbered(right(place)));
        if step > 10_000 {
            break;
        }
    }
    text
}

/// Makes a block another kind, and moves what is inside of it along.
fn with_kind(text: &str, blocks: &[Block], block: usize, kind: Kind) -> String {
    let it = &blocks[block];
    let new = New { kind, indent: it.indent, words: words_for(text, it, kind) };
    let inner = match kind {
        Kind::Task(_) => 2,
        kind if kind.is_item() => kind.mark().len(),
        _ => 0,
    };
    let by = (it.indent + inner) as isize - it.inner as isize;
    // From the end, so that the places before it stay right.
    let text = shifted(text, blocks, block + 1..family(blocks, block), by);
    let blocks = read_again(&text, blocks, block);
    put(&text, &blocks, block..block + 1, &[new])
}

/// The blocks up to one are where they were, and the next one may be another way.
fn read_again(text: &str, blocks: &[Block], block: usize) -> Vec<Block> {
    let now = read(text);
    if now.len() == blocks.len() {
        return now;
    }
    // What was inside of it is read another way without it, so only its neighbours count.
    let mut all = blocks[..=block].to_vec();
    let rest = now.into_iter().skip_while(|it| it.range.start <= blocks[block].range.end);
    all.extend(rest);
    all
}

/// Somebody typed into a block: these are its words now, and `at` is where the caret is in them.
pub fn typed(text: &str, blocks: &[Block], block: usize, words: &str, at: usize) -> Option<Done> {
    let it = blocks.get(block)?;
    let (range, new) = difference(&it.words, words)?;
    let indent = it.indent;
    if it.kind == Kind::Text && words == "```" {
        let code = New { kind: Kind::Code, indent, words: String::new() };
        return Some(done(put(text, blocks, block..block + 1, &[code]), block, 0));
    }
    if it.kind == Kind::Text && ["---", "***", "___"].contains(&words) {
        return Some(ruled(text, blocks, block));
    }
    if words.is_empty() && matches!(it.kind, Kind::Text | Kind::Other) {
        let empty = New { kind: Kind::Text, indent: 0, words: String::new() };
        return Some(done(put(text, blocks, block..block + 1, &[empty]), block, 0));
    }
    if let Some(rest) = words.strip_prefix("[] ").filter(|_| it.kind == Kind::Text) {
        let task = New { kind: Kind::Task(false), indent, words: rest.to_owned() };
        return Some(done(
            put(text, blocks, block..block + 1, &[task]),
            block,
            at.saturating_sub(3),
        ));
    }
    let space = " ".repeat(indent);
    let is_source = matches!(it.kind, Kind::Code | Kind::Other);
    if it.parts.is_empty() {
        // Code without a line has none to write in.
        let begin = it.range.start + text[it.range.clone()].find('\n')? + 1;
        let all = format!("{}{space}{words}\n{}", &text[..begin], &text[begin..]);
        return Some(done(all, block, at));
    }
    let new = match it.kind {
        // All of it has to be on one line.
        Kind::Heading(_) => new.replace('\n', " "),
        _ if is_source => new.replace('\n', &format!("\n{space}")),
        _ => new.replace('\n', &format!("\n{}", it.lead())),
    };
    let begin = it.in_text(range.start);
    // Where nothing is taken out, the end is the same place and not the beginning of the next line.
    let end = if range.is_empty() { begin } else { it.in_text(range.end) };
    // A line that was ended with nothing after it begins now.
    let hangs = it.parts.len() > 1 && it.parts.last().is_some_and(|it| it.range.is_empty());
    let is_begun = range.start == it.words.len() && hangs && !is_source;
    let new = if is_begun && !new.is_empty() { format!("\n{}{new}", it.lead()) } else { new };
    let caret = begin
        + new.len().saturating_sub(
            words.len().saturating_sub(at).saturating_sub(it.words.len() - range.end),
        );
    let all = format!("{}{new}{}", &text[..begin], &text[end..]);
    let now = read(&all);
    let block = find(&now, caret);
    Some(Done { at: now[block].in_words(caret), block, text: all })
}

fn done(text: String, block: usize, at: usize) -> Done {
    let blocks = read(&text);
    let block = block.min(blocks.len() - 1);
    Done { at: at.min(blocks[block].words.len()), block, text }
}

/// A line in the place of a block, and something to go on with after it.
fn ruled(text: &str, blocks: &[Block], block: usize) -> Done {
    let indent = blocks[block].indent;
    let rule = New { kind: Kind::Rule, indent, words: String::new() };
    let empty = New { kind: Kind::Text, indent: 0, words: String::new() };
    let is_next = blocks.get(block + 1).is_some_and(|it| it.is_empty());
    let new = if is_next { vec![rule] } else { vec![rule, empty] };
    done(put(text, blocks, block..block + 1, &new), block + 1, 0)
}

/// Shift and Return at a place in the words: the line ends there, and the block goes on.
pub fn broken(text: &str, blocks: &[Block], block: usize, at: usize) -> Option<Done> {
    let it = blocks.get(block)?;
    if !it.kind.is_words() || matches!(it.kind, Kind::Heading(_)) || it.words.is_empty() {
        return None;
    }
    let begin = it.in_text(at);
    let (before, after) = (text[..begin].trim_end_matches(' '), &text[begin..]);
    let is_end = at == it.words.len();
    let after = if is_end { after } else { after.trim_start_matches(' ') };
    let rest = if is_end { String::new() } else { format!("\n{}", it.lead()) };
    Some(done(
        format!("{before}\\{rest}{after}"),
        block,
        it.words[..at].trim_end_matches(' ').len() + 1,
    ))
}

/// Return at a place in the words: what is behind it goes into a block of its own.
pub fn split(text: &str, blocks: &[Block], block: usize, at: usize) -> Option<Done> {
    let it = blocks.get(block).filter(|it| it.kind.is_words())?;
    if it.words.is_empty() && it.kind != Kind::Text {
        // An item with nothing in it ends the list.
        return if it.level > 0 {
            indented(text, blocks, block, false, at)
        } else {
            turned(text, blocks, block, Kind::Text, 0)
        };
    }
    let next = match it.kind {
        Kind::Task(_) => Kind::Task(false),
        Kind::Numbered(number) => Kind::Numbered(number + 1),
        Kind::Bullet => Kind::Bullet,
        _ => Kind::Text,
    };
    let new = |kind, words: &str| New { kind, indent: it.indent, words: words.to_owned() };
    if at == 0 && !it.words.is_empty() {
        // What is there is pushed down.
        let kind = if it.kind.is_item() { it.kind } else { Kind::Text };
        let here = new(kind, "");
        let mark = it.range.start..it.range.end;
        let gap = between((&here).into(), it.into(), "");
        let first = block.checked_sub(1).map_or(String::new(), |at| {
            between((&blocks[at]).into(), (&here).into(), &text[blocks[at].range.end..mark.start])
        });
        let begin = block.checked_sub(1).map_or(0, |at| blocks[at].range.end);
        let all =
            format!("{}{first}{}{gap}{}", &text[..begin], here.written(), &text[mark.start..]);
        return Some(done(numbered(all, block + 1), block + 1, 0));
    }
    let (from, all) = (it.in_text(at), source(text, it));
    let begin = it.parts.first().map_or(from, |it| it.range.start);
    let (before, after) = all.split_at(from - begin);
    let before = match it.kind {
        Kind::Quote => it.words[..at].trim_end().replace('\n', "\\\n> "),
        _ => {
            let before = before.trim_end();
            before.strip_suffix('\\').filter(|_| breaks(before)).unwrap_or(before).to_owned()
        }
    };
    let after = match it.kind {
        Kind::Quote => it.words[at..].trim_start().replace('\n', "\\\n"),
        _ => after.trim_start_matches('\\').trim_start().to_owned(),
    };
    let those = [new(it.kind, &before), new(next, &after)];
    Some(done(numbered(put(text, blocks, block..block + 1, &those), block + 1), block + 1, 0))
}

/// An empty paragraph after a block, to go on with.
pub fn followed(text: &str, blocks: &[Block], block: usize, _: usize) -> Option<Done> {
    blocks.get(block)?;
    let empty = New { kind: Kind::Text, indent: 0, words: String::new() };
    Some(done(put(text, blocks, block + 1..block + 1, &[empty]), block + 1, 0))
}

/// Says in which language the code of a block is.
pub fn in_language(text: &str, blocks: &[Block], block: usize, language: &str) -> Option<Done> {
    let it = blocks.get(block).filter(|it| it.kind == Kind::Code && it.language != language)?;
    let whole = &text[it.range.clone()];
    let first = whole.split('\n').next().unwrap_or_default();
    let fence = first.trim_end_matches(|it| !matches!(it, '`' | '~'));
    let language = language.replace(['`', '~', '\n'], "");
    let begin = it.range.start;
    let [from, to] = [fence.len(), first.len()].map(|it| begin + it);
    Some(done(format!("{}{}{}", &text[..from], language.trim(), &text[to..]), block, 0))
}

/// Backspace where a block begins: it becomes plain, and then a part of what is before it.
pub fn back(text: &str, blocks: &[Block], block: usize) -> Option<Done> {
    let it = blocks.get(block)?;
    match it.kind {
        Kind::Rule => return None,
        Kind::Code | Kind::Other if !it.words.is_empty() => return None,
        kind if kind.is_item() && it.level > 0 => return indented(text, blocks, block, false, 0),
        Kind::Text => {}
        _ => return turned(text, blocks, block, Kind::Text, 0),
    }
    let before = blocks.get(block.checked_sub(1)?)?;
    if before.kind == Kind::Rule {
        return Some(done(put(text, blocks, block - 1..block, &[]), block - 1, 0));
    }
    if it.words.is_empty() {
        let at = before.words.len();
        return Some(done(put(text, blocks, block..block + 1, &[]), block - 1, at));
    }
    joined_with_next(text, blocks, block - 1)
}

/// Delete where the words of a block end: what is after it becomes a part of it.
pub fn joined_with_next(text: &str, blocks: &[Block], block: usize) -> Option<Done> {
    let (it, next) = (blocks.get(block)?, blocks.get(block + 1)?);
    if next.kind == Kind::Rule || next.is_empty() {
        return Some(done(put(text, blocks, block + 1..block + 2, &[]), block, it.words.len()));
    }
    if it.is_empty() {
        return Some(done(put(text, blocks, block..block + 1, &[]), block, 0));
    }
    if !it.kind.is_words() || !next.kind.is_words() {
        return None;
    }
    let words = words_for(text, next, it.kind);
    let all = New { kind: it.kind, indent: it.indent, words: source(text, it).to_owned() + &words };
    Some(done(put(text, blocks, block..block + 2, &[all]), block, it.words.len()))
}

/// Makes a block another kind. Its words stay.
pub fn turned(text: &str, blocks: &[Block], block: usize, kind: Kind, at: usize) -> Option<Done> {
    let it = blocks.get(block)?;
    if it.kind == kind {
        return None;
    }
    if kind == Kind::Rule {
        if it.words.is_empty() {
            return Some(ruled(text, blocks, block));
        }
        let all = New { kind, indent: it.indent, words: String::new() };
        let end = family(blocks, block);
        return Some(done(put(text, blocks, end..end, &[all]), block, at));
    }
    let all = with_kind(text, blocks, block, kind);
    Some(done(numbered(all, block), block, at))
}

/// Takes the words out of a block, and makes it another kind.
pub fn begun(text: &str, blocks: &[Block], block: usize, kind: Kind) -> Option<Done> {
    let empty = New { kind: Kind::Text, indent: blocks.get(block)?.indent, words: String::new() };
    let all = put(text, blocks, block..block + 1, &[empty]);
    let now = read(&all);
    turned(&all, &now, block, kind, 0).or_else(|| Some(done(all, block, 0)))
}

/// Puts an item into the one before it, or takes it out of the one it is in.
pub fn indented(
    text: &str,
    blocks: &[Block],
    block: usize,
    is_in: bool,
    at: usize,
) -> Option<Done> {
    let it = blocks.get(block).filter(|it| it.kind.is_item())?;
    let mut before = blocks[..block].iter().rev();
    let to = if is_in {
        let other = before.find(|other| other.level <= it.level)?;
        (other.level == it.level && other.kind.is_item()).then_some(other.inner)?
    } else {
        let other = before.find(|other| other.level < it.level && other.kind.is_item())?;
        other.indent
    };
    let by = to as isize - it.indent as isize;
    let end = family(blocks, block);
    let mut all = shifted(text, blocks, block..end, by);
    let now = read(&all);
    let (level, others) = (now.get(block)?.level, now[..block].iter().rev());
    let is_first = others.take_while(|it| it.level >= level).all(|it| it.level > level);
    if is_first && matches!(it.kind, Kind::Numbered(_)) {
        all = with_kind(&all, &now, block, Kind::Numbered(1));
    }
    // The list that it was in has one less.
    let all = numbered(all, block);
    Some(done(if is_in { numbered(all, end) } else { all }, block, at))
}

/// Ticks a task off, or not.
pub fn ticked(text: &str, blocks: &[Block], block: usize) -> Option<Done> {
    let it = blocks.get(block)?;
    let Kind::Task(is_done) = it.kind else { return None };
    let at = it.range.start + text[it.range.clone()].find('[')? + 1;
    let all = format!("{}{}{}", &text[..at], if is_done { " " } else { "x" }, &text[at + 1..]);
    Some(done(all, block, it.words.len()))
}

/// Takes a block out, with what is inside of it.
pub fn removed(text: &str, blocks: &[Block], block: usize) -> Option<Done> {
    let end = blocks.get(block).map(|_| family(blocks, block))?;
    let all = put(text, blocks, block..end, &[]);
    let all = if all.trim().is_empty() { String::new() } else { all };
    Some(done(
        numbered(all, block),
        block.min(blocks.len() - (end - block)).saturating_sub(usize::from(end == blocks.len())),
        0,
    ))
}

/// The same once more, under it.
pub fn doubled(text: &str, blocks: &[Block], block: usize) -> Option<Done> {
    let it = blocks.get(block)?;
    let end = family(blocks, block);
    let last = &blocks[end - 1];
    let all = &text[it.range.start..last.range.end];
    let gap = between(last.into(), it.into(), "");
    let at = last.range.end;
    let text = format!("{}{gap}{all}{}", &text[..at], &text[at..]);
    Some(done(numbered(text, end), end, 0))
}

/// Moves a block over the one before it or under the one after it, each with what is inside of it.
pub fn moved(text: &str, blocks: &[Block], block: usize, is_up: bool, at: usize) -> Option<Done> {
    let it = blocks.get(block)?;
    let end = family(blocks, block);
    let (first, second) = if is_up {
        let before = blocks[..block].iter().rposition(|other| other.level <= it.level)?;
        (blocks[before].level == it.level).then_some((before..block, block..end))?
    } else {
        let after = blocks.get(end).filter(|other| other.level == it.level)?;
        let _ = after;
        (block..end, end..family(blocks, end))
    };
    let slice =
        |it: &Range<usize>| &text[blocks[it.start].range.start..blocks[it.end - 1].range.end];
    let side = |at: usize| Side::from(&blocks[at]);
    let gap = |from: usize, to: usize| &text[blocks[from].range.end..blocks[to].range.start];
    let mut all = String::new();
    if let Some(before) = first.start.checked_sub(1) {
        all += &text[..blocks[before].range.end];
        all += &between(side(before), side(second.start), gap(before, first.start));
    }
    all += slice(&second);
    all += &between(side(second.end - 1), side(first.start), gap(first.end - 1, second.start));
    all += slice(&first);
    match blocks.get(second.end) {
        Some(after) => {
            all += &between(side(first.end - 1), after.into(), gap(second.end - 1, second.end));
            all += &text[after.range.start..];
        }
        None => all += &text[blocks[second.end - 1].range.end..],
    }
    let now = if is_up { first.start } else { first.start + second.len() };
    Some(done(numbered(all, now), now, at))
}

mod inline;
pub use inline::{Mark, Run, linked, marked, runs};

#[cfg(test)]
#[path = "blocks/tests.rs"]
mod tests;
