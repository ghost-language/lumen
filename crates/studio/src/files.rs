//! Reads the files that are shown.

use std::fs;
use std::ops::Range;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use rune::Pixels;
use rune_codecs::{DecodeLimits, gif, png};
use rune_kit::syntax::{Highlighter, Paint, Syntax, lang_for_path};
use studio_core::code::{self, Part};
use studio_core::map::{Map, TilesFile, is_tiled};
use studio_core::pack::{self, Pack};
use studio_core::sprite::{self, SpriteFile};
use studio_core::{File, Kind, Picture, Pictured, Project, palette};

use crate::art::Editor;
use crate::docs::Reading;
use crate::maps::MapEditor;
use crate::particles::ParticleEditor;
use crate::pixel_fonts::FontEditor;
use crate::song::SongEditor;
use crate::sound::Sound;
use crate::specimen::FontView;
use crate::text::TextEditor;
use crate::tiles::TilesEditor;

/// Text longer than this is slow to write in, and takes several times its size in memory.
const MOST_TEXT: u64 = 50_000_000;
/// No song that somebody made is longer than this.
const MOST_SONG: u64 = 4_000_000;
/// Nor is a picture's file ever this long.
const MOST_PICTURE: u64 = 64_000_000;
/// Nor a font's.
const MOST_FONT: u64 = 64_000_000;
/// Nor a sound's.
const MOST_SOUND: u64 = 200_000_000;

/// A file that is open, with what was read from it.
pub struct Opened {
    pub file: File,
    pub content: Content,
}

/// A text that can be shown as a page.
pub struct Page {
    pub text: Arc<str>,
    pub in_tables: Rc<Vec<Pictured>>,
}

/// What is shown of a file.
pub enum Content {
    /// Something that can be written in.
    Text(Box<TextEditor>),
    Picture {
        pixels: Pixels,
        width: u32,
        height: u32,
        colors: Vec<[u8; 4]>,
    },
    /// A picture that can be drawn on, or a sprite with layers and frames.
    Sprite(Box<Editor>),
    /// A map, with the sheets that its tiles are from.
    Map(Box<MapEditor>),
    /// What is known of the tiles in a picture.
    Tiles(Box<TilesEditor>),
    Sound(Sound),
    /// A font, with every character that it has.
    Font(Box<FontView>),
    /// A song, or a sound that is made of notes.
    Song(Box<SongEditor>),
    /// How particles look and move, with some that do.
    Particles(Box<ParticleEditor>),
    /// A font of pixels, to draw its characters.
    PixelFont(Box<FontEditor>),
    /// A page of the documentation.
    Doc(Reading),
    /// The page of a new tab.
    New,
    /// The game that runs.
    Game,
    /// The changes that were made in the chat.
    Changes,
    /// A pack of the library, with its name.
    Pack(String),
    /// Nothing, and why.
    Nothing(String),
}

impl Opened {
    /// What its tab is called.
    pub fn name(&self) -> &str {
        match &self.content {
            Content::Doc(reading) => reading.name(&self.file.path),
            Content::New => "New Tab",
            Content::Game => "Game",
            Content::Changes => "Changes",
            Content::Pack(name) => name,
            _ => self.file.name(),
        }
    }
}

impl Content {
    /// What is drawn on, pixel by pixel: a sprite, or the picture of a tileset.
    pub fn drawn(&self) -> Option<&Editor> {
        match self {
            Content::Sprite(editor) => Some(editor),
            Content::Tiles(it) if it.is_drawing => it.drawing.as_deref(),
            _ => None,
        }
    }

    /// Reads what it shows of other files again, where they have changed.
    pub fn look_again(&mut self) {
        match self {
            Content::Map(editor) => _ = editor.read_sheets(),
            Content::Tiles(editor) => editor.read_picture(),
            Content::Particles(editor) => editor.look_again(),
            _ => {}
        }
    }
}

/// Reads a file of a project.
pub fn open(project: &Project, file: &File) -> Opened {
    let content = read(&project.place(file), file).unwrap_or_else(Content::Nothing);
    Opened { file: file.clone(), content }
}

fn read(path: &Path, file: &File) -> Result<Content, String> {
    let bytes = |most: u64| {
        if file.size > most {
            return Err(format!("this file is too large to open ({})", file.size()));
        }
        pack::read(path).map_err(|why| format!("can't read this file: {why}"))
    };
    if file.is_tiles() {
        return tiles(&bytes(MOST_PICTURE)?, path);
    }
    let why = |why| format!("can't read this file: {why}");
    match file.kind {
        Kind::Picture if file.is_sprite() => {
            let file = SpriteFile::read(&bytes(MOST_PICTURE)?).map_err(why)?;
            Ok(Content::Sprite(Box::new(Editor::of_file(file))))
        }
        Kind::Picture if file.is_png() => {
            let image = sprite::from_png(&bytes(MOST_PICTURE)?).map_err(why)?;
            Ok(Content::Sprite(Box::new(Editor::of_picture(image))))
        }
        Kind::Picture => {
            let picture = decode(&bytes(MOST_PICTURE)?)
                .map_err(|why| format!("can't read this file: {why}"))?;
            let colors = palette(&picture);
            let Picture { width, height, pixels } = picture;
            Ok(Content::Picture {
                pixels: Pixels::from_rgba(width, height, pixels),
                width,
                height,
                colors,
            })
        }
        Kind::Sound if file.is_song() => {
            let song = lumen::synth::file::read(&bytes(MOST_SONG)?).map_err(why)?;
            let is_sound = file.path.ends_with(".sound");
            Ok(Content::Song(Box::new(SongEditor::new(song, is_sound))))
        }
        Kind::Sound if file.size > MOST_SOUND => {
            Err(format!("this file is too large to play ({})", file.size()))
        }
        Kind::Sound => Ok(Content::Sound(Sound::read(path.to_owned()))),
        Kind::Other if file.is_font() => {
            Ok(Content::Font(Box::new(FontView::read(bytes(MOST_FONT)?).map_err(why)?)))
        }
        Kind::Code | Kind::Data | Kind::Other => {
            if file.is_map() {
                let Pack { text, inside } = Pack::read(&bytes(MOST_PICTURE)?).map_err(why)?;
                let map = Map::read(&text).map_err(why)?;
                let editor = MapEditor::new(map, inside, path.to_owned());
                return Ok(Content::Map(Box::new(editor)));
            }
            if file.is_particles() {
                let Pack { text, inside } = Pack::read(&bytes(MOST_PICTURE)?).map_err(why)?;
                let settings = lumen::particles::file::read(text.as_bytes()).map_err(why)?;
                let editor = ParticleEditor::new(settings, inside, path.to_owned());
                return Ok(Content::Particles(Box::new(editor)));
            }
            let text = String::from_utf8(bytes(MOST_TEXT)?)
                .map_err(|_| "this isn't a text file".to_owned())?;
            if file.is_pixel_font() {
                let font = lumen::pixel_font::file::read(text.as_bytes()).map_err(why)?;
                return Ok(Content::PixelFont(Box::new(FontEditor::new(font))));
            }
            let mut editor = TextEditor::new(&text, &file.path);
            editor.is_tiled = file.kind == Kind::Data && is_tiled(&text);
            Ok(Content::Text(Box::new(editor)))
        }
    }
}

/// A tileset with its picture, from a file that is at a place.
pub fn tiles(bytes: &[u8], place: &Path) -> Result<Content, String> {
    let folder = place.parent().unwrap_or(place);
    let file =
        TilesFile::read(bytes, folder).map_err(|why| format!("can't read this file: {why}"))?;
    Ok(Content::Tiles(Box::new(TilesEditor::new(file, folder.to_owned()))))
}

/// The colours of a program of Ghost.
pub fn colors(parts: &[(Range<usize>, Part)]) -> Vec<(Range<usize>, Syntax)> {
    let kind = |part| match part {
        Part::Word => Syntax::Keyword,
        Part::Text => Syntax::String,
        Part::Value => Syntax::Number,
        Part::Called => Syntax::Function,
        Part::Class => Syntax::Type,
        Part::Comment => Syntax::Comment,
        Part::Mark => Syntax::Punctuation,
    };
    parts.iter().map(|(range, part)| (range.clone(), kind(*part))).collect()
}

/// The colours of any text. Its name says which language it is.
pub fn parts(text: &str, path: &str) -> Vec<(Range<usize>, Syntax)> {
    if Kind::of(path) == Kind::Code {
        return colors(&code::parts(text));
    }
    // A map of Tiled is JSON by another name.
    let language = if path.ends_with(".tmj") { Some("json") } else { lang_for_path(path) };
    let Some(language) = language else { return Vec::new() };
    let found = Highlighter::builtin().highlight(Some(language), text);
    let kinds = found.iter().filter_map(|(range, paint)| match paint {
        Paint::Kind(kind) => Some((range.clone(), *kind)),
        Paint::Color(_) => None,
    });
    kinds.collect()
}

/// Reads a picture that a page shows.
pub fn picture(project: &Project, file: &File) -> Option<Picture> {
    let is_small = file.kind == Kind::Picture && file.size <= MOST_PICTURE;
    decode(&fs::read(is_small.then(|| project.place(file))?).ok()?).ok()
}

/// Reads a PNG, a JPEG or the first frame of a GIF.
pub fn decode(bytes: &[u8]) -> Result<Picture, String> {
    if bytes.starts_with(b"\x89PNG") {
        let it =
            png::decode_rgba8(bytes, DecodeLimits::default()).map_err(|why| why.to_string())?;
        return Ok(Picture { width: it.info.width, height: it.info.height, pixels: it.pixels });
    }
    if bytes.starts_with(b"\xff\xd8") {
        let it =
            rune_jpeg::decode_rgba8(bytes, Default::default()).map_err(|why| why.to_string())?;
        return Ok(Picture { width: it.info.width, height: it.info.height, pixels: it.pixels });
    }
    if bytes.starts_with(b"GIF8") {
        let done = gif::decode_first_frame_rgba8(bytes, DecodeLimits::default());
        let (_, it) = done.map_err(|why| why.to_string())?;
        return Ok(Picture {
            width: it.info.width.into(),
            height: it.info.height.into(),
            pixels: it.pixels,
        });
    }
    Err("it isn't a PNG, JPEG or GIF image".to_owned())
}
