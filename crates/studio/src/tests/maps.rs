//! Makes maps and marks tiles in a window.

use studio_core::map::{Collision, Content as Tiles, Map, MapTool, MapValue, TileSet, TilesFile};
use studio_core::pack::{self, Pack};
use studio_core::sprite::Area;

use super::*;
use crate::map_act::{self, MapAct};
use crate::tiles::{Mark, Painter};

/// A game with a sheet of eight tiles, four beside each other.
pub(super) fn game(name: &str) -> Game {
    let game = Game::new(name);
    let pixel = |x: u32, y: u32| [(x / 16 * 60) as u8, (y / 16 * 200) as u8, 90, 255];
    let pixels: Vec<u8> = (0..32).flat_map(|y| (0..64).flat_map(move |x| pixel(x, y))).collect();
    let picture = png::encode_rgba8(64, 32, &pixels).unwrap();
    fs::write(game.0.join("resources/land.png"), picture).unwrap();
    fs::remove_file(game.0.join("resources/hero.png")).unwrap();
    game
}

fn window_of(game: &Game) -> Runtime<App> {
    let settings = game.0.join(".settings/settings");
    let mut window = window_with(Settings::default(), Some(settings), Some(game));
    window.frame(1.0 / 60.0);
    window
}

/// Makes a map of 10 by 8 tiles through the dialog.
pub(super) fn with_map(game: &Game) -> Runtime<App> {
    let mut window = window_of(game);
    window.update(|app, tx| Command::NewMap.run(app, tx));
    settle(&mut window);
    window.update(|app, _| app.map_art.new.size = [10, 8]);
    letters(&mut window, "town");
    assert!(matches!(window.state.map_art.new.tiles, Some(crate::maps::Tiles::Blank)));
    press(&mut window, "first-tiles");
    choose(&mut window, "land.png");
    press(&mut window, "Create");
    assert!(opened(&window).ends_with("/town.map"), "{:?}", window.state.no_game);
    window
}

/// Where something is in the window, in pixels of what is on the canvas.
fn place(window: &Runtime<App>, at: [f32; 2]) -> (f32, f32) {
    let name = if window.state.map().is_some() { "Map" } else { name_of_canvas(window) };
    let [x, y, ..] = window.find_by_role("image", name).unwrap().rect;
    let ([left, top, ..], zoom) = (camera(window).place(), camera(window).zoom());
    (x + left + at[0] * zoom, y + top + at[1] * zoom)
}

fn name_of_canvas(window: &Runtime<App>) -> &'static str {
    if window.state.sprite().is_some() { "Canvas" } else { "Tileset" }
}

fn pull(window: &mut Runtime<App>, from: [f32; 2], to: [f32; 2]) {
    let (from, to) = (place(window, from), place(window, to));
    pull_at(window, from, to);
}

fn pull_at(window: &mut Runtime<App>, (x, y): (f32, f32), (to_x, to_y): (f32, f32)) {
    window.pointer_down(x, y);
    settle(window);
    window.pointer_move((x + to_x) / 2.0, (y + to_y) / 2.0);
    window.pointer_move(to_x, to_y);
    settle(window);
    window.pointer_up(to_x, to_y);
    settle(window);
}

/// Pulls from the middle of one tile to that of another.
fn tiles(window: &mut Runtime<App>, from: [i32; 2], to: [i32; 2]) {
    let middle = |it: [i32; 2]| it.map(|it| it as f32 * 16.0 + 8.0);
    pull(window, middle(from), middle(to));
}

/// Paints an auto tile from one cell of a sheet to another, of which each tile has 3 by 3.
fn paint(window: &mut Runtime<App>, with: Painter, from: [i32; 2], to: [i32; 2]) {
    window.update(|app, _| app.map_art.painter = with);
    let middle = |it: [i32; 2]| it.map(|it| (it as f32 + 0.5) * 16.0 / 3.0);
    pull(window, middle(from), middle(to));
}

/// The four corners that go inwards, at a tile.
fn paint_corners(window: &mut Runtime<App>, [x, y]: [i32; 2]) {
    let [x, y] = [x * 3, y * 3];
    paint(window, Painter::Fill, [x, y], [x + 5, y + 5]);
    for it in [[2, 2], [3, 2], [2, 3], [3, 3]].map(|it| [x + it[0], y + it[1]]) {
        paint(window, Painter::Eraser, it, it);
    }
}

/// Takes a block of tiles from the sheet under the map.
fn take(window: &mut Runtime<App>, from: [i32; 2], to: [i32; 2]) {
    let [x, y, ..] = window.find_by_role("image", "Tileset").unwrap().rect;
    let zoom = window.state.map_art.looking.camera_mut().unwrap().zoom();
    let middle = |it: [i32; 2]| {
        let [across, down] = it.map(|it| (it as f32 * 16.0 + 8.0) * zoom);
        (x + across, y + down)
    };
    pull_at(window, middle(from), middle(to));
}

fn map(game: &Game) -> Map {
    let bytes = fs::read(game.0.join("resources/town.map")).unwrap();
    Map::read(&pack::text_of("town.map", bytes).unwrap()).unwrap()
}

/// The tileset that the map of the tests has inside.
const LAND: &str = "resources/town.map/tilesets/land.tiles";

fn set(game: &Game) -> TileSet {
    file(game, LAND).set
}

fn file(game: &Game, path: &str) -> TilesFile {
    let place = game.0.join(path);
    TilesFile::read(&pack::read(&place).unwrap(), place.parent().unwrap()).unwrap()
}

/// Opens the tileset of the layer.
fn open_land(window: &mut Runtime<App>) {
    open(window, "resources/town.map");
    press(window, "open-tiles");
}

fn open(window: &mut Runtime<App>, path: &str) {
    window.update(|app, _| {
        let files = app.project.iter().flat_map(|it| &it.files);
        let file = files.into_iter().find(|it| it.path == path).cloned().unwrap();
        app.open_file(&file);
    });
    settle(window);
}

/// Both read these files, and neither crate knows the other.
#[test]
fn a_game_reads_what_is_inside_as_the_editor_does() {
    let inside = vec![("a.png".to_owned(), vec![137, 80, 0]), ("b.tiles".to_owned(), b"{}".into())];
    let pack = Pack { text: "{ \"version\": 1 }".to_owned(), inside };
    let folder = std::env::temp_dir().join(format!("lumen-both-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("town.map"), pack.write().unwrap()).unwrap();
    let read = lumen::resource::Resource::open(&folder.join("town.map")).unwrap();
    assert_eq!(&*read.read("a.png").unwrap(), pack.get("a.png").unwrap());
    assert_eq!(read.read_resource("b.tiles").unwrap().about(), b"{}");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_map_is_made_and_drawn_on() {
    let game = game("map");
    let mut window = with_map(&game);
    let names: Vec<_> = map(&game).layers.iter().map(|it| it.name.clone()).collect();
    assert_eq!(names, ["Ground", "Above", "Objects"]);
    let land = file(&game, LAND);
    assert!(land.is_whole, "the map has its tileset, and that its image");
    assert_eq!(land.drawing.unwrap().sprite.area(), Area::new(0, 0, 64, 32));
    assert!(!game.0.join("resources/land.tiles").exists(), "nothing is beside the image");

    // A block of tiles is stamped, and a line of it erased.
    take(&mut window, [1, 0], [2, 1]);
    let stamp = &window.state.map_art.tools.stamp;
    assert_eq!([stamp.w, stamp.h], [2, 2]);
    tiles(&mut window, [3, 2], [3, 2]);
    type_key(&mut window, Key::Text("e".to_owned()));
    tiles(&mut window, [3, 2], [3, 2]);
    assert!(window.state.is_changed());
    type_key(&mut window, Key::Command('s'));
    assert!(!window.state.is_changed());
    let on_disk = map(&game);
    let row = |y| [3, 4].map(|x| on_disk.layers[0].cell([x, y]).tile());
    assert_eq!([row(2), row(3)], [[None, Some(2)], [Some(5), Some(6)]]);

    // It goes back a step at a time.
    type_key(&mut window, Key::Command('z'));
    let tile = |window: &Runtime<App>| window.state.map().unwrap().map().layers[0].cell([3, 2]);
    assert_eq!(tile(&window).tile(), Some(1));

    // The whole of it is chosen and copied, and what was copied is the brush.
    type_key(&mut window, Key::Command('a'));
    type_key(&mut window, Key::Command('c'));
    type_key(&mut window, Key::Command('v'));
    assert_eq!(window.state.map_art.tools.tool, MapTool::Stamp);
    assert_eq!(window.state.map_art.tools.stamp.w, 10);
}

#[test]
fn an_object_becomes_a_polygon_and_leads_to_another() {
    let game = game("map-polygons");
    let mut window = with_map(&game);
    type_key(&mut window, Key::Text("o".to_owned()));
    tiles(&mut window, [1, 1], [1, 1]);
    tiles(&mut window, [4, 2], [6, 4]);
    let [x, y, w, h] = window.find_by_role("radio", "Polygon").unwrap().rect;
    pull_at(&mut window, (x + w / 2.0, y + h / 2.0), (x + w / 2.0, y + h / 2.0));
    // A corner is pulled, and so is the middle of a line, which makes one more.
    pull(&mut window, [112.0, 80.0], [128.0, 96.0]);
    pull(&mut window, [88.0, 32.0], [88.0, 16.0]);
    press(&mut window, "add-link");
    type_key(&mut window, Key::Command('s'));
    let objects = |game: &Game| map(game).layers[2].objects().to_vec();
    let it = &objects(&game)[1];
    assert_eq!(it.outline(), [[64, 32], [88, 16], [112, 32], [128, 96], [64, 80]]);
    let link = |to: &str| [("target".to_owned(), MapValue::Object(to.to_owned()))];
    assert_eq!(it.values, link("object 1"));

    // The link still leads there when the other gets a new name.
    window.update(|app, _| {
        app.change_map(|it| {
            it.editor.document.choose_object(Some(0));
            it.editor.document.rename_object("spring");
        });
    });
    settle(&mut window);
    type_key(&mut window, Key::Command('s'));
    assert_eq!(objects(&game)[1].values, link("spring"));
}

#[test]
fn a_brush_is_saved_and_a_layer_moves_at_its_own_speed() {
    let game = game("map-brushes");
    let mut window = with_map(&game);
    take(&mut window, [1, 0], [2, 1]);
    press(&mut window, "map-keep");
    take(&mut window, [0, 0], [0, 0]);
    press(&mut window, "brush 0");
    assert_eq!(window.state.map_art.tools.stamp.w, 2);
    window.update(|app, _| {
        app.change_map(|it| {
            it.editor.document.slide_layer("Parallax", |it| it.parallax = [50, 100]);
        });
    });
    press(&mut window, "tint");
    assert!(window.find_by_role("button", "Reset").is_ok());
    type_key(&mut window, Key::Command('s'));
    let saved = map(&game);
    assert_eq!((saved.brushes.len(), saved.layers[0].parallax), (1, [50, 100]));
}

#[test]
fn a_tool_goes_to_a_layer_it_can_be_used_on() {
    let game = game("map-layers");
    let mut window = with_map(&game);
    let layer = |window: &Runtime<App>| window.state.map().unwrap().document.layer();
    type_key(&mut window, Key::Text("o".to_owned()));
    assert_eq!(layer(&window), 2);
    type_key(&mut window, Key::Text("b".to_owned()));
    assert_eq!(layer(&window), 1);

    // One that can't be drawn on says so.
    window.update(|app, tx| MapAct::HideLayer.run(app, tx));
    settle(&mut window);
    tiles(&mut window, [1, 1], [1, 1]);
    assert_eq!(window.state.art.note.as_deref(), Some("`Above` is hidden"));
    assert!(window.find("note").is_some());

    press_twice(&mut window, "map-layer 0");
    letters(&mut window, "Sea");
    type_key(&mut window, Key::Enter);
    let map = window.state.map().unwrap().map();
    assert_eq!(map.layers[0].name, "Sea");
    type_key(&mut window, Key::Text("e".to_owned()));
    assert_eq!(window.state.map_art.tools.tool, MapTool::Eraser, "the keys are the map's again");
}

#[test]
fn an_object_is_put_down_and_described() {
    let game = game("map-objects");
    let mut window = with_map(&game);
    type_key(&mut window, Key::Text("o".to_owned()));
    tiles(&mut window, [2, 1], [4, 2]);
    let object = |window: &Runtime<App>| window.state.map().unwrap().document.at_object().cloned();
    let area = object(&window).unwrap().area();
    assert_eq!(area, Area::new(32, 16, 48, 32), "it fits the tiles");

    press(&mut window, "object-name");
    letters(&mut window, "door");
    type_key(&mut window, Key::Enter);
    // The name of a new value can be typed at once, and what it is after a tab.
    press(&mut window, "add-value");
    letters(&mut window, "leads");
    type_key(&mut window, Key::Tab);
    letters(&mut window, "inn.map");
    // Pressing somewhere else ends it too.
    press(&mut window, "object-kind");
    let it = object(&window).unwrap();
    assert_eq!(it.name, "door");
    assert_eq!(it.values, [("leads".to_owned(), MapValue::Text("inn.map".to_owned()))]);
    type_key(&mut window, Key::Escape);

    // What is typed stays with its own value when another one goes.
    press(&mut window, "add-value");
    letters(&mut window, "weight");
    press(&mut window, "value-gone 0");
    assert_eq!(object(&window).unwrap().values, [("weight".to_owned(), MapValue::Number(0.0))]);

    // The arrows move it.
    window.update(|app, _| app.art.typing = None);
    type_key(&mut window, Key::Right);
    assert!(object(&window).unwrap().at[0] > 32);
    type_key(&mut window, Key::Delete);
    assert_eq!(object(&window), None);
}

#[test]
fn what_is_known_of_tiles_is_marked_and_the_map_has_it() {
    let game = game("map-tiles");
    let mut window = with_map(&game);
    take(&mut window, [3, 1], [3, 1]);
    tiles(&mut window, [5, 5], [5, 5]);
    let is_solid = |window: &Runtime<App>| {
        let editor = window.state.map().unwrap();
        !editor.map().blockers(&editor.sheets, [5, 5]).is_empty()
    };
    assert!(!is_solid(&window));

    press(&mut window, "open-tiles");
    assert_eq!(opened(&window), LAND);
    tiles(&mut window, [2, 1], [3, 1]);
    type_key(&mut window, Key::Command('s'));
    assert_eq!(set(&game).solid.into_iter().collect::<Vec<_>>(), [6, 7]);
    open(&mut window, "resources/town.map");
    assert!(is_solid(&window), "the map has seen it");

    // A terrain from a block, and what it is drawn with on the map.
    open_land(&mut window);
    type_key(&mut window, Key::Text("3".to_owned()));
    assert_eq!(window.state.map_art.mark, Mark::Terrain);
    type_key(&mut window, Key::Text("u".to_owned()));
    assert_eq!(window.state.map_art.painter, Painter::Rectangle);
    paint(&mut window, Painter::Rectangle, [1, 1], [4, 4]);
    type_key(&mut window, Key::Text("4".to_owned()));
    tiles(&mut window, [2, 0], [3, 0]);
    // One press chooses what moves, and any of its pictures will do.
    tiles(&mut window, [3, 0], [3, 0]);
    assert_eq!(window.state.tiles().unwrap().chosen, Some(2));
    type_key(&mut window, Key::Text("6".to_owned()));
    tiles(&mut window, [0, 1], [0, 1]);
    press(&mut window, "add-value");
    type_key(&mut window, Key::Command('s'));
    let set = set(&game);
    assert_eq!(set.terrains[0].tiles.keys().copied().collect::<Vec<_>>(), [0, 1, 4, 5]);
    assert_eq!(set.moving[&2].frames, [2, 3]);
    assert_eq!(set.values[&4], [("value".to_owned(), MapValue::Number(0.0))]);

    open(&mut window, "resources/town.map");
    press(&mut window, "terrain 0");
    assert_eq!(window.state.map_art.tools.terrain, Some(0));
    tiles(&mut window, [1, 1], [2, 1]);
    let document = &window.state.map().unwrap().document;
    assert!(document.at_layer().is_some_and(|it| !it.cell([2, 1]).is_empty()));
}

#[test]
fn a_map_that_is_not_saved_is_there_again() {
    let game = game("map-aside");
    let mut first = with_map(&game);
    tiles(&mut first, [1, 1], [1, 1]);
    first.update(|app, _| app.close());
    drop(first);

    let mut window = window_of(&game);
    open(&mut window, "resources/town.map");
    assert!(window.state.is_changed() && window.find("bar").is_some());
    assert_eq!(window.state.map().unwrap().map().layers[0].cell([1, 1]).tile(), Some(0));
    press(&mut window, "Discard Changes");
    assert!(window.state.map().unwrap().map().layers[0].cell([1, 1]).is_empty());
}

#[test]
fn a_map_of_tiled_becomes_one_of_ours() {
    let game = game("map-tiled");
    let text = r#"{ "tiledversion": "1.10", "orientation": "orthogonal", "infinite": false,
        "width": 2, "height": 1, "tilewidth": 16, "tileheight": 16,
        "tilesets": [{ "firstgid": 1, "image": "land.png", "tilewidth": 16, "tileheight": 16 }],
        "layers": [{ "type": "tilelayer", "name": "ground", "data": [3, 0] }] }"#;
    fs::write(game.0.join("resources/old.tmj"), text).unwrap();
    let mut window = window_of(&game);
    open(&mut window, "resources/old.tmj");
    press(&mut window, "offer-done");
    assert_eq!(opened(&window), "resources/old.map");
    let editor = window.state.map().unwrap();
    assert_eq!(editor.map().layers[0].cell([0, 0]).tile(), Some(2));
    assert!(editor.sheet().unwrap().1.is_ok(), "its sheet is there too");
    assert!(game.0.join("resources/old.tmj").exists());
}

#[test]
fn a_layer_says_what_is_in_the_way() {
    let game = game("map-way");
    let mut window = with_map(&game);
    tiles(&mut window, [4, 4], [4, 4]);
    press(&mut window, "collision");
    let name = Collision::All.title();
    let [x, y, w, h] = window.find_by_role("menuitemradio", name).unwrap().rect;
    window.pointer_down(x + w / 2.0, y + h / 2.0);
    window.pointer_up(x + w / 2.0, y + h / 2.0);
    settle(&mut window);
    let map = window.state.map().unwrap().map();
    let is_all = matches!(map.layers[0].content, Tiles::Tiles { collision: Collision::All, .. });
    assert!(is_all);
    type_key(&mut window, Key::Command('z'));
    press(&mut window, "new-layer");
    choose(&mut window, "land.tiles");
    assert_eq!(window.state.map().unwrap().document.at_layer().unwrap().name, "Layer");
}

/// Everything that can be done is done, with something of each kind there, and can be undone.
#[test]
fn everything_in_the_list_can_be_done_to_a_map() {
    let game = game("map-all");
    let mut window = with_map(&game);
    tiles(&mut window, [2, 2], [6, 2]);
    let was = window.state.map().unwrap().map().write();
    for act in map_act::ALL.iter().map(|it| it.0) {
        if matches!(act, MapAct::Export | MapAct::OpenTiles) {
            continue;
        }
        for is_object in [false, true] {
            window.update(|app, tx| {
                app.change_map(|it| {
                    it.editor.document.go_to_layer(if is_object { 2 } else { 0 });
                    it.editor.document.choose_all();
                });
                act.run(app, tx);
                assert_eq!(app.art.note, None, "{act:?}");
                app.change_map(map_act::resize);
            });
            settle(&mut window);
            window.update(|app, _| {
                let document = &mut app.map_mut().unwrap().document;
                while document.map().write() != was && document.can_undo().is_some() {
                    document.go(true);
                }
                while document.map().write() != was && document.can_redo().is_some() {
                    document.go(false);
                }
                assert_eq!(document.map().write(), was, "{act:?}");
            });
        }
    }
}

#[test]
fn shapes_and_flags_are_given_to_tiles() {
    let game = game("map-shapes");
    let mut window = with_map(&game);
    press(&mut window, "open-tiles");
    press(&mut window, "ready Bottom");
    tiles(&mut window, [2, 0], [3, 0]);
    let set_now = |window: &Runtime<App>| window.state.tiles().unwrap().document.set().clone();
    let corners = |window: &Runtime<App>| set_now(window).shape(3).unwrap().corners;
    assert_eq!(corners(&window), [[0, 8], [16, 8], [16, 16], [0, 16]]);

    // A corner of the last one is pulled, and only that tile changes with it.
    let [x, y, wide, _] = window.find_by_role("image", "Collision shape").unwrap().rect;
    let (x, y, zoom) = (x + 8.0, y + 8.0, (wide - 16.0) / 16.0);
    pull_at(&mut window, (x, y + 8.0 * zoom), (x + 4.0 * zoom, y + 4.0 * zoom));
    assert_eq!(corners(&window)[0], [4, 4]);
    assert_eq!(set_now(&window).shape(2).unwrap().corners[0], [0, 8]);
    pull_at(&mut window, (x + 16.0 * zoom, y + 12.0 * zoom), (x + 12.0 * zoom, y + 12.0 * zoom));
    assert_eq!(corners(&window).len(), 5, "a place between two makes another");
    press(&mut window, "platform");
    assert!(set_now(&window).shape(3).unwrap().is_platform);
    type_key(&mut window, Key::Command('z'));
    type_key(&mut window, Key::Command('z'));
    assert_eq!(corners(&window).len(), 4);

    type_key(&mut window, Key::Text("2".to_owned()));
    tiles(&mut window, [0, 1], [1, 1]);
    press(&mut window, "add-flag");
    tiles(&mut window, [1, 1], [1, 1]);
    type_key(&mut window, Key::Command('s'));
    let set = set(&game);
    let flags: Vec<Vec<u32>> =
        set.flags.iter().map(|it| it.tiles.iter().copied().collect()).collect();
    assert_eq!(flags, [vec![4, 5], vec![5]]);
}

#[test]
fn tiles_are_drawn_and_the_map_shows_it_at_once() {
    let game = game("map-draw");
    let mut window = with_map(&game);
    take(&mut window, [1, 0], [1, 0]);
    tiles(&mut window, [2, 2], [2, 2]);
    let color = |window: &Runtime<App>| {
        let editor = window.state.map().unwrap();
        editor.sheet().unwrap().1.as_ref().unwrap().picture.get([18, 2])
    };
    let before = color(&window);

    // From the map to what is known of its tiles, and from there to drawing one of them.
    press(&mut window, "open-tiles");
    tiles(&mut window, [1, 0], [1, 0]);
    press(&mut window, "mode Draw");
    assert_eq!(opened(&window), LAND);
    assert_eq!(window.state.sprite().unwrap().sheet.as_ref().unwrap().tile, [1, 0]);
    window.update(|app, _| app.art.tools.front = [250, 10, 20, 255]);
    pull(&mut window, [18.5, 2.5], [40.5, 2.5]);
    let picture =
        |window: &Runtime<App>, at| window.state.sprite().unwrap().document.color_at(at, true);
    assert_eq!(picture(&window, [31, 2]), [250, 10, 20, 255]);
    assert_ne!(picture(&window, [33, 2]), [250, 10, 20, 255], "it stays in its tile");

    // The map shows it though it isn't saved, and as it was once it is taken back.
    open(&mut window, "resources/town.map");
    assert_eq!(color(&window), [250, 10, 20, 255]);
    open_land(&mut window);
    type_key(&mut window, Key::Command('z'));
    open(&mut window, "resources/town.map");
    assert_eq!(color(&window), before);

    open_land(&mut window);
    press(&mut window, "mode Set Up");
    assert_eq!(window.state.tiles().unwrap().chosen, Some(1));
}

#[test]
fn a_tileset_is_shared_with_other_maps_or_the_own_of_one() {
    let game = game("map-share");
    let mut window = with_map(&game);
    take(&mut window, [1, 0], [1, 0]);
    tiles(&mut window, [2, 2], [2, 2]);
    window.update(|app, tx| MapAct::ShareTiles.run(app, tx));
    settle(&mut window);
    let named = |window: &Runtime<App>| {
        let map = window.state.map().unwrap();
        let (path, sheet) = map.sheet().unwrap();
        (path.to_owned(), sheet.is_ok())
    };
    assert_eq!(named(&window), ("land.tiles".to_owned(), true));
    assert!(file(&game, "resources/land.tiles").is_whole);
    type_key(&mut window, Key::Command('s'));
    assert!(pack::read(&game.0.join(LAND)).is_err(), "the map has it no longer");

    // It can be undone, though the map was saved without it.
    window.update(|app, tx| MapAct::KeepTiles.run(app, tx));
    settle(&mut window);
    // The one of before is still there to be undone, so this one has another name.
    assert_eq!(named(&window), ("tilesets/land-2.tiles".to_owned(), true));
    type_key(&mut window, Key::Command('s'));
    assert!(file(&game, "resources/town.map/tilesets/land-2.tiles").is_whole);
    assert!(game.0.join("resources/land.tiles").exists());
}

#[test]
fn a_tileset_of_before_becomes_one_file() {
    let game = game("map-older");
    let text = TileSet::new("land.png", [16, 16]).write();
    fs::write(game.0.join("resources/land.tiles"), text).unwrap();
    let mut window = window_of(&game);
    open(&mut window, "resources/land.tiles");
    assert!(!window.state.is_changed());
    tiles(&mut window, [0, 0], [0, 0]);
    type_key(&mut window, Key::Command('s'));
    let said = window.state.art.said.clone().unwrap();
    assert!(said.contains("You can delete land.png"), "{said}");
    fs::remove_file(game.0.join("resources/land.png")).unwrap();
    let file = file(&game, "resources/land.tiles");
    assert_eq!((file.is_whole, file.set.solid.len()), (true, 1));
    assert_eq!(file.drawing.unwrap().sprite.area(), Area::new(0, 0, 64, 32));

    // Another picture takes its place, which is a step like any other.
    let taken = |width| crate::sheets::Taken {
        name: "other.png".to_owned(),
        image: studio_core::sprite::Image::new(width, 16),
        source: None,
    };
    window.update(|app, _| app.replace_tiles(taken(32)));
    settle(&mut window);
    assert_eq!(window.state.tiles().unwrap().grid(), [2, 1]);
    type_key(&mut window, Key::Command('z'));
    assert_eq!(window.state.tiles().unwrap().grid(), [4, 2]);
}

#[test]
fn a_sheet_is_made_to_be_drawn_on() {
    let game = game("map-sheet");
    let mut window = window_of(&game);
    window.update(|app, tx| Command::NewTiles.run(app, tx));
    settle(&mut window);
    window.update(|app, _| app.art.new_tiles = [[8, 8], [4, 3]]);
    letters(&mut window, "cave");
    press(&mut window, "Create");
    assert_eq!(opened(&window), "resources/cave.tiles");
    let editor = window.state.sprite().unwrap();
    assert_eq!(editor.sprite().area(), Area::new(0, 0, 32, 24));
    assert_eq!(editor.document.lattice().unwrap().tile, [8, 8]);
    assert!(file(&game, "resources/cave.tiles").is_whole);
    assert!(!game.0.join("resources/cave.png").exists());

    // One that begins with an image has a copy of it.
    window.update(|app, tx| Command::NewTiles.run(app, tx));
    settle(&mut window);
    press(&mut window, "first-image");
    choose(&mut window, "land.png");
    assert_eq!(window.state.typed.text, "land");
    press(&mut window, "Create");
    assert_eq!(opened(&window), "resources/land.tiles");
    let land = file(&game, "resources/land.tiles").drawing.unwrap();
    assert_eq!(land.sprite.area(), Area::new(0, 0, 64, 32));
}

#[test]
fn inner_corners_and_tiles_that_move_together_are_marked() {
    let game = game("map-together");
    let mut window = with_map(&game);
    press(&mut window, "open-tiles");
    type_key(&mut window, Key::Text("3".to_owned()));
    paint_corners(&mut window, [0, 0]);
    type_key(&mut window, Key::Text("4".to_owned()));
    window.update(|app, _| app.map_art.together = [2, 2]);
    tiles(&mut window, [0, 0], [3, 1]);
    tiles(&mut window, [0, 0], [1, 1]);
    type_key(&mut window, Key::Command('s'));
    let set = set(&game);
    assert_eq!(set.terrains[0].tiles[&0].name(), "n ne e s sw w nw");
    assert_eq!(set.moving.len(), 4);
    assert_eq!(set.moving[&5].frames, [5, 7]);
}

#[test]
fn a_tree_is_said_to_stand() {
    let game = game("map-depth");
    let mut window = with_map(&game);
    press(&mut window, "open-tiles");
    type_key(&mut window, Key::Text("5".to_owned()));
    assert_eq!(window.state.map_art.mark, Mark::Depth);
    tiles(&mut window, [1, 0], [2, 1]);
    let depth = |window: &Runtime<App>| -> Vec<(u32, i32)> {
        let set = window.state.tiles().unwrap().document.set();
        set.depth.iter().map(|it| (*it.0, *it.1)).collect()
    };
    assert_eq!(depth(&window), [(1, 16), (2, 16), (5, 0), (6, 0)]);
    // A press only chooses it, and its foot is moved for all of it.
    tiles(&mut window, [2, 0], [2, 0]);
    assert_eq!(depth(&window).len(), 4);
    press(&mut window, "tile-foot");
    window.update(|app, _| {
        app.change_tiles(|it, _, _| it.document.edit("Base Offset", |set| set.set_foot(2, 4, 3)));
    });
    assert_eq!(depth(&window), [(1, 13), (2, 13), (5, -3), (6, -3)]);
    type_key(&mut window, Key::Command('s'));
    assert_eq!(set(&game).depth[&5], -3);
}

/// Goes down the column to the button that makes the tiles that are missing.
fn make(window: &mut Runtime<App>) {
    let (x, y) = window.find("trial").unwrap();
    window.wheel(x, y, -2_000.0);
    settle(window);
    press(window, "make-tiles");
}

#[test]
fn a_brush_paints_all_that_it_goes_over() {
    let game = game("map-brush");
    let mut window = with_map(&game);
    press(&mut window, "open-tiles");
    type_key(&mut window, Key::Text("3".to_owned()));
    let names = |window: &Runtime<App>| -> Vec<(u32, String)> {
        let set = window.state.tiles().unwrap().document.set();
        set.terrains[0].tiles.iter().map(|it| (*it.0, it.1.name())).collect()
    };
    let named = |it: &[(u32, &str)]| -> Vec<(u32, String)> {
        it.iter().map(|it| (it.0, it.1.to_owned())).collect()
    };
    // From one tile through the next, whose other end isn't reached.
    paint(&mut window, Painter::Brush, [1, 1], [4, 1]);
    assert_eq!(names(&window), named(&[(0, "e"), (1, "w")]));
    // What is painted already can be gone over again.
    paint(&mut window, Painter::Brush, [1, 1], [1, 2]);
    assert_eq!(names(&window), named(&[(0, "e s"), (1, "w")]));

    // The other button erases, and all of a stroke is undone at once.
    window.update(|app, _| app.map_art.painter = Painter::Fill);
    tiles(&mut window, [0, 0], [3, 1]);
    assert_eq!(names(&window).len(), 8);
    let (x, y) = place(&window, [8.0, 8.0]);
    window.secondary_down(x, y);
    window.secondary_up(x, y);
    settle(&mut window);
    assert_eq!(names(&window).len(), 7);
    type_key(&mut window, Key::Command('z'));
    type_key(&mut window, Key::Command('z'));
    assert_eq!(names(&window), named(&[(0, "e s"), (1, "w")]));
}

#[test]
fn the_missing_tiles_are_drawn_into_the_picture() {
    let game = game("map-auto");
    let color = |[x, y]: [i32; 2]| [(x * 2) as u8, (y * 5) as u8, 40, 255];
    let picture = studio_core::sprite::Image::from_fn(96, 48, color);
    fs::write(game.0.join("resources/pond.png"), studio_core::sprite::png(&picture).unwrap())
        .unwrap();
    let text = TileSet::new("pond.png", [16, 16]).write();
    fs::write(game.0.join("resources/pond.tiles"), text).unwrap();
    let mut window = window_of(&game);
    open(&mut window, "resources/pond.tiles");
    type_key(&mut window, Key::Text("3".to_owned()));
    paint(&mut window, Painter::Rectangle, [1, 1], [7, 7]);
    let tiles_now = |window: &Runtime<App>| window.state.tiles().unwrap().document.set().clone();
    assert_eq!(tiles_now(&window).terrains[0].tiles.len(), 9, "one drag paints all of it");
    assert!(window.find("make-tiles").is_none(), "it says what is still to be painted");

    paint_corners(&mut window, [3, 0]);
    make(&mut window);
    assert_eq!(window.state.art.note, None);
    assert_eq!(opened(&window), "resources/pond.tiles");
    let set = tiles_now(&window);
    assert_eq!((set.terrains[0].tiles.len(), set.terrains[0].made.len()), (47, 34));
    // Everything behind the last tile, which was full, so that rows are added.
    assert_eq!(window.state.tiles().unwrap().grid(), [6, 9]);

    // They are taken out of the picture with the same step, and are saved with it.
    type_key(&mut window, Key::Command('z'));
    assert_eq!(window.state.tiles().unwrap().grid(), [6, 3]);
    window.update(|app, tx| MapAct::Redo.run(app, tx));
    settle(&mut window);
    assert_eq!((tiles_now(&window), window.state.tiles().unwrap().grid()), (set.clone(), [6, 9]));
    type_key(&mut window, Key::Command('s'));
    assert!(!window.state.is_changed());
    let saved = file(&game, "resources/pond.tiles").drawing.unwrap().sprite;
    let saved = saved.flatten(0, saved.area());
    assert_eq!([saved.width(), saved.height()], [96, 144]);
    assert_eq!(saved.get([20, 20]), color([20, 20]));
    assert!(!saved.part(Area::new(0, 48, 96, 80)).is_clear());

    // Made again, they stay where they are.
    make(&mut window);
    assert_eq!(tiles_now(&window), set);

    // Another tile stands for them, until it is the middle again.
    assert_eq!(set.terrains[0].face(), Some(7));
    let (x, _) = window.find("choose-face").unwrap();
    window.pointer_move(x, 400.0);
    window.wheel(x, 400.0, -2_000.0);
    settle(&mut window);
    press(&mut window, "choose-face");
    tiles(&mut window, [1, 0], [1, 0]);
    assert_eq!(tiles_now(&window).terrains[0].shown, Some(1));
    assert_eq!(tiles_now(&window).terrains[0].tiles, set.terrains[0].tiles, "nothing is painted");
    press(&mut window, "middle-face");
    assert_eq!(tiles_now(&window), set);

    // Trying it out changes nothing.
    make(&mut window);
    press(&mut window, "trial");
    assert_eq!(tiles_now(&window), set);
}

#[test]
fn the_outline_of_a_map_has_its_objects() {
    let game = game("map-outline");
    let mut window = with_map(&game);
    assert!(!window.state.has(Panel::Outline), "it has no objects yet");
    type_key(&mut window, Key::Text("o".to_owned()));
    tiles(&mut window, [2, 1], [4, 2]);
    settle(&mut window);
    let layer = window.state.map().unwrap().document.layer();
    press(&mut window, &format!("outline layer {layer}"));
    window.update(|app, _| {
        app.change_map(|it| it.editor.document.choose_object(None));
    });
    press(&mut window, &format!("outline object {layer} 0"));
    let document = &window.state.map().unwrap().document;
    assert_eq!((document.layer(), document.object()), (layer, Some(0)));

    // It has the same menu there as beside the map.
    window.update(|app, _| {
        app.change_map(|it| it.editor.document.choose_object(None));
    });
    ask(&mut window, &format!("outline object {layer} 0"), "Rename Object");
    letters(&mut window, "door");
    type_key(&mut window, Key::Enter);
    let objects = |window: &Runtime<App>| -> Vec<String> {
        let map = window.state.map().unwrap().map();
        map.layers[layer].objects().iter().map(|it| it.name.clone()).collect()
    };
    assert_eq!(objects(&window), ["door"]);
    ask(&mut window, &format!("outline object {layer} 0"), "Delete Object");
    assert!(objects(&window).is_empty());
}

/// The editor and a game have the same tiles for the same drawing.
#[test]
fn a_game_fits_auto_tiles_as_the_editor_does() {
    use lumen::engine::{Engine, Nowhere};
    use lumen::gamepad::Pads;
    use lumen::sound::Sound;
    use studio_core::map::{Cell, Sides, Terrain, fit};
    let game = Game::new("fitting");
    let folder = game.0.join("resources");
    let picture = png::encode_rgba8(12, 6, &[200; 12 * 6 * 4]).unwrap();
    fs::write(folder.join("land.png"), picture).unwrap();
    let mut set = TileSet::new("land.png", [1, 1]);
    // One has every shape, one only some of them, and the first goes on into the second.
    let mut grass = Terrain::new("Grass", [0; 4]);
    grass.tiles.extend((0..).zip(Sides::every()));
    grass.tiles.extend([(47, Sides::ALL), (48, Sides::ALL)]);
    grass.often.insert(47, 4);
    grass.joins.push("Wall".to_owned());
    let mut wall = Terrain::new("Wall", [0; 4]);
    let shapes = ["", "n", "e", "s", "w", "n s", "e w", "n e s w", "e se s", "n ne e"];
    wall.tiles.extend((50..).zip(shapes.map(Sides::named)));
    set.terrains = vec![grass, wall];
    fs::write(folder.join("land.tiles"), set.write()).unwrap();

    let mut map = Map::new([24, 18], [1, 1]);
    let empty = map.tile_layer("Ground", "land.tiles");
    map.layers = vec![empty.clone()];
    fs::write(folder.join("empty.map"), map.write()).unwrap();
    let (mut drawn, mut program) = (empty, String::new());
    let mut dice = 7_u32;
    for _ in 0..700 {
        let mut by_chance = || {
            dice = dice.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (dice >> 16) as i32
        };
        let at = [by_chance() % 24, by_chance() % 18];
        let (cell, name) = match by_chance() % 7 {
            0 => (Cell::default(), "null"),
            1 | 2 => (Cell::new(50), "\"Wall\""),
            _ => (Cell::new(0), "\"Grass\""),
        };
        let of = |cell: Cell| set.terrain_of(cell.tile()?).map(|it| it.0);
        if of(drawn.cell(at)) != of(cell) {
            drawn.set(at, cell);
        }
        fit(&mut drawn, &set, Area::new(at[0] - 1, at[1] - 1, 3, 3), map.area());
        program += &format!("map.setAutoTile(\"Ground\", {}, {}, {name});\n", at[0], at[1]);
    }
    let wanted = map.area().pixels().map(|at| drawn.cell(at).tile().map_or(-1, i64::from));
    let program = format!(
        "import {{ Tilemap }} from \"lumen:map\";\n\
         let map = new Tilemap(\"resources/empty.map\");\n{program}\
         let all = [];\n\
         for (let y in 0..<18) {{\n\
         for (let x in 0..<24) {{ all.push(map.getTile(0, x, y) ?? -1); }}\n\
         }}\n\
         assert all == {:?};\n",
        wanted.collect::<Vec<_>>()
    );
    let main = game.0.join("main.gs");
    fs::write(&main, program).unwrap();
    let folder = main.parent().unwrap().to_owned();
    let painter = Box::new(lumen::paint::software::Software::new(8, 8));
    let (pads, sound) = (Pads::none(), Sound::new(true));
    let engine = Engine::new(folder, painter, Box::new(Nowhere), pads, sound, [8, 8]);
    let mut played = lumen::game::Game::new(engine, false);
    played.start(&main);
    assert!(!played.has_report(), "a game has other tiles than the editor");
}

const SNAIL: &str = "import { Object } from \"lumen:scene\";
// It takes its house along.
export class Snail extends Object { speed = 8; isAsleep = false; says = \"\"; guards = null; }
";

/// Presses something in a list with the other button, and chooses from its menu.
fn ask(window: &mut Runtime<App>, row: &str, name: &str) {
    let (x, y) = window.find(row).unwrap_or_else(|| panic!("there is no `{row}`"));
    window.secondary_down(x, y);
    window.secondary_up(x, y);
    settle(window);
    choose(window, name);
}

#[test]
fn what_is_listed_beside_a_map_has_a_menu() {
    let game = game("map-menus");
    let mut window = with_map(&game);
    type_key(&mut window, Key::Text("o".to_owned()));
    tiles(&mut window, [0, 0], [1, 1]);
    tiles(&mut window, [4, 2], [5, 3]);
    let names = |window: &Runtime<App>| -> Vec<String> {
        let layer = window.state.map().unwrap().document.at_layer().unwrap();
        layer.objects().iter().map(|it| it.name.clone()).collect()
    };
    assert_eq!(names(&window), ["object 1", "object 2"]);

    // The one that is pressed is meant, and not the one that was chosen.
    ask(&mut window, "object 0", "Rename Object");
    letters(&mut window, "door");
    type_key(&mut window, Key::Enter);
    assert_eq!(names(&window), ["door", "object 2"]);
    ask(&mut window, "object 1", "Duplicate Object");
    assert_eq!(names(&window).len(), 3);
    ask(&mut window, "object 0", "Delete Object");
    assert!(!names(&window).contains(&"door".to_owned()));
    type_key(&mut window, Key::Command('z'));
    assert_eq!(names(&window)[0], "door");

    // What is typed stays with its object when another is pressed, and Escape takes none of it.
    ask(&mut window, "object 1", "Rename Object");
    letters(&mut window, "chest");
    press(&mut window, "object 0");
    assert_eq!(names(&window)[..2], ["door", "chest"]);
    ask(&mut window, "object 1", "Rename Object");
    letters(&mut window, "crate");
    type_key(&mut window, Key::Escape);
    assert_eq!(names(&window)[1], "chest");

    let layer = |window: &Runtime<App>| {
        let document = &window.state.map().unwrap().document;
        (document.layer(), document.at_layer().unwrap().name.clone())
    };
    let at = layer(&window).0;
    ask(&mut window, &format!("map-layer {at}"), "Rename Layer");
    letters(&mut window, "places");
    type_key(&mut window, Key::Enter);
    assert_eq!(layer(&window), (at, "places".to_owned()));
}

#[test]
fn what_tiles_are_marked_with_has_a_menu() {
    let game = game("mark-menus");
    let mut window = with_map(&game);
    press(&mut window, "open-tiles");
    window.update(|app, _| app.map_art.mark = Mark::Flags);
    settle(&mut window);
    for name in ["water", "ladder"] {
        press(&mut window, "add-flag");
        letters(&mut window, name);
        type_key(&mut window, Key::Enter);
    }
    let names = |window: &Runtime<App>| -> Vec<String> {
        let set = window.state.tiles().unwrap().document.set();
        set.flags.iter().map(|it| it.name.clone()).collect()
    };
    ask(&mut window, "flag 0", "Rename");
    letters(&mut window, "sea");
    type_key(&mut window, Key::Enter);
    assert_eq!(names(&window), ["sea", "ladder"]);
    ask(&mut window, "flag 1", "Delete");
    assert_eq!(names(&window), ["sea"]);
}

#[test]
fn objects_with_a_class_have_a_field_for_each_value() {
    let game = game("map-classes");
    for folder in ["objects", "sprites"] {
        fs::create_dir_all(game.0.join(folder)).unwrap();
    }
    fs::write(game.0.join("objects/snail.gs"), SNAIL).unwrap();
    let spot = "import { Object } from \"lumen:scene\";\nexport class Spot extends Object {}\n";
    fs::write(game.0.join("objects/spot.gs"), spot).unwrap();
    let snail = include_bytes!("../../../../examples/18_scenes/sprites/animals/snail.sprite");
    fs::write(game.0.join("sprites/snail.sprite"), snail).unwrap();
    let mut window = with_map(&game);
    window.update(|app, _| app.find_objects_now());
    let object = |window: &Runtime<App>| window.state.map().unwrap().document.at_object().cloned();

    // One is chosen above the map, and stands where somebody clicks.
    type_key(&mut window, Key::Text("o".to_owned()));
    press(&mut window, "map-class");
    choose_one(&mut window, "Snail");
    pull(&mut window, [41.0, 65.0], [41.0, 65.0]);
    let it = object(&window).unwrap();
    assert_eq!((it.name.as_str(), it.kind.as_str(), it.is_point()), ("Snail 1", "Snail", true));
    assert_eq!(it.at, [40, 64]);
    pull(&mut window, [88.0, 64.0], [88.0, 64.0]);
    assert_eq!(object(&window).unwrap().name, "Snail 2");

    // It can be pressed where it is seen, also far above its feet.
    window.update(|app, _| app.change_map(|it| it.editor.document.choose_object(None)).unwrap());
    pull(&mut window, [36.0, 54.0], [36.0, 54.0]);
    assert_eq!(object(&window).unwrap().name, "Snail 1");

    // Each value has the field that fits, and is only written once it is another.
    assert!(object(&window).unwrap().values.is_empty());
    assert!(window.find_by_role("button", "speed").is_ok(), "it has its name, not what is in it");
    press(&mut window, "value-of speed");
    letters(&mut window, "fast");
    type_key(&mut window, Key::Enter);
    assert!(object(&window).unwrap().values.is_empty(), "a speed is a number");
    assert!(window.state.art.note.as_ref().unwrap().contains("is a number"));
    press(&mut window, "value-of speed");
    letters(&mut window, "12");
    type_key(&mut window, Key::Enter);
    press(&mut window, "value-of isAsleep");
    press(&mut window, "link 3");
    choose_one(&mut window, "Snail 2");
    let named = |name: &str, it| (name.to_owned(), it);
    let guards = named("guards", MapValue::Object("Snail 2".to_owned()));
    let isnt = named("isAsleep", MapValue::Is(true));
    let all = [named("speed", MapValue::Number(12.0)), isnt.clone(), guards.clone()];
    assert_eq!(object(&window).unwrap().values, all);
    press(&mut window, "value-back speed");
    assert_eq!(object(&window).unwrap().values, [isnt, guards]);

    // Another kind, one that is typed, and back.
    press(&mut window, "object-kind");
    choose_one(&mut window, "Spot");
    assert_eq!(object(&window).unwrap().kind, "Spot");
    press(&mut window, "object-kind");
    choose(&mut window, "Other…");
    letters(&mut window, "door");
    type_key(&mut window, Key::Enter);
    assert_eq!(object(&window).unwrap().kind, "door");
    assert!(!MapAct::OpenClass.can(&window.state));
    press(&mut window, "object-kind");
    choose_one(&mut window, "Snail");

    press(&mut window, "open-class");
    assert_eq!(opened(&window), "objects/snail.gs");
    let text = window.state.text().unwrap();
    let [from, to] = text.caret();
    assert_eq!(&text.text()[from.min(to)..from.max(to)], "Snail");
}

#[test]
fn a_game_without_classes_has_objects_as_before() {
    let mut window = with_map(&game("map-no-classes"));
    window.update(|app, _| app.find_objects_now());
    type_key(&mut window, Key::Text("o".to_owned()));
    assert!(window.find("map-class").is_none() && window.find("class-list").is_none());
    tiles(&mut window, [2, 1], [4, 2]);
    press(&mut window, "object-kind");
    letters(&mut window, "door");
    type_key(&mut window, Key::Enter);
    let object = window.state.map().unwrap().document.at_object().cloned().unwrap();
    assert_eq!((object.name.as_str(), object.kind.as_str()), ("object 1", "door"));
}

/// Chooses one of several in a menu.
fn choose_one(window: &mut Runtime<App>, name: &str) {
    let [x, y, w, h] = window.find_by_role("menuitemradio", name).unwrap().rect;
    window.pointer_down(x + w / 2.0, y + h / 2.0);
    window.pointer_up(x + w / 2.0, y + h / 2.0);
    settle(window);
}
