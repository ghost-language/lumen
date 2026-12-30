//! The words in the source of the app. Much is only said now and then, and no scene has all of it, but every text of
//! ours stands between quotes somewhere. This reads as much of Rust as is needed to find those, and to say who each
//! one is given to.

use std::path::Path;

/// A text between quotes.
#[derive(Clone, Debug)]
pub struct Literal {
    /// The file it is in, from `src` on.
    pub file: String,
    /// The function it is in, or the constant.
    pub item: String,
    pub words: String,
    /// What it is given to, from the inside out.
    pub given: Vec<Given>,
    /// Whether something is only compared with it.
    pub is_compared: bool,
    /// Whether a variable brought it there, and it is written somewhere else.
    pub is_brought: bool,
}

/// A call, or something else with brackets, that a text is in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Given {
    /// `label` for `.label(…)`, `Button::new`, `format!`, or the name of a struct.
    pub to: String,
    /// Which argument it is, from 0 on.
    pub at: usize,
    /// The field of the struct.
    pub field: String,
}

/// What only passes a text on, so that it is given to what is around that.
const PASSES: [&str; 7] = ["", "format!", "concat!", "Some", "if", "else", "match"];

impl Literal {
    /// What it is given to in the end, such as `label`.
    pub fn taker(&self) -> Option<&Given> {
        self.given.iter().find(|it| !PASSES.contains(&&*it.to))
    }

    /// Where it is, for a finding: the file and the function, which stay when lines move.
    pub fn place(&self) -> String {
        if self.item.is_empty() {
            return self.file.clone();
        }
        format!("{}, {}", self.file, self.item)
    }
}

/// A part of a program.
#[derive(Clone, Debug, PartialEq)]
enum Token {
    Name(String),
    Text(String),
    Sign(char),
}

fn tokens(code: &str) -> Vec<Token> {
    let code: Vec<char> = code.chars().collect();
    let is_at = |at: usize, words: &str| {
        words.chars().enumerate().all(|(i, it)| code.get(at + i) == Some(&it))
    };
    let mut all = Vec::new();
    let mut at = 0;
    while let Some(&it) = code.get(at) {
        // A text can begin with letters: `r"…"`, `r#"…"#`, `b"…"`.
        let mut start = at + usize::from(it == 'b');
        let is_raw = code.get(start) == Some(&'r');
        start += usize::from(is_raw);
        let hashes =
            code[start.min(code.len())..].iter().take_while(|it| is_raw && **it == '#').count();
        if is_at(at, "//") {
            at += code[at..].iter().take_while(|it| **it != '\n').count();
        } else if is_at(at, "/*") {
            at += (0..code.len() - at)
                .find(|it| is_at(at + it, "*/"))
                .map_or(code.len(), |it| it + 2);
        } else if code.get(start + hashes) == Some(&'"') {
            let from = start + hashes + 1;
            if is_raw {
                let end = format!("\"{}", "#".repeat(hashes));
                let to = (from..code.len()).find(|it| is_at(*it, &end)).unwrap_or(code.len());
                all.push(Token::Text(code[from..to].iter().collect()));
                at = to + end.len();
            } else {
                let (words, to) = unescaped(&code, from);
                all.push(Token::Text(words));
                at = to;
            }
        } else if it == '\'' {
            // A letter, or else the name of a lifetime.
            at += match (code.get(at + 1), code.get(at + 2)) {
                (Some('\\'), _) => {
                    3 + code[(at + 3).min(code.len())..]
                        .iter()
                        .take_while(|it| **it != '\'')
                        .count()
                        + 1
                }
                (_, Some('\'')) => 3,
                _ => 1,
            };
        } else if it.is_alphanumeric() || it == '_' {
            let name: String =
                code[at..].iter().take_while(|it| it.is_alphanumeric() || **it == '_').collect();
            at += name.chars().count();
            all.push(Token::Name(name));
        } else {
            if !it.is_whitespace() {
                all.push(Token::Sign(it));
            }
            at += 1;
        }
    }
    all
}

/// What a text says that begins there, and where it is over.
fn unescaped(code: &[char], mut at: usize) -> (String, usize) {
    let mut words = String::new();
    while let Some(&it) = code.get(at) {
        at += 1;
        match it {
            '"' => break,
            '\\' => {
                let what = code.get(at).copied().unwrap_or_default();
                at += 1;
                match what {
                    'n' => words.push('\n'),
                    't' => words.push('\t'),
                    // The line goes on where the next one has words.
                    '\n' => at += code[at..].iter().take_while(|it| it.is_whitespace()).count(),
                    'u' => {
                        let hex: String =
                            code[at + 1..].iter().take_while(|it| **it != '}').collect();
                        at += hex.len() + 2;
                        words.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                    }
                    'x' => at += 2,
                    '0' | 'r' => {}
                    _ => words.push(what),
                }
            }
            _ => words.push(it),
        }
    }
    (words, at)
}

/// A bracket that is open.
#[derive(Default)]
struct Open {
    given: Given,
    /// The function that begins here.
    function: Option<String>,
    /// Whether what is in it is no part of the app: a test, or an attribute.
    is_apart: bool,
}

/// Every text in a file, but for those of its tests.
pub fn literals(file: &str, code: &str) -> Vec<Literal> {
    let all = tokens(code);
    let name = |at: usize| match all.get(at) {
        Some(Token::Name(it)) => it.as_str(),
        _ => "",
    };
    let is = |at: usize, sign: char| all.get(at) == Some(&Token::Sign(sign));
    let before = |at: usize, sign: char| at > 0 && is(at - 1, sign);
    let mut open: Vec<Open> = Vec::new();
    let (mut function, mut constant, mut is_test) = (None, None, false);
    let mut found: Vec<Literal> = Vec::new();
    // `let more = "…"`, and where that begins: what `more` is given to is given the text.
    let mut binding: Option<(String, usize)> = None;
    let mut bound: Vec<(String, Literal)> = Vec::new();
    for (at, it) in all.iter().enumerate() {
        match it {
            Token::Name(it) if it == "let" => {
                let at = at + usize::from(name(at + 1) == "mut");
                binding = is(at + 2, '=').then(|| (name(at + 1).to_owned(), open.len()));
            }
            Token::Name(it) if it == "fn" => function = Some(name(at + 1).to_owned()),
            Token::Name(it) if it == "const" || it == "static" => {
                if open.iter().all(|it| it.function.is_none()) && name(at + 1) != "fn" {
                    constant = Some((name(at + 1).to_owned(), open.len()));
                }
            }
            Token::Name(it) if it == "cfg" && is(at + 1, '(') && name(at + 2) == "test" => {
                is_test = true
            }
            Token::Name(it) => {
                let is_field = is(at + 1, ':') && !is(at + 2, ':') && !before(at, ':');
                if let Some(last) = open.last_mut().filter(|_| is_field) {
                    last.given.field = it.clone();
                }
                let is_value =
                    !is_field && !before(at, '.') && !is(at + 1, '(') && !is(at + 1, '!');
                for (_, text) in bound.iter().filter(|of| is_value && of.0 == *it) {
                    let given = open.iter().rev().map(|it| it.given.clone()).collect();
                    found.push(Literal { given, is_brought: true, ..text.clone() });
                }
            }
            Token::Sign(sign @ ('(' | '[' | '{')) => {
                let mut one = Open {
                    given: Given { to: caller(&all, at), ..Given::default() },
                    ..Open::default()
                };
                one.is_apart = *sign == '['
                    && (before(at, '#') || at > 1 && before(at, '!') && is(at - 2, '#'));
                if *sign == '{' && open.iter().all(|it| it.given.to != "fn") {
                    one.function = function.take();
                    one.is_apart |= std::mem::take(&mut is_test);
                }
                open.push(one);
            }
            Token::Sign(')' | ']' | '}') => {
                // Another function may have something else by the same name.
                if open.pop().is_some_and(|it| it.function.is_some()) {
                    bound.clear();
                }
            }
            Token::Sign(';') => {
                if constant.as_ref().is_some_and(|it| it.1 == open.len()) {
                    constant = None;
                }
                if binding.as_ref().is_some_and(|it| it.1 >= open.len()) {
                    binding = None;
                }
                if open.last().is_none_or(|it| it.given.to.is_empty()) {
                    (function, is_test) = (None, false);
                }
                if let Some(last) = open.last_mut() {
                    (last.given.at, last.given.field) = (0, String::new());
                }
            }
            Token::Sign(',') => {
                if let Some(last) = open.last_mut() {
                    last.given.at += 1;
                    last.given.field.clear();
                }
            }
            // `|name| …` has a `name` of its own.
            Token::Sign('|') if [',', '(', '='].iter().any(|it| before(at, *it)) => {
                let inside = all[at + 1..].iter().take_while(|it| **it != Token::Sign('|'));
                let own: Vec<_> = inside.collect();
                bound.retain(|it| !own.contains(&&Token::Name(it.0.clone())));
            }
            Token::Sign(_) => {}
            Token::Text(words) if !open.iter().any(|it| it.is_apart) => {
                let is_case = is(at + 1, '=') && is(at + 2, '>')
                    || is(at + 1, '|') && matches!(all.get(at + 2), Some(Token::Text(_)))
                    || name(at + 1) == "if"
                    || open.last().is_some_and(|it| it.given.to == "matches!" && it.given.at > 0);
                let is_equal = |at: usize| is(at + 1, '=') && (is(at, '=') || is(at, '!'));
                let item = open.iter().rev().find_map(|it| it.function.clone());
                let text = Literal {
                    file: file.to_owned(),
                    item: item.or_else(|| Some(constant.as_ref()?.0.clone())).unwrap_or_default(),
                    words: words.clone(),
                    given: open.iter().rev().map(|it| it.given.clone()).collect(),
                    is_compared: is_case || is_equal(at + 1) || at > 1 && is_equal(at - 2),
                    is_brought: false,
                };
                if let Some((to, from)) = &binding {
                    let passes = open[(*from).min(open.len())..]
                        .iter()
                        .all(|it| PASSES.contains(&&*it.given.to));
                    if passes && !text.is_compared {
                        bound.push((to.clone(), text.clone()));
                    }
                }
                found.push(text);
            }
            Token::Text(_) => {}
        }
    }
    found
}

/// Who a bracket belongs to.
fn caller(all: &[Token], at: usize) -> String {
    let Some(before) = at.checked_sub(1) else { return String::new() };
    match (&all[before], before.checked_sub(1).map(|it| &all[it])) {
        (Token::Sign('!'), Some(Token::Name(name))) => format!("{name}!"),
        (Token::Name(name), Some(Token::Sign(':')))
            if before > 2 && all[at] == Token::Sign('(') =>
        {
            match &all[before - 3] {
                Token::Name(of) => format!("{of}::{name}"),
                _ => name.clone(),
            }
        }
        (Token::Name(_), Some(Token::Name(keyword))) if keyword == "fn" => "fn".to_owned(),
        // `if is {`: a block, and no struct.
        (Token::Name(name), _)
            if all[at] == Token::Sign('{') && !name.starts_with(char::is_uppercase) =>
        {
            String::new()
        }
        (Token::Name(name), _) => name.clone(),
        _ => String::new(),
    }
}

/// A function that takes something, with the place it has it at.
pub struct Taker {
    pub name: String,
    pub at: usize,
    /// Whether other files can use it.
    pub is_open: bool,
}

/// Which functions of a file take something by this name, and at which place: `fn act(app: &App, key: &str)`, or
/// `let act = |key, name| …`. What a method is called on doesn't count.
pub fn takers(code: &str, what: &str) -> Vec<Taker> {
    let all = tokens(code);
    let name = |at: usize| match all.get(at) {
        Some(Token::Name(it)) => it.as_str(),
        _ => "",
    };
    let is = |at: usize, sign: char| all.get(at) == Some(&Token::Sign(sign));
    let mut found = Vec::new();
    for at in 0..all.len() {
        let is_function = name(at) == "fn";
        let begins = if is_function {
            // Past the types it stands for, such as `<T>`.
            (at + 2..all.len()).find(|it| is(*it, '('))
        } else {
            let from = at + 3 + usize::from(name(at + 3) == "move");
            (name(at) == "let" && is(at + 2, '=') && is(from, '|')).then_some(from)
        };
        let Some(begins) = begins else { continue };
        let (mut place, mut depth) = (0_usize, 0);
        let mut is_method = false;
        for (it, token) in all.iter().enumerate().skip(begins + 1) {
            match token {
                Token::Sign('|') if !is_function && depth == 0 => break,
                Token::Sign(')') if depth == 0 => break,
                Token::Sign('(' | '[' | '<') => depth += 1,
                Token::Sign(')' | ']') => depth -= 1,
                Token::Sign('>') if !is(it - 1, '-') => depth -= 1,
                Token::Sign(',') if depth == 0 => place += 1,
                Token::Name(own) if own == "self" => is_method = true,
                Token::Name(own) if own == what && depth == 0 && !is(it - 1, ':') => {
                    let is_open = at > 0 && (name(at - 1) == "pub" || is(at - 1, ')'));
                    found.push(Taker {
                        name: name(at + 1).to_owned(),
                        at: place - usize::from(is_method),
                        is_open,
                    });
                    break;
                }
                _ => {}
            }
        }
    }
    found
}

/// Every file of Rust in there, with its place, in one order.
pub fn files(folder: &Path) -> Vec<(String, String)> {
    let mut all = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(at) = folders.pop() {
        for entry in std::fs::read_dir(at).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|it| it == "rs") {
                let name = path.strip_prefix(folder).unwrap().to_string_lossy().replace('\\', "/");
                all.push((name, std::fs::read_to_string(&path).unwrap()));
            }
        }
    }
    all.sort();
    all
}

#[test]
fn a_text_knows_who_it_is_given_to() {
    let code = r##"
        /// "No".
        const NAME: &str = "Name";
        #[doc = "No"]
        fn draw(look: &'static Look) -> El {
            let tall = if is_seen { 'a' } else { '"' };
            row().key("eye").label(format!("Hide {}", it.name)).child(look.icon_button("a", &icons::EYE, "Show \
                Layer", act));
            Button::new(r#"Say "hi""#);
            Number { label: "Width", ..x };
            match it { "one" | "two" => "Three", _ if it == "four" => "Five" };
            let more = "Eight";
            hint(1, more);
            let name = "Nine";
            let other = |name| tip(name);
            matches!(it, "six" | "seven")
        }
        #[cfg(test)]
        mod tests { fn no() { "No" } }
        fn after() { "After" }
    "##;
    let all = literals("a.rs", code);
    let said: Vec<_> = all.iter().map(|it| (&*it.item, &*it.words, it.is_compared)).collect();
    let draw = |words| ("draw", words, false);
    assert_eq!(
        said,
        [
            ("NAME", "Name", false),
            draw("eye"),
            draw("Hide {}"),
            draw("a"),
            draw("Show Layer"),
            draw("Say \"hi\""),
            draw("Width"),
            ("draw", "one", true),
            ("draw", "two", true),
            draw("Three"),
            ("draw", "four", true),
            draw("Five"),
            draw("Eight"),
            draw("Eight"),
            draw("Nine"),
            ("draw", "six", true),
            ("draw", "seven", true),
            ("after", "After", false),
        ]
    );
    let taker = |words: &str| {
        all.iter().find(|it| it.words == words).unwrap().taker().cloned().unwrap_or_default()
    };
    let given =
        |to: &str, at, field: &str| Given { to: to.to_owned(), at, field: field.to_owned() };
    assert_eq!(taker("Hide {}"), given("label", 0, ""));
    assert_eq!(taker("Show Layer"), given("icon_button", 2, ""));
    assert_eq!(taker("Say \"hi\""), given("Button::new", 0, ""));
    assert_eq!(taker("Width"), given("Number", 0, "label"));
    // Once where it is written, and once for what the variable is given to.
    let eight = all.iter().filter(|it| it.words == "Eight" && it.is_brought);
    assert_eq!(eight.filter_map(Literal::taker).collect::<Vec<_>>(), [&given("hint", 1, "")]);
}
