//! The icon and the colour of each kind of file. Wherever a file is seen it has the same ones, and so
//! does what makes a new one.

use rune::{Color, El, Icon, icon};
use studio_core::library::{LIBRARY, is_pack};
use studio_core::resources::Group;
use studio_core::{File, Kind};

use crate::app::App;
use crate::icons;
use crate::theme::Look;
use crate::{chatting, docs, new_tab, playing};

/// A colour of the theme. What has none of its own is as strong as the text beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hue {
    Plain,
    Red,
    Amber,
    Green,
    Blue,
    Purple,
    Cyan,
}

use Hue::*;

/// How a file is drawn.
#[derive(Clone, Copy)]
pub struct FileIcon {
    pub image: &'static Icon,
    hue: Hue,
}

impl FileIcon {
    /// Its colour, or this one if it has none of its own.
    pub fn color_or(self, look: &Look, plain: Color) -> Color {
        match self.hue {
            Plain => plain,
            Red => look.red.ink,
            Amber => look.amber.ink,
            Green => look.green.ink,
            Blue => look.blue.ink,
            Purple => look.purple.ink,
            Cyan => look.cyan.ink,
        }
    }

    pub fn drawn(self, size: f32, look: &Look) -> El {
        icon(self.image, size).color(self.color_or(look, look.soft)).a11y_hidden()
    }
}

/// The icon of a file.
pub fn of(file: &File) -> FileIcon {
    let (image, hue) = image_and_hue(file);
    FileIcon { image, hue }
}

/// The icon of what is in a group of resources.
pub fn of_group(group: &Group) -> FileIcon {
    named(match group.folder {
        "scenes" => "it.map",
        "sprites" => "it.sprite",
        "tilesets" => "it.tiles",
        "sounds" => "it.sound",
        "music" => "it.song",
        "particles" => "it.particles",
        "shaders" => "it.wgsl",
        "fonts" => "it.font",
        "data" => "it.json",
        "documents" => "it.md",
        LIBRARY => "it.zip",
        _ => "it.gs",
    })
}

/// The icon of a file of the game by its path, whether it is still there or not.
pub fn at(app: &App, path: &str) -> FileIcon {
    let file = app.project.iter().flat_map(|it| &it.files).find(|it| it.path == path);
    file.map_or_else(|| named(path), of)
}

/// The icon that a file with this name has.
pub fn named(name: &str) -> FileIcon {
    of(&File { kind: Kind::of(name), path: name.to_owned(), size: 0, changed: None })
}

fn image_and_hue(file: &File) -> (&'static Icon, Hue) {
    match file.path.as_str() {
        new_tab::PLACE => return (&icons::PLUS, Plain),
        playing::PLACE => return (&icons::PLAY, Plain),
        chatting::CHANGES => return (&icons::CHANGES, Plain),
        path if docs::is_doc(path) => return (&icons::PAGE, Plain),
        path if is_pack(path) => return (&icons::PACKAGE, Amber),
        _ => {}
    }
    match file.kind {
        Kind::Code => (&icons::GHOST, Plain),
        Kind::Picture if file.is_sprite() => (&icons::SPRITE, Amber),
        Kind::Picture => (&icons::PICTURE, Green),
        Kind::Sound => match file.what() {
            "Song" => (&icons::MUSIC, Red),
            "Sound Effect" => (&icons::SOUND, Purple),
            _ => (&icons::WAVE, Purple),
        },
        Kind::Data if file.is_map() || file.name().ends_with(".tmj") => (&icons::MAP, Cyan),
        Kind::Data if file.is_tiles() => (&icons::TILES, Green),
        Kind::Data if file.is_particles() => (&icons::PARTICLES, Blue),
        Kind::Data if file.is_pixel_font() => (&icons::FONT, Amber),
        Kind::Data => (&icons::BRACES, Amber),
        Kind::Other => of_name(file.name()),
    }
}

/// What a game has beside what it is made of.
fn of_name(name: &str) -> (&'static Icon, Hue) {
    let name = name.to_ascii_lowercase();
    let (stem, end) = name.rsplit_once('.').unwrap_or((&name, ""));
    match (stem, end) {
        ("license" | "licence" | "copying", _) => (&icons::LICENSE, Amber),
        ("", "gitignore" | "gitattributes" | "gitmodules" | "gitkeep") => (&icons::GIT, Red),
        (_, "md" | "markdown") => (&icons::MARKDOWN, Blue),
        (_, "tmx") => (&icons::MAP, Cyan),
        (_, "tsx") => (&icons::TILES, Green),
        (_, "ttf" | "otf" | "woff" | "woff2") => (&icons::FONT, Red),
        (_, "wgsl" | "glsl" | "vert" | "frag" | "hlsl") => (&icons::SHADER, Purple),
        (_, "webp" | "bmp" | "tga" | "svg" | "psd" | "ase" | "aseprite") => {
            (&icons::PICTURE, Green)
        }
        (_, "flac" | "aif" | "aiff" | "m4a" | "mid" | "midi") => (&icons::WAVE, Purple),
        (_, "mp4" | "webm" | "mov" | "avi") => (&icons::ANIMATION, Purple),
        (_, "csv" | "tsv") => (&icons::TABLE, Green),
        (_, "toml" | "yaml" | "yml" | "ini" | "cfg" | "conf" | "editorconfig") => {
            (&icons::SETTINGS, Plain)
        }
        (_, "xml" | "html" | "css" | "js" | "ts" | "py" | "rs" | "lua" | "c" | "h") => {
            (&icons::SOURCE, Blue)
        }
        (_, "sh" | "bat" | "cmd" | "ps1") => (&icons::OUTPUT, Green),
        (_, "zip" | "gz" | "7z" | "rar" | "tar" | lumen::archive::EXTENSION) => {
            (&icons::PACKAGE, Amber)
        }
        (_, "txt" | "log" | "pdf") => (&icons::CODE, Plain),
        _ => (&icons::FILE, Plain),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_game_is_made_of_is_told_apart() {
        let names = [
            "a.gs",
            "a.sprite",
            "a.png",
            "a.song",
            "a.sound",
            "a.wav",
            "a.map",
            "a.tiles",
            "a.particles",
            "a.font",
            "a.json",
            "a.wgsl",
            "a.md",
            "a.txt",
            "a.zzz",
        ];
        let icon = |name: &str| std::ptr::from_ref(named(name).image);
        for (at, one) in names.iter().enumerate() {
            for other in &names[..at] {
                assert_ne!(icon(one), icon(other), "{one} and {other} look the same");
            }
        }
        // An ending says it, wherever the file is and however it is written.
        assert_eq!(icon("art/Hero.PNG"), icon("a.png"));
        assert_eq!(named(".gitignore").hue, Red);
        assert_eq!(named("LICENSE").hue, Amber);
        assert_eq!(icon("Makefile"), icon("a.zzz"));
    }
}
