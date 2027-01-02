// Calls everything that Lumen has, once at least, and checks what it answers.
import "lumen:color";
import "lumen:lumen";
import "lumen:mouse";
import "lumen:timer";
import "lumen:editor";
import "lumen:system";
import "lumen:window";
import "lumen:joystick";
import "lumen:keyboard";
import "lumen:filesystem";
import font, { Font } from "lumen:font";
import audio, { Source } from "lumen:audio";
import { Tilemap, PathGrid } from "lumen:map";
import { game, Scene, Camera, Entity, Script } from "lumen:scene";
import { Image, Sprite, Animation, Spritesheet } from "lumen:image";
import canvas, { Quad, Shader, Target, Particles } from "lumen:canvas";

function is(found, wanted) {
    if (found != wanted) { throw new Error(`${found} should be ${wanted}`); }
}

function near(found, wanted) {
    if ((found - wanted).abs() > 0.001) { throw new Error(`${found} should be near ${wanted}`); }
}

let didLoad = false;

function load() {
    didLoad = true;
    colors();
    files();
    images();
    animations();
    sprites();
    maps();
    fonts();
    windows();
    input();
    sounds();
    engine();
    scenes();
}

class Box extends Entity {
    width = 10;
    height = 10;
    updates = 0;
    touched = 0;

    update(dt) { this.updates++; }
    touch(other) { this.touched++; }
}

class Wait extends Script {
    begin() { this.owner.name = "waited for"; }
}

function scenes() {
    game.title = "Scenes";
    is(window.title, "Scenes");
    is(game.scene, null);
    game.add(new Script());
    game.go("hall", { guests: 2 });
}

// Once the first frame has made the scene that `scenes()` asked for.
function inHall(frame) {
    let { scene } = game;
    if (frame == 1) {
        is([scene is Scene, scene.name, scene.entities, scene.map, scene.guests], [true, "hall", [], null, 2]);
        let box = scene.add(new Box());
        scene.add(new Box()).name = "other";
        is([box.scene == scene, box.isRemoved], [true, false]);
        is(box.add(new Wait()).owner, box);
        box.x = 20;
        box.y = 20;
        let moved = box.move(1, 1);
        is([moved.x, moved.y], [box.x, box.y]);
        is([scene.find("other").name, scene.find(Box) == box], ["other", true]);
        scene.camera.zoom = 2;
        scene.camera.follow(box);
        scene.camera.follow(null);
        scene.camera.lookAt(0, 0);
        let { camera } = scene;
        is(camera is Camera, true);
        is(camera.toScreen(...camera.toWorld(30, 40)), [30, 40]);
        is([camera.width, camera.height], [window.width / 2, window.height / 2]);
    }
    if (frame == 2) {
        let box = scene.find("waited for");
        is(box.updates, 1);
        box.remove();
    }
    if (frame == 3) { is(scene.entities.length(), 1); }
}

function colors() {
    is(color.red.toHex(), "#e03c3cff");
    is(color.rgb(1, 2, 3).toHex(), "#010203ff");
    let mixed = color.rgba(10, 20, 30, 0.5);
    is([mixed.getRed(), mixed.getGreen(), mixed.getBlue()], [10, 20, 30]);
    is(mixed.getAlpha(), 127);
    is(color.hex("#f0a").toHex(), "#ff00aaff");
    is(color.hsl(120, 1, 0.5).toHex(), "#00ff00ff");
    is(color.white.withAlpha(0.2).getAlpha(), 51);
    is(color.black.lerp(color.white, 0.5).getRed(), 128);
    is(color.white.toString(), `${color.white}`);
}

function files() {
    filesystem.setIdentity("lumen-test");
    is(filesystem.getSaveDirectory().endsWith("lumen-test"), true);
    filesystem.write("a/b.txt", "one");
    filesystem.append("a/b.txt", " two");
    is(filesystem.read("a/b.txt"), "one two");
    is(filesystem.exists("a/b.txt"), true);
    is(filesystem.getDirectoryItems("a"), ["b.txt"]);
    filesystem.remove("a/b.txt");
    is(filesystem.read("a/b.txt"), null);
    filesystem.remove("a/b.txt");
    filesystem.createDirectory("c/d");
    is(filesystem.getDirectoryItems("c"), ["d"]);
    is(filesystem.getDirectoryItems("nowhere"), []);
    is(filesystem.readAsset("wave.wgsl").contains("Numbers"), true);
}

function images() {
    let image = new Image("player.png");
    is([image.getWidth(), image.getHeight()], image.getDimensions());
    is(image.toString().contains("player.png"), true);
    is(type(image.getPixel(3, 3)), type(color.white));
    image.setFilter("linear");
    image.setFilter("nearest");
    let part = image.clip(2, 3, 8);
    is(part.getDimensions(), [8, 8]);

    let quad = new Quad(1, 2, 3, 4);
    is([quad.getX(), quad.getY(), quad.getWidth(), quad.getHeight()], [1, 2, 3, 4]);
    quad.setViewport(5, 6, 7, 8);
    is(quad.getX(), 5);

    let sheet = new Spritesheet("player.png", 8);
    is(sheet.getCount(), sheet.getColumns() * sheet.getRows());
    is(sheet.getFrameDimensions(), [sheet.getFrameWidth(), sheet.getFrameHeight()]);
    is(sheet.getImage().getWidth(), image.getWidth());
    is(sheet.getQuad(1).getX(), 8);
}

function paths() {
    let grid = new PathGrid(5, 4);
    is([`${grid}`, grid.getColumns(), grid.getRows()], ["PathGrid: 5x4 cells, 0 solid", 5, 4]);
    is(grid.findPath(0, 0, 4, 0), [[1, 0], [2, 0], [3, 0], [4, 0]]);
    is(grid.findPath(0, 0, 2, 2), [[1, 1], [2, 2]]);
    is(grid.findPath(0, 0, 1, 1, { diagonals: false }).length(), 2);
    is([grid.findPath(1, 1, 1, 1), grid.findPath(0, 0, 9, 0), grid.findPath(-1, 0, 2, 0)], [[], null, null]);

    // A wall with a gap at the bottom, past which nobody goes slanted.
    for (let row in 0..2) { grid.setSolid(2, row, true); }
    is([grid.isSolid(2, 1), grid.isSolid(2, 3), grid.isSolid(5, 0)], [true, false, true]);
    is(grid.findPath(1, 2, 3, 2), [[1, 3], [2, 3], [3, 3], [3, 2]]);
    grid.setSolid(2, 3, true);
    is([grid.findPath(0, 0, 4, 0), grid.findPath(0, 0, 4, 0, { nearest: true })], [null, [[1, 0]]]);
    is([grid.findPath(0, 0, 2, 0), grid.findPath(0, 0, 2, 0, { nearest: true })], [null, [[1, 0]]]);
    // Somebody who is in a wall gets out of it.
    is(grid.findPath(2, 0, 4, 0), [[3, 0], [4, 0]]);

    // It goes around what is slow, unless that is further still.
    let field = new PathGrid(3, 3);
    field.setCost(1, 0, 5);
    is([field.getCost(1, 0), field.getCost(0, 0), field.getCost(3, 0)], [5, 1, null]);
    is(field.findPath(0, 0, 2, 0), [[1, 1], [2, 0]]);
    field.setCost(1, 1, 50);
    is(field.findPath(0, 0, 2, 0, { limit: 100 }), [[0, 1], [1, 2], [2, 1], [2, 0]]);
    field.setCost(1, 0, 0.5);
    is(field.findPath(0, 0, 2, 0), [[1, 0], [2, 0]]);
    is(field.findPath(0, 0, 2, 0, { limit: 1 }), null);

    // The game is asked about each cell once, and never about the one that somebody is on.
    let asked = [];

    let canEnter = (column, row) => {
        asked.push([column, row]);

        return column != 1 or row == 2;
    };

    is(field.findPath(0, 0, 2, 0, { canEnter }), [[0, 1], [1, 2], [2, 1], [2, 0]]);
    // Others can be passed, but nobody squeezes through between two walls.
    let others = [[1, 0], [0, 1]];
    let isFree = (column, row) => !others.contains([column, row]);
    is(new PathGrid(3, 3).findPath(0, 0, 1, 1, { canEnter: isFree }), [[1, 1]]);
    let closed = new PathGrid(3, 3);
    for (let [column, row] in others) { closed.setSolid(column, row, true); }
    is(closed.findPath(0, 0, 1, 1), null);
    is([asked.contains([0, 0]), asked.length() == new Set(asked.map((it) => `${it}`)).length()], [false, true]);

    // What fails in there fails here, and the grid goes on.
    let failed = null;
    try {
        field.findPath(0, 0, 2, 2, { canEnter: () => { throw new Error("nobody knows"); } });
    } catch (error) { failed = error.message; }
    is([failed, field.findPath(0, 0, 0, 1)], ["nobody knows", [[0, 1]]]);

    // On a map somebody has a size, and goes straight where nothing is in the way.
    let town = new Tilemap("town.map");
    is(new PathGrid(town).isSolid(1, 0), false);
    is(town.findPath(1, 7, 4, 4, 27, 13), [{ x: 27, y: 13 }]);
    is(town.findPath(1, 1, 4, 4, 1, 1), []);
    // Tile 1 is as high as a half, from its top, so the way is below it.
    let path = town.findPath(1, 0, 6, 2, 17, 0);
    is(path.last(), { x: 17, y: 0 });
    is(path.some((it) => it.y >= 3), true);
    is([town.findPath(1, 0, 6, 2, 9, 0), town.findPath(1, 1, 2, 2, 90, 1)], [null, null]);
    is(town.findPath(1, 0, 6, 2, 9, 0, { nearest: true }).length() > 0, true);
    for (let { x, y } in town.findPath(1, 1, 2, 2, 18, 1, { diagonals: false, costs: { wet: 3 } })) {
        is(town.isSolid(x, y, 2, 2), false);
    }
    is(town.findPath(1, 7, 4, 4, 27, 7, { canEnter: (column, row) => column != 2 }), null);
    for (let column in 0..3) { town.setTile("ground", column, 0, 1); }
    is([town.findPath(1, 0, 2, 2, 26, 0) == null, town.findPath(1, 4, 2, 2, 26, 4)], [true, [{ x: 26, y: 4 }]]);
}

function maps() {
    paths();
    let town = new Tilemap("town.map");
    is(`${town}`, "Tilemap: town.map, 4x3 tiles, 3 layers");
    is([town.getWidth(), town.getHeight(), town.getDimensions()], [32, 18, [32, 18]]);
    is([town.getColumns(), town.getRows()], [4, 3]);
    is([town.getTileWidth(), town.getTileHeight()], [8, 6]);
    is(town.getLayers(), ["ground", "things", "bridge"]);

    is([town.getTile("ground", 2, 0), town.getTile("ground", 3, 0)], [2, null]);
    is([town.getTile("ground", -1, 0), town.getTile("bridge", 1, 1)], [null, 3]);
    is(town.getValues("ground", 2, 0), { "kind": "water", "deep": 1.5 });
    is([town.getValues("ground", 0, 0), town.getValues("ground", 3, 0)], [{}, null]);
    is(town.toTile(8, 5.9), [1, 0]);
    is(town.toTile(-1, 6), [-1, 1]);

    // Tile 1 is solid, a bridge goes over it, and nobody leaves the map.
    is([town.isSolid(8, 0), town.isSolid(8, 6), town.isSolid(0, 0)], [true, false, false]);
    is([town.isSolid(0, 0, 8, 6), town.isSolid(1, 0, 8, 6), town.isSolid(1, 6, 8)], [false, true, false]);
    // It is as tall as it is wide if only one is said, and so reaches out of the map here.
    is([town.isSolid(16, 11), town.isSolid(16, 11, 8)], [false, true]);
    is([town.isSolid(-1, 0), town.isSolid(24, 12, 8, 6), town.isSolid(24, 12, 9, 6)], [true, false, true]);

    // Tile 1 is as high as a half, from its top.
    is([town.isSolid(8, 3), town.isSolid(8, 0, 8, 3), town.isSolid(8, 3, 8, 3)], [false, true, false]);
    let moved = town.move(1, 1, 5, 3, 4, 0);
    is([moved.x, moved.y, moved.right, moved.left, moved.below], [3, 1, true, false, false]);
    moved = town.move(9, 4, 2, 2, 0, -3);
    is([moved.y, moved.above], [3, true]);
    moved = town.move(9, 13, 2, 2, 40, 40);
    is([moved.x, moved.y, moved.right, moved.below], [30, 16, true, true]);

    is([town.hasFlag("wet", 17, 1), town.hasFlag("wet", 1, 1), town.hasFlag("wet", 9, 1, 8)], [true, false, true]);
    // The bridge is over what is wet there.
    is([town.hasFlag("cold", 9, 7), town.hasFlag("cold", 9, 1)], [false, true]);
    is([town.getFlags("ground", 2, 0), town.getFlags("ground", 1, 0), town.getFlags("ground", 3, 0)], [["wet"], ["cold"], []]);

    is(town.getObjects().length(), 3);
    let door = town.getObjects("door")[0];
    is([door.name, door.x, door.height, door.values.to, door.values.locked], ["inn", 8, 6.5, "inn.map", true]);
    is(town.getObject("start"), { "name": "start", "kind": "", "x": 4, "y": 3, "width": 0, "height": 0, "points": [4, 3], "values": {} });
    is(town.getObject("nobody"), null);
    is([door.points, town.getObject("pond").points], [[8, 0, 16, 0, 16, 6.5, 8, 6.5], [16, 2, 24, 2, 16, 10]]);
    is(town.getObject(town.getObject("pond").values.by), door);
    let named = (things) => things.map((it) => it.name);
    is([named(town.getObjectsAt(17, 3)), named(town.getObjectsAt(23, 9)), named(town.getObjectsAt(14, 1, 5, 5))], [["pond"], [], ["inn", "pond"]]);
    is(named(town.getObjectsAt(0, 0, 5)), ["start"]);

    // What a game changes is only so for this one.
    let other = new Tilemap("town.map");
    town.setTile("ground", 1, 0, 0);
    town.setTile("ground", 0, 0, null);
    is([town.getTile("ground", 1, 0), town.isSolid(8, 0), town.getTile("ground", 0, 0)], [0, false, null]);
    is(other.getTile("ground", 1, 0), 1);
    is([other.getTile(0, 1, 0), other.getTile(2, 1, 1)], [1, 3]);

    // An auto tile and those beside it get the tiles that fit, and nothing is past the edges.
    let made = new Tilemap("town.map");
    for (let row in 0..<3) {
        for (let column in 0..<4) { made.setAutoTile("ground", column, row, null); }
    }
    made.setAutoTile("ground", 1, 1, "Path");
    is([made.getAutoTile("ground", 1, 1), made.getTile("ground", 1, 1)], ["Path", 3]);
    made.setAutoTile("ground", 2, 1, "Path");
    is([made.getTile("ground", 1, 1), made.getTile("ground", 2, 1)], [0, 1]);
    made.setAutoTile("ground", 2, 1, "Pond");
    is([made.getTile("ground", 1, 1), made.getTile("ground", 2, 1)], [0, 4]);
    made.setAutoTile("ground", 2, 1, null);
    is([made.getTile("ground", 1, 1), made.getAutoTile("ground", 2, 1), made.getAutoTile("ground", 9, 9)], [3, null, null]);
    is([town.isVisible("bridge"), town.isVisible("ground")], [false, true]);
    town.setVisible("bridge", true);
    is([town.isVisible("bridge"), other.isVisible("bridge")], [true, false]);

    town.draw();
    town.draw(10, 20);
    town.drawLayer("bridge");
    town.drawBelow("things", 5, 5);
    town.drawAbove("things");
    let drawn = [];
    town.drawSorted([
        { y: 40, draw: () => drawn.push("guard") },
        { y: 11.5, draw: () => { canvas.rectangle(0, 0, 1, 1); drawn.push("hero"); }, name: "hero" },
        { y: 40, draw: () => drawn.push("dog") },
    ]);
    town.drawSorted([]);
    is(drawn, ["hero", "guard", "dog"]);
}

function sprites() {
    let hero = new Sprite("hero.sprite");
    is(hero.getAnimations(), ["idle", "walk", "jump", "fall"]);
    is([hero.getAnimation(), hero.getFrame(), hero.getFrameCount()], ["idle", 0, 6]);
    is([hero.getWidth(), hero.getHeight(), hero.getDimensions()], [8, 6, [8, 6]]);
    is(hero.getSheet().getCount(), 6);
    is(new Image("hero.sprite").getWidth(), 24);

    // Each frame is shown for as long as the file says.
    hero.play("walk");
    near(hero.getLength(), 0.4);
    let seen = [];
    for (let i in 0..<5) {
        seen.push(hero.getFrame());
        hero.update(0.1);
    }
    is(seen, [2, 3, 4, 3, 2]);
    // The one that plays already goes on.
    hero.play("walk");
    near(hero.getElapsed(), 0.1);

    hero.play("jump", "once");
    is([hero.getFrame(), hero.getLength()], [4, 0.4]);
    hero.update(0.25);
    is([hero.getFrame(), hero.isPlaying(), hero.isFinished()], [5, true, false]);
    hero.update(9);
    is([hero.getFrame(), hero.isPlaying(), hero.isFinished()], [5, false, true]);
    hero.play("jump", "once");
    is([hero.getFrame(), hero.isFinished()], [4, false]);
    hero.play("fall", "loop");
    is(hero.getFrame(), 5);

    hero.seek(0.35);
    is(hero.getFrame(), 4);
    let other = hero.clone();
    is([other.getAnimation(), other.getElapsed()], ["fall", 0]);
    hero.pause();
    hero.update(0.1);
    is([hero.isPaused(), hero.getFrame()], [true, 4]);
    hero.resume();
    hero.pause();
    hero.play();
    is(hero.isPlaying(), true);
    hero.setSpeed(-1);
    is(hero.getSpeed(), -1);
    hero.seek(0.05);
    hero.update(0.1);
    near(hero.getElapsed(), 0.35);
    hero.stop();
    is([hero.isPaused(), hero.getElapsed()], [true, 0]);
    hero.reset();
    is(hero.isPlaying(), true);
    is(`${hero}`, "Sprite: hero.sprite, fall");

    // A picture is a sprite with one frame.
    let still = new Sprite("player.png");
    still.update(3);
    is([still.getFrame(), still.getAnimation(), still.getAnimations()], [0, null, []]);
    is([still.getSlice("hand"), still.getSlices()], [null, []]);
}

function animations() {
    let sheet = new Spritesheet("player.png", 8);
    let walk = new Animation(sheet, [0, 1, 2], 0.1);
    is([walk.getFrameCount(), walk.getMode(), walk.getSpeed()], [3, "loop", 1]);
    near(walk.getLength(), 0.3);
    walk.update(0.15);
    is(walk.getFrame(), 1);
    near(walk.getElapsed(), 0.15);
    walk.update(0.2);
    is(walk.getFrame(), 0);
    walk.setMode("once");
    walk.seek(5);
    is([walk.getFrame(), walk.isFinished(), walk.isPlaying()], [2, true, false]);
    walk.reset();
    walk.pause();
    is(walk.isPaused(), true);
    walk.update(0.1);
    is(walk.getFrame(), 0);
    walk.resume();
    walk.setSpeed(2);
    walk.setDuration(0.2);
    is(walk.getDuration(), 0.2);
    let other = walk.clone();
    walk.stop();
    other.play();
    is([walk.isPlaying(), other.isPlaying(), other.getSpeed()], [false, true, 2]);
    is(other.getSheet().getCount(), sheet.getCount());
}

function fonts() {
    let system = font.system();
    is(system.getHeight() > 0, true);
    is(font.system(38).getSize(), 38);
    is(system.getWidth("two words") > system.getWidth("two"), true);
    is(system.getWrap("two words", system.getWidth("words"))[1], ["two", "words"]);
    is(system.getAscent() - system.getDescent() > 0, true);
    is(system.getBaseline(), system.getAscent());
    let own = font.system(20);
    own.setLineHeight(33);
    is(own.getLineHeight(), 33);
    own.setSmooth(true);
    is(own.isSmooth(), true);
    canvas.setFont(own);
    is(canvas.getFont().getLineHeight(), 33);
    canvas.resetFont();
}

function windows() {
    window.setTitle("A test");
    is(window.title, "A test");
    is([window.width, window.height], [800, 600]);
    window.setSize(640, 0);
    is(window.getDimensions(), [640, 600]);
    window.setMode(640, 480, false);
    window.setLogicalSize(320, 240);
    is([window.getLogicalSize(), window.scale, canvas.width], [[320, 240], 2, 640]);
    window.setPixelPerfect(true);
    window.clearLogicalSize();
    is(window.toggleFullscreen(), true);
    window.setFullscreen(false);
    is(window.fullscreen, false);
    window.setResizable(true);
    window.setBorderless(true);
    window.setVsync(false);
    window.setIcon(new Image("player.png"));
    window.setPosition(1, 2);
    window.center();
    window.maximize();
    window.minimize();
    window.restore();
    is(window.getDesktopDimensions().length(), 2);
    is([window.focused, window.fps >= 0], [true, true]);
}

function input() {
    is(keyboard.isDown("a", "Space"), false);
    is(keyboard.isUp("Left Shift"), true);
    is(keyboard.wasPressed("a") or keyboard.wasReleased("a"), false);
    keyboard.stopTextInput();
    is(keyboard.isTextInputActive(), false);
    keyboard.startTextInput();

    mouse.hideCursor();
    is(mouse.isVisible(), false);
    mouse.showCursor();
    is(mouse.isButtonDown("left") or mouse.wasButtonPressed("right") or mouse.wasButtonReleased("x1"), false);
    is(mouse.isButtonUp("middle"), true);
    window.setLogicalSize(320, 240);
    mouse.setPosition(10, 20);
    is([mouse.getPosition(), mouse.x, mouse.y], [[10, 20], 10, 20]);
    is(mouse.getWorldPosition(), [10, 20]);
    window.clearLogicalSize();
    mouse.setRelativeMode(true);
    mouse.setRelativeMode(false);
    mouse.setGrabbed(false);
    is([mouse.wheel, mouse.wheelX], [0, 0]);

    is([joystick.count, joystick.isConnected(1), joystick.getName(1)], [0, false, null]);
    is(joystick.isDown(1, "a") or joystick.isUp(1, "a"), false);
    is(joystick.wasPressed(1, "start") or joystick.wasReleased(1, "back"), false);
    is(joystick.getAxis(1, "leftx"), 0);
    joystick.vibrate(1, 0.5, 0.5, 0.1);
}

function sounds() {
    audio.setVolume(0.5);
    is(audio.getVolume(), 0.5);
    let song = new Source("theme.song");
    song.setTrackVolume("Lead", 0.5);
    is(song.getTrackVolume("Lead"), 0.5);
    is(song.getTempo(), 120);
    song.setTempo(90);
    is(song.getTempo(), 90);
    song.goTo(2);
    is(song.getBeat(), 2);
    song.play();
    is(song.isPlaying(), true);
    song.stop();
    let sound = new Source("blip.wav");
    sound.setVolume(0.25);
    is(sound.getVolume(), 0.25);
    sound.setLooping(true);
    is(sound.isLooping(), true);
    sound.setPanning(1, 0);
    sound.setPosition(90, 10);
    sound.clearEffects();
    audio.play(sound);
    is(sound.isPlaying(), true);
    sound.pause();
    is(sound.isPaused(), true);
    sound.resume();
    sound.fadeOut(0.01);
    sound.clone().fadeIn(0.01);
    audio.pause();
    audio.resume();
    audio.stop(sound);
    is(sound.isPlaying(), false);
    audio.stop();
}

function engine() {
    // A beta has more behind a hyphen.
    is(lumen.version.split("-")[0].split(".").length(), 3);
    lumen.setTargetFps(120);
    is(lumen.getTargetFps(), 120);
    is(editor.isOpen, false);
    editor.panel("Nobody looks", (panel) => { throw new Error("nobody should"); });
    is(["linux", "darwin", "windows"].contains(system.os), true);
    is(system.processorCount > 0, true);
    is(system.getPowerInfo().length(), 3);
    is(type(system.getClipboardText()), "string");
    timer.sleep(0.001);
    is([timer.getDelta(), timer.getTime(), timer.frame, timer.getFps()], [0, 0, 0, 0]);
}

let frames = 0;

function update(delta) {
    is([didLoad, delta, timer.delta, timer.frame], [true, timer.delta, delta, frames]);
    is([timer.time > 0, timer.averageDelta > 0, timer.fps >= 0], [true, true, true]);
}

function draw() {
    shapes();
    transforms();
    targets();
    frames++;
    inHall(frames);
    if (frames == 3) {
        console.log("everything works");
        lumen.quit();
    }
}

function shapes() {
    canvas.setBackgroundColor(color.hex("#203040"));
    canvas.clear();
    canvas.clear(1, 2, 3);
    canvas.setColor(255, 0, 0, 0.5);
    is(canvas.getColor().getAlpha(), 127);
    canvas.setLineWidth(3);
    is(canvas.getLineWidth(), 3);
    canvas.setPointSize(2);
    canvas.rectangle(1, 2, 30, 40);
    canvas.filledRectangle(1, 2, 30, 40);
    canvas.circle(50, 50, 20);
    canvas.filledCircle(50, 50, 20, 6);
    canvas.ellipse(50, 50, 20, 10);
    canvas.filledEllipse(50, 50, 20, 10, 12);
    canvas.arc(50, 50, 20, 0, 2);
    canvas.filledArc(50, 50, 20, 0, 2, 5);
    canvas.polygon(0, 0, 10, 0, 5, 5);
    canvas.filledPolygon([0, 0, 10, 0, 5, 5]);
    canvas.line(0, 0, 10, 10, 20, 0);
    canvas.point(5, 5);
    canvas.setBlendMode("add");
    canvas.setBlendMode("multiply");
    canvas.setBlendMode("none");
    canvas.setBlendMode("alpha");
    canvas.setScissor(0, 0, 100, 100);
    canvas.clearScissor();
    canvas.print("some text", 10, 10);
    canvas.printf("some text that is long", 10, 30, 60, "center");
    font.system().print(12, 1, 2);
    font.system().printf("a b c", 1, 2, 10, "right");

    let sheet = new Spritesheet("player.png", 8);
    sheet.getImage().draw(10, 10, 0.5, 2, 2, 4, 4);
    sheet.getImage().drawQuad(sheet.getQuad(1), 10, 10);
    sheet.draw(1, 10, 10);
    new Animation(sheet, [0, 1], 0.1, "ping-pong").draw(3, 4);
    new Sprite("hero.sprite").draw(30, 4, 0, -1, 1, 4, 6);
}

function transforms() {
    canvas.push();
    canvas.translate(10, 20);
    canvas.scale(2);
    is(canvas.toScreen(1, 1), [12, 22]);
    is(canvas.toWorld(12, 22), [1, 1]);
    is(canvas.getVisible(), [-5, -10, 320, 240]);
    canvas.rotate(1);
    canvas.shear(0.1, 0);
    canvas.pop();
    canvas.origin();
    is(canvas.toScreen(1, 1), [1, 1]);
    canvas.push("all");
    canvas.setColor(color.white);
    canvas.pop();
    is(canvas.getColor().getAlpha(), 127);
}

function targets() {
    let target = new Target(32, 16);
    is([target.getWidth(), target.getHeight()], target.getDimensions());
    canvas.setTarget(target);
    is([canvas.width, canvas.height], [32, 16]);
    canvas.clear(color.red);
    canvas.setTarget();
    is(canvas.width, 640);
    target.draw(5, 5);

    let shader = new Shader("wave.wgsl");
    shader.send("strength", 0.5);
    shader.send("offset", [0.1, 0.2]);
    canvas.setShader(shader);
    canvas.filledRectangle(0, 0, 5, 5);
    canvas.setShader();
    let image = new Image("player.png");
    let sparks = new Particles({ rate: 0, max: 50, lifetime: 1, image: image, area: [4, 4], drag: 1 });
    is([sparks.isEmitting(), sparks.getCount()], [true, 0]);
    sparks.setPosition(10, 10);
    sparks.emit(60);
    is(sparks.getCount(), 50);
    sparks.draw();
    for (let shape in ["square", "circle", "glow"]) {
        sparks.set({ shape: shape, image: null, sizes: [4, 0], sizeVariation: 0.5, blendMode: "add" });
        sparks.set({ direction: 0, spread: 1, speed: [1, 2], gravity: [0, 9], rotation: 1, spin: [-1, 1] });
        sparks.set({ colors: [color.white, color.red] });
        sparks.update(0.1);
        sparks.draw();
    }
    sparks.set({ sizes: [[0, 4], [0.2, 24], [1, 0]], colors: [[0, color.white], [0.1, color.red]] });
    sparks.update();
    is(sparks.toString(), "Particles: 50");
    sparks.stop();
    is(sparks.isEmitting(), false);
    sparks.start();
    sparks.clear();
    is(sparks.getCount(), 0);
    let heroes = new Particles({ image: new Sprite("hero.sprite"), burst: 3, lifetime: 1 });
    for (let playback in ["loop", "lifetime", "random"]) {
        heroes.set({ animation: "fall", playback: playback });
        heroes.emit();
        heroes.update(0.2);
        heroes.draw();
    }
    heroes.set({ animation: null });
    let magic = new Particles("magic.particles", { rate: 0 });
    magic.emit();
    magic.draw();
    is(magic.toString(), "Particles: magic.particles, 12");

    is(filesystem.exists("shot.png"), frames > 0);
    canvas.screenshot("shot.png");
}
