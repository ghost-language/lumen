//! How names and sentences are written: their capitals and their signs. These only know of the words themselves.

/// What is written with a capital in a sentence too, or without one where others have it. Other names, such as those
/// of commands and panels, are known by whoever asks.
const PROPER: &[&str] = &[
    // Ours.
    "Lumen",
    "Lumen Studio",
    "Ghost",
    "Wisp",
    // Of others, as they write them.
    "Affinity Photo",
    "Anthropic",
    "Aseprite",
    "Claude",
    "Claude Code",
    "CraftPix.net",
    "Finder",
    "File Explorer",
    "Gemini",
    "GitHub",
    "Google",
    "Inter",
    "JetBrains Mono",
    "Keychain",
    "Lucide",
    "Mac",
    "Markdown",
    "Ollama",
    "OpenAI",
    "OpenRouter",
    "Photoshop",
    "Credential Manager",
    "Tiled",
    "Trash",
    "Recycle Bin",
    "TrueType",
    "Windows",
    // Keys.
    "Alt",
    "Backspace",
    "Ctrl",
    "Delete",
    "End",
    "Enter",
    "Escape",
    "Home",
    "Shift",
    "Space",
    "Tab",
];

/// The short forms of units, which stay as they are.
const UNITS: [&str; 11] = ["px", "ms", "s", "bpm", "pt", "dB", "Hz", "kHz", "kB", "MB", "GB"];

/// The words of a text, with where each one is in it.
fn words(text: &str) -> Vec<(usize, &str)> {
    let mut at = 0;
    let parts = text.split(' ').map(|it| {
        let place = at;
        at += it.len() + 1;
        (place, it)
    });
    parts.filter(|it| !it.1.is_empty()).collect()
}

/// A word without the signs around it.
fn bare(word: &str) -> &str {
    word.trim_matches(|it: char| !it.is_alphanumeric() && !"`{}_/.".contains(it))
        .trim_end_matches('.')
}

/// Whether a word is written as it is for another reason: code, a file, a number, a short form such as `PNG`, or a name
/// such as `macOS`.
fn is_its_own(word: &str) -> bool {
    let is_unit = UNITS.contains(&word);
    let has_sign =
        is_unit || word.contains(['`', '{', '}', '/', '_', '.', '#', '\\', '=', '<', '>']);
    has_sign || !word.starts_with(char::is_alphabetic) || word.chars().skip(1).any(char::is_uppercase)
        // Signs of a letter, such as X and Y, and the names of notes.
        || word.chars().count() == 1 && word.starts_with(char::is_uppercase) && word != "A"
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    let first: String = letters.next().into_iter().flat_map(char::to_uppercase).collect();
    first + letters.as_str()
}

/// How a name is written in Title Case, if it isn't yet.
pub fn title_case(text: &str, small: &[String]) -> Option<String> {
    let all = words(text);
    let mut is_first = true;
    let mut right = Vec::new();
    for (at, (_, word)) in all.iter().enumerate() {
        let inside = bare(word);
        let is_last = at + 1 == all.len();
        let is_small = small.iter().any(|it| it.eq_ignore_ascii_case(inside));
        let written = if inside.is_empty() || is_its_own(inside) {
            inside.to_owned()
        } else if is_small && !is_first && !is_last {
            inside.to_lowercase()
        } else {
            inside.split('-').map(capital).collect::<Vec<_>>().join("-")
        };
        right.push(if inside.is_empty() {
            (*word).to_owned()
        } else {
            word.replacen(inside, &written, 1)
        });
        // After a colon it begins again. A number before the first word doesn't count.
        is_first = word.ends_with(':') || is_first && !inside.starts_with(char::is_alphabetic);
    }
    let right = right.join(" ");
    (right != words(text).iter().map(|it| it.1).collect::<Vec<_>>().join(" ")).then_some(right)
}

/// How a text is written in sentence case, if it isn't yet. `names` are written as they are.
pub fn sentence_case(text: &str, names: &[String]) -> Option<String> {
    let all = words(text);
    let count = |name: &str, at: usize| {
        let parts = name.split(' ');
        let is_it = parts.clone().enumerate().all(|(i, it)| {
            let word = all.get(at + i).map(|it| bare(it.1));
            word.is_some_and(|word| word == it || word.strip_suffix("'s") == Some(it))
        });
        if is_it { parts.count() } else { 0 }
    };
    let known: Vec<_> = PROPER.iter().copied().chain(names.iter().map(String::as_str)).collect();
    let mut right: Vec<String> = Vec::new();
    let mut at = 0;
    let mut is_first = true;
    while at < all.len() {
        let word = all[at].1;
        let inside = bare(word);
        let is_named = known.iter().map(|it| count(it, at)).max().unwrap_or(0);
        if is_named > 0 {
            right.extend(all[at..at + is_named].iter().map(|it| it.1.to_owned()));
            at += is_named;
            is_first = right.last().is_some_and(|it| it.ends_with(['.', ':', '?', '!']));
            continue;
        }
        let written = match () {
            _ if inside.is_empty() || is_its_own(inside) => inside.to_owned(),
            _ if is_first => capital(inside),
            _ => inside.to_lowercase(),
        };
        right.push(if inside.is_empty() {
            word.to_owned()
        } else {
            word.replacen(inside, &written, 1)
        });
        is_first = word.ends_with(['.', ':', '?', '!']) || is_first && inside.is_empty();
        at += 1;
    }
    let right = right.join(" ");
    (right != all.iter().map(|it| it.1).collect::<Vec<_>>().join(" ")).then_some(right)
}

/// Signs that aren't the guide's, each with what to write instead. It is about texts of ours, in which `{…}` stands for
/// what is put in later.
pub fn signs(text: &str) -> Vec<&'static str> {
    let mut wrong = Vec::new();
    let mut say = |is: bool, what| wrong.extend(is.then_some(what));
    // What is in backticks is code, and is as it is.
    let outside: String = text.split('`').step_by(2).collect::<Vec<_>>().join("`");
    let letters: Vec<char> = outside.chars().collect();
    say(outside.contains("..."), "`...` is written as one sign, …");
    say(outside.contains('!') && !outside.contains("!="), "there are no exclamation marks");
    say(
        outside.contains(['’', '‘', '“', '”']),
        "quotes and apostrophes are straight, and what somebody named is in backticks",
    );
    say(
        outside.contains(['—', '–']),
        "a dash is only in the title of a window. Use a full stop, a comma or a colon",
    );
    say(
        letters.iter().any(|it| matches!(u32::from(*it), 0x1F300..=0x1FAFF | 0x2728)),
        "there are no emoji",
    );
    let ends_number = |it: Option<&char>| it.is_some_and(|it| it.is_ascii_digit() || *it == '}');
    let begins_number = |it: Option<&char>| it.is_some_and(|it| it.is_ascii_digit() || *it == '{');
    let is_by = |it: &[char]| (it == [' ', 'x', ' ']) || it == [' ', 'X', ' '];
    let has_x = (1..letters.len().saturating_sub(3)).any(|at| {
        is_by(&letters[at..at + 3])
            && ends_number(letters.get(at - 1))
            && begins_number(letters.get(at + 3))
    });
    say(has_x, "a size is written with a real ×: 32 × 32");
    let has_tight = (1..letters.len()).any(|at| {
        letters[at] == '×'
            && (ends_number(letters.get(at - 1)) && begins_number(letters.get(at + 1)))
    });
    say(has_tight, "a × has spaces around it: 32 × 32");
    let far = |unit: &str| {
        outside
            .match_indices(unit)
            .any(|(at, _)| ends_number(outside[..at].chars().last().as_ref()))
    };
    say(far(" %") || far(" °"), "percent and degrees have no space before them: 100%, 15°");
    let is_near = |unit: &str| {
        outside.match_indices(unit).any(|(at, _)| {
            let goes_on =
                outside[at + unit.len()..].chars().next().is_some_and(char::is_alphanumeric);
            !goes_on && ends_number(outside[..at].chars().last().as_ref())
        })
    };
    say(UNITS.iter().any(|it| is_near(it)), "there is a space before a unit: 240 ms");
    wrong
}

/// Whether there is more than one sentence in it, so that the last one ends with a full stop as well.
pub fn has_sentences(text: &str) -> bool {
    let is_end = |(at, _): &(usize, &str)| {
        let (before, after) = (&text[..*at], &text[at + 2..]);
        before.chars().last().is_some_and(|it| it.is_alphanumeric() || "`})".contains(it))
            && after.chars().next().is_some_and(|it| it.is_uppercase() || "`{".contains(it))
    };
    text.match_indices(". ").any(|it| is_end(&it))
}

/// Whether it ends as a sentence does.
pub fn is_ended(text: &str) -> bool {
    text.trim_end().ends_with(['.', '?', '…', ':'])
}

/// Whether a text has a word in it, by itself. A word with a capital has to have it there too.
pub fn has_word(text: &str, word: &str, or_several: bool) -> bool {
    let is_strict = word.starts_with(char::is_uppercase);
    let (text, word) = if is_strict {
        (text.to_owned(), word.to_owned())
    } else {
        (text.to_lowercase(), word.to_lowercase())
    };
    let is_letter =
        |it: Option<char>| it.is_some_and(|it| it.is_alphanumeric() || it == '_' || it == '-');
    text.match_indices(&word).any(|(at, _)| {
        let rest = &text[at + word.len()..];
        let rest = if or_several {
            rest.strip_prefix("es").or_else(|| rest.strip_prefix('s')).unwrap_or(rest)
        } else {
            rest
        };
        // Not in `it.word`, which is code.
        let before = text[..at].chars().last();
        !is_letter(before) && before != Some('.') && !is_letter(rest.chars().next())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_in_title_case() {
        let small: Vec<_> = ["a", "to", "from", "in", "for"].map(str::to_owned).into();
        for right in [
            "Go to File",
            "Find in Files",
            "Rotate 90° Clockwise",
            "Export GIF…",
            "Pixel-Perfect",
            "Open main.gs",
            "What It Is For",
            "Layer: To Do",
            "Blank, 16 px",
            "3 Files",
            "New {} from Image",
        ] {
            assert_eq!(title_case(right, &small), None, "{right}");
        }
        for (wrong, right) in [
            ("Go To File", "Go to File"),
            ("Pixel-perfect", "Pixel-Perfect"),
            ("Rename symbol…", "Rename Symbol…"),
            ("What it is for", "What It Is For"),
        ] {
            assert_eq!(title_case(wrong, &small).as_deref(), Some(right));
        }
    }

    #[test]
    fn sentences_have_one_capital() {
        let names = ["New Sprite".to_owned(), "Undo".to_owned()];
        for right in [
            "Tile size",
            "API key",
            "Opened in Lumen Studio on macOS. It works.",
            "Use New Sprite, then Undo.",
            "Ghost's own",
            "`main.gs` stays",
            "{count} files",
        ] {
            assert_eq!(sentence_case(right, &names), None, "{right}");
        }
        for (wrong, right) in [
            ("Tile Size", "Tile size"),
            ("New games Folder", "New games folder"),
            ("no results", "No results"),
            ("It is open. close it", "It is open. Close it"),
        ] {
            assert_eq!(sentence_case(wrong, &names).as_deref(), Some(right));
        }
    }

    #[test]
    fn signs_are_those_of_the_guide() {
        for right in [
            "Loading…",
            "32 × 32",
            "{} × {} px",
            "100%",
            "15°",
            "{by}×",
            "2×",
            "{size} pt",
            "Can't do it.",
            "`a ... b`",
            "0O != =>",
            "max 3",
        ] {
            assert_eq!(signs(right), Vec::<&str>::new(), "{right}");
        }
        for wrong in [
            "Loading...",
            "32 x 32",
            "{}×{}",
            "100 %",
            "{size}pt",
            "16px",
            "Can’t",
            "Done!",
            "A — b",
            "✨ New",
            "“{name}”",
        ] {
            assert_eq!(signs(wrong).len(), 1, "{wrong}: {:?}", signs(wrong));
        }
        assert!(has_sentences("One. Two") && has_sentences("Copied `{a}`. {b} left"));
        assert!(!has_sentences("Version 1. x") && !has_sentences("Open main.gs"));
    }

    #[test]
    fn a_word_is_found_by_itself() {
        assert!(has_word("Hover over a tile", "hover", false));
        assert!(has_word("New Assets", "asset", true));
        assert!(!has_word("New Assets", "asset", false));
        assert!(!has_word("Assetto", "asset", true));
        assert!(!has_word("toggle it", "Toggle", false));
        assert!(!has_word("tile.values", "value", true));
        assert!(!has_word("sub-pixel", "pixel", true));
    }
}
