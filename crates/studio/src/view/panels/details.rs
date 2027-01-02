//! What is known about the file that is open, and the colours of a picture.

use lumen::particles::SHAPES;
use rune::{Color, El, Tx, col, el, row, text};
use studio_core::print::Place;
use studio_core::{File, Kind, wave};

use super::ROW;
use crate::app::App;
use crate::files::{Content, Opened};
use crate::kinds;
use crate::parts::{line, sentence};
use crate::theme::*;

/// A picture with more colours than this was not drawn with a palette.
const MOST_COLORS: usize = 256;

pub fn details(app: &App, look: &Look) -> El {
    let Some(Opened { file, content }) = app.opened() else { return el() };
    let mut facts = vec![("Kind", file.what().to_owned()), ("Size", file.size())];
    match content {
        Content::Text(editor) => {
            facts.push(("Lines", editor.known().starts.len().to_string()));
        }
        Content::Picture { width, height, colors, .. } => {
            facts.push(("Pixels", format!("{width} × {height}")));
            facts.push(("Colors", colors.len().to_string()));
        }
        Content::Sound(sound) => {
            if let Some(Ok(heard)) = sound.heard() {
                facts.push(("Length", wave::time(sound.length())));
                facts.push(("Channels", channels(heard.channels())));
                facts.push(("Rate", format!("{} Hz", heard.rate())));
            }
        }
        Content::Font(font) => {
            let about = &font.about;
            let names = [
                ("Family", &about.family),
                ("Style", &about.style),
                ("Version", &about.version),
                ("Designer", &about.designer),
                ("License", &about.license),
                ("Copyright", &about.copyright),
            ];
            let told = names.into_iter().filter(|it| !it.1.is_empty());
            // Most of them begin with the word that stands beside it.
            let words = |it: &str| it.strip_prefix("Version ").unwrap_or(it).to_owned();
            facts.extend(told.map(|(name, it)| (name, words(it))));
            facts.push(("Characters", font.characters.len().to_string()));
            if let Some(size) = font.pixel {
                facts.push(("Pixel size", format!("{size} px")));
            }
        }
        Content::Map(editor) => {
            let (map, [wide, tall]) = (editor.map(), editor.map().pixels());
            facts.push(("Tiles", format!("{} × {}", map.size[0], map.size[1])));
            facts.push(("Pixels", format!("{wide} × {tall}")));
            facts.push(("Layers", map.layers.len().to_string()));
        }
        Content::Tiles(editor) => {
            let (set, [columns, rows]) = (editor.document.set(), editor.grid());
            facts.push(("Tiles", format!("{columns} × {rows}")));
            facts.push(("Tile size", format!("{} × {} px", set.tile[0], set.tile[1])));
            facts.push(("Pixels", format!("{} × {}", editor.image.width(), editor.image.height())));
            if !editor.is_whole {
                facts.push(("Image", set.picture.clone()));
            }
            if let Some(source) = &set.source {
                facts.push(("Copied from", source.file.clone()));
            }
        }
        Content::Sprite(editor) => {
            let (sprite, area) = (editor.sprite(), editor.sprite().area());
            facts.push(("Pixels", format!("{} × {}", area.w, area.h)));
            facts.push(("Layers", sprite.layers.len().to_string()));
            facts.push(("Frames", sprite.frames.len().to_string()));
            if !sprite.animations.is_empty() {
                facts.push(("Animations", sprite.animations.len().to_string()));
            }
        }
        Content::Song(editor) => {
            let song = editor.song();
            if editor.is_sound {
                facts.push(("Length", format!("{:.2} s", editor.shape.2)));
            } else {
                facts.push(("Tracks", song.tracks.len().to_string()));
                facts.push(("Tempo", format!("{} bpm", song.tempo)));
                let seconds = f64::from(song.length()) / song.speed().max(1.0);
                facts.push(("Length", wave::time(seconds)));
            }
            facts.push(("Format", "Notes".to_owned()));
        }
        Content::PixelFont(editor) => {
            let font = editor.font();
            let words = [("Name", &font.name), ("Author", &font.author)];
            facts.extend(
                words.into_iter().filter(|it| !it.1.is_empty()).map(|(a, b)| (a, b.clone())),
            );
            facts.push(("Pixel size", format!("{} px", font.height())));
            facts.push(("Characters", font.glyphs.len().to_string()));
        }
        Content::Particles(editor) => {
            let settings = editor.settings();
            let shape = SHAPES.iter().find(|it| it.1 == settings.shape);
            let shape = shape.map_or_else(String::new, |it| sentence(it.0));
            let image = settings.image.clone();
            facts.push(match image {
                Some(image) => ("Image", image),
                None => ("Shape", shape),
            });
            // As many as there are once those that begin make up for those that end.
            let [least, most] = settings.lifetime;
            let usual = (settings.rate * (least + most) / 2.0).round() as usize;
            let usual = if editor.is_burst() { settings.burst } else { usual };
            facts.push(("Particles", format!("about {}", usual.min(settings.max))));
        }
        Content::Doc(_)
        | Content::New
        | Content::Game
        | Content::Changes
        | Content::Pack(_)
        | Content::Nothing(_) => {}
    }
    let sprite = match content {
        Content::Sprite(editor) if !editor.is_picture => Some(editor),
        _ => None,
    };
    let head = row()
        .w_full()
        .gap(11.0)
        .pb(10.0)
        .items_center()
        .child(
            row()
                .size(34.0, 34.0)
                .center()
                .radius(9.0)
                .fill(look.block)
                .child(kinds::of(file).drawn(18.0, look)),
        )
        .child(col().grow(1.0).w(0.0).child(line(file.name(), TITLE, look.ink)).child(line(
            if file.folder().is_empty() { "In this game" } else { file.folder() },
            SMALL,
            look.muted,
        )));
    let mut table = col().key("details").w_full().px(ROW).child(head).child(look.rule());
    for (at, (name, value)) in facts.into_iter().enumerate() {
        if at > 0 {
            table = table.child(look.rule());
        }
        table = table.child(look.fact(name, value));
    }
    if let Some(editor) = sprite {
        let name = "Export PNG on save";
        let png = editor.file.exports.as_deref();
        let switch = look.switch(png.is_some(), name, App::turn_export).key("export");
        let about = match png {
            Some(png) => format!("Saving also exports all frames to {png}."),
            None => "Saving writes only the sprite file.".to_owned(),
        };
        table = table
            .child(look.rule())
            .child(
                row()
                    .w_full()
                    .h(38.0)
                    .items_center()
                    .child(text(name).font(BODY).color(look.muted))
                    .child(el().grow(1.0))
                    .child(switch),
            )
            .child(text(about).font(SMALL).color(look.muted).wrap());
    }
    let used = app.used.iter().filter(|it| it.0 == file.path).flat_map(|it| &it.1);
    let used: Vec<El> = used.map(|(by, at)| use_of(by, *at, look)).collect();
    if used.is_empty() {
        return table;
    }
    let title = text("Used in").font(HEADING).color(look.soft).px(ROW).pt(16.0).pb(4.0);
    let used = col().key("used").w_full().children(used);
    col().w_full().child(table).child(title).child(used)
}

/// A file that names the one that is seen. Pressing it goes to the line that does.
fn use_of(by: &File, at: usize, look: &Look) -> El {
    let place = Place { words: 0..0, path: by.path.clone(), line: at };
    let is_text = by.kind == Kind::Code;
    let number = is_text.then(|| text(at.to_string()).font(CODE).color(look.muted));
    let by = by.clone();
    row()
        .key(format!("used {}", by.path))
        .role("button")
        .label(format!("Used in {}", by.path))
        .w_full()
        .h(26.0)
        .px(8.0)
        .gap(8.0)
        .radius(CONTROL)
        .items_center()
        .focusable(true)
        .hover(look.hover)
        .child(kinds::of(&by).drawn(14.0, look))
        .child(line(&by.path, BODY, look.ink))
        .child(el().grow(1.0))
        .children(number)
        .on_press(
            move |app: &mut App, tx: &mut Tx| {
                if is_text { app.go_to(&place, tx) } else { app.open_file(&by) }
            },
        )
}

fn channels(count: u16) -> String {
    match count {
        1 => "Mono".to_owned(),
        2 => "Stereo".to_owned(),
        count => count.to_string(),
    }
}

/// The colours of a picture. Pressing one copies it.
pub fn colors(app: &App, look: &Look) -> El {
    let Some(Content::Picture { colors, .. }) = app.opened().map(|it| &it.content) else {
        return el();
    };
    let title = match app.copied {
        Some(color) => format!("Copied {}", hex(color)),
        None if colors.len() > MOST_COLORS => {
            format!("{MOST_COLORS} most used colors of {}", colors.len())
        }
        None => format!("{} colors, most used first", colors.len()),
    };
    let swatches = colors.iter().take(MOST_COLORS).map(|&color| {
        let [r, g, b, a] = color;
        el().key(hex(color))
            .role("button")
            .label(hex(color))
            .help(hex(color))
            .size(24.0, 24.0)
            .radius(6.0)
            .fill(Color::srgba_u8(r, g, b, a))
            .border(1.0, look.line)
            .focusable(true)
            .on_press(move |app: &mut App, tx: &mut Tx| {
                tx.copy(hex(color));
                app.copied = Some(color);
            })
    });
    col()
        .key("colors")
        .gap(14.0)
        .child(text(title).font(SMALL).color(look.muted))
        .child(row().key("swatches").w_full().flex_wrap().gap(6.0).children(swatches))
}

/// A colour as it is written in code.
fn hex([r, g, b, a]: [u8; 4]) -> String {
    if a == 255 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
    }
}
