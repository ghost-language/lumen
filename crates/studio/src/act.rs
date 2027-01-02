//! Everything that can be done to the sprite that is open. It is a part of the list of commands,
//! and the keys, the menus and the tooltips are made from it as well.

use rune::{Chord, Icon, Key, KeyEvent, Tx};
use studio_core::Panel;
use studio_core::sprite::{
    Adjust, Animation, Begin, Brush, Join, Outline, Picked, Place, Tip, Tool, Way, palette,
};

use crate::app::App;
use crate::art::{Art, Asking, Editor};
use crate::icons;
use crate::lettering;

/// Something that can be done to a sprite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Undo,
    Redo,
    Cut,
    Copy,
    CopyAll,
    Paste,
    Delete,
    ChooseAll,
    ChooseNone,
    ChooseAgain,
    Invert,
    Grow,
    Shrink,
    Border,
    FlipAcross,
    FlipDown,
    TurnRight,
    TurnLeft,
    ToBrush,
    SwapColors,
    Replace,
    Adjust,
    Outline,
    NewLayer,
    NewGroup,
    RenameLayer,
    CopyLayer,
    LayerByCopy,
    LayerByCut,
    MergeDown,
    DeleteLayer,
    HideLayer,
    NewFrame,
    EmptyFrame,
    LinkedFrame,
    DeleteFrame,
    Reverse,
    Link,
    Unlink,
    Animation,
    Play,
    NextFrame,
    LastFrame,
    ToStart,
    ToEnd,
    ToFrame,
    Onion,
    Preview,
    Timeline,
    Grid,
    Mirror,
    MirrorDown,
    Tiles,
    InTile,
    Reference,
    Size,
    Scale,
    Crop,
    Trim,
    Turn,
    Flip,
    Split,
    Colors,
    ExportSheet,
    ExportGif,
}

/// The keys that do something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keys {
    on: On,
    is_cmd: bool,
    is_shift: bool,
    is_alt: bool,
    /// Control on a Mac. Elsewhere it is the same as `is_cmd`.
    is_ctrl: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum On {
    Char(char),
    Function(u8),
    Named(&'static str),
}

impl Keys {
    const fn new(on: On) -> Keys {
        Keys { on, is_cmd: false, is_shift: false, is_alt: false, is_ctrl: false }
    }

    /// Whether these are the keys that were pressed. `base` is what the key types by itself.
    pub fn are(self, event: &KeyEvent, base: Option<char>) -> bool {
        let mods = event.mods;
        let is_command = matches!(event.key, Key::Command(_)) || mods.cmd;
        if self.is_ctrl {
            let On::Char(it) = self.on else { return false };
            return Chord::parse(&format!("ctrl+{it}")).is_ok_and(|it| it.matches(event));
        }
        if is_command != self.is_cmd || mods.alt != self.is_alt {
            return false;
        }
        // Control on a Mac: ⌃G isn't the key of the tool that G takes.
        if mods.ctrl && !is_command {
            return false;
        }
        match (self.on, &event.key) {
            (On::Char(it), Key::Command(typed)) => *typed == it && mods.shift == self.is_shift,
            (On::Char(it), Key::Text(typed)) => {
                let typed = typed.to_lowercase();
                let is_typed = typed.chars().eq([it]) || self.is_alt && base == Some(it);
                // A sign such as `<` is not the same with Shift, and needs no other say in it.
                is_typed && (mods.shift == self.is_shift || !it.is_alphabetic())
            }
            (On::Function(it), Key::Function(typed)) => *typed == it,
            (On::Named(it), key) => {
                let is_it = match key {
                    Key::Enter => it == "Enter",
                    Key::Home => it == "Home",
                    Key::End => it == "End",
                    Key::Up => it == "Up",
                    Key::Down => it == "Down",
                    Key::Delete | Key::Backspace => it == "Delete",
                    Key::Text(typed) => it == "Space" && typed == " ",
                    _ => false,
                };
                is_it && mods.shift == self.is_shift && !mods.ctrl
            }
            _ => false,
        }
    }

    /// How they are written.
    pub fn written(self) -> String {
        let is_mac = cfg!(target_os = "macos");
        let mut all = String::new();
        let mut add = |is: bool, mac: &str, other: &str| {
            if is {
                all += if is_mac { mac } else { other };
            }
        };
        if is_mac {
            add(self.is_ctrl, "⌃", "");
            add(self.is_alt, "⌥", "");
            add(self.is_shift, "⇧", "");
            add(self.is_cmd, "⌘", "");
        } else {
            add(self.is_cmd || self.is_ctrl, "", "Ctrl ");
            add(self.is_alt, "", "Alt ");
            add(self.is_shift, "", "Shift ");
        }
        match self.on {
            On::Char(it) => all.push(it.to_ascii_uppercase()),
            On::Function(it) => all += &format!("F{it}"),
            On::Named("Delete") if is_mac => all.push('⌫'),
            On::Named("Up") => all.push('↑'),
            On::Named("Down") => all.push('↓'),
            On::Named(it) => all += it,
        }
        all
    }
}

pub const fn key(it: char) -> Option<Keys> {
    Some(Keys::new(On::Char(it)))
}

pub const fn shift(it: char) -> Option<Keys> {
    Some(Keys { is_shift: true, ..Keys::new(On::Char(it)) })
}

pub const fn cmd(it: char) -> Option<Keys> {
    Some(Keys { is_cmd: true, ..Keys::new(On::Char(it)) })
}

pub const fn cmd_shift(it: char) -> Option<Keys> {
    Some(Keys { is_cmd: true, is_shift: true, ..Keys::new(On::Char(it)) })
}

const fn alt(it: char) -> Option<Keys> {
    Some(Keys { is_alt: true, ..Keys::new(On::Char(it)) })
}

/// With Control on a Mac too, for what has the same key in a program, such as going to a line.
const fn ctrl(it: char) -> Option<Keys> {
    Some(Keys { is_ctrl: true, ..Keys::new(On::Char(it)) })
}

const fn function(it: u8) -> Option<Keys> {
    Some(Keys::new(On::Function(it)))
}

pub const fn named(it: &'static str) -> Option<Keys> {
    Some(Keys::new(On::Named(it)))
}

/// With the command key and Option or Alt.
pub const fn cmd_alt(it: char) -> Option<Keys> {
    Some(Keys { is_cmd: true, is_alt: true, ..Keys::new(On::Char(it)) })
}

pub const fn alt_named(it: &'static str) -> Option<Keys> {
    Some(Keys { is_alt: true, ..Keys::new(On::Named(it)) })
}

pub const fn cmd_named(it: &'static str) -> Option<Keys> {
    Some(Keys { is_cmd: true, ..Keys::new(On::Named(it)) })
}

/// What is known of one of them.
type Row = (Act, &'static str, &'static Icon, Option<Keys>);

/// Every one, in the order they are listed.
pub const ALL: &[Row] = &[
    (Act::Undo, "Undo", &icons::UNDO, cmd('z')),
    (Act::Redo, "Redo", &icons::REDO, cmd_shift('z')),
    (Act::Cut, "Cut", &icons::CUT, cmd('x')),
    (Act::Copy, "Copy", &icons::COPY, cmd('c')),
    (Act::CopyAll, "Copy Merged", &icons::ALL_LAYERS, cmd_shift('c')),
    (Act::Paste, "Paste", &icons::PASTE, cmd('v')),
    (Act::Delete, "Delete", &icons::DELETE, named("Delete")),
    (Act::ChooseAll, "Select All", &icons::SELECT, cmd('a')),
    (Act::ChooseNone, "Deselect", &icons::CLOSE, cmd('d')),
    (Act::ChooseAgain, "Reselect", &icons::AGAIN, cmd_shift('d')),
    (Act::Invert, "Invert Selection", &icons::CONTRAST, cmd_shift('i')),
    (Act::Grow, "Expand Selection", &icons::PLUS, None),
    (Act::Shrink, "Contract Selection", &icons::MINUS, None),
    (Act::Border, "Select Border", &icons::SELECT_ONE, None),
    (Act::FlipAcross, "Flip Horizontal", &icons::FLIP_ACROSS, shift('h')),
    (Act::FlipDown, "Flip Vertical", &icons::FLIP_DOWN, shift('v')),
    (Act::TurnRight, "Rotate 90° Clockwise", &icons::ROTATE, None),
    (Act::TurnLeft, "Rotate 90° Counterclockwise", &icons::ROTATE_LEFT, None),
    (Act::ToBrush, "New Brush from Selection", &icons::BRUSH, shift('b')),
    (Act::SwapColors, "Swap Colors", &icons::SWAP, key('x')),
    (Act::Replace, "Replace Color…", &icons::PICKER, shift('r')),
    (Act::Adjust, "Adjust Colors…", &icons::GENERAL, cmd('u')),
    (Act::Outline, "Outline…", &icons::BOTH, shift('o')),
    (Act::NewLayer, "New Layer", &icons::PLUS, shift('n')),
    (Act::NewGroup, "New Group", &icons::ADD_FOLDER, None),
    (Act::RenameLayer, "Rename Layer", &icons::PENCIL, None),
    (Act::CopyLayer, "Duplicate Layer", &icons::COPY_LAYER, None),
    (Act::LayerByCopy, "New Layer via Copy", &icons::ONION, None),
    (Act::LayerByCut, "New Layer via Cut", &icons::CUT, None),
    (Act::MergeDown, "Merge Down", &icons::MERGE, None),
    (Act::DeleteLayer, "Delete Layer", &icons::DELETE, None),
    (Act::HideLayer, "Show or Hide Layer", &icons::EYE_OFF, shift('x')),
    (Act::NewFrame, "New Frame", &icons::PLUS, alt('n')),
    (Act::EmptyFrame, "New Empty Frame", &icons::SELECT, alt('b')),
    (Act::LinkedFrame, "New Linked Frame", &icons::CEL_LINK, alt('m')),
    (Act::DeleteFrame, "Delete Frames", &icons::DELETE, alt('c')),
    (Act::Reverse, "Reverse Frames", &icons::SWAP, None),
    (Act::Link, "Link Cels", &icons::CEL_LINK, None),
    (Act::Unlink, "Unlink Cel", &icons::UNLINK, None),
    (Act::Animation, "New Animation from Frames", &icons::TAG, function(2)),
    (Act::Play, "Play or Stop Animation", &icons::PLAY, named("Enter")),
    (Act::NextFrame, "Next Frame", &icons::STEP_ON, key('.')),
    (Act::LastFrame, "Previous Frame", &icons::STEP_BACK, key(',')),
    (Act::ToStart, "First Frame", &icons::FIRST, named("Home")),
    (Act::ToEnd, "Last Frame", &icons::LAST, named("End")),
    (Act::ToFrame, "Go to Frame…", &icons::ENTER, ctrl('g')),
    (Act::Onion, "Onion Skin", &icons::ONION, function(3)),
    (Act::Preview, "Show or Hide Preview", &icons::PREVIEW, function(7)),
    (Act::Timeline, "Show or Hide Timeline", &icons::SIDE_BOTTOM, cmd_shift('j')),
    (Act::Grid, "Show or Hide Pixel Grid", &icons::GRID, cmd('\'')),
    (Act::Mirror, "Horizontal Symmetry", &icons::MIRROR, shift('m')),
    (Act::MirrorDown, "Vertical Symmetry", &icons::MIRROR_DOWN, None),
    (Act::Tiles, "Tiled Mode", &icons::TILES, shift('t')),
    (Act::InTile, "Lock to Tile", &icons::IN_TILE, shift('i')),
    (Act::Reference, "Reference Image…", &icons::PICTURE, None),
    (Act::Size, "Canvas Size…", &icons::CROP, key('c')),
    (Act::Scale, "Sprite Size…", &icons::FIT, None),
    (Act::Crop, "Crop to Selection", &icons::CROP, None),
    (Act::Trim, "Trim Sprite", &icons::CUT, None),
    (Act::Turn, "Rotate Sprite", &icons::ROTATE, None),
    (Act::Flip, "Flip Sprite", &icons::FLIP_ACROSS, None),
    (Act::Split, "Import Sprite Sheet…", &icons::ANIMATION, None),
    (Act::Colors, "New Palette from Sprite", &icons::COLORS, None),
    (Act::ExportSheet, "Export Sprite Sheet…", &icons::PICTURE, None),
    (Act::ExportGif, "Export GIF…", &icons::ANIMATION, None),
];

/// What the tools are called, and their keys.
pub const TOOLS: &[(Tool, &str, &Icon, Option<Keys>)] = &[
    (Tool::Select, "Rectangular Marquee", &icons::SELECT, key('m')),
    (Tool::SelectEllipse, "Elliptical Marquee", &icons::SELECT_CIRCLE, shift('s')),
    (Tool::Lasso, "Lasso", &icons::LASSO, key('q')),
    (Tool::SelectPolygon, "Polygonal Lasso", &icons::SELECT_POLYGON, shift('q')),
    (Tool::Wand, "Magic Wand", &icons::WAND, key('w')),
    (Tool::Move, "Move", &icons::MOVE, key('v')),
    (Tool::Pencil, "Pencil", &icons::PENCIL, key('b')),
    (Tool::Spray, "Spray", &icons::SPRAY, key('s')),
    (Tool::Eraser, "Eraser", &icons::CLEAR, key('e')),
    (Tool::Picker, "Eyedropper", &icons::PICKER, key('i')),
    (Tool::Fill, "Fill", &icons::BUCKET, key('g')),
    (Tool::Gradient, "Gradient", &icons::GRADIENT, shift('g')),
    (Tool::Line, "Line", &icons::LINE, key('l')),
    (Tool::Curve, "Curve", &icons::CURVE, shift('l')),
    (Tool::Rectangle, "Rectangle", &icons::RECTANGLE, key('u')),
    (Tool::Ellipse, "Ellipse", &icons::CIRCLE, shift('u')),
    (Tool::Contour, "Contour", &icons::CONTOUR, key('d')),
    (Tool::Polygon, "Polygon", &icons::POLYGON, shift('d')),
    (Tool::Text, "Text", &icons::FONT, key('t')),
    (Tool::Slice, "Slice", &icons::SLICE, shift('c')),
    (Tool::Blur, "Blur", &icons::BLUR, key('r')),
    (Tool::Jumble, "Jumble", &icons::JUMBLE, key('j')),
    (Tool::Hand, "Hand", &icons::HAND, key('h')),
    (Tool::Zoom, "Zoom", &icons::ZOOM, key('z')),
];

/// What a tool is called, its picture and its keys.
pub fn about(tool: Tool) -> (&'static str, &'static Icon, Option<Keys>) {
    let found = TOOLS.iter().find(|it| it.0 == tool).unwrap_or(&TOOLS[0]);
    (found.1, found.2, found.3)
}

/// The tool that a key takes.
pub fn tool_of(event: &KeyEvent, base: Option<char>) -> Option<Tool> {
    TOOLS.iter().find(|it| it.3.is_some_and(|keys| keys.are(event, base))).map(|it| it.0)
}

impl Act {
    fn row(self) -> &'static Row {
        ALL.iter().find(|it| it.0 == self).unwrap_or(&ALL[0])
    }

    /// What it is called in a list of all: whatever it would do now.
    pub fn title(self) -> &'static str {
        self.row().1
    }

    /// What it would do now.
    pub fn name(self, app: &App) -> &'static str {
        let either = |is: bool, one, other| if is { one } else { other };
        match (self, app.sprite()) {
            (Act::Preview, _) => {
                either(app.is_in_sight(Panel::Preview), "Hide Preview", "Show Preview")
            }
            (Act::Timeline, _) => {
                either(app.art.is_timeline_open, "Hide Timeline", "Show Timeline")
            }
            (Act::Grid, _) => either(app.art.has_grid, "Hide Pixel Grid", "Show Pixel Grid"),
            (Act::HideLayer, Some(editor)) => {
                let layer = editor.sprite().layers.get(editor.document.layer());
                either(layer.is_some_and(|it| it.is_visible), "Hide Layer", "Show Layer")
            }
            (Act::Play, Some(editor)) => {
                either(editor.play.is_some(), "Stop Animation", "Play Animation")
            }
            _ => self.title(),
        }
    }

    /// Whether it is on, if it is something that stays on.
    pub fn is_on(self, app: &App) -> Option<bool> {
        let again = &app.art.tools.again;
        Some(match self {
            Act::Onion => app.art.onion.is_some(),
            Act::InTile => app.art.tools.is_in_tile,
            Act::Mirror => again.across.is_some(),
            Act::MirrorDown => again.down.is_some(),
            Act::Tiles => again.tiles_across,
            _ => return None,
        })
    }

    pub fn icon(self) -> &'static Icon {
        self.row().2
    }

    pub fn keys(self) -> Option<String> {
        self.row().3.map(Keys::written)
    }

    /// The one that a key does.
    pub fn of(event: &KeyEvent, base: Option<char>) -> Option<Act> {
        ALL.iter().find(|it| it.3.is_some_and(|keys| keys.are(event, base))).map(|it| it.0)
    }

    /// Whether it does anything now.
    pub fn can(self, app: &App) -> bool {
        let Some(editor) = app.sprite() else { return false };
        let (document, sprite) = (&editor.document, editor.sprite());
        let has_choice = document.chosen().is_some();
        let has_frames = sprite.frames.len() > 1;
        match self {
            Act::Undo => document.can_undo().is_some(),
            Act::Redo => document.can_redo().is_some(),
            Act::Paste => app.art.clip.is_some(),
            Act::ChooseNone
            | Act::Grow
            | Act::Shrink
            | Act::Border
            | Act::ToBrush
            | Act::Crop
            | Act::LayerByCopy
            | Act::LayerByCut => has_choice,
            Act::DeleteFrame
            | Act::Play
            | Act::NextFrame
            | Act::LastFrame
            | Act::ToStart
            | Act::ToEnd
            | Act::ToFrame => has_frames,
            Act::Reverse | Act::Link => document.frames().len() > 1,
            Act::Unlink => sprite.is_shared(document.layer(), document.frame()),
            Act::MergeDown => document.layer() > 0,
            // A tileset has one picture, and no frames.
            Act::NewFrame | Act::EmptyFrame | Act::LinkedFrame | Act::Split | Act::Animation => {
                editor.sheet.is_none()
            }
            Act::DeleteLayer => sprite.layers.len() > 1,
            Act::InTile => editor.sheet.is_some(),
            _ => true,
        }
    }

    /// Does it, if it can be done now.
    pub fn run(self, app: &mut App, tx: &mut Tx) {
        if !self.can(app) {
            return;
        }
        match self {
            Act::ExportSheet => return app.export_sheet(tx),
            Act::ExportGif => return app.export_gif(tx),
            Act::Preview => return app.show_or_hide(Panel::Preview),
            Act::Reference => return app.ask_reference(tx),
            Act::RenameLayer => {
                let layer = app.sprite().map(|it| &it.sprite().layers[it.document.layer()]);
                let Some((key, name)) = layer.map(|it| (layer_field(it.id), it.name.clone()))
                else {
                    return;
                };
                app.art.begin_typing(&key, &name);
                return tx.focus_when_shown("layer-field", true);
            }
            _ => {}
        }
        if matches!(self, Act::Undo | Act::Redo) {
            app.go_with_tiles(self == Act::Undo);
        }
        app.change_sprite(|editor, art| {
            (art.note, art.said) = (None, None);
            if self != Act::ToFrame {
                art.going = None;
            }
            // What was asked before is not answered by doing something else.
            let is_step = matches!(self, Act::Undo | Act::Redo);
            if is_step && art.asking == Some(Asking::Reference) {
                // What is set there is done already, and can be undone from there.
            } else if art.asking.take().is_some() {
                editor.document.cancel();
            }
            if let Err(why) = self.act(editor, art) {
                art.note = Some(why);
            }
        });
        if self == Act::ToFrame {
            app.ask_for_frame(tx);
        }
    }

    fn act(self, editor: &mut Editor, art: &mut Art) -> Result<(), String> {
        let document = &mut editor.document;
        let area = document.sprite().area();
        let turned = |by: f32| move |place: Place| Place { angle: place.angle + by, ..place };
        match self {
            Act::Undo => document.undo(),
            Act::Redo => document.redo(),
            Act::Cut => {
                art.clip = document.copy(false).or(art.clip.take());
                document.cut()?;
            }
            Act::Copy => art.clip = document.copy(false).or(art.clip.take()),
            Act::CopyAll => art.clip = document.copy(true).or(art.clip.take()),
            Act::Paste => {
                if let Some(clip) = art.clip.clone() {
                    document.paste(&clip)?;
                    if !art.tools.tool.selects() {
                        art.take(Tool::Move);
                    }
                }
            }
            Act::Delete => {
                if art.tools.tool != Tool::Slice || !document.delete_slice() {
                    document.delete()?;
                }
            }
            Act::ChooseAll => document.choose_all(),
            Act::ChooseNone => document.choose(None),
            Act::ChooseAgain => document.choose_again(),
            Act::Invert => document.invert(),
            Act::Grow => document.grow(1),
            Act::Shrink => document.grow(-1),
            Act::Border => {
                let border = document.chosen().map(|it| it.border(1));
                document.choose(border);
            }
            Act::FlipAcross => document.transform("Flip", art.tools.is_smooth, |it| Place {
                size: [-it.size[0], it.size[1]],
                ..it
            })?,
            Act::FlipDown => document.transform("Flip", art.tools.is_smooth, |it| Place {
                size: [it.size[0], -it.size[1]],
                ..it
            })?,
            Act::TurnRight => document.transform("Rotate", art.tools.is_smooth, turned(90.0))?,
            Act::TurnLeft => document.transform("Rotate", art.tools.is_smooth, turned(-90.0))?,
            Act::ToBrush => {
                if let Some(brush) = document.brush() {
                    art.tools.brush = brush;
                    document.choose(None);
                    art.take(Tool::Pencil);
                }
            }
            Act::SwapColors => art.swap_colors(),
            Act::Replace => {
                art.asking = Some(Asking::Replace([art.tools.front, art.tools.back], 0));
            }
            Act::Adjust => art.asking = Some(Asking::Adjust(Adjust::default())),
            Act::Outline => {
                let color = art.tools.front;
                art.asking =
                    Some(Asking::Outline(Outline { color, is_inside: false, is_square: false }));
            }
            Act::NewLayer => document.add_layer(false),
            Act::NewGroup => document.add_layer(true),
            Act::CopyLayer => document.copy_layer(),
            Act::LayerByCopy => document.choose_to_layer(true)?,
            Act::LayerByCut => document.choose_to_layer(false)?,
            Act::MergeDown => document.merge_down()?,
            Act::DeleteLayer => document.remove_layer(document.layer())?,
            Act::HideLayer => {
                let at = document.layer();
                let is_seen = document.sprite().layers[at].is_visible;
                document.edit(seen(!is_seen), |sprite| {
                    sprite.layers[at].is_visible = !sprite.layers[at].is_visible;
                });
            }
            Act::NewFrame => document.add_frame(Begin::Copy),
            Act::EmptyFrame => document.add_frame(Begin::Empty),
            Act::LinkedFrame => document.add_frame(Begin::Link),
            Act::DeleteFrame => document.remove_frames(),
            Act::Reverse => {
                let frames = document.frames();
                document.edit("Reverse", |sprite| sprite.reverse_frames(frames));
            }
            Act::Link => {
                let (frames, layers) = (document.frames(), layers_of(editor));
                editor.document.edit("Link", |sprite| {
                    layers.into_iter().for_each(|at| sprite.link(at, frames.clone()));
                });
            }
            Act::Unlink => {
                let (layer, frame) = (document.layer(), document.frame());
                document.edit("Unlink", |sprite| sprite.unlink(layer, frame));
            }
            Act::Animation => {
                let frames = document.frames();
                let count = document.sprite().animations.len();
                let color = Animation::COLORS[count % Animation::COLORS.len()];
                let has =
                    |name: &str| document.sprite().animations.iter().any(|it| it.name == name);
                let name = (1..).map(|at| format!("animation{at}")).find(|it| !has(it));
                document.edit("New Animation", |sprite| {
                    sprite.animations.push(Animation {
                        name: name.unwrap_or_default(),
                        from: frames.start,
                        to: frames.end - 1,
                        way: Way::Forward,
                        color,
                    });
                });
                art.ask_animation(document.sprite(), count);
                art.is_timeline_open = true;
            }
            Act::Play => editor.play_or_stop(),
            Act::NextFrame => document.step(true),
            Act::LastFrame => document.step(false),
            Act::ToStart => document.go_to_frame(0),
            Act::ToEnd => document.go_to_frame(document.sprite().frames.len() - 1),
            Act::Onion => art.onion = if art.onion.is_some() { None } else { Some([1, 1]) },
            Act::InTile => art.tools.is_in_tile = !art.tools.is_in_tile,
            Act::Timeline => art.is_timeline_open = !art.is_timeline_open,
            Act::Grid => art.has_grid = !art.has_grid,
            Act::Mirror => {
                let again = &mut art.tools.again;
                again.across = if again.across.is_some() { None } else { Some(area.w - 1) };
            }
            Act::MirrorDown => {
                let again = &mut art.tools.again;
                again.down = if again.down.is_some() { None } else { Some(area.h - 1) };
            }
            Act::Tiles => {
                let is_on = !art.tools.again.tiles_across;
                (art.tools.again.tiles_across, art.tools.again.tiles_down) = (is_on, is_on);
            }
            Act::Size => art.asking = Some(Asking::Size([area.w, area.h], [1, 1])),
            Act::Scale => art.asking = Some(Asking::Scale([area.w, area.h])),
            Act::Split => {
                let side = area.w.min(area.h);
                art.asking = Some(Asking::Split([side, side]));
            }
            Act::Crop => {
                if let Some(area) = document.chosen().map(|it| it.area()) {
                    document.crop(area);
                }
            }
            Act::Trim => {
                let bounds = document.sprite().bounds();
                if !bounds.is_empty() {
                    document.edit("Trim", |sprite| sprite.crop(bounds));
                }
            }
            Act::Turn => _ = document.edit("Rotate Sprite", |sprite| sprite.turn()),
            Act::Flip => _ = document.edit("Flip Sprite", |sprite| sprite.flip(true)),
            Act::Colors => {
                let colors = palette::of_image(&document.sprite().sheet());
                if colors.len() > palette::MOST_COLORS {
                    return Err(format!(
                        "can't create a palette: the sprite has {} colors, and the most is {}",
                        colors.len(),
                        palette::MOST_COLORS
                    ));
                }
                document.edit("New Palette", |sprite| sprite.palette = colors);
            }
            Act::ExportSheet
            | Act::ExportGif
            | Act::Preview
            | Act::Reference
            | Act::ToFrame
            | Act::RenameLayer => {}
        }
        Ok(())
    }
}

/// The key that is held to choose in another way than the button says that is chosen.
pub fn held(join: Join) -> Option<&'static str> {
    let is_mac = cfg!(target_os = "macos");
    match join {
        Join::Add => Some(if is_mac { "⇧" } else { "Shift" }),
        Join::Take => Some(if is_mac { "⌥" } else { "Alt" }),
        Join::Replace | Join::Both => None,
    }
}

/// What the name of a layer is known by while it is typed in the list of them.
pub fn layer_field(id: u32) -> String {
    format!("layer {id}")
}

/// What it is called that a layer comes to be seen, or no longer is.
pub fn seen(is_seen: bool) -> &'static str {
    if is_seen { "Show Layer" } else { "Hide Layer" }
}

/// The layers that something is done to: those that are picked, or the one that is seen.
fn layers_of(editor: &Editor) -> Vec<usize> {
    let sprite = editor.sprite();
    match editor.document.picked() {
        Some(Picked { layers, .. }) => layers.iter().filter_map(|id| sprite.place(*id)).collect(),
        None => vec![editor.document.layer()],
    }
}

/// The keys that work on a sprite and aren't in the list: the arrows, Escape, the size of the
/// brush, and what ends a shape.
pub fn on_key(app: &mut App, event: &KeyEvent, tx: &mut Tx) -> bool {
    let base = tx.key_base();
    let is_plain = !event.mods.cmd && !event.mods.alt && !event.mods.ctrl;
    match &event.key {
        Key::Text(it) if is_plain && (it == "[" || it == "]") => {
            let by = if it == "]" { 1 } else { -1 };
            let brush = app.art.tools.held_mut();
            brush.size = (brush.size + by).clamp(1, studio_core::sprite::MOST_SIZE);
            return true;
        }
        Key::Escape => return app.change_sprite(escape).unwrap_or(false),
        Key::Enter if is_plain => {
            let is_done = app.change_sprite(|editor, art| {
                if art.asking.is_some() {
                    answer(editor, art);
                } else if editor.document.is_waiting() {
                    editor.document.finish_with(Some(&art.tools));
                } else if editor.document.is_lifted() {
                    editor.document.settle();
                } else {
                    return false;
                }
                true
            });
            if is_done == Some(true) {
                return true;
            }
        }
        Key::Left | Key::Right | Key::Up | Key::Down if is_plain => {
            let far = if event.mods.shift { 8 } else { 1 };
            let by = match event.key {
                Key::Left => [-far, 0],
                Key::Right => [far, 0],
                Key::Up => [0, -far],
                _ => [0, far],
            };
            return app.change_sprite(|editor, art| arrow(editor, art, by)).unwrap_or(false);
        }
        _ => {}
    }
    // The keys of a tool that is taken already do more with it.
    if let Some(tool) = tool_of(event, base) {
        let tools = &mut app.art.tools;
        if tools.tool == tool && matches!(tool, Tool::Rectangle | Tool::Ellipse) {
            tools.is_filled = !tools.is_filled;
        }
        app.change_sprite(|editor, art| {
            editor.document.finish_with(Some(&art.tools));
            art.take(tool);
        });
        return true;
    }
    match Act::of(event, base) {
        Some(act) => {
            act.run(app, tx);
            true
        }
        None => false,
    }
}

/// Goes back by one: what is open closes, and what has begun is taken back.
fn escape(editor: &mut Editor, art: &mut Art) -> bool {
    let document = &mut editor.document;
    if art.popup.take().is_some() || art.typing.take().is_some() {
        return true;
    }
    if art.asking.take().is_some() || document.is_busy() {
        document.cancel();
    } else if editor.play.is_some() {
        editor.play_or_stop();
    } else if document.is_lifted() {
        document.settle();
    } else if document.picked().is_some() {
        document.pick(None);
    } else if document.chosen().is_some() {
        document.choose(None);
    } else {
        return art.note.take().is_some();
    }
    true
}

fn arrow(editor: &mut Editor, art: &mut Art, by: [i32; 2]) -> bool {
    let document = &mut editor.document;
    let moves = document.chosen().is_some() || art.tools.tool == Tool::Move;
    if moves {
        art.note = document.nudge(by).err();
    } else if by[0] != 0 {
        document.step(by[0] > 0);
    } else {
        let (at, sprite) = (document.layer(), document.sprite());
        let shown = |at: &usize| sprite.is_listed(*at);
        let next = if by[1] < 0 {
            (at + 1..sprite.layers.len()).find(shown)
        } else {
            (0..at).rev().find(shown)
        };
        if let Some(at) = next {
            document.go_to_layer(at);
        }
    }
    true
}

/// Shows what is asked, on the sprite itself.
pub fn try_out(editor: &mut Editor, art: &Art) {
    let document = &mut editor.document;
    match art.asking {
        Some(Asking::Text(it)) => {
            let (layer, frame) = (document.layer(), document.frame());
            let clip = lettering::written(&art.letters.text, it, &art.fonts, art.tools.front);
            document.try_edit(|sprite, _, _| {
                let is_free = sprite.is_free(layer) && !sprite.layers[layer].is_group;
                if let Some(clip) = clip.filter(|_| is_free) {
                    let cel = sprite.cel(layer, frame).map(|it| &**it);
                    let cel = lettering::over(cel, &clip, sprite.area());
                    sprite.put(layer, frame, cel);
                }
            });
        }
        Some(Asking::Adjust(adjust)) => document.try_out(&|_, was| adjust.apply(was)),
        Some(Asking::Outline(outline)) => document.try_edit(|sprite, places, _| {
            places.iter().for_each(|(layer, frame)| outline.draw(sprite, *layer, *frame));
        }),
        Some(Asking::Replace([from, to], far)) => {
            document.try_out(&|_, was| studio_core::sprite::replaced(was, from, to, far));
        }
        _ => {}
    }
}

/// Does what was asked.
pub fn answer(editor: &mut Editor, art: &mut Art) {
    try_out(editor, art);
    let document = &mut editor.document;
    match art.asking.take() {
        Some(Asking::Adjust(_)) => document.keep("Adjust Colors"),
        Some(Asking::Outline(_)) => document.keep("Outline"),
        Some(Asking::Replace(..)) => document.keep("Replace Color"),
        Some(Asking::Size([w, h], [across, down])) => {
            let area = document.sprite().area();
            // A third of what is added or taken goes to each side that the content isn't at.
            let from = |more: i32, side: i32| -more * side / 2;
            let area = studio_core::sprite::Area::new(
                from(w - area.w, across),
                from(h - area.h, down),
                w,
                h,
            );
            document.edit("Canvas Size", |sprite| sprite.crop(area));
        }
        Some(Asking::Scale([w, h])) => {
            document.edit("Sprite Size", |sprite| sprite.scale(w, h));
        }
        Some(Asking::Split([w, h])) => {
            document.edit("Import Sprite Sheet", |sprite| _ = sprite.split(w, h));
        }
        Some(Asking::Text(it)) => {
            art.lettering = it;
            document.cancel();
            let clip = lettering::written(&art.letters.text, it, &art.fonts, art.tools.front);
            // It is a piece of its own at first, to be moved to where it belongs.
            if let Some(clip) = clip {
                match document.paste(&clip) {
                    Ok(()) => art.take(Tool::Move),
                    Err(why) => art.note = Some(why),
                }
            }
        }
        Some(Asking::Reference) | None => {}
    }
}

/// The names of the usual tips.
pub fn tip_name(brush: &Brush) -> &'static str {
    match brush.tip {
        Tip::Round => "Round",
        Tip::Square => "Square",
        Tip::Line => "Line",
        Tip::Picture(_) => "Image",
    }
}
