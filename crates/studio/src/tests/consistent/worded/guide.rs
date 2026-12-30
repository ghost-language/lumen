//! What `docs/copy-guide.md` says, read from the page itself, so that the page and the checks can't differ. Whoever writes
//! a word into a column *Not*, or after a *Never*, has it looked for in the whole app from then on.

pub const PAGE: &str = include_str!("../../../../../../docs/copy-guide.md");

/// Where a word that isn't to be used is looked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Where {
    /// Everywhere, one or several of it: the name of a thing.
    Anywhere,
    /// At the beginning of a command, a button or a step: what is done.
    First,
}

/// A word that isn't to be used.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Avoided {
    pub word: String,
    /// What to say instead, in the words of the guide. Empty if it is only told not to.
    pub instead: String,
    pub place: Where,
}

/// Every word that the guide says not to use, but for those it uses itself for something else.
pub fn avoided(page: &str) -> Vec<Avoided> {
    let mut all: Vec<Avoided> = Vec::new();
    for it in in_tables(page) {
        // One word can be in two rows: what to say depends on what is meant.
        match all.iter_mut().find(|other| (&other.word, other.place) == (&it.word, it.place)) {
            Some(other) => other.instead = format!("{} or {}", other.instead, it.instead),
            None => all.push(it),
        }
    }
    let is_there =
        |all: &[Avoided], word: &str| all.iter().any(|it| it.word.eq_ignore_ascii_case(word));
    for word in never(page) {
        if !is_there(&all, &word) {
            all.push(Avoided { word, instead: String::new(), place: Where::Anywhere });
        }
    }
    all
}

fn cells(line: &str) -> Vec<&str> {
    line.trim().trim_matches('|').split('|').map(str::trim).collect()
}

/// What stands between two of these signs.
fn between<'a>(words: &'a str, sign: &str) -> Vec<&'a str> {
    words.split(sign).skip(1).step_by(2).collect()
}

/// The words of the columns that are called *Not*.
fn in_tables(page: &str) -> Vec<Avoided> {
    let list = page.split("## Word list").nth(1).unwrap_or_default();
    let used: Vec<_> = between(list, "**").iter().map(|it| it.to_lowercase()).collect();
    let mut all = Vec::new();
    let mut head: Option<Vec<&str>> = None;
    for line in page.lines() {
        if !line.starts_with('|') {
            head = None;
            continue;
        }
        let Some(head) = &head else {
            head = Some(cells(line));
            continue;
        };
        let cells = cells(line);
        let Some(not) = head.iter().position(|it| *it == "Not").and_then(|it| cells.get(it)) else {
            continue;
        };
        if not.starts_with("--") {
            continue;
        }
        let mut add = |word: &str, instead: &str, place| {
            if !word.is_empty() && !used.contains(&word.to_lowercase()) {
                all.push(Avoided { word: word.to_owned(), instead: instead.to_owned(), place });
            }
        };
        if head.contains(&"But") {
            // Words in italics, what to do about them beside it.
            let but = head.iter().position(|it| *it == "But").and_then(|it| cells.get(it));
            for word in between(not, "*") {
                add(word, but.copied().unwrap_or_default(), Where::Anywhere);
            }
        } else if head.first() == Some(&"Use") {
            // The words themselves. What is done begins with a capital, as its name does.
            for word in not.split(',') {
                let word = word.split('(').next().unwrap_or_default().trim();
                let is_done = cells[0].trim_matches('*').starts_with(char::is_uppercase);
                let place = if is_done { Where::First } else { Where::Anywhere };
                add(word, cells[0], place);
            }
        }
    }
    all
}

/// The words in italics that follow right after a *Never* or a *Not*: "Never *Yes* or *No*."
fn never(page: &str) -> Vec<String> {
    const BEFORE: [&str; 9] = [
        "ever ",
        "ot ",
        "No ",
        "on't ",
        "never says ",
        "never write ",
        "Don't say ",
        "Never write ",
        "Don't write ",
    ];
    let page = page.replace("\n  ", " ").replace('\n', " ");
    let mut all: Vec<String> = Vec::new();
    let parts: Vec<_> = page.split('*').collect();
    // Only what is between two signs alone, and not a word in bold.
    for (at, word) in parts.iter().enumerate().skip(1).step_by(2) {
        let before = parts[at - 1];
        let goes_on = [", ", " or ", ", or ", " and "].contains(&before)
            && at > 2
            && all.last().is_some_and(|it| it == parts[at - 2]);
        let is_after = BEFORE.iter().any(|it| before.ends_with(it));
        if (is_after || goes_on) && !word.is_empty() {
            all.push((*word).to_owned());
        }
    }
    all
}

/// The words that stay small in Title Case.
pub fn small_words(page: &str) -> Vec<String> {
    let list = page.split("small words stay small").nth(1).unwrap_or_default();
    let list = between(list, "*").first().copied().unwrap_or_default();
    list.split(',').map(|it| it.trim().to_owned()).collect()
}

/// How many letters a tooltip has at most.
pub fn longest_tooltip(page: &str) -> usize {
    let most = page.split("## Tooltips").nth(1).and_then(|it| it.split("At most ").nth(1));
    most.and_then(|it| it.split(' ').next()?.parse().ok()).unwrap_or(0)
}

#[test]
fn the_guide_is_read_as_it_is_meant() {
    let page = "Never *Yes* or *No*. Say *Play*, and don't *hover* over it.\n- Not *a*,\n  *b* or *c d*. **Do.** Never **bold** *e*.\n\n\
        | Not | But |\n|---|---|\n| *simply*, *just* | Leave it out |\n\n\
        ## Word list\n\n| Use | For | Not |\n|---|---|---|\n| **game** | A folder | project, work space |\n\
        | **New** | | Create, Insert (in a menu) |\n| **Create** | | OK |\n| **sound** | | SFX |\n";
    let found = avoided(page);
    let word =
        |word: &str| found.iter().find(|it| it.word == word).map(|it| (&*it.instead, it.place));
    assert_eq!(word("project"), Some(("**game**", Where::Anywhere)));
    assert_eq!(word("work space"), Some(("**game**", Where::Anywhere)));
    assert_eq!(word("SFX"), Some(("**sound**", Where::Anywhere)));
    assert_eq!(word("Insert"), Some(("**New**", Where::First)));
    assert_eq!(word("Create"), None, "it is a word for something else");
    assert_eq!(word("just"), Some(("Leave it out", Where::Anywhere)));
    for it in ["Yes", "No", "hover", "a", "b", "c d"] {
        assert_eq!(word(it), Some(("", Where::Anywhere)), "{it}");
    }
    assert_eq!(word("Play"), None);
    assert_eq!(word("e"), None);
}

#[test]
fn the_guide_says_what_the_checks_ask_it() {
    let all = avoided(PAGE);
    let is_there = |word: &str| all.iter().any(|it| it.word == word);
    for word in [
        "project",
        "hotkey",
        "cannot",
        "please",
        "Toggle",
        "simply",
        "Launch",
        "we",
        "successfully",
    ] {
        assert!(is_there(word), "{word}");
    }
    assert!(small_words(PAGE).iter().any(|it| it == "with"));
    assert_eq!(longest_tooltip(PAGE), 75);
}
