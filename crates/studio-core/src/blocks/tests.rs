use super::*;

/// The blocks of a page, one on each line: how deep it is, what it is and what it says.
fn outline(text: &str) -> String {
    let blocks = read(text);
    let mut end = 0;
    for it in &blocks {
        assert!(it.range.start >= end && it.range.end <= text.len(), "{text:?}: {blocks:#?}");
        end = it.range.end;
        for at in 0..=it.words.len() {
            if it.words.is_char_boundary(at) && !it.parts.is_empty() {
                let there = it.in_text(at);
                assert!(text.is_char_boundary(there));
                assert_eq!(it.in_words(there), at, "{text:?}: {it:#?}");
            }
        }
    }
    let line = |it: &Block| {
        let kind = match it.kind {
            Kind::Text => "T".to_owned(),
            Kind::Heading(size) => format!("H{size}"),
            Kind::Bullet => "*".to_owned(),
            Kind::Numbered(number) => format!("{number}"),
            Kind::Task(is_done) => if is_done { "[x]" } else { "[ ]" }.to_owned(),
            Kind::Quote => ">".to_owned(),
            Kind::Code => format!("C{}", it.language),
            Kind::Rule => "--".to_owned(),
            Kind::Other => "O".to_owned(),
        };
        format!("{}{kind} {}", "  ".repeat(it.level), it.words.replace('\n', "|"))
    };
    blocks.iter().map(line).collect::<Vec<_>>().join("\n")
}

const PAGE: &str = "# A *page*

Some words that
go on.\\
And on.

- One
- Two
  goes on
  - Inside

  A paragraph of two.
- [ ] Do
- [x] Done

3. Three
4. Four
> Quoted
> words
>
> More

```ghost
let a = 1;

```
---
| A | B |
|---|---|
| 1 | 2 |

![A picture](it.png)
";

#[test]
fn a_page_is_read() {
    let all = "H1 A *page*
T Some words that go on.|And on.
* One
* Two goes on
  * Inside
  T A paragraph of two.
[ ] Do
[x] Done
3 Three
4 Four
> Quoted words
> More
Cghost let a = 1;|
-- 
O | A | B |||---|---||| 1 | 2 |
O ![A picture](it.png)";
    assert_eq!(outline(PAGE), all);
}

#[test]
fn what_is_still_being_typed_stays_text() {
    for text in ["#", "-", "1.", "--", "*", "``", "#no", "-no", "1.no", "a | b", "<b>it</b>"] {
        assert_eq!(outline(text), format!("T {text}"));
    }
    assert_eq!(outline("# "), "H1 ");
    assert_eq!(outline("- "), "* ");
    assert_eq!(outline("- a\n-"), "* a\n* ", "the space is gone once it was saved");
    assert_eq!(outline("- [ ]"), "[ ] ");
    assert_eq!(outline("a "), "T a ");
}

#[test]
fn more_space_is_an_empty_paragraph() {
    assert_eq!(outline(""), "T ");
    assert_eq!(outline("\n"), "T ");
    assert_eq!(outline("a\n\nb\n"), "T a\nT b");
    assert_eq!(outline("a\n\n\n\nb\n"), "T a\nT \nT b");
    assert_eq!(outline("a\n\n"), "T a\nT ");
    assert_eq!(outline("\n\na"), "T \nT a");
}

#[test]
fn other_ways_to_write_it_are_read() {
    assert_eq!(outline("A\n===\nB\n---\nC"), "H1 A\nH2 B\nT C");
    assert_eq!(outline("* a\n\n* b\n10. c\n    1. d"), "* a\n* b\n10 c\n  1 d");
    assert_eq!(outline("    code\n\n    more\n\nx"), "O     code||    more\nT x");
    assert_eq!(outline("~~~\na\n```\n~~~\nb"), "C a|```\nT b");
    assert_eq!(outline("> - a\n> - b\nc"), "O > - a|> - b|c");
    assert_eq!(outline("> a\nb\n\nc"), "> a b\nT c");
    assert_eq!(outline("- a\n  ```sh\n  x\n  ```\n- b"), "* a\n  Csh x\n* b");
    assert_eq!(
        outline("<div>\na\n</div>\n\n<!-- b\n\nc -->\nd"),
        "O <div>|a|</div>\nO <!-- b||c -->\nT d"
    );
    assert_eq!(outline("\u{e9}\u{e9}\\\n\u{fc} \u{1f431}"), "T \u{e9}\u{e9}|\u{fc} \u{1f431}");
    assert_eq!(outline("```"), "C ");
    assert_eq!(outline("- - -\n***"), "-- \n-- ");
}

/// Does something, and answers the text with `|` where somebody is then.
fn after(done: Option<Done>) -> String {
    let done = done.expect("it can be done");
    let blocks = read(&done.text);
    let it = &blocks[done.block];
    let at = it.in_text(done.at.min(it.words.len()));
    format!("{}|{}", &done.text[..at], &done.text[at..])
}

/// The same for what is done where the `|` is.
fn at(marked: &str, act: impl Fn(&str, &[Block], usize, usize) -> Option<Done>) -> String {
    let at = marked.find('|').unwrap();
    let text = marked.replacen('|', "", 1);
    let blocks = read(&text);
    let block = find(&blocks, at);
    after(act(&text, &blocks, block, blocks[block].in_words(at)))
}

fn types(marked: &str, new: &str) -> String {
    at(marked, |text, blocks, block, at| {
        let words = &blocks[block].words;
        let words = format!("{}{new}{}", &words[..at], &words[at..]);
        typed(text, blocks, block, &words, at + new.len())
    })
}

#[test]
fn what_is_typed_changes_only_that() {
    assert_eq!(types("# A|\n\nb\nc\n", "x"), "# Ax|\n\nb\nc\n");
    assert_eq!(types("a\n  b|  \nc", "x"), "a\n  bx|  \nc");
    assert_eq!(types("> a\n> |b\n", "x"), "> a\n> x|b\n");
    assert_eq!(types("```\na\n|\n```", "x\ny"), "```\na\nx\ny|\n```");
    assert_eq!(types("- a\n  ```\n  a|\n  ```", "\nb"), "- a\n  ```\n  a\n  b|\n  ```");
    assert_eq!(types("a\n\n|\n\nb", "x"), "a\n\nx|\n\nb");
    assert_eq!(types("```\n|```\n", "x"), "```\nx|\n```\n");
    // A change that joins two lines.
    let page = "one\ntwo";
    let done = typed(page, &read(page), 0, "onetwo", 3);
    assert_eq!(after(done), "one|two");
}

#[test]
fn signs_make_blocks() {
    assert_eq!(types("#|a", " "), "# |a");
    assert_eq!(types("a\n\n-|\n\nb", " "), "a\n\n- |\n\nb");
    assert_eq!(types("1.|", " "), "1. |");
    assert_eq!(types(">|", " "), "> |");
    assert_eq!(types("[]|a", " "), "- [ ] |a");
    assert_eq!(types("- [ ]|", " "), "- [ ] |");
    assert_eq!(types("a\n\n``|\n\nb", "`"), "a\n\n```ghost\n|\n```\n\nb");
    assert_eq!(types("a\n\n--|\n\nb", "-"), "a\n\n---\n\n|\n\nb");
    assert_eq!(types("--|", "-"), "---\n\n|");
}

#[test]
fn what_is_emptied_stays() {
    for (marked, all) in [
        ("# a\nx|\n\nb", "# a\n\n|\n\nb"),
        ("x|\n", "|\n"),
        ("a\n\nx|", "a\n\n|"),
        ("- a\n\nx|\n\n- b", "- a\n\n|\n\n- b"),
        ("- a\n- x|\n- b", "- a\n- |\n- b"),
        ("# x|\na", "# |\na"),
    ] {
        let all_ = at(marked, |text, blocks, block, _| typed(text, blocks, block, "", 0));
        assert_eq!(all_, all);
    }
}

#[test]
fn return_begins_another_block() {
    for (marked, all) in [
        ("# a|\n\nb", "# a\n\n|\n\nb"),
        ("# a|\nb", "# a\n\n|\n\nb"),
        ("a| b\nc\n", "a\n\n|b\nc\n"),
        ("|a", "\n\n|a"),
        ("- a|\n- b\n", "- a\n- |\n- b\n"),
        ("- a\n\n- b|\n", "- a\n\n- b\n- |\n"),
        ("1. a|\n2. b\n3. c", "1. a\n2. |\n3. b\n4. c"),
        ("1. a|\n1. b\n1. c", "1. a\n1. |\n1. b\n1. c"),
        ("- [x] a|b", "- [x] a\n- [ ] |b"),
        ("- |a", "- \n- |a"),
        ("- a\n- |\n- b", "- a\n\n|\n\n- b"),
        ("- a\n- |", "- a\n\n|"),
        ("- a\n  - |", "- a\n- |"),
        ("a\n- a\n  b| c", "a\n- a\n  b\n- |c"),
        ("> a| b\n", "> a\n\n|b\n"),
        ("a\n\n|\n\nb", "a\n\n\n\n|\n\nb"),
        ("a|", "a\n\n|"),
    ] {
        assert_eq!(at(marked, split), all, "{marked:?}");
    }
}

#[test]
fn a_line_ends_and_the_block_goes_on() {
    assert_eq!(at("a |b\n", broken), "a\\\n|b\n");
    assert_eq!(at("> a| b", broken), "> a\\\n> |b");
    assert_eq!(at("- a|b\n- c", broken), "- a\\\n  |b\n- c");
    assert_eq!(at("- a|\n- c", broken), "- a\\|\n- c");
    assert_eq!(outline("- a\\\n- c"), "* a|\n* c");
    assert_eq!(types("- a\\|\n- c", "x"), "- a\\\n  x|\n- c");
    assert_eq!(types("> a\\|", "x"), "> a\\\n> x|");
    assert_eq!(at("a\\|\n\nb", split), "a\n\n|\n\nb");
    assert_eq!(at("> a\\\n> |b", split), "> a\n\n|b");
    let hangs = "a\\";
    assert_eq!(after(typed(hangs, &read(hangs), 0, "a", 1)), "a|");
    assert_eq!(outline("a\\\\"), "T a\\\\", "one that is meant");
}

#[test]
fn a_number_that_gets_longer_takes_what_is_inside_along() {
    let text = "8. a|\n9. b\n   - in";
    assert_eq!(at(text, split), "8. a\n9. |\n10. b\n    - in");
}

#[test]
fn backspace_makes_plain_and_then_joins() {
    let back = |text: &str, blocks: &[Block], block: usize, _: usize| back(text, blocks, block);
    for (marked, all) in [
        ("# |a", "|a"),
        ("- a\n- |b", "- a\n\n|b"),
        ("- a\n  - |b\n    - c", "- a\n- |b\n  - c"),
        ("- |a\n  - b\n- c", "|a\n\n- b\n- c"),
        ("> |a\n> b", "|a b"),
        ("a\n\n|b\nc\n", "a|b\nc\n"),
        ("# a\n\n|b\nc", "# a|b c"),
        ("- a\n\n|b", "- a|b"),
        ("---\n\n|b", "|b"),
        ("a\n\n|\n\nb", "a|\n\nb"),
        ("```\nx\n```\n\n|", "```\nx|\n```"),
    ] {
        assert_eq!(at(marked, back), all, "{marked:?}");
    }
    assert_eq!(super::back("a", &read("a"), 0), None);
    let code = "a\n\n```\nx\n```";
    assert_eq!(super::back(code, &read(code), 1), None, "code isn't thrown away");
}

#[test]
fn delete_joins_with_what_follows() {
    let join = |text: &str, blocks: &[Block], block: usize, _: usize| {
        joined_with_next(text, blocks, block)
    };
    assert_eq!(at("a|\n\n# b\n", join), "a|b\n");
    assert_eq!(at("- a|\n- b\n- c", join), "- a|b\n- c");
    assert_eq!(at("a|\n\n---\n\nb", join), "a|\n\nb");
    assert_eq!(at("a\n\n|\n\n# b", join), "a\n\n# |b");
}

#[test]
fn a_block_becomes_another_kind() {
    for (marked, kind, all) in [
        ("a|\n\nb", Kind::Heading(2), "## a|\n\nb"),
        ("a\nb|", Kind::Heading(1), "# a b|"),
        ("# a|", Kind::Heading(3), "### a|"),
        ("a\n===\nb|", Kind::Bullet, "a\n===\n- b|"),
        ("# a|\nb", Kind::Text, "a|\n\nb"),
        ("- a|\n  - b", Kind::Numbered(1), "1. a|\n   - b"),
        ("- a\n- b|\n- c", Kind::Numbered(1), "- a\n1. b|\n- c"),
        ("1. a\n2. b|", Kind::Task(false), "1. a\n- [ ] b|"),
        ("a\nb|", Kind::Quote, "> a b|"),
        ("> a\n> b|", Kind::Text, "a b|"),
        ("a\n\nlet a = 1;|", Kind::Code, "a\n\n```ghost\nlet a = 1;|\n```"),
        ("```\na\nb|\n```", Kind::Text, "a\\\nb|"),
        ("a\n\n|", Kind::Rule, "a\n\n---\n\n|"),
        ("a|\n\nb", Kind::Rule, "a|\n\n---\n\nb"),
    ] {
        let turn = |text: &str, blocks: &[Block], block: usize, at: usize| {
            turned(text, blocks, block, kind, at)
        };
        assert_eq!(at(marked, turn), all, "{marked:?}");
    }
    let page = "a\n\n/he\n\nb";
    assert_eq!(after(begun(page, &read(page), 1, Kind::Heading(1))), "a\n\n# |\n\nb");
    assert_eq!(after(begun(page, &read(page), 1, Kind::Text)), "a\n\n|\n\nb");
}

#[test]
fn items_go_in_and_out() {
    let go = |is_in| {
        move |text: &str, blocks: &[Block], block: usize, at: usize| {
            indented(text, blocks, block, is_in, at)
        }
    };
    assert_eq!(at("- a\n- b|\n  - c\n- d", go(true)), "- a\n  - b|\n    - c\n- d");
    assert_eq!(at("1. a\n2. b|\n3. c", go(true)), "1. a\n   1. b|\n2. c");
    assert_eq!(at("- a\n  - b|\n  - c", go(false)), "- a\n- b|\n  - c");
    let first = "- a\n- b";
    assert_eq!(indented(first, &read(first), 0, true, 0), None);
    assert_eq!(indented(first, &read(first), 0, false, 0), None);
}

#[test]
fn blocks_are_moved_copied_and_taken_out() {
    let page = "# A\nb\n\n- c\n  - d\n- e\n\n---\n";
    let (blocks, all) = (read(page), |it: Option<Done>| it.unwrap().text);
    assert_eq!(all(moved(page, &blocks, 2, false, 0)), "# A\nb\n\n- e\n- c\n  - d\n\n---\n");
    assert_eq!(all(moved(page, &blocks, 1, true, 0)), "b\n\n# A\n\n- c\n  - d\n- e\n\n---\n");
    assert_eq!(all(moved(page, &blocks, 5, true, 0)), "# A\nb\n\n- c\n  - d\n\n---\n\n- e\n");
    assert_eq!(moved(page, &blocks, 3, true, 0), None, "it stays in its item");
    assert_eq!(moved(page, &blocks, 0, true, 0), None);
    assert_eq!(all(doubled(page, &blocks, 2)), "# A\nb\n\n- c\n  - d\n- c\n  - d\n- e\n\n---\n");
    assert_eq!(all(removed(page, &blocks, 2)), "# A\nb\n\n- e\n\n---\n");
    assert_eq!(all(removed(page, &blocks, 1)), "# A\n\n- c\n  - d\n- e\n\n---\n");
    assert_eq!(all(removed(page, &blocks, 5)), "# A\nb\n\n- c\n  - d\n- e\n");
    assert_eq!(all(removed("a\n", &read("a\n"), 0)), "");
    let tasks = "- [ ] a\n- [x] b";
    assert_eq!(all(ticked(tasks, &read(tasks), 0)), "- [x] a\n- [x] b");
    assert_eq!(all(ticked(tasks, &read(tasks), 1)), "- [ ] a\n- [ ] b");
}

/// Whatever is done to whatever page, it can be read afterwards, and nothing is out of place.
#[test]
fn nothing_breaks() {
    let pages = [
        PAGE,
        "",
        "\n\n\n",
        "- a\n\n  b\n\n      c\n> d\n```",
        "1. a\n   > q\n\n   # h\n\u{1f431}",
    ];
    let kinds = [
        Kind::Text,
        Kind::Heading(1),
        Kind::Bullet,
        Kind::Numbered(1),
        Kind::Task(false),
        Kind::Quote,
        Kind::Code,
        Kind::Rule,
    ];
    for page in pages {
        outline(page);
        let blocks = read(page);
        for (block, it) in blocks.iter().enumerate() {
            let mut all: Vec<Option<Done>> = kinds
                .iter()
                .flat_map(|kind| {
                    [turned(page, &blocks, block, *kind, 0), begun(page, &blocks, block, *kind)]
                })
                .collect();
            all.extend([true, false].map(|is| indented(page, &blocks, block, is, 0)));
            all.extend([true, false].map(|is| moved(page, &blocks, block, is, 0)));
            all.extend([back(page, &blocks, block), joined_with_next(page, &blocks, block)]);
            all.extend([removed(page, &blocks, block), doubled(page, &blocks, block)]);
            all.push(typed(page, &blocks, block, "", 0));
            for at in (0..=it.words.len()).filter(|at| it.words.is_char_boundary(*at)) {
                all.push(split(page, &blocks, block, at));
                all.push(broken(page, &blocks, block, at));
                for new in [" ", "x", "\n", "\n\n- y", "`", "#"] {
                    let words = format!("{}{new}{}", &it.words[..at], &it.words[at..]);
                    all.push(typed(page, &blocks, block, &words, at + new.len()));
                }
            }
            for done in all.into_iter().flatten() {
                outline(&done.text);
                let blocks = read(&done.text);
                let it = &blocks[done.block];
                assert!(done.at == usize::MAX || done.at <= it.words.len(), "{done:?}");
                if let Some(change) = done.change(page) {
                    let mut text = page.to_owned();
                    text.replace_range(change.range, &change.text);
                    assert_eq!(text, done.text);
                }
            }
        }
    }
}
