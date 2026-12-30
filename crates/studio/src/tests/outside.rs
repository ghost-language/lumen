//! Edits images in another app, and has them back.

use std::path::Path;

use rune::OpenPathError;
use studio_core::map::TILES_ENDING;
use studio_core::sprite::{Cel, Image, Rgba, Sprite, SpriteFile, from_png, png as png_of};

use super::explorer::{CMD, type_with};
use super::*;
use crate::saving::Bar;

const RED: Rgba = [255, 0, 0, 255];
const BLUE: Rgba = [0, 0, 255, 255];

fn window_of(game: &Game, editor: Option<&str>) -> Runtime<App> {
    let settings = Settings { image_editor: editor.map(PathBuf::from), ..Settings::default() };
    window_with(settings, Some(game.0.join(".settings/settings")), Some(game))
}

fn plain(width: i32, height: i32, color: Rgba) -> Image {
    Image::from_fn(width, height, |_| color)
}

fn show(window: &mut Runtime<App>, path: &str) {
    window.update(|app, _| app.open_and_keep(path));
    settle(window);
    assert_eq!(opened(window), path);
}

/// Opens what is seen in another app, and answers the file that got.
fn edit(window: &mut Runtime<App>) -> PathBuf {
    window.update(|app, tx| {
        assert!(Command::EditOutside.can(app));
        Command::EditOutside.run(app, tx);
    });
    settle(window);
    let [asked] = &window.take_path_requests()[..] else { panic!("it is opened once") };
    asked.path.clone()
}

/// Saves an image as another app does, and comes back.
fn save(window: &mut Runtime<App>, place: &Path, image: &Image) {
    write_later(place, &png_of(image).unwrap());
    window.update(|app, _| app.catch_up());
    settle(window);
}

/// Writes a file as if some time had gone by, as two that are written at once look like one.
fn write_later(place: &Path, bytes: &[u8]) {
    let was = fs::metadata(place).unwrap().modified().unwrap();
    fs::write(place, bytes).unwrap();
    let file = fs::File::options().write(true).open(place).unwrap();
    file.set_modified(was + Duration::from_secs(2)).unwrap();
}

/// A sprite of 4 by 4 pixels with two layers, whose upper one has a red pixel.
fn layered(game: &Game) {
    let mut sprite = Sprite::from_image(plain(4, 4, BLUE));
    sprite.add_layer(Some(0));
    sprite.layers[1].name = "Eyes/Mouth".to_owned();
    sprite.put(1, 0, Cel { at: [2, 1], image: plain(1, 1, RED), opacity: 200 });
    let bytes = SpriteFile::new(sprite).write().unwrap();
    fs::write(game.0.join("resources/face.sprite"), bytes).unwrap();
}

#[test]
fn a_layer_is_edited_in_another_app_and_comes_back() {
    let game = Game::new("outside-layer");
    layered(&game);
    let mut window = window_of(&game, None);
    show(&mut window, "resources/face.sprite");
    window.update(|app, _| {
        app.change_sprite(|it, _| it.document.go_to_layer(1));
    });
    let place = edit(&mut window);
    assert_eq!(place.file_name().unwrap(), "face - Eyes-Mouth.png");
    assert!(!place.starts_with(game.0.join("resources")), "the game has no file of it");
    // It is as large as the canvas, with the pixel where it is, and nothing of how much is seen.
    let mut image = from_png(&fs::read(&place).unwrap()).unwrap();
    assert_eq!([image.width(), image.height()], [4, 4]);
    assert_eq!((image.get([2, 1]), image.get([0, 0])), (RED, [0; 4]));

    image.set([0, 0], RED);
    save(&mut window, &place, &image);
    let cel = |window: &Runtime<App>| {
        let editor = window.state.sprite().unwrap();
        let cel = editor.sprite().cel(1, 0).unwrap();
        (cel.image.get([0, 0]), cel.opacity, editor.document.is_changed())
    };
    assert_eq!(cel(&window), (RED, 200, true));
    // Nothing is taken twice, and one step back is as it was.
    window.update(|app, _| app.catch_up());
    type_key(&mut window, Key::Command('z'));
    assert!(!window.state.sprite().unwrap().document.is_changed());

    // It is taken while the window is only looked at, too.
    image.set([3, 3], RED);
    write_later(&place, &png_of(&image).unwrap());
    wait_until(&mut window, "it is taken", App::is_changed);

    // Another size doesn't fit beside the other layer.
    save(&mut window, &place, &plain(5, 4, RED));
    let note = window.state.art.note.clone().unwrap();
    assert!(note.contains("is 5 by 4 pixels, and the canvas 4 by 4"), "{note}");
}

#[test]
fn what_was_closed_meanwhile_is_opened_again() {
    let game = Game::new("outside-closed");
    layered(&game);
    let mut window = window_of(&game, None);
    show(&mut window, "resources/face.sprite");
    let place = edit(&mut window);
    window.update(|app, _| app.close_shown());
    settle(&mut window);
    window.update(|app, _| app.catch_up());
    assert!(window.state.tabs.every().all(|it| it.path() != "resources/face.sprite"));
    save(&mut window, &place, &plain(4, 4, RED));
    assert_eq!(opened(&window), "resources/face.sprite");
    assert!(window.state.is_changed());
}

#[test]
fn an_image_of_the_game_is_opened_itself_in_the_chosen_app() {
    let game = Game::new("outside-itself");
    let mut window = window_of(&game, Some("/Applications/Aseprite.app"));
    show(&mut window, "resources/hero.png");
    window.update(|app, tx| Command::EditOutside.run(app, tx));
    settle(&mut window);
    let [asked] = &window.take_open_with_requests()[..] else { panic!("it is opened once") };
    assert_eq!(asked.application, Path::new("/Applications/Aseprite.app"));
    assert_eq!(
        asked.paths,
        [window.state.project.as_ref().unwrap().folder.join("resources/hero.png")]
    );
    assert!(!window.state.has_outside());

    window.set_headless_open_with_error(Some(OpenPathError::Unsupported));
    window.update(|app, tx| Command::EditOutside.run(app, tx));
    settle(&mut window);
    let problem = window.state.problem.clone().unwrap();
    assert!(problem.starts_with("can't open `Aseprite`: "), "{problem}");
}

#[test]
fn a_tileset_is_edited_in_another_app() {
    let game = maps::game("outside-tiles");
    let mut window = window_of(&game, None);
    make_tiles(&mut window);
    let place = edit(&mut window);
    assert_eq!(place.file_name().unwrap(), "land.png");
    // It has only one layer, so it can be larger afterwards.
    save(&mut window, &place, &plain(64, 48, RED));
    assert_eq!(window.state.tiles().unwrap().grid(), [4, 3]);
    type_key(&mut window, Key::Command('z'));
    assert_eq!(window.state.tiles().unwrap().grid(), [4, 2]);
    type_with(&mut window, Key::Command('z'), Mods { shift: true, ..CMD });
    assert_eq!(window.state.tiles().unwrap().grid(), [4, 3]);
}

/// Makes a tileset with a copy of `land.png`, and goes to its tiles.
fn make_tiles(window: &mut Runtime<App>) {
    window.update(|app, tx| Command::NewTiles.run(app, tx));
    settle(window);
    press(window, "first-image");
    choose(window, "land.png");
    press(window, "Create");
    assert_eq!(opened(window), format!("resources/land.{TILES_ENDING}"));
    if window.state.tiles().is_none() {
        press(window, "mode Set Up");
    }
}

#[test]
fn a_tileset_says_when_the_image_it_was_copied_from_has_changed() {
    let game = maps::game("outside-source");
    let mut window = window_of(&game, None);
    make_tiles(&mut window);
    let land = game.0.join("resources/land.png");
    let bar = |window: &Runtime<App>| {
        let work = window.state.opened().unwrap().content.work().unwrap();
        work.upkeep().bar.clone()
    };
    let there = Some(Bar::Source("land.png".to_owned()));
    let write = |window: &mut Runtime<App>, image: &Image| {
        write_later(&land, &png_of(image).unwrap());
        window.update(|app, _| app.catch_up());
        settle(window);
    };
    assert_eq!(bar(&window), None);

    write(&mut window, &plain(64, 48, RED));
    assert_eq!(bar(&window), there);
    press(&mut window, "Update Image");
    assert_eq!((bar(&window), window.state.tiles().unwrap().grid()), (None, [4, 3]));
    // One step back is the image from before, which is another one than the file again.
    type_key(&mut window, Key::Command('z'));
    assert_eq!(window.state.tiles().unwrap().grid(), [4, 2]);
    window.update(|app, _| app.catch_up());
    settle(&mut window);
    assert_eq!(bar(&window), there);

    press(&mut window, "Keep Current");
    assert_eq!((bar(&window), window.state.tiles().unwrap().grid()), (None, [4, 2]));
    write(&mut window, &plain(64, 32, BLUE));
    assert_eq!(bar(&window), there);

    // It is asked for when the file is opened, too, and goes with an image that is moved.
    type_key(&mut window, Key::Command('s'));
    window.update(|app, _| app.close_shown());
    settle(&mut window);
    show(&mut window, "resources/land.tiles");
    assert_eq!(bar(&window), there);
    // Once it is gone, there is nothing to say.
    fs::remove_file(&land).unwrap();
    window.update(|app, _| app.catch_up());
    assert_eq!(bar(&window), None);
}

#[test]
fn particles_have_their_image_edited_in_another_app() {
    let game = Game::new("outside-particles");
    let mut window = window_of(&game, None);
    let text = r#"{ "format": "lumen-particles", "version": 1, "image": "dot.png",
        "files": { "dot.png": "DOT" } }"#;
    let dot = studio_core::base64::encode(&png_of(&plain(2, 2, BLUE)).unwrap());
    fs::write(game.0.join("resources/dust.particles"), text.replace("DOT", &dot)).unwrap();
    window.update(|app, _| app.catch_up());
    show(&mut window, "resources/dust.particles");
    let it = window.state.particles().unwrap();
    println!(
        "{:?} {:?} {:?}",
        it.settings().image,
        it.inside,
        it.image.as_ref().map(|it| it.is_ok())
    );
    let place = edit(&mut window);
    assert_eq!(place.file_name().unwrap(), "dot.png");
    save(&mut window, &place, &plain(3, 3, RED));
    let image = |window: &Runtime<App>| {
        let editor = window.state.particles().unwrap();
        let name = editor.settings().image.clone().unwrap();
        from_png(studio_core::pack::get(&editor.inside, &name).unwrap()).unwrap().width()
    };
    assert_eq!(image(&window), 3);
    type_key(&mut window, Key::Command('z'));
    assert_eq!(image(&window), 2);
}
