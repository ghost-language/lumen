//! Images that somebody edits in another app: they are written to a file for it, and each time that
//! is saved there, it is taken back as one step that can be undone.
//!
//! A PNG of the game is opened itself. What is inside of a file, or a layer, is written to a folder
//! of this app, as the game has no file for it.

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

use rune::{FileDialogOptions, Tx};
use studio_core::sprite::{Cel, Id, Image, png};
use studio_core::{pack, write_file};

use crate::app::App;
use crate::art::Editor;
use crate::files::Content;
use crate::particles::Shows;
use crate::saving::{Work, file_at};
use crate::tiles::OUTSIDE;

/// How often it is looked whether something was saved.
const OFTEN: Duration = Duration::from_millis(700);

/// Which image of a file it is.
#[derive(Clone, Debug, PartialEq)]
enum Part {
    /// A layer in a frame, of a sprite or of the image of a tileset.
    Layer(Id, usize),
    /// The image that particles have inside.
    Inside(String),
}

/// An image that is out.
#[derive(Debug)]
struct Out {
    /// The file of the game that it is of.
    path: String,
    part: Part,
    place: PathBuf,
    /// When it was written last, here or there.
    changed: Option<SystemTime>,
    image: Image,
}

/// All that are out, until another game is opened.
#[derive(Debug, Default)]
pub struct Outside {
    all: Vec<Out>,
    looked: Option<Instant>,
}

fn changed(place: &Path) -> Option<SystemTime> {
    fs::metadata(place).ok()?.modified().ok()
}

/// A layer as large as the canvas, without how much of it is seen.
fn layer_of(editor: &Editor) -> Option<(Id, usize, Image)> {
    let (at, frame, sprite) = (editor.document.layer(), editor.document.frame(), editor.sprite());
    let layer = sprite.layers.get(at).filter(|it| !it.is_group)?;
    let area = sprite.area();
    let image = sprite.cel(at, frame).map_or_else(
        || Image::new(area.w, area.h),
        |it| it.image.part(area.moved([-it.at[0], -it.at[1]])),
    );
    Some((layer.id, frame, image))
}

/// Puts an image back where it was from. Answers whether anything is different.
fn put_back(editor: &mut Editor, id: Id, frame: usize, image: Image) -> Result<bool, String> {
    let sprite = editor.sprite();
    let gone = "The layer that was open in another app is gone.";
    let at = sprite.place(id).filter(|_| frame < sprite.frames.len()).ok_or(gone)?;
    let (size, area) = ([image.width(), image.height()], sprite.area());
    let is_only = sprite.layers.len() == 1 && sprite.frames.len() == 1;
    if size != [area.w, area.h] && !is_only {
        return Err(format!(
            "The image from the other app is {} by {} pixels, and the canvas {} by {}. They have \
             to be the same size.",
            size[0], size[1], area.w, area.h
        ));
    }
    Ok(editor.document.edit(OUTSIDE, |sprite| {
        if size != [area.w, area.h] {
            let name = std::mem::take(&mut sprite.layers[at].name);
            sprite.replace(image);
            sprite.layers[0].name = name;
            return;
        }
        let opacity = sprite.cel(at, frame).map_or(255, |it| it.opacity);
        sprite.put(at, frame, Cel { at: [0, 0], image, opacity });
    }))
}

impl App {
    /// The image that would be edited in another app, with what its file is to be called.
    fn image_for_outside(&self) -> Option<(Part, String, Image)> {
        let opened = self.opened()?;
        let name = opened.file.name();
        let stem = name.rsplit_once('.').map_or(name, |it| it.0);
        let editor = match &opened.content {
            Content::Sprite(editor) => editor,
            Content::Tiles(it) => it.drawing.as_ref()?,
            Content::Particles(it) => {
                let name = it.settings().image.as_ref()?;
                let bytes = pack::get(&it.inside, name)?;
                let image = studio_core::sprite::from_png(bytes).ok()?;
                return Some((Part::Inside(name.clone()), name.clone(), image));
            }
            _ => return None,
        };
        let (id, frame, image) = layer_of(editor)?;
        let sprite = editor.sprite();
        let mut name = stem.to_owned();
        if sprite.layers.len() > 1 {
            name += &format!(" - {}", sprite.layers[editor.document.layer()].name);
        }
        if sprite.frames.len() > 1 {
            name += &format!(" - {}", frame + 1);
        }
        Some((Part::Layer(id, frame), format!("{name}.png"), image))
    }

    /// Whether what is seen is a PNG of the game without changes, which is edited as it is.
    fn is_image_itself(&self) -> bool {
        let is_png = |it: &crate::files::Opened| it.file.is_png() && !self.is_changed();
        self.opened().is_some_and(is_png)
    }

    pub fn can_edit_outside(&self) -> bool {
        self.is_image_itself() || self.image_for_outside().is_some()
    }

    /// Opens the image that is seen in the app that somebody chose for them, or in the one that
    /// the system has.
    pub fn edit_outside(&mut self, tx: &mut Tx) {
        self.follow_outside(true);
        let Some(path) = self.opened().map(|it| it.file.path.clone()) else { return };
        if self.is_image_itself() {
            let place = self.project.as_ref().map(|it| it.folder.join(&path));
            return place.iter().for_each(|it| self.open_in_image_editor(it, tx));
        }
        let Some((part, name, image)) = self.image_for_outside() else { return };
        let Some(folder) = self.place_outside(&path) else { return };
        // A layer can be called anything, and a file can't.
        let is_wrong = |it: char| it.is_control() || r#"/\:*?"<>|"#.contains(it);
        let place = folder.join(name.replace(is_wrong, "-"));
        let written = png(&image).and_then(|it| {
            let made = fs::create_dir_all(&folder).and_then(|()| write_file(&place, &it));
            made.map_err(|why| why.to_string())
        });
        if let Err(why) = written {
            return self.art.note = Some(format!("Can't write the image for another app: {why}."));
        }
        self.outside.all.retain(|it| it.place != place);
        let changed = changed(&place);
        self.outside.all.push(Out { path, part, place: place.clone(), changed, image });
        self.art.note = None;
        self.art.said =
            Some("When you save the image in the other app, it's updated here.".to_owned());
        self.open_in_image_editor(&place, tx);
    }

    /// Where images of a file are while they are out.
    fn place_outside(&self, path: &str) -> Option<PathBuf> {
        let folder = self.settings_file.as_ref()?.parent()?.join("editing");
        Some(folder.join(self.sum_of(path)?))
    }

    fn open_in_image_editor(&mut self, place: &Path, tx: &mut Tx) {
        let Some(editor) = self.settings.image_editor.clone() else {
            return self.open_outside(place, tx);
        };
        let name = editor.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let wrong = move |why| Some(format!("can't open `{name}`: {why}"));
        let (told, asked) = (
            wrong.clone(),
            tx.open_paths_with_then::<App>(&editor, [place], move |app, done, _| {
                app.problem = done.err().and_then(wrong)
            }),
        );
        if let Err(why) = asked {
            self.problem = told(why);
        }
    }

    /// Has the images go with files that were moved.
    pub fn move_outside(&mut self, it: &studio_core::Move) {
        for out in &mut self.outside.all {
            if let Some(now) = it.of(&out.path) {
                out.path = now;
            }
        }
    }

    /// Whether any image is out, so that somebody has to look after it.
    pub fn has_outside(&self) -> bool {
        !self.outside.all.is_empty()
    }

    /// Takes back what was saved in another app. It is looked for every now and then, or `now`.
    pub fn follow_outside(&mut self, now: bool) -> bool {
        let is_due = self.outside.looked.is_none_or(|it| it.elapsed() >= OFTEN);
        if !self.has_outside() || !(is_due || now) {
            return false;
        }
        self.outside.looked = Some(Instant::now());
        let mut is_new = false;
        for mut out in std::mem::take(&mut self.outside.all) {
            let when = changed(&out.place);
            let is_kept = match when.filter(|_| when != out.changed) {
                None => true,
                Some(_) => {
                    // One that is half written is looked at again.
                    let read = fs::read(&out.place).ok();
                    let image = read.and_then(|it| crate::files::decode(&it).ok());
                    let image = image.map(|it| Image::from_bytes(it.width, it.height, &it.pixels));
                    match image {
                        Some(image) if image != out.image => {
                            let taken = self.take_back(&mut out, image, when);
                            is_new |= taken != Some(true);
                            taken.is_some()
                        }
                        Some(_) => {
                            out.changed = when;
                            true
                        }
                        None => true,
                    }
                }
            };
            if is_kept {
                self.outside.all.push(out);
            }
        }
        is_new
    }

    /// Puts an image back into its file, which is opened again if it was closed. Answers whether
    /// that has to wait, or `None` if it has no place any more.
    fn take_back(&mut self, out: &mut Out, image: Image, when: Option<SystemTime>) -> Option<bool> {
        let folder = self.project.as_ref()?.folder.clone();
        if self.tabs.find_mut(&out.path).is_none() {
            let file = file_at(&folder, &out.path);
            file.changed?;
            self.open_file(&file);
        }
        let shown = self.tabs.find_mut(&out.path)?;
        if shown.opened.content.work().is_some_and(Work::is_busy) {
            return Some(true);
        }
        (out.image, out.changed) = (image.clone(), when);
        let taken = match (&mut shown.opened.content, &mut out.part) {
            (Content::Sprite(editor), Part::Layer(id, frame)) => {
                let taken = put_back(editor, *id, *frame, image);
                editor.refresh(&self.art);
                taken
            }
            (Content::Tiles(editor), Part::Layer(id, frame)) => {
                let drawing = editor.drawing.as_mut()?;
                let taken = put_back(drawing, *id, *frame, image);
                drawing.refresh(&self.art);
                if taken == Ok(true) {
                    editor.document.mark(OUTSIDE, |_| {});
                }
                editor.follow();
                taken
            }
            (Content::Particles(editor), Part::Inside(name)) => {
                // They can show another one by now, or none.
                let shown = editor.settings().image.clone()?;
                pack::get(&editor.inside, &shown)?;
                png(&image).map(|bytes| {
                    editor.show_image(Some(Shows::Copy(name.clone(), Rc::new(bytes))));
                    true
                })
            }
            _ => return None,
        };
        let size = match &shown.opened.content {
            Content::Sprite(it) => Some([it.sprite().width, it.sprite().height]),
            Content::Tiles(it) => Some([it.image.width(), it.image.height()]),
            _ => None,
        };
        if let (Some([wide, tall]), Some(camera)) = (size, &mut shown.camera) {
            camera.resize(wide as u32, tall as u32);
        }
        match taken {
            Ok(is_new) => {
                shown.is_kept |= is_new;
                self.art.note = None;
            }
            Err(why) => self.art.note = Some(why),
        }
        self.lend_tiles();
        Some(false)
    }

    /// Asks which app images are edited in.
    pub fn ask_for_image_editor(&mut self, tx: &mut Tx) {
        let programs = match std::env::consts::OS {
            "macos" => "/Applications",
            "windows" => r"C:\Program Files",
            _ => "/usr/bin",
        };
        let options = FileDialogOptions {
            title: "Choose Image Editor".to_owned(),
            directory: Some(PathBuf::from(programs)),
            ..FileDialogOptions::default()
        };
        tx.open_file(options, |app: &mut App, answer, _| match answer {
            Ok(Some(editor)) => app.choose_image_editor(Some(editor)),
            Ok(None) => {}
            Err(why) => app.problem = Some(format!("can't open the file dialog: {why}")),
        });
    }

    /// Takes the app that images are edited in, or the one that the system has for them.
    pub fn choose_image_editor(&mut self, editor: Option<PathBuf>) {
        self.settings.image_editor = editor;
        self.keep_settings();
    }
}
