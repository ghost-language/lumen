//! Runs small games with the program itself, without a window.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A folder for one test, which is gone after it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let folder = std::env::temp_dir().join(format!("lumen-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }

    fn file(&self, name: &str, text: &str) -> &Folder {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
        self
    }

    /// Runs a program in the folder, which also keeps what it saves.
    fn run(&self, program: &Path, arguments: &[&str]) -> Output {
        Command::new(program)
            .args(arguments)
            .current_dir(&self.0)
            .env(
                "LUMEN_HEADLESS",
                std::env::var("LUMEN_HEADLESS").unwrap_or_else(|_| "1".to_owned()),
            )
            .env("HOME", &self.0)
            .env("APPDATA", self.0.join("data"))
            .env("LOCALAPPDATA", self.0.join("cache"))
            .env_remove("XDG_DATA_HOME")
            .env_remove("XDG_CACHE_HOME")
            .output()
            .unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.0);
    }
}

fn lumen() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_lumen"))
}

fn said(output: &Output) -> String {
    let text = [&output.stdout[..], &output.stderr[..]].concat();
    String::from_utf8_lossy(&text).replace('\r', "")
}

#[test]
fn everything_can_be_called() {
    let folder = Folder::new("everything");
    let game = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/everything");
    let output = folder.run(lumen(), &[game]);
    assert_eq!(said(&output).trim(), "everything works");
    assert!(output.status.success());
}

/// What a game that fails says, and that it ends for it.
fn fails(name: &str, program: &str, wanted: &str) {
    let folder = Folder::new(name);
    folder
        .file("main.gs", program)
        .file("sounds/blip.wav", "")
        .file("theme.song", include_str!("everything/theme.song"))
        .file("bad.wgsl", "fn paint(pixel: Pixel) -> vec4f {\n    return vec3f(1.0);\n}\n");
    let sprite = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/everything/hero.sprite");
    std::fs::copy(sprite, folder.0.join("hero.sprite")).unwrap();
    let blip = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/everything/blip.wav");
    std::fs::copy(blip, folder.0.join("tick.wav")).unwrap();
    for (name, old, new) in [("town.map", "", ""), ("lost.map", "town.tiles", "towm.tiles")] {
        folder.file(name, &include_str!("everything/town.map").replace(old, new));
    }
    folder.file("town.tiles", include_str!("everything/town.tiles"));
    let lost = "{ \"format\": \"lumen-particles\", \"version\": 1, \"image\": \"hera.sprite\" }";
    folder.file("fire.particles", lost).file("smoke.particles", "{}");
    for (name, below) in [("one", "two"), ("two", "one"), ("lone", "gone")] {
        let text = lost.replace("image", "subEmitter").replace("hera.sprite", below);
        let text = text.replace(below, &format!("{below}.particles"));
        folder.file(&format!("{name}.particles"), &text);
    }
    let output = folder.run(lumen(), &["."]);
    let said = said(&output);
    assert!(said.contains(wanted), "{name} should say\n{wanted}\nbut says\n{said}");
    assert_eq!(output.status.code(), Some(1), "{name}");
}

#[test]
fn failures_are_reported_where_they_are() {
    let import = "import canvas, { Shader } from \"lumen:canvas\";\nimport \"lumen:color\";\nimport \"lumen:keyboard\";\n\
                  import \"lumen:filesystem\";\nimport { Image, Sprite } from \"lumen:image\";\n\
                  import { Tilemap } from \"lumen:map\";\n";
    let cases = [
        ("syntax", "function draw( {}", "syntax error: "),
        ("top", "let x = null;\nx.y;", "property error: `x` is null, so it has no `y`"),
        ("load", "function load() { throw new Error(\"no\"); }", "= in load()"),
        (
            "draw",
            "function draw() { canvas.line(1, 2); }",
            "`canvas.line()` expects at least 2 points, each an x and a y, got 2 numbers",
        ),
        (
            "argument",
            "function update() { canvas.print(1, \"a\", 2); }",
            "`canvas.print()` expects argument 2 to be a number, got a string",
        ),
        ("key", "function update() { keyboard.isDown(\"Spcae\"); }", "did you mean `Space`?"),
        (
            "color",
            "function draw() { canvas.setColor(color.hex(\"zz\")); }",
            "can't read `zz` as a color",
        ),
        ("mode", "function draw() { canvas.setBlendMode(\"ad\"); }", "did you mean \"add\"?"),
        ("setting", "new canvas.Particles({ sped: 5 });", "did you mean `speed`?"),
        ("range", "new canvas.Particles({ speed: [1, 2, 3] });", "can't use this for `speed`"),
        (
            "least",
            "new canvas.Particles({ lifetime: -1 });",
            "it takes a number from 0 up, or a list",
        ),
        (
            "shape",
            "new canvas.Particles({ shape: \"round\" });",
            "\"square\", \"circle\" or \"glow\"",
        ),
        (
            "playback",
            "new canvas.Particles({ playback: \"onec\" });",
            "\"loop\", \"lifetime\" or \"random\"",
        ),
        (
            "no-sprite",
            "new canvas.Particles({ animation: \"walk\" });",
            "can't show `walk`, because the particles have no sprite",
        ),
        (
            "no-animation",
            "new canvas.Particles({ animation: \"wakl\", image: new Sprite(\"hero.sprite\") });",
            "did you mean \"walk\"?",
        ),
        (
            "no-image",
            "new canvas.Particles({ image: \"a.png\" });",
            "it takes an `Image` or a `Sprite`",
        ),
        (
            "particles",
            "new canvas.Particles(\"fire.partciles\");",
            "did you mean `fire.particles`?",
        ),
        (
            "particles-image",
            "new canvas.Particles(\"fire.particles\");",
            "its image `hera.sprite` can't be read: there is no such file",
        ),
        (
            "no-particles",
            "new canvas.Particles(\"smoke.particles\");",
            "can't load `smoke.particles`: it has no particles of Lumen in it",
        ),
        (
            "particles-round",
            "new canvas.Particles(\"one.particles\");",
            "its sub-emitter `one.particles` can't be read: it leads back to the same file",
        ),
        (
            "particles-below",
            "new canvas.Particles(\"lone.particles\");",
            "its sub-emitter `gone.particles` can't be read: there is no such file",
        ),
        (
            "particles-sub-emitter",
            "new canvas.Particles({ subEmitter: \"sparks.particles\" });",
            "it takes `Particles`, or `null`",
        ),
        (
            "particles-setting",
            "new canvas.Particles({}, { rate: 3 });",
            "expects argument 1 to be the path of a `.particles` file, got a map",
        ),
        (
            "undo",
            "function draw() { canvas.scale(0); canvas.toWorld(1, 1); }",
            "can't undo the current transform",
        ),
        ("asset", "let image = new Image(\"sounds/blip.wv\");", "did you mean `blip.wav`?"),
        (
            "animation",
            "let hero = new Sprite(\"hero.sprite\"); function load() { hero.play(\"wakl\"); }",
            "can't play `wakl`, because `hero.sprite` has no such one",
        ),
        (
            "song",
            "import { Source } from \"lumen:audio\"; new Source(\"theme.song\").getTrackVolume(\"Leed\");",
            "did you mean \"Lead\"?",
        ),
        (
            "track",
            "import { Source } from \"lumen:audio\"; new Source(\"tick.wav\").getTempo();",
            "can only be used on a `.song`",
        ),
        ("sprite", "new Sprite(\"bad.wgsl\");", "can't load `bad.wgsl`: it is not a PNG"),
        (
            "layer",
            "let map = new Tilemap(\"town.map\"); map.getTile(\"grund\", 0, 0);",
            "can't find the layer `grund` in `town.map`",
        ),
        (
            "place",
            "let map = new Tilemap(\"town.map\"); map.setTile(\"ground\", 4, 0, 0);",
            "can't change (4, 0), which is outside the map",
        ),
        (
            "tile",
            "let map = new Tilemap(\"town.map\"); map.setTile(\"ground\", 0, 0, 6);",
            "can't use tile 6, which the sheet doesn't have",
        ),
        (
            "auto tile",
            "let map = new Tilemap(\"town.map\"); map.setAutoTile(\"ground\", 0, 0, \"Pathh\");",
            "can't find the auto tile `Pathh` in the tileset of `ground`",
        ),
        (
            "number",
            "let map = new Tilemap(\"town.map\"); map.getTile(3, 0, 0);",
            "can't find layer 3 in `town.map`",
        ),
        (
            "sorted",
            "let map = new Tilemap(\"town.map\"); function draw() { map.drawSorted([{ y: 1 }]); }",
            "expects argument 1 to be a list of maps such as { y: hero.y, draw: drawHero }",
        ),
        (
            "tiles",
            "new Tilemap(\"lost.map\");",
            "can't load `lost.map`: `towm.tiles`, which it uses, can't be read: there is no such file",
        ),
        ("save", "function load() { filesystem.read(\"../secret\"); }", "can't reach `../secret`"),
        ("shader", "let shader = new Shader(\"bad.wgsl\");", "can't use `bad.wgsl:2`: "),
    ];
    for (name, program, wanted) in cases {
        fails(name, &format!("{import}{program}\n"), wanted);
    }
}

#[test]
fn a_game_can_end_itself() {
    let folder = Folder::new("exit");
    folder.file("main.gs", "import \"ghost:os\";\nfunction update() { os.exit(3); }\n");
    assert_eq!(folder.run(lumen(), &["main.gs"]).status.code(), Some(3));
}

const GAME: &str = "import \"lumen:filesystem\";\nimport \"lumen:lumen\";\nimport { word } from \"words/one\";\n\
                    function update() { console.log(word, filesystem.readAsset(\"words/two.txt\")); lumen.quit(); }\n";

#[test]
fn a_game_is_one_file_if_it_should_be() {
    let folder = Folder::new("ship");
    folder.file("game/main.gs", GAME).file("game/words/one.gs", "export let word = \"one\";\n");
    folder.file("game/words/two.txt", "two");
    let works = |output: &Output| {
        assert_eq!(said(output).trim(), "one two");
        assert!(output.status.success());
    };
    works(&folder.run(lumen(), &["game"]));

    let output = folder.run(lumen(), &["package", "game"]);
    assert_eq!(said(&output).trim(), "packaged game -> game.lumen");
    works(&folder.run(lumen(), &["game.lumen"]));

    let name = format!("play{}", std::env::consts::EXE_SUFFIX);
    let output = folder.run(lumen(), &["build", "game", "-o", &name]);
    assert_eq!(said(&output).trim(), format!("built game -> {name}"));
    std::fs::remove_dir_all(folder.0.join("game/words")).unwrap();
    // Whatever it is called with is for the game.
    works(&folder.run(&folder.0.join(&name), &["-h"]));

    // The cut-off end of an archive is noticed.
    let archive = std::fs::read(folder.0.join("game.lumen")).unwrap();
    std::fs::write(folder.0.join("half.lumen"), &archive[..archive.len() / 2]).unwrap();
    let output = folder.run(lumen(), &["half.lumen"]);
    assert_eq!(
        said(&output).trim(),
        "error: can't unpack `half.lumen`: it is damaged, or not a game"
    );
}

#[test]
fn the_command_says_what_it_needs() {
    let folder = Folder::new("command");
    folder.file("pong/main.gs", "").file("empty/readme.txt", "");
    let cases: [(&[&str], &str); 10] = [
        (
            &[],
            "error: there is no `main.gs` here; run `lumen <file|directory|archive>`, or `lumen -h` for more",
        ),
        (&["pnog"], "error: can't find `pnog`; did you mean `pong`?"),
        (&["empty"], "error: there is no `main.gs` in `empty`, which is where a game starts"),
        (&["--fast"], "error: there is no flag `--fast`; `lumen -h` lists them"),
        (
            &["build"],
            "error: usage: lumen build <directory> [--target mac|windows|linux] [-o output]",
        ),
        (&["package", "pong", "-o"], "error: usage: lumen package <directory> [-o output]"),
        (
            &["build", "pong", "--target", "amiga"],
            "error: can't build for `amiga`; a target is `mac`, `windows` or `linux`",
        ),
        (
            &["build", "pong", "--target", if cfg!(windows) { "linux" } else { "windows" }],
            if cfg!(windows) {
                "error: can't build for Linux, because this Lumen was installed without the other \
                 systems; the one that comes with Lumen Studio has them"
            } else {
                "error: can't build for Windows, because this Lumen was installed without the \
                 other systems; the one that comes with Lumen Studio has them"
            },
        ),
        (
            &["package", "empty"],
            "error: there is no `main.gs` in `empty`, which is where a game starts",
        ),
        (&["package", "none"], "error: can't read `none`: there is no such file"),
    ];
    for (arguments, wanted) in cases {
        let output = folder.run(lumen(), arguments);
        assert_eq!(said(&output).trim(), wanted);
        assert_eq!(output.status.code(), Some(1));
    }
    assert_eq!(
        said(&folder.run(lumen(), &["-v"])).trim(),
        concat!("lumen ", env!("CARGO_PKG_VERSION"))
    );
}
