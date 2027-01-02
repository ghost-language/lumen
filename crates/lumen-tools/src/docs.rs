//! The documentation of Lumen, Ghost and Lumen Studio: which pages there are, and what a tool finds
//! in them.

use rune_json::Value;
use std::borrow::Cow;
use std::fmt::Write;
use std::sync::{Arc, OnceLock};
use studio_core::docs::{Docs, Shelf, Spot};

use crate::values::text;

/// How many places a search answers with.
const FOUND: usize = 12;

/// Pages of Ghost that don't come with it. They are read on the web.
const ELSEWHERE: [&str; 3] = ["tags.md", "embedding.md", "upgrading.md"];
/// Where those are.
const GHOST: &str = "https://github.com/ghost-language/ghost/blob/1.0/docs";

/// A page of Ghost, whose links lead somewhere from here too.
fn of_ghost(text: &'static str) -> Cow<'static, str> {
    let mut text = Cow::Borrowed(text);
    for page in ELSEWHERE {
        let link = format!("]({page}");
        if text.contains(&link) {
            text = text.replace(&link, &format!("]({GHOST}/{page}")).into();
        }
    }
    text
}

/// Every page that comes with Lumen.
pub fn all() -> &'static Arc<Docs> {
    static DOCS: OnceLock<Arc<Docs>> = OnceLock::new();
    DOCS.get_or_init(|| {
        let of_ghost = ghost_lang::reference::PAGES.iter().map(|(path, text)| {
            let shelf = match path.split('/').nth(1) {
                Some("modules") => Shelf::GhostModules,
                Some("values") => Shelf::GhostValues,
                _ if *path == "tour.md" => Shelf::Start,
                _ => Shelf::Ghost,
            };
            (format!("ghost/{path}"), shelf, of_ghost(text))
        });
        let of_lumen = lumen::modules::PAGES.iter().map(|(path, text)| {
            let shelf = match path.split('/').nth(1) {
                Some("modules") => Shelf::LumenModules,
                Some("classes") => Shelf::LumenClasses,
                _ => Shelf::Start,
            };
            (format!("lumen/{path}"), shelf, Cow::Borrowed(*text))
        });
        let own = [
            ("files", include_str!("../../../docs/files.md")),
            ("library", include_str!("../../../docs/library.md")),
            ("code", include_str!("../../../docs/code.md")),
            ("sprites", include_str!("../../../docs/sprites.md")),
            ("maps", include_str!("../../../docs/maps.md")),
            ("sounds", include_str!("../../../docs/sounds.md")),
            ("particles", include_str!("../../../docs/particles.md")),
            ("data", include_str!("../../../docs/data.md")),
            ("documents", include_str!("../../../docs/documents.md")),
            ("fonts", include_str!("../../../docs/fonts.md")),
            ("pixel-fonts", include_str!("../../../docs/pixel-fonts.md")),
            ("panels", include_str!("../../../docs/panels.md")),
            ("chat", include_str!("../../../docs/chat.md")),
            ("mcp", include_str!("../../../docs/mcp.md")),
        ];
        let own = own.map(|(name, text)| (format!("editor/{name}.md"), Shelf::Editor, text.into()));
        Arc::new(Docs::new(of_lumen.chain(of_ghost).chain(own)))
    })
}

/// One line of a longer text.
fn short(text: &str) -> String {
    const LONGEST: usize = 160;
    let line = text.split("\n\n").next().unwrap_or_default().replace('\n', " ");
    match line.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line,
    }
}

/// What a place is called, so that it is found again by that.
fn name(docs: &Docs, spot: Spot) -> String {
    let doc = &docs.all[spot.doc];
    match spot.part.map(|part| &doc.page.parts[part]) {
        Some(part) if part.name.is_some() && doc.shelf.is_reference() => doc.whole(part),
        Some(part) => format!("{}#{}", doc.key, part.written),
        None if doc.shelf.is_reference() => doc.page.title.clone(),
        None => doc.key.clone(),
    }
}

/// Finds places in the pages.
pub fn search(given: &Value) -> Result<String, String> {
    let words = text(given, "query").ok_or("`query` is missing")?;
    let docs = all();
    let found = docs.search(words);
    if found.is_empty() {
        return Ok(format!(
            "Nothing in the documentation has `{words}`. Try fewer words, or `read_docs` without a \
             page for a list of all pages."
        ));
    }
    let mut out = String::from("Read any of these with `read_docs`:\n\n");
    for spot in found.iter().take(FOUND) {
        let doc = &docs.all[spot.doc];
        let about = match spot.part {
            Some(part) => {
                let written = &doc.page.parts[part].written;
                format!("{written} — {}", short(&doc.page.parts[part].about))
            }
            None => format!("{} — {}", doc.page.title, short(&doc.brief())),
        };
        _ = writeln!(out, "- `{}`: {about}", name(docs, *spot));
    }
    if found.len() > FOUND {
        _ = writeln!(out, "\n{} more. Use more words to narrow it down.", found.len() - FOUND);
    }
    Ok(out)
}

/// Answers a page, a part of one, or the list of all.
pub fn read(given: &Value) -> Result<String, String> {
    let docs = all();
    let Some(wanted) = text(given, "page") else { return Ok(contents(docs)) };
    let wanted = wanted.trim();
    let Some(spot) = find(docs, wanted) else {
        let near = docs.search(wanted);
        let near: Vec<String> =
            near.iter().take(3).map(|it| format!("`{}`", name(docs, *it))).collect();
        let help = match &near[..] {
            [] => "`read_docs` without a page lists all of them".to_owned(),
            near => format!("did you mean {}?", near.join(", ")),
        };
        return Err(format!("there is no page `{wanted}`; {help}"));
    };
    let doc = &docs.all[spot.doc];
    Ok(match spot.part {
        Some(part) => {
            let it = &doc.page.parts[part];
            format!("# {}: {}\n\n{}", doc.page.title, it.written, doc.under(part))
        }
        None => doc.text.to_string(),
    })
}

fn contents(docs: &Docs) -> String {
    let mut out = String::new();
    for shelf in Shelf::ALL {
        let mut pages = docs.on(shelf).peekable();
        if pages.peek().is_some() {
            _ = writeln!(out, "## {}\n", shelf.title());
        }
        for (doc, it) in pages {
            let place = name(docs, Spot { doc, part: None });
            _ = writeln!(out, "- `{place}`: {}", short(&it.brief()));
        }
        out.push('\n');
    }
    out
}

/// The place that is called something, as a search or a list says it, or a program.
fn find(docs: &Docs, wanted: &str) -> Option<Spot> {
    let whole = |doc| Spot { doc, part: None };
    let titled = |title: &str| {
        let is_it = |it: &&str| it.eq_ignore_ascii_case(title);
        docs.all.iter().position(|it| is_it(&&*it.page.title))
    };
    if let Some(doc) = docs.find(wanted).or_else(|| titled(wanted)) {
        return Some(whole(doc));
    }
    if let Some((key, heading)) = wanted.split_once('#') {
        let doc = docs.find(key).or_else(|| titled(key))?;
        let parts = &docs.all[doc].page.parts;
        return Some(Spot { doc, part: Some(parts.iter().position(|it| it.written == heading)?) });
    }
    let wanted = wanted.trim_end_matches("()");
    if let Some((of, member)) = wanted.rsplit_once('.') {
        let schemes = ["lumen:", "ghost:", ""].map(|it| format!("{it}{of}"));
        return schemes.iter().find_map(|title| {
            let doc = titled(title)?;
            Some(Spot { doc, part: Some(docs.all[doc].part(member)?) })
        });
    }
    // `canvas` is most often the module, and `new Image` the class.
    let class = wanted.strip_prefix("new ").and_then(titled).map(whole);
    let module = || ["lumen:", "ghost:"].iter().find_map(|it| titled(&format!("{it}{wanted}")));
    class.or_else(|| module().map(whole))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::object;

    fn page(name: &str) -> Result<String, String> {
        read(&object([("page", name.into())]))
    }

    #[test]
    fn what_a_search_finds_can_be_read() {
        for words in ["draw text", "sprite", "Tilemap", "collision", "print", "for loop"] {
            let found = search(&object([("query", words.into())])).unwrap();
            let names: Vec<&str> = found
                .lines()
                .filter_map(|it| Some(it.strip_prefix("- `")?.split_once("`: ")?.0))
                .collect();
            assert!(!names.is_empty(), "nothing for {words}");
            for name in names {
                assert!(page(name).is_ok(), "`{name}` was found for {words}, but can't be read");
            }
        }
    }

    #[test]
    fn everything_that_is_listed_can_be_read() {
        let list = read(&object([])).unwrap();
        let names = list.lines().filter_map(|it| Some(it.strip_prefix("- `")?.split_once('`')?.0));
        assert_eq!(names.clone().count(), all().all.len());
        names.for_each(|name| assert!(page(name).is_ok(), "`{name}` can't be read"));
    }

    #[test]
    fn a_page_is_found_by_its_names() {
        let canvas = page("lumen:canvas").unwrap();
        assert_eq!(page("canvas"), Ok(canvas.clone()));
        assert_eq!(page("lumen/reference/modules/canvas.md"), Ok(canvas));
        assert!(page("canvas.print()").unwrap().starts_with("# lumen:canvas: "));
        assert!(page("cnavas").unwrap_err().starts_with("there is no page `cnavas`; "));
    }
}
