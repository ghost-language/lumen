//! The sprite that is open, and how somebody has set the tools to draw on it.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use rune::{Drag, Mods, Pixels, PointerPress, TextEdit};
use rune_kit::{Hsv, NumberFieldState};
use studio_core::sprite::{
    Adjust, Clip, Document, Held, Image, Outline, Rgba, Sprite, SpriteFile, Tool, Tools, Touch,
    palette,
};

use crate::camera::Camera;
use crate::lettering::{Font, Lettering};
use crate::saving::{Upkeep, Work};
use crate::sheets::{OnSheet, Taken};

/// What frames before the one that is seen are tinted with, and those after it.
const BEFORE: [u8; 3] = [255, 70, 70];
const AFTER: [u8; 3] = [70, 130, 255];
/// How near a grip has to be to be taken, on the screen.
const REACH: f32 = 7.0;

/// Tools that share a place in the strip. The one that was used last is seen there.
pub const GROUPS: [&[Tool]; 13] = [
    &[Tool::Select, Tool::SelectEllipse, Tool::Lasso, Tool::SelectPolygon, Tool::Wand],
    &[Tool::Move],
    &[Tool::Pencil, Tool::Spray],
    &[Tool::Eraser],
    &[Tool::Picker],
    &[Tool::Fill, Tool::Gradient],
    &[Tool::Line, Tool::Curve],
    &[Tool::Rectangle, Tool::Ellipse],
    &[Tool::Contour, Tool::Polygon],
    &[Tool::Text],
    &[Tool::Blur, Tool::Jumble],
    &[Tool::Slice],
    &[Tool::Hand, Tool::Zoom],
];

/// Something that opens from a button, until something else is pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Popup {
    /// The tools of a group.
    Group(usize),
    Brush,
    Ink,
    Palette,
    Blend,
    Font,
    More,
    /// What is taken out of a table.
    Rows,
    /// What can be done to a cell of a table, at the pointer.
    Cell(PointerPress),
    /// What the block is that somebody writes in.
    Kind,
    /// What can be done to a block, which is known by its number.
    Block(u64),
}

/// What a menu of the timeline is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listed {
    Layer,
    Frame,
    Cel,
}

/// What is asked over the canvas before it is done. It is seen there while it is set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Asking {
    Adjust(Adjust),
    Outline(Outline),
    /// One colour in the place of another, and how far others can be from it.
    Replace([Rgba; 2], u8),
    /// How large the canvas is to be, and where what is on it goes: 0 to 2 for each side.
    Size([i32; 2], [i32; 2]),
    /// How large the sprite is to be drawn.
    Scale([i32; 2]),
    /// How large the frames of a sheet are.
    Split([i32; 2]),
    /// A text, whose words are in `Art::letters`.
    Text(Lettering),
    /// The picture that is drawn after. What is set of it is done at once.
    Reference,
}

/// The number of a frame to go to, while it is typed.
pub struct Going {
    pub typed: TextEdit,
    /// The frame that was seen before, which Escape goes back to.
    pub from: usize,
}

/// How the tools are set. It belongs to the app, and is the same for every sprite.
pub struct Art {
    pub tools: Tools,
    /// The tool of each group that was used last.
    pub last: [Tool; GROUPS.len()],
    pub clip: Option<Clip>,
    /// Why the last thing that was tried on a sprite didn't work.
    pub note: Option<String>,
    /// What went well and is good to know.
    pub said: Option<String>,
    /// How large a new sprite is to be.
    pub new_size: [i32; 2],
    /// How large new tiles are to be, and how many across and down.
    pub new_tiles: [[i32; 2]; 2],
    /// The picture that a new tileset is to begin with, if it isn't a blank one.
    pub taken: Option<Taken>,
    pub popup: Option<Popup>,
    pub asking: Option<Asking>,
    pub going: Option<Going>,
    /// The name or code that is being typed, by its key, and what is typed.
    pub typing: Option<String>,
    pub words: TextEdit,
    /// The text that is written on a sprite, and the fonts that can be used for it.
    pub letters: TextEdit,
    pub fonts: Vec<Font>,
    /// How the last one was written.
    pub lettering: Lettering,
    /// The colour that is drawn with, as it was picked. A grey has no hue, and it would jump.
    pub picked: Hsv,
    /// The colours of the palette that are marked, by their places.
    pub marked: Vec<usize>,
    /// Whether the pointer is over the palette.
    pub is_over_colors: bool,
    /// Whether the pixels have lines between them, once they are large.
    pub has_grid: bool,
    /// How many frames are seen through, before and after.
    pub onion: Option<[usize; 2]>,
    /// Whether the panel with the preview is seen, which is asked before each frame.
    pub is_previewed: bool,
    /// Whether what it shows stands still, at the frame that is drawn on.
    pub is_still: bool,
    pub is_timeline_open: bool,
    /// How tall it is.
    pub timeline: f32,
    /// The animation whose name and way are asked, by its place.
    pub animation: Option<usize>,
    /// The layer whose menu is open, or the cel's, and where that is.
    pub menu: Option<(Listed, PointerPress)>,
    /// What is typed into the fields with numbers.
    pub numbers: HashMap<String, NumberFieldState>,
    /// How far the line around what is chosen has gone.
    pub ants: u8,
    /// How far the corner of the reference image is from the pointer that moves it.
    pub shift: [i32; 2],
    /// Whether Space is held, which moves the sheet or the shape that is drawn.
    pub is_space: bool,
}

impl Default for Art {
    fn default() -> Art {
        let front = [26, 28, 44, 255];
        Art {
            tools: Tools { front, back: [244, 244, 244, 255], ..Tools::default() },
            last: GROUPS.map(|it| it[0]),
            clip: None,
            note: None,
            said: None,
            new_size: [32, 32],
            new_tiles: [[16, 16], [8, 8]],
            taken: None,
            popup: None,
            asking: None,
            going: None,
            typing: None,
            words: TextEdit::new(""),
            letters: TextEdit::new(""),
            fonts: Vec::new(),
            lettering: Lettering::new([0, 0]),
            picked: Hsv::from_srgb8([front[0], front[1], front[2]]),
            marked: Vec::new(),
            is_over_colors: false,
            has_grid: true,
            onion: None,
            is_previewed: false,
            is_still: false,
            is_timeline_open: true,
            timeline: 168.0,
            animation: None,
            menu: None,
            numbers: HashMap::new(),
            ants: 0,
            shift: [0, 0],
            is_space: false,
        }
    }
}

impl Asking {
    /// Whether it is about the colour that is drawn with.
    pub fn has_color(self) -> bool {
        matches!(self, Asking::Outline(_) | Asking::Replace(..) | Asking::Text(_))
    }
}

impl Art {
    /// Takes a tool.
    pub fn take(&mut self, tool: Tool) {
        self.tools.tool = tool;
        self.popup = None;
        (self.note, self.said) = (None, None);
        if let Some(group) = GROUPS.iter().position(|it| it.contains(&tool)) {
            self.last[group] = tool;
        }
    }

    /// Draws with another colour: that of the left button, or of the right one.
    pub fn set_color(&mut self, color: Rgba, is_back: bool) {
        if is_back {
            self.tools.back = color;
            return;
        }
        self.tools.front = color;
        let [r, g, b, _] = color;
        if self.picked.to_srgb8() != [r, g, b] {
            self.picked = Hsv::from_srgb8([r, g, b]);
        }
    }

    /// Lets something be typed, which begins as it is.
    pub fn begin_typing(&mut self, key: &str, words: &str) {
        self.typing = Some(key.to_owned());
        self.words = TextEdit::new(words);
        // What is typed takes the place of it.
        self.words.set_selection(0, words.len());
    }

    /// Asks how an animation is called and played.
    pub fn ask_animation(&mut self, sprite: &Sprite, at: usize) {
        self.animation = Some(at);
        self.typing = None;
        self.words = TextEdit::new(sprite.animations.get(at).map_or("", |it| &it.name));
    }

    pub fn swap_colors(&mut self) {
        let (front, back) = (self.tools.front, self.tools.back);
        self.set_color(back, false);
        self.tools.back = front;
    }
}

/// What goes through frames by itself.
#[derive(Clone, Copy, Debug)]
pub struct Play {
    pub frame: usize,
    is_forward: bool,
    /// Where it began, and where it goes back to.
    pub from: usize,
    until: Instant,
}

impl Play {
    fn new(sprite: &Sprite, frame: usize) -> Play {
        let time = sprite.frames.get(frame).map_or(0, |it| it.time);
        let until = Instant::now() + Duration::from_millis(time.into());
        Play { frame, is_forward: true, from: frame, until }
    }

    /// Goes on if it is time to. Answers how long it is until the next one.
    fn go_on(&mut self, sprite: &Sprite) -> Duration {
        let now = Instant::now();
        // One that was hidden for long doesn't have to go through all that it has missed.
        if now > self.until + Duration::from_secs(1) {
            self.until = now;
        }
        while self.until <= now {
            let frame = self.frame.min(sprite.frames.len() - 1);
            (self.frame, self.is_forward) = sprite.after(frame, self.is_forward);
            self.until += Duration::from_millis(sprite.frames[self.frame].time.max(1).into());
        }
        self.until - now
    }
}

/// A sprite that is open.
pub struct Editor {
    pub document: Document,
    /// What its file has besides the sprite.
    pub file: SpriteFile,
    /// Whether the file is only a picture, which has neither layers nor frames.
    pub is_picture: bool,
    /// What is seen of the frame, row by row.
    bytes: Vec<u8>,
    size: [i32; 2],
    pub pixels: Pixels,
    /// The frames that are seen through, tinted.
    pub onion: Option<Pixels>,
    /// The picture that is drawn after.
    pub reference: Option<(Rc<Image>, Pixels)>,
    onion_of: Option<(u64, usize, [usize; 2])>,
    /// Where the pointer is, on the sprite.
    pub hover: Option<[f32; 2]>,
    /// The first frame and the first row of the timeline that are in sight, and how many are.
    pub sight: [[usize; 2]; 2],
    /// Whether it plays on the canvas.
    pub play: Option<Play>,
    /// What the small window shows, which always plays.
    pub preview: Option<(Play, Pixels)>,
    preview_of: (u64, usize),
    pub upkeep: Upkeep,
    /// Whether a tile that moves is another one than when that was asked last.
    pub has_moved: bool,
    /// What is known of its tiles, if it is a sheet of them.
    pub sheet: Option<OnSheet>,
}

impl Work for Editor {
    fn is_changed(&self) -> bool {
        self.document.is_changed()
    }

    fn revision(&self) -> u64 {
        self.document.revision()
    }

    fn is_busy(&self) -> bool {
        self.document.is_busy()
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        self.file().write()
    }

    fn upkeep(&self) -> &Upkeep {
        &self.upkeep
    }

    fn upkeep_mut(&mut self) -> &mut Upkeep {
        &mut self.upkeep
    }
}

impl Editor {
    /// Opens a picture as a sprite.
    pub fn of_picture(image: Image) -> Editor {
        let mut sprite = Sprite::from_image(image);
        sprite.palette = palette::colors_of(&sprite);
        Editor { is_picture: true, ..Editor::of_file(SpriteFile::new(sprite)) }
    }

    /// Opens a sprite.
    pub fn of_file(file: SpriteFile) -> Editor {
        let document = Document::new(file.sprite.clone());
        let mut editor = Editor {
            document,
            file,
            is_picture: false,
            bytes: Vec::new(),
            size: [0, 0],
            pixels: Pixels::from_rgba(1, 1, vec![0; 4]),
            onion: None,
            reference: None,
            onion_of: None,
            hover: None,
            sight: [[0, 64], [0, 32]],
            play: None,
            preview: None,
            preview_of: (0, 0),
            upkeep: Upkeep::default(),
            has_moved: false,
            sheet: None,
        };
        editor.refresh(&Art::default());
        editor
    }

    pub fn sprite(&self) -> &Sprite {
        self.document.sprite()
    }

    /// The pixel that the pointer is on, if it is on the sprite.
    pub fn pixel(&self) -> Option<[i32; 2]> {
        let at = self.hover?.map(|it| it.floor() as i32);
        self.sprite().area().has(at).then_some(at)
    }

    /// The colours that are in the picture, or in the palette.
    pub fn colors(&self) -> &[Rgba] {
        &self.sprite().palette
    }

    /// Draws again what has changed.
    pub fn refresh(&mut self, art: &Art) {
        let changed = self.document.take_changed();
        let sprite = self.document.sprite();
        let whole = sprite.area();
        let is_new = self.size != [whole.w, whole.h];
        let area = if is_new { whole } else { changed.and(whole) };
        if is_new {
            self.size = [whole.w, whole.h];
            self.bytes = vec![0; (whole.w * whole.h * 4) as usize];
        }
        let frame = self.document.frame();
        if !area.is_empty() {
            let image = sprite.flatten(frame, area);
            let wide = area.w as usize * 4;
            for (row, bytes) in image.bytes().chunks_exact(wide).enumerate() {
                let from = ((area.y + row as i32) * whole.w + area.x) as usize * 4;
                self.bytes[from..from + wide].copy_from_slice(bytes);
            }
            self.pixels = Pixels::from_rgba(whole.w as u32, whole.h as u32, self.bytes.clone());
        }
        self.show_reference();
        self.see_through(art);
        self.show_preview(art);
    }

    fn show_reference(&mut self) {
        let image = self.document.sprite().reference.as_ref().map(|it| &it.image);
        let is_same = match (&self.reference, image) {
            (Some((was, _)), Some(is)) => Rc::ptr_eq(was, is),
            (was, is) => was.is_none() && is.is_none(),
        };
        if !is_same {
            self.reference = image.map(|it| {
                let size = [it.width(), it.height()].map(|it| it as u32);
                (Rc::clone(it), Pixels::from_rgba(size[0], size[1], it.bytes()))
            });
        }
    }

    /// Makes the picture of the frames before and after. While something is drawn they stay.
    fn see_through(&mut self, art: &Art) {
        let sprite = self.document.sprite();
        let frame = self.document.frame();
        let Some(counts) = art.onion.filter(|_| sprite.frames.len() > 1 && self.play.is_none())
        else {
            (self.onion, self.onion_of) = (None, None);
            return;
        };
        let now = (self.document.revision(), frame, counts);
        let is_busy = self.document.is_busy() && self.onion.is_some();
        if self.onion_of == Some(now) || is_busy {
            return;
        }
        self.onion_of = Some(now);
        let area = sprite.area();
        let mut bytes = vec![0_u8; (area.w * area.h * 4) as usize];
        let [before, after] = counts;
        let before = (1..=before).rev().filter_map(|by| Some((frame.checked_sub(by)?, by, BEFORE)));
        let after = (1..=after).rev().map(|by| (frame + by, by, AFTER));
        for (at, far, tint) in before.chain(after) {
            if at >= sprite.frames.len() {
                continue;
            }
            // Those further away are fainter.
            let strength = 120 / far as u16;
            for (pixel, out) in sprite
                .flatten(at, area)
                .bytes()
                .as_chunks::<4>()
                .0
                .iter()
                .zip(bytes.as_chunks_mut::<4>().0)
            {
                if pixel[3] > 0 {
                    for side in 0..3 {
                        out[side] = ((u16::from(pixel[side]) + u16::from(tint[side])) / 2) as u8;
                    }
                    out[3] = (u16::from(pixel[3]) * strength / 255) as u8;
                }
            }
        }
        self.onion = Some(Pixels::from_rgba(area.w as u32, area.h as u32, bytes));
    }

    fn show_preview(&mut self, art: &Art) {
        // The tiles of a sheet are seen there without a picture of their own.
        if !art.is_previewed || self.sheet.is_some() {
            self.preview = None;
            return;
        }
        let sprite = self.document.sprite();
        let play = match &self.preview {
            Some((play, _)) => *play,
            None => Play::new(sprite, self.document.frame()),
        };
        // It stays with the animation that is worked on.
        let frame = self.document.frame();
        let is_elsewhere =
            art.is_still || sprite.animation_at(play.frame) != sprite.animation_at(frame);
        let mut play = if is_elsewhere { Play::new(sprite, frame) } else { play };
        play.frame = play.frame.min(sprite.frames.len() - 1);
        let now = (self.document.revision(), play.frame);
        let pixels = match self.preview.take() {
            Some((_, pixels)) if self.preview_of == now => pixels,
            _ => {
                let area = sprite.area();
                let bytes = sprite.flatten(play.frame, area).bytes();
                Pixels::from_rgba(area.w as u32, area.h as u32, bytes)
            }
        };
        (self.preview, self.preview_of) = (Some((play, pixels)), now);
    }

    /// Begins to play on the canvas, or ends it where it began.
    pub fn play_or_stop(&mut self) {
        match self.play.take() {
            Some(play) => self.document.go_to_frame(play.from),
            None if self.sprite().frames.len() > 1 => {
                self.document.settle();
                self.play = Some(Play::new(self.sprite(), self.document.frame()));
            }
            None => {}
        }
    }

    /// Goes on with what plays and with what is sprayed. Answers when it wants to be asked again.
    pub fn go_on(&mut self, art: &Art) -> Option<Duration> {
        let mut soon: Option<Duration> = None;
        let mut wait = |time: Duration| soon = Some(soon.map_or(time, |it| it.min(time)));
        if let Some(play) = &mut self.play {
            wait(play.go_on(self.document.sprite()));
            self.document.go_to_frame(play.frame);
        }
        if let Some((play, _)) = &mut self.preview
            && self.document.sprite().frames.len() > 1
            && !art.is_still
        {
            wait(play.go_on(self.document.sprite()));
        }
        let wide = self.document.sprite().area().w;
        if let Some(sheet) = self.sheet.as_mut().filter(|_| art.is_previewed) {
            let (is_new, next) = sheet.go_on(wide);
            self.has_moved |= is_new;
            next.into_iter().for_each(&mut wait);
        }
        if self.document.tick(&art.tools) {
            wait(Duration::from_millis(33));
        }
        let is_missing = art.is_previewed && self.preview.is_none() && self.sheet.is_none();
        if soon.is_some() || is_missing {
            self.refresh(art);
        }
        soon
    }

    /// The file as it is to be written.
    pub fn file(&self) -> SpriteFile {
        let mut file = self.file.clone();
        file.sprite = self.sprite().clone();
        file
    }
}

/// Where something is on a sprite that is seen at a place on the canvas.
pub fn on_sprite(camera: &Camera, [x, y]: [f32; 2]) -> [f32; 2] {
    let ([left, top, ..], zoom) = (camera.place(), camera.zoom());
    [(x - left) / zoom, (y - top) / zoom]
}

/// What a drag says to a sprite.
pub fn touch(camera: &Camera, at: [f32; 2], mods: Mods, art: &Art) -> Touch {
    Touch {
        at: on_sprite(camera, at),
        held: Held { shift: mods.shift, alt: mods.alt, cmd: mods.cmd },
        is_moving: art.is_space,
        reach: REACH / camera.zoom(),
        ..Touch::default()
    }
}

/// The same with how hard a pen is pressed.
pub fn touch_of(camera: &Camera, drag: &Drag, mods: Mods, art: &Art) -> Touch {
    Touch {
        pressure: drag.metrics().and_then(|it| it.pressure),
        ..touch(camera, [drag.x, drag.y], mods, art)
    }
}

/// A slime that hops, for pictures of the window.
pub fn sample() -> SpriteFile {
    use studio_core::sprite::{Animation, Area, Begin, Cel, Id, Way, draw};
    const LINE: Rgba = [26, 28, 44, 255];
    const DARK: Rgba = [37, 113, 121, 255];
    const MIDDLE: Rgba = [56, 183, 100, 255];
    const LIGHT: Rgba = [167, 240, 112, 255];
    let mut sprite = Sprite::new(32, 32);
    sprite.layers[0].name = "shadow".to_owned();
    for name in ["body", "shine", "face"] {
        sprite.add_layer(Some(sprite.layers.len() - 1));
        if let Some(layer) = sprite.layers.last_mut() {
            layer.name = name.to_owned();
        }
    }
    sprite.palette = palette::preset(0);
    // How wide and tall it is in each frame, and how far over the ground.
    let hop = [(20, 17, 0), (22, 14, 0), (18, 20, 3), (18, 20, 8), (20, 17, 5), (22, 14, 0)];
    (1..hop.len()).for_each(|at| sprite.add_frame(at - 1, Begin::Empty));
    for (frame, (wide, tall, up)) in hop.into_iter().enumerate() {
        let time = if frame == 0 { 240 } else { 90 };
        sprite.frames[frame].time = time;
        let mut put = |layer: usize, pixels: &[([i32; 2], Rgba)]| {
            let mut image = Image::new(32, 32);
            pixels.iter().for_each(|(at, color)| image.set(*at, *color));
            sprite.put(layer, frame, Cel { at: [0, 0], image, opacity: 255 });
        };
        let body = Area::new(16 - wide / 2, 28 - up - tall, wide, tall);
        let ring = draw::ellipse(body);
        let inside = draw::filled(&ring);
        let mut pixels: Vec<([i32; 2], Rgba)> = Vec::new();
        for [x, y] in inside {
            let (down, across) = ((y - body.y) * 100 / tall, (x - body.x) * 100 / wide);
            let color = match down + across / 3 {
                it if it > 92 => DARK,
                it if it < 34 => LIGHT,
                _ => MIDDLE,
            };
            pixels.push(([x, y], color));
        }
        pixels.extend(ring.into_iter().map(|at| (at, LINE)));
        put(1, &pixels);
        let shade = Area::new(16 - wide / 2 + up / 3, 27, wide - up * 2 / 3, 3);
        let shade = draw::filled(&draw::ellipse(shade));
        put(0, &shade.into_iter().map(|at| (at, [26, 28, 44, 90])).collect::<Vec<_>>());
        let (left, top) = (body.x + 4, body.y + 3);
        let shine = [[left, top + 1], [left + 1, top], [left + 2, top], [left, top + 2]];
        put(2, &shine.map(|at| (at, [244, 244, 244, 255])));
        let eyes = body.y + tall / 2;
        let mut face = Vec::new();
        for x in [12, 18] {
            face.extend(
                (0..3).flat_map(|y| [[x, eyes + y], [x + 1, eyes + y]]).map(|at| (at, LINE)),
            );
            face.push(([x, eyes], [244, 244, 244, 255]));
        }
        face.extend([[15, eyes + 4], [16, eyes + 4]].map(|at| (at, LINE)));
        put(3, &face);
    }
    let part = |name: &str, from: Id, to: Id, color: Rgba| Animation {
        name: name.to_owned(),
        from: from as usize,
        to: to as usize,
        way: Way::Forward,
        color,
    };
    sprite.animations =
        vec![part("idle", 0, 1, Animation::COLORS[0]), part("hop", 2, 5, Animation::COLORS[2])];
    SpriteFile::new(sprite)
}
