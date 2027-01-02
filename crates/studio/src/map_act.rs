//! Everything that can be done to the map that is open, or to the tiles of a sheet. It is a part
//! of the list of commands, and the keys, the menus and the tooltips are made from it as well.

use rune::{Icon, Key, KeyEvent, Tx};
use studio_core::map::{self, MapTool, Stamp};
use studio_core::sprite::Join;

use crate::act::{self, Keys, cmd, cmd_shift, key, named, shift};
use crate::app::App;
use crate::icons;
use crate::maps::AtMap;
use crate::tiles::{Mark, Painter};

/// Something that can be done to a map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapAct {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Delete,
    ChooseAll,
    ChooseNone,
    Invert,
    Across,
    Down,
    Turn,
    Random,
    KeepBrush,
    Objects,
    RenameLayer,
    CopyLayer,
    DeleteLayer,
    HideLayer,
    RenameObject,
    CopyObject,
    /// Opens the program with the class of the object that is chosen.
    OpenClass,
    Grid,
    Solid,
    Moving,
    Tiles,
    OpenTiles,
    /// Has the tileset of the layer be a file that other maps can use too, or the map's own.
    ShareTiles,
    KeepTiles,
    Size,
    Export,
}

type Row = (MapAct, &'static str, &'static Icon, Option<Keys>);

/// Every one, in the order they are listed.
pub const ALL: &[Row] = &[
    (MapAct::Undo, "Undo", &icons::UNDO, cmd('z')),
    (MapAct::Redo, "Redo", &icons::REDO, cmd_shift('z')),
    (MapAct::Cut, "Cut", &icons::CUT, cmd('x')),
    (MapAct::Copy, "Copy", &icons::COPY, cmd('c')),
    (MapAct::Paste, "Paste", &icons::PASTE, cmd('v')),
    (MapAct::Delete, "Delete", &icons::DELETE, named("Delete")),
    (MapAct::ChooseAll, "Select All", &icons::SELECT, cmd('a')),
    (MapAct::ChooseNone, "Deselect", &icons::CLOSE, cmd('d')),
    (MapAct::Invert, "Invert Selection", &icons::CONTRAST, cmd_shift('i')),
    (MapAct::Across, "Flip Brush Horizontal", &icons::FLIP_ACROSS, key('x')),
    (MapAct::Down, "Flip Brush Vertical", &icons::FLIP_DOWN, key('y')),
    (MapAct::Turn, "Rotate Brush", &icons::ROTATE, key('z')),
    (MapAct::Random, "Random Tiles", &icons::RANDOM, key('r')),
    (MapAct::KeepBrush, "Save Brush", &icons::BOOKMARK, None),
    (MapAct::Objects, "New Object Layer", &icons::OBJECTS, shift('n')),
    (MapAct::RenameLayer, "Rename Layer", &icons::PENCIL, None),
    (MapAct::CopyLayer, "Duplicate Layer", &icons::COPY_LAYER, None),
    (MapAct::DeleteLayer, "Delete Layer", &icons::DELETE, None),
    (MapAct::HideLayer, "Show or Hide Layer", &icons::EYE_OFF, shift('x')),
    (MapAct::RenameObject, "Rename Object", &icons::PENCIL, None),
    (MapAct::CopyObject, "Duplicate Object", &icons::COPY, cmd_shift('d')),
    (MapAct::OpenClass, "Open Class", &icons::BOX, None),
    (MapAct::Grid, "Show or Hide Grid", &icons::GRID, cmd('\'')),
    (MapAct::Solid, "Show or Hide Collision", &icons::SOLID, shift('s')),
    (MapAct::Moving, "Play Tile Animations", &icons::PLAY, None),
    (MapAct::Tiles, "Show or Hide Tileset", &icons::SIDE_BOTTOM, cmd_shift('j')),
    (MapAct::OpenTiles, "Edit Tileset", &icons::EDIT_TILES, None),
    (MapAct::ShareTiles, "Share Tileset with Other Maps", &icons::EXPORT, None),
    (MapAct::KeepTiles, "Copy Tileset into Map", &icons::COPY, None),
    (MapAct::Size, "Map Size…", &icons::CROP, key('c')),
    (MapAct::Export, "Export as Image…", &icons::PICTURE, None),
];

/// What the tools are called, and their keys.
pub const TOOLS: &[(MapTool, &str, &Icon, Option<Keys>)] = &[
    (MapTool::Select, "Select", &icons::SELECT, key('m')),
    (MapTool::Stamp, "Stamp", &icons::STAMP, key('b')),
    (MapTool::Eraser, "Eraser", &icons::CLEAR, key('e')),
    (MapTool::Pick, "Eyedropper", &icons::PICKER, key('i')),
    (MapTool::Fill, "Fill", &icons::BUCKET, key('g')),
    (MapTool::Line, "Line", &icons::LINE, key('l')),
    (MapTool::Rectangle, "Rectangle", &icons::RECTANGLE, key('u')),
    (MapTool::Object, "Object", &icons::OBJECT, key('o')),
    (MapTool::Hand, "Hand", &icons::HAND, key('h')),
    (MapTool::Zoom, "Zoom", &icons::ZOOM, None),
];

impl MapAct {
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
        let art = &app.map_art;
        match self {
            MapAct::Grid => either(art.has_grid, "Hide Grid", "Show Grid"),
            MapAct::Solid => either(art.shows_solid, "Hide Collision", "Show Collision"),
            MapAct::Tiles => either(art.is_tiles_open, "Hide Tileset", "Show Tileset"),
            MapAct::Delete => {
                let object = app.map().and_then(|it| it.document.object());
                either(object.is_some(), "Delete Object", "Delete")
            }
            MapAct::HideLayer => {
                let layer = app.map().and_then(|it| it.document.at_layer());
                act::seen(layer.is_some_and(|it| !it.is_visible))
            }
            _ => self.title(),
        }
    }

    /// Whether it is on, if it is something that stays on.
    pub fn is_on(self, app: &App) -> Option<bool> {
        match self {
            MapAct::Random => Some(app.map_art.tools.is_random),
            MapAct::Moving => Some(app.map_art.is_moving),
            _ => None,
        }
    }

    pub fn icon(self) -> &'static Icon {
        self.row().2
    }

    pub fn keys(self) -> Option<String> {
        self.row().3.map(Keys::written)
    }

    /// The one that a key does.
    fn of(event: &KeyEvent, base: Option<char>) -> Option<MapAct> {
        ALL.iter().find(|it| it.3.is_some_and(|keys| keys.are(event, base))).map(|it| it.0)
    }

    /// Whether it does anything now.
    pub fn can(self, app: &App) -> bool {
        if let Some(editor) = app.tiles() {
            return match self {
                MapAct::Undo => editor.document.can_undo().is_some(),
                MapAct::Redo => editor.document.can_redo().is_some(),
                MapAct::Grid => true,
                _ => false,
            };
        }
        let Some(editor) = app.map() else { return false };
        let document = &editor.document;
        let has_choice = document.chosen().is_some();
        let has_tiles = document.at_layer().is_some_and(|it| it.has_tiles());
        let tools = &app.map_art.tools;
        match self {
            MapAct::Undo => document.can_undo().is_some(),
            MapAct::Redo => document.can_redo().is_some(),
            MapAct::Copy => has_choice && has_tiles,
            MapAct::Cut => has_choice && has_tiles && document.why_not().is_none(),
            MapAct::Delete => {
                document.why_not().is_none() && (has_choice || document.object().is_some())
            }
            MapAct::Paste => app.clip.is_some(),
            MapAct::ChooseNone => has_choice,
            MapAct::Across | MapAct::Down | MapAct::Turn => {
                tools.terrain.is_none() && !tools.stamp.is_empty()
            }
            MapAct::Random => tools.terrain.is_none(),
            MapAct::KeepBrush => {
                let is_known = |it: &map::Brush| {
                    it.stamp == tools.stamp
                        && document.at_layer().and_then(|it| it.tiles()) == Some(&*it.tiles)
                };
                has_tiles
                    && tools.terrain.is_none()
                    && !tools.stamp.is_empty()
                    && !document.map().brushes.iter().any(is_known)
            }
            MapAct::CopyLayer | MapAct::DeleteLayer | MapAct::HideLayer => {
                document.at_layer().is_some()
            }
            MapAct::CopyObject | MapAct::RenameObject => {
                document.object().is_some() && document.why_not().is_none()
            }
            MapAct::OpenClass => app.class_chosen().is_some(),
            MapAct::OpenTiles => editor.sheet().is_some(),
            MapAct::ShareTiles => editor.sheet().is_some_and(|it| editor.has_inside(it.0)),
            MapAct::KeepTiles => {
                editor.sheet().is_some_and(|it| it.1.is_ok() && !editor.has_inside(it.0))
            }
            _ => true,
        }
    }

    /// Does it, if it can be done now.
    pub fn run(self, app: &mut App, tx: &mut Tx) {
        if !self.can(app) {
            return;
        }
        (app.art.note, app.art.said) = (None, None);
        match self {
            MapAct::Export => return app.export_map(tx),
            MapAct::OpenTiles => return app.open_sheet(),
            MapAct::OpenClass => return app.open_class(tx),
            MapAct::RenameLayer | MapAct::RenameObject => return self.begin_renaming(app, tx),
            MapAct::ShareTiles => return app.share_sheet(),
            MapAct::KeepTiles => return app.keep_sheet(),
            MapAct::Objects => return app.add_layer(None),
            MapAct::Paste => {
                // What was copied is put down where somebody wants it, as often as they want.
                let clip = app.clip.clone();
                let tools = &mut app.map_art.tools;
                (tools.stamp, tools.terrain) = (clip.unwrap_or(tools.stamp.clone()), None);
                (tools.tool, tools.is_random) = (MapTool::Stamp, false);
                return;
            }
            MapAct::Copy | MapAct::Cut => {
                app.clip = app.map().and_then(|it| it.document.copy()).or(app.clip.take());
            }
            MapAct::Grid => {
                app.map_art.has_grid = !app.map_art.has_grid;
                return;
            }
            _ => {}
        }
        let is_back = self == MapAct::Undo;
        if matches!(self, MapAct::Undo | MapAct::Redo)
            && app.change_tiles(|it, _, _| it.go(is_back)).is_some()
        {
            app.fit_camera();
            return;
        }
        app.change_map(|it| self.act(it));
    }

    /// Has the name be typed where the layers and the objects are listed.
    fn begin_renaming(self, app: &mut App, tx: &mut Tx) {
        let Some(document) = app.map().map(|it| &it.document) else { return };
        let (key, name, field) = if self == MapAct::RenameLayer {
            let name = document.at_layer().map(|it| it.name.clone());
            (format!("map-layer {}", document.layer()), name, "layer-field")
        } else {
            let (at, name) = (document.object(), document.at_object().map(|it| it.name.clone()));
            (object_field(at.unwrap_or_default()), name, "typed-field")
        };
        app.art.begin_typing(&key, &name.unwrap_or_default());
        tx.focus_when_shown(field, true);
    }

    fn act(self, AtMap { editor, tools, .. }: &mut AtMap) {
        let document = &mut editor.document;
        let brush = |tools: &mut Stamp, turn: fn(&Stamp) -> Stamp| *tools = turn(tools);
        let at = document.layer();
        match self {
            MapAct::Undo => document.go(true),
            MapAct::Redo => document.go(false),
            MapAct::Cut => document.cut(&tools.tools, &editor.sheets),
            MapAct::Delete => document.delete(&tools.tools, &editor.sheets),
            MapAct::ChooseAll => {
                document.choose_all();
                tools.tools.tool = MapTool::Select;
            }
            MapAct::ChooseNone => document.choose(None),
            MapAct::Invert => document.invert(),
            MapAct::Across => brush(&mut tools.tools.stamp, Stamp::across),
            MapAct::Down => brush(&mut tools.tools.stamp, Stamp::down),
            MapAct::Turn => brush(&mut tools.tools.stamp, Stamp::right),
            MapAct::Random => tools.tools.is_random = !tools.tools.is_random,
            MapAct::KeepBrush => {
                document.keep_brush(&tools.tools.stamp);
                tools.is_tiles_open = true;
            }
            MapAct::CopyLayer => document.copy_layer(),
            MapAct::DeleteLayer => document.delete_layer(),
            MapAct::HideLayer => {
                let is_seen = document.at_layer().is_some_and(|it| it.is_visible);
                document.edit_layer(act::seen(!is_seen), at, |it| it.is_visible = !is_seen);
            }
            MapAct::CopyObject => document.duplicate_object(),
            MapAct::Solid => tools.shows_solid = !tools.shows_solid,
            MapAct::Moving => tools.is_moving = !tools.is_moving,
            MapAct::Tiles => tools.is_tiles_open = !tools.is_tiles_open,
            MapAct::Size => tools.asking = Some((document.map().size, [0, 0])),
            MapAct::Grid
            | MapAct::Copy
            | MapAct::Paste
            | MapAct::Objects
            | MapAct::RenameLayer
            | MapAct::RenameObject
            | MapAct::OpenClass
            | MapAct::OpenTiles
            | MapAct::ShareTiles
            | MapAct::KeepTiles
            | MapAct::Export => {}
        }
    }
}

/// What the name of an object is known by while it is typed in the list of them.
pub fn object_field(at: usize) -> String {
    format!("object-row {at}")
}

/// Changes how large the map is, as it was asked.
pub fn resize(AtMap { editor, tools, .. }: &mut AtMap) {
    let Some((size, at)) = tools.asking.take() else { return };
    let was = editor.map().size;
    // What is added or taken goes to the sides that the content isn't at.
    let from = [0, 1].map(|side| (size[side] - was[side]) * at[side] / 2);
    editor.document.choose(None);
    editor.document.edit("Map Size", |map| map.resize(size, from));
}

/// The keys that work on a map and aren't in the list: the arrows, Escape, and the size of the
/// brush.
pub fn on_key(app: &mut App, event: &KeyEvent, tx: &mut Tx) -> bool {
    let base = tx.key_base();
    let is_plain = !event.mods.cmd && !event.mods.alt && !event.mods.ctrl;
    match &event.key {
        Key::Text(it) if is_plain && (it == "[" || it == "]") => {
            let tools = &mut app.map_art.tools;
            tools.size = (tools.size + if it == "]" { 1 } else { -1 }).clamp(1, MOST_SIZE);
            return true;
        }
        Key::Escape => return app.change_map(escape).unwrap_or(false),
        Key::Enter if is_plain && app.map_art.asking.is_some() => {
            app.change_map(resize);
            return true;
        }
        Key::Left | Key::Right | Key::Up | Key::Down if is_plain => {
            let by = match event.key {
                Key::Left => [-1, 0],
                Key::Right => [1, 0],
                Key::Up => [0, -1],
                _ => [0, 1],
            };
            let is_far = event.mods.shift;
            return app.change_map(|it| arrow(it, by, is_far)).unwrap_or(false);
        }
        _ => {}
    }
    let tool = TOOLS.iter().find(|it| it.3.is_some_and(|keys| keys.are(event, base)));
    if let Some((tool, ..)) = tool {
        app.take_map_tool(*tool);
        return true;
    }
    match MapAct::of(event, base) {
        Some(act) => {
            act.run(app, tx);
            true
        }
        None => false,
    }
}

/// How many places the eraser has on a side at most, and a terrain.
pub const MOST_SIZE: i32 = 32;

impl App {
    /// Takes a tool for maps. One for tiles is no use on a layer of objects, and the other way
    /// round, so it goes to the nearest layer that it is for.
    pub fn take_map_tool(&mut self, tool: MapTool) {
        self.map_art.tools.tool = tool;
        self.art.note = None;
        self.change_map(|it| {
            let document = &mut it.editor.document;
            document.settle();
            let wants_tiles = match tool {
                MapTool::Object => false,
                MapTool::Select | MapTool::Hand | MapTool::Zoom => return,
                _ => true,
            };
            if document.at_layer().is_some_and(|it| it.has_tiles() != wants_tiles) {
                let (at, layers) = (document.layer(), &document.map().layers);
                let fits = |it: &usize| layers[*it].has_tiles() == wants_tiles;
                let near = (0..layers.len()).filter(fits).min_by_key(|it| it.abs_diff(at));
                if let Some(near) = near {
                    document.go_to_layer(near);
                }
            }
        });
    }
}

/// Goes back by one: what is open closes, and what has begun is taken back.
fn escape(AtMap { editor, art, tools, .. }: &mut AtMap) -> bool {
    let document = &mut editor.document;
    if tools.popup.take().is_some() || art.typing.take().is_some() || tools.asking.take().is_some()
    {
        return true;
    }
    if document.is_busy() {
        document.cancel();
    } else if document.chosen().is_some() {
        document.choose(None);
    } else if document.object().is_some() {
        document.choose_object(None);
    } else {
        return art.note.take().is_some();
    }
    true
}

/// Moves what is chosen, or goes to the layer above or below.
fn arrow(AtMap { editor, tools, .. }: &mut AtMap, by: [i32; 2], is_far: bool) -> bool {
    let document = &mut editor.document;
    if document.chosen().is_some() || document.object().is_some() {
        document.nudge(&tools.tools, &editor.sheets, by, is_far);
        return true;
    }
    if by[1] == 0 {
        return false;
    }
    let last = document.map().layers.len().saturating_sub(1);
    let at = document.layer();
    document.go_to_layer(if by[1] < 0 { (at + 1).min(last) } else { at.saturating_sub(1) });
    true
}

/// The keys that work on the tiles of a sheet and aren't in the list.
pub fn on_tiles_key(app: &mut App, event: &KeyEvent, tx: &mut Tx) -> bool {
    let base = tx.key_base();
    let is_plain = !event.mods.cmd && !event.mods.alt && !event.mods.ctrl;
    match &event.key {
        Key::Text(it) if is_plain => {
            if let Some((mark, ..)) = Mark::ALL.iter().find(|mark| it.chars().eq([mark.2])) {
                app.map_art.mark = *mark;
                return true;
            }
            let painter = Painter::ALL.iter().find(|painter| it.chars().eq([painter.3]));
            if let Some((painter, ..)) = painter.filter(|_| app.map_art.mark == Mark::Terrain) {
                app.map_art.painter = *painter;
                return true;
            }
        }
        Key::Escape => {
            let is_done = app.change_tiles(|editor, _, art| {
                if editor.document.is_busy() {
                    editor.release(false);
                    return true;
                }
                std::mem::take(&mut editor.is_picking)
                    || art.typing.take().is_some()
                    || editor.chosen.take().is_some()
            });
            return is_done == Some(true);
        }
        _ => {}
    }
    match MapAct::of(event, base).filter(|it| it.can(app)) {
        Some(act) => {
            act.run(app, tx);
            true
        }
        None => false,
    }
}

/// How what is chosen is joined, with what that is called.
pub const JOINS: [(&str, &str, &Icon, Join); 4] = [
    ("map-join-new", "New Selection", &icons::SELECT, Join::Replace),
    ("map-join-add", "Add to Selection", &icons::JOIN, Join::Add),
    ("map-join-take", "Subtract from Selection", &icons::TAKE, Join::Take),
    ("map-join-both", "Intersect with Selection", &icons::BOTH, Join::Both),
];
