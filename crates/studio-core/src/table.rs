//! A file of data as a table: lines of values, or JSON that is a list of maps or a map of them. The
//! text stays what counts. Whatever is done to a table is a few changes of its text, and the rest of
//! the file stays as somebody wrote it.

use std::ops::Range;

use crate::code::Change;

/// How a file holds its table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// A line for each row, with this between two values. The first line has the names.
    Lines(char),
    /// JSON: a map for each row.
    List,
    /// JSON: a map with a map for each name. The names are the first column.
    Named,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sort {
    Text,
    Number,
    Truth,
    Null,
    /// A list or a map, which is shown as it is written.
    More,
}

/// One value of a row.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Cell {
    /// The value as it is written.
    range: Range<usize>,
    /// Its name, where the row has one for each.
    key: Option<Range<usize>>,
    column: usize,
    sort: Sort,
    words: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    /// All of it. What is between two rows isn't a part of either.
    range: Range<usize>,
    /// Where its name is, if the rows have names.
    name: Option<(Range<usize>, String)>,
    cells: Vec<Cell>,
    /// For each column, which of the cells is in it.
    at: Vec<Option<usize>>,
}

/// A table, and where everything in it is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    /// How the file holds it.
    pub form: Form,
    /// The names of its columns.
    pub columns: Vec<String>,
    /// The line with the names, where there is one.
    head: Option<Row>,
    rows: Vec<Row>,
    /// What is around the rows, without its brackets.
    inside: Range<usize>,
}

/// A value that becomes another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Put {
    /// Its row, from 0, without the line of names.
    pub row: usize,
    /// Its column.
    pub column: usize,
    /// What is there afterwards, as somebody reads it.
    pub words: String,
}

/// What a column is called that holds the names of the rows.
pub const NAME: &str = "Name";

impl Table {
    /// Reads a file as a table. `None` if it is none.
    pub fn read(path: &str, text: &str) -> Option<Table> {
        let ending = path.rsplit_once('.').map_or("", |it| it.1).to_ascii_lowercase();
        match &*ending {
            "csv" => Some(lines(text, separator_of(text))),
            "tsv" => Some(lines(text, '\t')),
            "json" => json(text),
            _ => None,
        }
    }

    /// Whether a file can be a table, without reading it.
    pub fn can_be(path: &str) -> bool {
        let ending = path.rsplit_once('.').map_or("", |it| it.1).to_ascii_lowercase();
        matches!(&*ending, "csv" | "tsv" | "json")
    }

    /// How many rows it has.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether it has no rows.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    fn has_names(&self) -> bool {
        self.form == Form::Named
    }

    fn cell(&self, row: usize, column: usize) -> Option<&Cell> {
        let row = self.rows.get(row)?;
        row.at.get(column).copied().flatten().map(|it| &row.cells[it])
    }

    /// What is in a cell, as somebody reads it.
    pub fn words(&self, row: usize, column: usize) -> &str {
        if self.has_names() && column == 0 {
            return self.rows.get(row).and_then(|it| it.name.as_ref()).map_or("", |it| &it.1);
        }
        self.cell(row, column).map_or("", |it| &it.words)
    }

    /// Whether everything in a column is a number, so that it stands on the right.
    pub fn is_of_numbers(&self, column: usize) -> bool {
        let mut those = (0..self.rows.len())
            .map(|row| self.words(row, column))
            .filter(|it| !it.is_empty())
            .peekable();
        those.peek().is_some() && those.all(|it| it.parse::<f64>().is_ok())
    }

    /// Where a row begins in the text.
    pub fn place(&self, row: usize) -> usize {
        self.rows.get(row).map_or(self.inside.start, |it| it.range.start)
    }

    /// Why a value can't be there. `None` if it can.
    pub fn refuses(&self, row: usize, column: usize, words: &str) -> Option<String> {
        if !self.has_names() || column > 0 {
            return None;
        }
        if words.is_empty() {
            return Some("a row needs a name".to_owned());
        }
        let is_taken = |it: (usize, &Row)| {
            it.0 != row && it.1.name.as_ref().is_some_and(|name| name.1 == words)
        };
        self.rows.iter().enumerate().any(is_taken).then(|| format!("there is a `{words}` already"))
    }

    /// The same for the name of a column.
    pub fn refuses_name(&self, column: usize, words: &str) -> Option<String> {
        if words.is_empty() {
            return Some("a column needs a name".to_owned());
        }
        let is_taken = self.columns.iter().enumerate().any(|(at, it)| at != column && it == words);
        is_taken.then(|| format!("there is a `{words}` already"))
    }

    // What is done to it. Each answers the changes of the text, in order.

    /// Writes some values.
    pub fn put(&self, text: &str, puts: &[Put]) -> Vec<Change> {
        let mut changes = Vec::new();
        for (at, row) in self.rows.iter().enumerate() {
            let those: Vec<&Put> = puts.iter().filter(|it| it.row == at).collect();
            if those.is_empty() {
                continue;
            }
            match self.form {
                Form::Lines(separator) => {
                    let mut values = row.written(text, self.columns.len());
                    for it in those {
                        if let Some(value) = values.get_mut(it.column) {
                            *value = quoted(&it.words, separator);
                        }
                    }
                    changes.push(change(row.range.clone(), &joined(&values, separator)));
                }
                Form::List | Form::Named => self.put_in_map(text, at, &those, &mut changes),
            }
        }
        changes.sort_by_key(|it| it.range.start);
        changes
    }

    fn put_in_map(&self, text: &str, at: usize, puts: &[&Put], changes: &mut Vec<Change>) {
        let row = &self.rows[at];
        let mut new = String::new();
        let mut gone = Vec::new();
        for it in puts {
            if self.has_names() && it.column == 0 {
                if let Some((range, _)) = &row.name {
                    changes.push(change(range.clone(), &string(&it.words)));
                }
                continue;
            }
            match self.cell(at, it.column) {
                Some(cell) if it.words.is_empty() && cell.sort != Sort::Text => {
                    gone.extend(row.at[it.column]);
                }
                Some(cell) => {
                    let value = written(&it.words, cell.sort == Sort::Text);
                    changes.push(change(cell.range.clone(), &value));
                }
                None if it.words.is_empty() => {}
                None => {
                    let Some(name) = self.columns.get(it.column) else { continue };
                    let is_text = (0..self.rows.len())
                        .filter_map(|other| self.cell(other, it.column))
                        .any(|other| other.sort == Sort::Text);
                    let (before, colon) = row.between(text);
                    if !(row.cells.is_empty() && new.is_empty()) {
                        new += before;
                    }
                    new += &format!("{}{colon}{}", string(name), written(&it.words, is_text));
                }
            }
        }
        gone.sort_unstable();
        changes.extend(row.without(&gone));
        if !new.is_empty() {
            // After the last one that stays, or else the comma before it goes with what is taken out.
            let end = row.cells.last().map_or(row.range.start + 1, |it| it.range.end);
            match changes.iter_mut().find(|it| it.range.end == end && it.text.is_empty()) {
                Some(it) if gone.len() == row.cells.len() => {
                    it.text = new.trim_start_matches([',', ' ', '\n', '\t']).to_owned();
                }
                Some(it) => it.text = new,
                None => match changes.iter_mut().find(|it| it.range.end == end) {
                    Some(it) => it.text += &new,
                    None => changes.push(change(end..end, &new)),
                },
            }
        }
    }

    /// Puts a row under another, or the first one. It has the same fields, with nothing in them.
    pub fn add_row(&self, text: &str, after: Option<usize>) -> Vec<Change> {
        let Some(at) = after.filter(|_| !self.is_empty()).map(|it| it.min(self.len() - 1)) else {
            return self.add_first(text);
        };
        let row = &self.rows[at];
        let end = row.range.end;
        if let Form::Lines(separator) = self.form {
            let empty = vec![String::new(); self.columns.len()];
            let line = blank(&empty, separator);
            return vec![change(end..end, &format!("\n{line}"))];
        }
        // As the one over it is written, so that its fields are where they are there.
        let begin = row.name.as_ref().map_or(row.range.start, |it| it.0.start);
        let mut new = String::new();
        let mut from = begin;
        if let Some((range, name)) = &row.name {
            new += &string(&self.free_name(name));
            from = range.end;
        }
        for cell in &row.cells {
            new += &text[from..cell.range.start];
            new += match cell.sort {
                Sort::Text => "\"\"",
                Sort::Number => "0",
                Sort::Truth => "false",
                Sort::Null | Sort::More => "null",
            };
            from = cell.range.end;
        }
        new += &text[from..end];
        vec![change(end..end, &format!("{}{new}", self.between_rows(text)))]
    }

    fn add_first(&self, text: &str) -> Vec<Change> {
        match self.form {
            Form::Lines(separator) => {
                let end = self.head.as_ref().map_or(0, |it| it.range.end);
                let line = blank(&vec![String::new(); self.columns.len()], separator);
                vec![change(end..end, &format!("\n{line}"))]
            }
            Form::List if text[self.inside.clone()].trim().is_empty() => {
                vec![change(self.inside.clone(), "\n  {}\n")]
            }
            Form::List | Form::Named => Vec::new(),
        }
    }

    /// Takes rows out.
    pub fn remove_rows(&self, text: &str, rows: Range<usize>) -> Vec<Change> {
        let rows = rows.start.min(self.len())..rows.end.min(self.len());
        if rows.is_empty() {
            return Vec::new();
        }
        let begin = |it: &Row| it.name.as_ref().map_or(it.range.start, |name| name.0.start);
        let (first, last) = (&self.rows[rows.start], &self.rows[rows.end - 1]);
        let range = match (rows.start.checked_sub(1), self.rows.get(rows.end), &self.head) {
            // The line break before it goes too, and that after it stays.
            (Some(before), ..) => self.rows[before].range.end..last.range.end,
            (None, _, Some(head)) => head.range.end..last.range.end,
            (None, Some(next), None) => begin(first)..begin(next),
            (None, None, None) => self.inside.clone(),
        };
        debug_assert!(text.is_char_boundary(range.start) && text.is_char_boundary(range.end));
        vec![change(range, "")]
    }

    /// Puts a column after another, with a name that no other has. Answers that as well.
    pub fn add_column(&self, text: &str, after: Option<usize>) -> (String, Vec<Change>) {
        let name = free("column", |it| self.columns.iter().any(|other| other == it));
        let at = after.map_or(self.columns.len(), |it| (it + 1).min(self.columns.len()));
        let changes = match self.form {
            Form::Lines(separator) => self.each_line(text, |values, is_head| {
                let new = if is_head { quoted(&name, separator) } else { String::new() };
                values.insert(at, new);
            }),
            Form::List | Form::Named => {
                let add = |row: &Row| {
                    let (before, colon) = row.between(text);
                    let new = format!("{}{colon}null", string(&name));
                    let over = (0..at).rev().find_map(|it| row.at.get(it).copied().flatten());
                    match (over, row.cells.first()) {
                        (Some(it), _) => {
                            let end = row.cells[it].range.end;
                            change(end..end, &format!("{before}{new}"))
                        }
                        (None, Some(first)) => {
                            let start = first.key.as_ref().map_or(first.range.start, |it| it.start);
                            change(start..start, &format!("{new}{before}"))
                        }
                        (None, None) => {
                            let inside = row.range.start + 1..row.range.end - 1;
                            change(inside, &format!(" {new} "))
                        }
                    }
                };
                self.rows.iter().map(add).collect()
            }
        };
        (name, changes)
    }

    /// Takes a column out of every row.
    pub fn remove_column(&self, text: &str, column: usize) -> Vec<Change> {
        if column >= self.columns.len() || self.has_names() && column == 0 {
            return Vec::new();
        }
        match self.form {
            // A table without columns has nothing at all.
            Form::Lines(_) if self.columns.len() == 1 => vec![change(0..text.len(), "")],
            Form::Lines(_) => self.each_line(text, |values, _| {
                if column < values.len() {
                    values.remove(column);
                }
            }),
            Form::List | Form::Named => {
                let out = |row: &Row| {
                    let at = row.at.get(column).copied().flatten();
                    at.map(|it| row.without(&[it])).unwrap_or_default()
                };
                self.rows.iter().flat_map(out).collect()
            }
        }
    }

    /// Gives a column another name.
    pub fn rename_column(&self, column: usize, name: &str) -> Vec<Change> {
        if self.columns.get(column).is_none_or(|it| it == name) || self.is_fixed(column) {
            return Vec::new();
        }
        if let (Form::Lines(separator), Some(head)) = (self.form, &self.head) {
            let of = head.cells.get(column).map(|it| it.range.clone());
            return of.into_iter().map(|it| change(it, &quoted(name, separator))).collect();
        }
        let of = |row: &Row| {
            let cell = row.at.get(column).copied().flatten()?;
            Some(change(row.cells[cell].key.clone()?, &string(name)))
        };
        self.rows.iter().filter_map(of).collect()
    }

    /// Whether a column is that of the names, which can't be taken out or called something else.
    pub fn is_fixed(&self, column: usize) -> bool {
        self.has_names() && column == 0
    }

    /// Changes the values of every line.
    fn each_line(&self, text: &str, act: impl Fn(&mut Vec<String>, bool)) -> Vec<Change> {
        let Form::Lines(separator) = self.form else { return Vec::new() };
        let all =
            self.head.iter().map(|it| (it, true)).chain(self.rows.iter().map(|it| (it, false)));
        all.map(|(row, is_head)| {
            let mut values = row.written(text, self.columns.len());
            act(&mut values, is_head);
            let new = if is_head { joined(&values, separator) } else { blank(&values, separator) };
            change(row.range.clone(), &new)
        })
        .collect()
    }

    /// What is between two rows of JSON.
    fn between_rows<'a>(&self, text: &'a str) -> std::borrow::Cow<'a, str> {
        let begin = |it: &Row| it.name.as_ref().map_or(it.range.start, |name| name.0.start);
        match &self.rows[..] {
            [first, second, ..] => (&text[first.range.end..begin(second)]).into(),
            [only] => format!(",{}", &text[self.inside.start..begin(only)]).into(),
            [] => ",".into(),
        }
    }

    fn free_name(&self, like: &str) -> String {
        let is_taken = |it: &str| {
            self.rows.iter().any(|row| row.name.as_ref().is_some_and(|name| name.1 == it))
        };
        free(like.trim_end_matches(|it: char| it.is_ascii_digit() || it == ' '), is_taken)
    }
}

impl Row {
    /// What is before the name of a field but the first, and between a name and its value.
    fn between<'a>(&self, text: &'a str) -> (&'a str, &'a str) {
        let key = |it: &Cell| it.key.clone().unwrap_or(it.range.clone());
        match &self.cells[..] {
            [first, second, ..] => (
                &text[first.range.end..key(second).start],
                &text[key(first).end..first.range.start],
            ),
            [only] => (", ", &text[key(only).end..only.range.start]),
            [] => (", ", ": "),
        }
    }

    /// The changes that take some of its fields out, by where they are in the row. They are in order.
    fn without(&self, gone: &[usize]) -> Vec<Change> {
        let start = |at: usize| {
            let cell = &self.cells[at];
            cell.key.as_ref().map_or(cell.range.start, |it| it.start)
        };
        if gone.len() == self.cells.len() && !gone.is_empty() {
            return vec![change(start(0)..self.cells[gone.len() - 1].range.end, "")];
        }
        // Those from the first on take what is after them along, and the others what is before.
        let begins = gone.iter().enumerate().take_while(|(at, it)| at == *it).count();
        let first = (begins > 0).then(|| change(start(0)..start(begins), ""));
        let others = gone[begins..]
            .iter()
            .map(|it| change(self.cells[it - 1].range.end..self.cells[*it].range.end, ""));
        first.into_iter().chain(others).collect()
    }

    /// Its values as they are written, as many as there are columns.
    fn written(&self, text: &str, columns: usize) -> Vec<String> {
        let mut all: Vec<String> =
            self.cells.iter().map(|it| text[it.range.clone()].to_owned()).collect();
        if all.len() < columns {
            all.resize(columns, String::new());
        }
        all
    }
}

fn change(range: Range<usize>, text: &str) -> Change {
    Change { range, text: text.to_owned() }
}

fn free(like: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let like = if like.is_empty() { "row" } else { like };
    if !is_taken(like) {
        return like.to_owned();
    }
    (2..).map(|it| format!("{like}{it}")).find(|it| !is_taken(it)).unwrap_or_default()
}

// Lines of values.

/// What is between two values, by what the first line has more of.
fn separator_of(text: &str) -> char {
    let line = text.lines().next().unwrap_or_default();
    let count = |it: char| line.matches(it).count();
    [',', ';', '\t'].into_iter().rev().max_by_key(|it| count(*it)).unwrap_or(',')
}

fn lines(text: &str, separator: char) -> Table {
    let mut rows = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let (row, next) = read_line(text, at, separator);
        // A line with nothing in it is no row.
        if !row.range.is_empty() {
            rows.push(row);
        }
        at = next;
    }
    let head = (!rows.is_empty()).then(|| rows.remove(0));
    let columns: Vec<String> =
        head.iter().flat_map(|it| &it.cells).map(|it| it.words.clone()).collect();
    for row in &mut rows {
        row.at = (0..columns.len()).map(|it| (it < row.cells.len()).then_some(it)).collect();
    }
    Table { form: Form::Lines(separator), columns, head, rows, inside: 0..text.len() }
}

fn read_line(text: &str, start: usize, separator: char) -> (Row, usize) {
    let mut cells = Vec::new();
    let mut at = start;
    loop {
        let from = at;
        let mut words = String::new();
        if text[at..].starts_with('"') {
            at += 1;
            loop {
                let Some(end) = text[at..].find('"').map(|it| at + it) else {
                    words += &text[at..];
                    at = text.len();
                    break;
                };
                words += &text[at..end];
                at = end + 1;
                if !text[at..].starts_with('"') {
                    break;
                }
                words.push('"');
                at += 1;
            }
        }
        let rest = &text[at..];
        let end = at + rest.find([separator, '\n']).unwrap_or(rest.len());
        words += text[at..end].trim_end_matches('\r');
        let sort = if words.parse::<f64>().is_ok() { Sort::Number } else { Sort::Text };
        let column = cells.len();
        let range = from..end - usize::from(text[from..end].ends_with('\r'));
        cells.push(Cell { range, key: None, column, sort, words });
        at = end;
        if text[at..].starts_with(separator) {
            at += separator.len_utf8();
            continue;
        }
        let range = start..cells.last().map_or(at, |it| it.range.end);
        let next = (at + 1).min(text.len()).max(at);
        return (Row { range, name: None, cells, at: Vec::new() }, next);
    }
}

fn quoted(words: &str, separator: char) -> String {
    let needs = words.contains([separator, '"', '\n', '\r'])
        || words.starts_with(' ')
        || words.ends_with(' ');
    if needs { format!("\"{}\"", words.replace('"', "\"\"")) } else { words.to_owned() }
}

fn joined(values: &[String], separator: char) -> String {
    values.join(&separator.to_string())
}

/// The same for a row that may have nothing in it: a line without anything would be no row.
fn blank(values: &[String], separator: char) -> String {
    let line = joined(values, separator);
    if line.is_empty() { "\"\"".to_owned() } else { line }
}

// JSON.

/// A value of JSON, and where it is.
struct Value {
    range: Range<usize>,
    inside: Inside,
}

enum Inside {
    Map(Vec<(Range<usize>, String, Value)>),
    List(Vec<Value>),
    Text(String),
    Plain(Sort),
}

/// How deep lists and maps can be in each other.
const DEEPEST: usize = 64;

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn skip(&mut self) {
        let rest = &self.text[self.at..];
        self.at += rest.len() - rest.trim_start_matches([' ', '\t', '\n', '\r']).len();
    }

    fn takes(&mut self, what: char) -> bool {
        self.skip();
        let is_it = self.text[self.at..].starts_with(what);
        self.at += usize::from(is_it);
        is_it
    }

    fn string(&mut self) -> Option<(Range<usize>, String)> {
        self.skip();
        let start = self.at;
        let bytes = self.text.as_bytes();
        if bytes.get(start) != Some(&b'"') {
            return None;
        }
        let mut at = start + 1;
        while *bytes.get(at)? != b'"' {
            at += if bytes[at] == b'\\' { 2 } else { 1 };
        }
        self.at = at + 1;
        let range = start..self.at;
        let words = rune_json::parse_owned(self.text.get(range.clone())?).ok()?;
        Some((range, words.as_str()?.to_owned()))
    }

    fn value(&mut self, depth: usize) -> Option<Value> {
        self.skip();
        let start = self.at;
        let inside = match self.text[start..].chars().next()? {
            _ if depth > DEEPEST => return None,
            '{' => {
                self.at += 1;
                let mut all = Vec::new();
                if !self.takes('}') {
                    loop {
                        let (range, name) = self.string()?;
                        if !self.takes(':') {
                            return None;
                        }
                        all.push((range, name, self.value(depth + 1)?));
                        if self.takes('}') {
                            break;
                        }
                        if !self.takes(',') {
                            return None;
                        }
                    }
                }
                Inside::Map(all)
            }
            '[' => {
                self.at += 1;
                let mut all = Vec::new();
                if !self.takes(']') {
                    loop {
                        all.push(self.value(depth + 1)?);
                        if self.takes(']') {
                            break;
                        }
                        if !self.takes(',') {
                            return None;
                        }
                    }
                }
                Inside::List(all)
            }
            '"' => Inside::Text(self.string()?.1),
            _ => {
                let rest = &self.text[start..];
                let end = rest.find([',', '}', ']', ' ', '\t', '\n', '\r']).unwrap_or(rest.len());
                self.at += end;
                Inside::Plain(match &rest[..end] {
                    "true" | "false" => Sort::Truth,
                    "null" => Sort::Null,
                    it if it.parse::<f64>().is_ok() => Sort::Number,
                    _ => return None,
                })
            }
        };
        Some(Value { range: start..self.at, inside })
    }
}

fn json(text: &str) -> Option<Table> {
    let mut reader = Reader { text, at: 0 };
    let value = reader.value(0)?;
    reader.skip();
    if reader.at < text.len() {
        return None;
    }
    let inside = value.range.start + 1..value.range.end - 1;
    let (form, those): (Form, Vec<_>) = match value.inside {
        Inside::List(all) => (Form::List, all.into_iter().map(|it| (None, it)).collect()),
        Inside::Map(all) if !all.is_empty() => {
            (Form::Named, all.into_iter().map(|(at, name, it)| (Some((at, name)), it)).collect())
        }
        _ => return None,
    };
    let mut columns: Vec<String> = Vec::new();
    if form == Form::Named {
        columns.push(NAME.to_owned());
    }
    let first = columns.len();
    let mut rows = Vec::new();
    for (name, value) in those {
        let Inside::Map(fields) = value.inside else { return None };
        let mut cells: Vec<Cell> = Vec::new();
        for (key, field, value) in fields {
            let column = columns[first..].iter().position(|it| *it == field).map(|it| it + first);
            let column = column.unwrap_or_else(|| {
                columns.push(field);
                columns.len() - 1
            });
            let (sort, words) = match value.inside {
                Inside::Text(words) => (Sort::Text, words),
                Inside::Plain(Sort::Null) => (Sort::Null, String::new()),
                Inside::Plain(sort) => (sort, text[value.range.clone()].to_owned()),
                _ => (Sort::More, on_one_line(&text[value.range.clone()])),
            };
            cells.push(Cell { range: value.range, key: Some(key), column, sort, words });
        }
        rows.push(Row { range: value.range, name, cells, at: Vec::new() });
    }
    for row in &mut rows {
        // If a name is there twice, the last one counts, as where it is read.
        row.at = vec![None; columns.len()];
        for (at, cell) in row.cells.iter().enumerate() {
            row.at[cell.column] = Some(at);
        }
    }
    Some(Table { form, columns, head: None, rows, inside })
}

/// A list or a map without the line breaks between its parts.
fn on_one_line(text: &str) -> String {
    let mut words = String::new();
    let (mut is_text, mut is_escaped) = (false, false);
    for it in text.chars() {
        if is_text || !matches!(it, '\n' | '\r' | '\t' | ' ') {
            words.push(it);
        } else if it == ' ' && words.ends_with([',', ':']) || it == '\n' && words.ends_with(',') {
            words.push(' ');
        }
        if it == '"' && !is_escaped {
            is_text = !is_text;
        }
        is_escaped = it == '\\' && !is_escaped;
    }
    words
}

fn string(words: &str) -> String {
    let mut new = String::from("\"");
    for it in words.chars() {
        match it {
            '"' => new += "\\\"",
            '\\' => new += "\\\\",
            '\n' => new += "\\n",
            '\r' => new += "\\r",
            '\t' => new += "\\t",
            it if (it as u32) < 0x20 => new += &format!("\\u{:04x}", it as u32),
            it => new.push(it),
        }
    }
    new.push('"');
    new
}

/// What was typed, as a value of JSON. What was a text stays one, also if it is a number now.
fn written(words: &str, is_text: bool) -> String {
    let is_value = !is_text && !words.is_empty() && {
        let mut reader = Reader { text: words, at: 0 };
        // `1.` and `.5` are numbers for somebody who types, and none in JSON.
        reader.value(0).is_some()
            && reader.at == words.len()
            && rune_json::parse_owned(words).is_ok()
    };
    if is_value { words.to_owned() } else { string(words) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code::changed;

    fn of(path: &str, text: &str) -> Table {
        Table::read(path, text).unwrap()
    }

    fn all(table: &Table) -> Vec<Vec<&str>> {
        let row = |row| (0..table.columns.len()).map(|it| table.words(row, it)).collect();
        (0..table.len()).map(row).collect()
    }

    fn put(path: &str, text: &str, puts: &[(usize, usize, &str)]) -> String {
        let puts: Vec<Put> =
            puts.iter().map(|it| Put { row: it.0, column: it.1, words: it.2.to_owned() }).collect();
        changed(text, &of(path, text).put(text, &puts))
    }

    const FOES: &str = "name,health,says\nSlime,3,\"Blub, \"\"blub\"\"\"\n\nOgre,40\n";

    #[test]
    fn lines_are_a_table() {
        let table = of("foes.csv", FOES);
        assert_eq!(table.columns, ["name", "health", "says"]);
        assert_eq!(all(&table), [["Slime", "3", "Blub, \"blub\""], ["Ogre", "40", ""]]);
        assert!(table.is_of_numbers(1) && !table.is_of_numbers(0));
        assert_eq!(of("a.csv", "a;b\n1;2").columns, ["a", "b"]);
        assert_eq!(all(&of("a.tsv", "a\tb\r\n1\t2\r\n")), [["1", "2"]]);
        let empty = of("a.csv", "");
        assert!(empty.is_empty() && empty.columns.is_empty());
    }

    #[test]
    fn a_line_changes_only_where_it_has_to() {
        let new = put("a.csv", FOES, &[(1, 2, "Hm, no"), (1, 0, "Troll")]);
        assert_eq!(new, FOES.replace("Ogre,40", "Troll,40,\"Hm, no\""));
        let table = of("a.csv", FOES);
        let new = changed(FOES, &table.add_row(FOES, Some(1)));
        assert_eq!(new, format!("{},,\n", FOES));
        assert_eq!(changed(FOES, &table.remove_rows(FOES, 1..2)).lines().count(), 2);
        assert_eq!(changed(FOES, &table.remove_rows(FOES, 0..2)), "name,health,says\n");
        let (name, changes) = table.add_column(FOES, Some(0));
        let new = changed(FOES, &changes);
        assert_eq!(name, "column");
        assert_eq!(of("a.csv", &new).columns, ["name", "column", "health", "says"]);
        assert!(new.starts_with("name,column,health,says\nSlime,,3,\"Blub"));
        let new = changed(FOES, &table.remove_column(FOES, 1));
        assert!(new.starts_with("name,says\nSlime,\"Blub") && new.ends_with("\nOgre,\n"));
        assert_eq!(changed("a,b", &of("a.csv", "a,b").rename_column(1, "c, d")), "a,\"c, d\"");
    }

    const LIST: &str = "[\n  { \"name\": \"Slime\", \"health\": 3, \"drops\": [\"gel\", 2] },\n  { \"name\": \"007\", \"wild\": true }\n]\n";

    #[test]
    fn a_list_of_maps_is_a_table() {
        let table = of("foes.json", LIST);
        assert_eq!(table.columns, ["name", "health", "drops", "wild"]);
        assert_eq!(all(&table)[0], ["Slime", "3", "[\"gel\", 2]", ""]);
        assert_eq!(all(&table)[1], ["007", "", "", "true"]);
        for no in
            ["{\"a\": 1}", "[1, 2]", "[{\"a\": 1}, 2]", "{}", "[{\"a\": 1}", "", "[{\"a\": x}]"]
        {
            assert_eq!(Table::read("a.json", no), None, "{no}");
        }
    }

    #[test]
    fn a_value_of_json_keeps_its_kind() {
        let new = put("a.json", LIST, &[(0, 1, "4"), (1, 0, "8"), (1, 1, "40"), (1, 3, "")]);
        assert_eq!(
            new,
            LIST.replace("\"health\": 3", "\"health\": 4")
                .replace("\"007\", \"wild\": true", "\"8\", \"health\": 40")
        );
        assert_eq!(put("a.json", LIST, &[(0, 1, "many")]), LIST.replace(": 3", ": \"many\""));
        // The first and the last of a row go with the comma that belongs to them.
        let gone = put("a.json", "[{\"a\": 1, \"b\": 2}]", &[(0, 0, "")]);
        assert_eq!(gone, "[{\"b\": 2}]");
        let gone = put("a.json", "[{\"a\": 1, \"b\": 2}]", &[(0, 0, ""), (0, 1, "")]);
        assert_eq!(gone, "[{}]");
    }

    #[test]
    fn rows_and_columns_of_json_are_written_like_those_beside_them() {
        let table = of("a.json", LIST);
        let new = changed(LIST, &table.add_row(LIST, Some(0)));
        let line = "\n  { \"name\": \"\", \"health\": 0, \"drops\": null },\n";
        assert!(new.contains(line), "{new}");
        assert_eq!(of("a.json", &new).len(), 3);
        assert_eq!(all(&of("a.json", &changed(LIST, &table.remove_rows(LIST, 0..1)))).len(), 1);
        let none = changed(LIST, &table.remove_rows(LIST, 0..2));
        assert_eq!(none, "[]\n");
        let first = of("a.json", &none);
        assert_eq!(changed(&none, &first.add_row(&none, None)), "[\n  {}\n]\n");
        let new = changed(LIST, &table.add_column(LIST, Some(0)).1);
        assert!(new.contains("\"Slime\", \"column\": null, \"health\": 3"), "{new}");
        let new = changed(LIST, &table.remove_column(LIST, 0));
        assert!(new.contains("{ \"health\": 3") && new.contains("{ \"wild\": true }"), "{new}");
        let new = changed(LIST, &table.rename_column(0, "title"));
        assert_eq!(new, LIST.replace("\"name\"", "\"title\""));
    }

    #[test]
    fn a_map_of_maps_has_its_names_first() {
        let text = "{\n  \"slime\": {\n    \"health\": 3\n  },\n  \"ogre\": {\n    \"health\": 40\n  }\n}\n";
        let table = of("a.json", text);
        assert_eq!(table.columns, [NAME, "health"]);
        assert_eq!(all(&table), [["slime", "3"], ["ogre", "40"]]);
        assert_eq!(put("a.json", text, &[(0, 0, "blob")]), text.replace("slime", "blob"));
        assert!(table.refuses(0, 0, "ogre").is_some() && table.refuses(0, 0, "").is_some());
        assert_eq!(table.refuses(0, 0, "slime"), None);
        let new = changed(text, &table.add_row(text, Some(1)));
        assert!(new.contains("  },\n  \"ogre2\": {\n    \"health\": 0\n  }\n}"), "{new}");
        assert!(table.remove_column(text, 0).is_empty() && table.rename_column(0, "a").is_empty());
        let new = changed(text, &table.remove_rows(text, 0..1));
        assert_eq!(new, "{\n  \"ogre\": {\n    \"health\": 40\n  }\n}\n");
    }

    #[test]
    fn nothing_that_is_damaged_brings_it_down() {
        for whole in [FOES, LIST, "a\"b,\"c\nd,\"e\"f,g\n\u{e9},\"\u{e9}"] {
            for at in (0..whole.len()).filter(|it| whole.is_char_boundary(*it)) {
                for path in ["a.csv", "a.json", "a.tsv"] {
                    for text in [&whole[..at], &whole[at..]] {
                        let Some(table) = Table::read(path, text) else { continue };
                        let last = table.columns.len().saturating_sub(1);
                        let puts = [Put { row: 0, column: last, words: "x".to_owned() }];
                        changed(text, &table.put(text, &puts));
                        changed(text, &table.add_row(text, Some(0)));
                        changed(text, &table.add_column(text, Some(0)).1);
                        changed(text, &table.remove_column(text, last));
                        changed(text, &table.remove_rows(text, 0..1));
                    }
                }
            }
        }
    }
}
