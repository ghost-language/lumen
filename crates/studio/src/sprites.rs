//! What the app does with the sprite that is open.

use std::path::Path;
use std::time::Duration;

use rune::{FileDialogOptions, TextEdit, Tx};
use studio_core::sprite::{Image, Reference, Rgba, gif, palette, png};
use studio_core::write_file;

use crate::act;
use crate::app::App;
use crate::art::{Art, Asking, Editor, Going};
use crate::camera::Camera;
use crate::files::Content;
use crate::lettering::{self, Lettering};

/// The field that a text for a sprite is typed into.
pub const LETTERS: &str = "letters";

/// The field that the number of a frame is typed into.
pub const FRAME: &str = "frame-field";

/// How often the line around what is chosen goes on.
const ANTS: Duration = Duration::from_millis(120);

impl App {
    /// The sprite that is seen, or the picture of a tileset that is drawn on.
    pub fn sprite(&self) -> Option<&Editor> {
        self.opened()?.content.drawn()
    }

    pub fn sprite_mut(&mut self) -> Option<&mut Editor> {
        match &mut self.tabs.shown_mut()?.opened.content {
            Content::Sprite(editor) => Some(editor),
            Content::Tiles(it) if it.is_drawing => it.drawing.as_deref_mut(),
            _ => None,
        }
    }

    /// The sprite with what it is worked on with.
    pub fn at_work(&mut self) -> Option<(&mut Editor, &mut Art, &mut Camera)> {
        let shown = self.tabs.shown_mut()?;
        match &mut shown.opened.content {
            Content::Sprite(editor) => Some((editor, &mut self.art, shown.camera.as_mut()?)),
            Content::Tiles(it) if it.is_drawing => {
                Some((it.drawing.as_deref_mut()?, &mut self.art, shown.camera.as_mut()?))
            }
            _ => None,
        }
    }

    /// Does something to the sprite that is seen, and draws what is different then.
    pub fn change_sprite<T>(&mut self, act: impl FnOnce(&mut Editor, &mut Art) -> T) -> Option<T> {
        let (editor, art, camera) = self.at_work()?;
        let answer = act(editor, art);
        editor.refresh(art);
        let area = editor.sprite().area();
        camera.resize(area.w as u32, area.h as u32);
        // What somebody works on doesn't make way for the next file.
        let is_changed = editor.document.is_changed();
        if let Some(shown) = self.tabs.shown_mut().filter(|_| is_changed) {
            shown.is_kept = true;
        }
        Some(answer)
    }

    /// The path of the file that is seen.
    pub fn shown_path(&self) -> &str {
        self.opened().map_or("", |opened| &opened.file.path)
    }

    /// Goes on with what moves by itself on the canvas.
    pub fn go_on(&mut self, tx: &mut Tx) -> bool {
        let is_other = self.go_on_with_preview(tx);
        is_other
            | self.on_any(|app| {
                app.look_after(tx);
                app.go_on_with_page(tx)
            })
    }

    fn go_on_with_page(&mut self, tx: &mut Tx) -> bool {
        if self.map().is_some() {
            return self.go_on_with_map(tx);
        }
        if self.tiles().is_some() {
            return self.go_on_with_tiles(tx);
        }
        let Some((editor, art, _)) = self.at_work() else { return false };
        let before = editor.document.revision();
        let mut soon = editor.go_on(art);
        let has_ants = editor.document.chosen().is_some();
        if has_ants {
            art.ants = (art.ants + 1) % 8;
            soon = Some(soon.map_or(ANTS, |it| it.min(ANTS)));
        }
        if let Some(soon) = soon {
            tx.wake_after(soon);
        }
        let has_moved = std::mem::take(&mut editor.has_moved);
        has_ants || has_moved || editor.document.revision() != before || editor.preview.is_some()
    }

    // Text, and what is drawn after.

    /// Asks for a text that is written at a place on the sprite.
    pub fn begin_text(&mut self, at: [i32; 2], tx: &mut Tx) {
        let fonts = lettering::fonts(self.project.as_ref());
        self.change_sprite(|editor, art| {
            let is_open = matches!(art.asking, Some(Asking::Text(_)));
            if !is_open {
                art.letters = TextEdit::new("");
                let font = art.lettering.font.min(fonts.len() - 1);
                art.lettering.font = font;
                art.fonts = fonts;
            }
            let now = match art.asking {
                Some(Asking::Text(it)) => it,
                _ => art.lettering,
            };
            art.asking = Some(Asking::Text(Lettering { at, ..now }));
            act::try_out(editor, art);
        });
        tx.focus_when_shown(LETTERS, false);
    }

    /// Shows what is set about the picture that is drawn after, or asks for one first.
    pub fn ask_reference(&mut self, tx: &mut Tx) {
        if self.sprite().is_some_and(|it| it.sprite().reference.is_some()) {
            self.art.asking = Some(Asking::Reference);
            return;
        }
        self.open_reference(tx);
    }

    /// Asks for a picture to draw after.
    pub fn open_reference(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Open Reference Image".to_owned(),
            directory: self.project.as_ref().map(|it| it.folder.clone()),
            ..FileDialogOptions::default()
        };
        tx.open_file(options, |app: &mut App, answer, _| match answer {
            Ok(Some(path)) => app.take_reference(&path),
            Ok(None) => {}
            Err(why) => app.art.note = Some(format!("can't open the file dialog: {why}")),
        });
    }

    /// Has a picture seen under the sprite, to draw after.
    pub fn take_reference(&mut self, path: &Path) {
        let read = std::fs::read(path).map_err(|why| why.to_string());
        let image = read.and_then(|it| crate::files::decode(&it));
        self.change_sprite(|editor, art| {
            let image = match image {
                Ok(it) => Image::from_bytes(it.width, it.height, &it.pixels),
                Err(why) => return art.note = Some(format!("can't open the image: {why}")),
            };
            editor.document.edit("Add Reference Image", |sprite| {
                sprite.reference = Some(Reference::new(image, sprite.area()));
            });
            art.asking = Some(Asking::Reference);
        });
    }

    // Going to a frame.

    /// Asks for the number of a frame, with the one that is seen in the field.
    pub fn ask_for_frame(&mut self, tx: &mut Tx) {
        self.change_sprite(|editor, art| {
            // An animation that plays would go on from the frame that is typed.
            if editor.play.is_some() {
                editor.play_or_stop();
            }
            let now = editor.document.frame();
            let mut typed = TextEdit::new((now + 1).to_string());
            typed.set_selection(0, typed.text.len());
            // Asked once more, it still goes back to where it began.
            let from = art.going.take().map_or(now, |it| it.from);
            art.going = Some(Going { typed, from });
        });
        tx.focus_when_shown(FRAME, false);
    }

    /// Goes to the frame whose number is typed so far, or to the nearest one that there is.
    pub fn go_to_typed_frame(&mut self) {
        self.change_sprite(|editor, art| {
            let Some(typed) = art.going.as_ref().map(|it| it.typed.text.trim()) else { return };
            let Ok(number) = typed.parse::<usize>() else { return };
            editor.document.go_to_frame(number.clamp(1, editor.sprite().frames.len()) - 1);
        });
    }

    /// Closes the field with the number. The frame that is seen stays, or it is again the one from before.
    pub fn end_going(&mut self, is_taken: bool) {
        self.change_sprite(|editor, art| {
            let Some(Going { from, .. }) = art.going.take() else { return };
            if !is_taken {
                editor.document.go_to_frame(from);
            } else if editor.document.frame() != from {
                // As with a press on its number, what was picked elsewhere isn't any more. Nobody would
                // see that the next command is about that.
                editor.document.pick(None);
            }
        });
    }

    // The palette.

    /// Has shading go through the colours that are marked.
    pub fn shade_with_marked(&mut self) {
        let colors = self.sprite().map(|it| it.colors().to_vec()).unwrap_or_default();
        let marked = self.art.marked.iter().filter_map(|at| colors.get(*at).copied()).collect();
        self.art.tools.shades = marked;
    }

    /// Has what is asked about a colour go on with the one that is drawn with now.
    pub fn ask_with_color(&mut self) {
        self.change_sprite(|editor, art| {
            let (front, back) = (art.tools.front, art.tools.back);
            match &mut art.asking {
                Some(Asking::Outline(it)) => it.color = front,
                Some(Asking::Replace(colors, _)) => *colors = [front, back],
                Some(Asking::Text(_)) => {}
                _ => return,
            }
            act::try_out(editor, art);
        });
    }

    pub fn set_palette(&mut self, colors: Vec<Rgba>) {
        self.change_sprite(|editor, art| {
            art.marked.clear();
            editor.document.edit("Palette", |sprite| sprite.palette = colors);
        });
    }

    /// Has the sprite use the colours of its palette and no others.
    pub fn snap_to_palette(&mut self) {
        self.change_sprite(|editor, _| {
            let colors = editor.colors().to_vec();
            if !colors.is_empty() {
                let snap = palette::snapping(colors);
                editor.document.try_out(&|_, was| snap(was));
                editor.document.keep("Apply Palette");
            }
        });
    }

    pub fn remove_marked(&mut self) {
        self.change_sprite(|editor, art| {
            let marked = std::mem::take(&mut art.marked);
            editor.document.edit("Palette", |sprite| {
                let mut at = 0;
                sprite.palette.retain(|_| {
                    at += 1;
                    !marked.contains(&(at - 1))
                });
            });
        });
    }

    /// Asks for a palette, which many sites and apps write.
    pub fn open_palette(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Open Palette".to_owned(),
            directory: self.project.as_ref().map(|it| it.folder.clone()),
            ..FileDialogOptions::default()
        };
        tx.open_file(options, |app: &mut App, answer, _| {
            let read = |path: &Path| {
                let bytes = std::fs::read(path).map_err(|why| why.to_string())?;
                palette::read(&String::from_utf8_lossy(&bytes))
            };
            match answer {
                Ok(Some(path)) => match read(&path) {
                    Ok(colors) => app.set_palette(colors),
                    Err(why) => app.art.note = Some(format!("can't open the palette: {why}")),
                },
                Ok(None) => {}
                Err(why) => app.art.note = Some(format!("can't open the file dialog: {why}")),
            }
        });
    }

    pub fn save_palette(&mut self, tx: &mut Tx) {
        let Some(editor) = self.sprite() else { return };
        let bytes = palette::write(editor.colors()).into_bytes();
        self.export(Ok(bytes), "hex", tx);
    }

    // What is made of a sprite for others.

    /// Writes all of its frames into one picture.
    pub fn export_sheet(&mut self, tx: &mut Tx) {
        let Some(editor) = self.sprite() else { return };
        let bytes = png(&editor.sprite().sheet());
        self.export(bytes, "png", tx);
    }

    pub fn export_gif(&mut self, tx: &mut Tx) {
        let Some(editor) = self.sprite() else { return };
        let sprite = editor.sprite();
        let frame = |(at, frame): (usize, &studio_core::sprite::Frame)| {
            (sprite.flatten(at, sprite.area()), frame.time)
        };
        let frames: Vec<_> = sprite.frames.iter().enumerate().map(frame).collect();
        self.export(Ok(gif::write(&frames)), "gif", tx);
    }

    /// Asks where something is to go, and writes it there.
    pub fn export(&mut self, bytes: Result<Vec<u8>, String>, ending: &str, tx: &mut Tx) {
        let bytes = match bytes {
            Ok(bytes) => bytes,
            Err(why) => return self.art.note = Some(format!("can't export it: {why}")),
        };
        let path = self.project.as_ref().map(|it| it.folder.join(self.shown_path()));
        let name = path.as_ref().and_then(|it| it.file_stem()).unwrap_or_default();
        let options = FileDialogOptions {
            title: "Export".to_owned(),
            directory: path.as_ref().and_then(|it| it.parent()).map(Path::to_owned),
            file_name: Some(format!("{}.{ending}", name.to_string_lossy())),
            ..FileDialogOptions::default()
        };
        tx.save_file(options, move |app: &mut App, answer, _| match answer {
            Ok(Some(path)) => match write_file(&path, &bytes) {
                Ok(()) => app.catch_up(),
                Err(why) => app.art.note = Some(format!("can't export it: {why}")),
            },
            Ok(None) => {}
            Err(why) => app.art.note = Some(format!("can't open the file dialog: {why}")),
        });
    }
}
