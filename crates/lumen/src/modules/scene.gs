// What `lumen:scene` has: the classes that games are made of, and what runs them. The functions that aren't declared
// here are in `scene.rs`, beside this.
import "lumen:canvas";
import "lumen:color";
import "lumen:window";
import { Tilemap } from "lumen:map";
import { Sprite } from "lumen:image";

// What the engine has to know of an instance is in the one private field of its class, so that a game can use every
// other name. Only the class can read that, and `lend` has it give the code here a way to.
let known = null;
let aimOf = null;

function lend(read) { known = read; }

function lendAim(read) { aimOf = read; }

// How often something was added. What it was when all of that had begun is in `settled`.
let added = 0;
let settled = 0;
let hasRemoved = false;

// The scene that is shown, and the one to go to.
let current = null;
let next = null;
let everywhere = [];

// What objects, scripts and scenes have in common: the same things happen to all of them.
abstract class Thing {
    private lumen = {
        owner: null,
        scripts: [],
        objects: [],
        name: "",
        map: null,
        camera: null,
        hasBegun: false,
        isRemoved: false,
        hasEnded: false,
    };
    private static lumen = lend((it) => it.lumen);

    begin() {}

    update(dt) {}

    draw() {}

    end() {}
}

class Script extends Thing {
    get owner() { return known(this).owner; }

    get scene(): Scene? { return sceneOf(this); }

    touch(other) {}

    remove() { take(this); }
}

class Object extends Thing {
    // The sprite it looks like, if that isn't the one with the name of its class.
    static sprite: string? = null;

    name: string = "";
    // Where it stands: the middle of its lower side.
    x: number = 0;
    y: number = 0;
    // How much room it takes, over that place.
    width: number = 0;
    height: number = 0;
    sprite = null;

    get scene(): Scene? { return sceneOf(this); }

    get isRemoved(): boolean { return known(this).isRemoved; }

    touch(other) {}

    draw() {
        let { sprite } = this;
        if (sprite == null) { return; }
        sprite.draw(this.x.round(), this.y.round(), 0, 1, 1, sprite.getWidth() / 2, sprite.getHeight());
    }

    add(script) { return attach(this, known(this).scripts, script); }

    move(across: number, down: number): map {
        let [x, y] = [this.x - this.width / 2, this.y - this.height];
        let moved = this.scene?.map?.move(x, y, this.width, this.height, across, down);
        moved = moved ?? {
            x: x + across, y: y + down, left: false, right: false, above: false, below: false,
        };
        this.x = moved.x + this.width / 2;
        this.y = moved.y + this.height;

        return { ...moved, x: this.x, y: this.y };
    }

    remove() { take(this); }
}

class Camera {
    private lumen = { target: null, map: null };
    private static lumen = lendAim((it) => it.lumen);

    // The left edge and the top of what is seen.
    x: number = 0;
    y: number = 0;
    zoom: number = 1;

    get width(): number { return window.width / this.zoom; }

    get height(): number { return window.height / this.zoom; }

    follow(target) {
        aimOf(this).target = target;
        aim(this);
    }

    lookAt(x: number, y: number) {
        let { map } = aimOf(this);
        this.x = inside(x - this.width / 2, this.width, map?.getWidth());
        this.y = inside(y - this.height / 2, this.height, map?.getHeight());
    }

    toWorld(x: number, y: number): list { return [this.x + x / this.zoom, this.y + y / this.zoom]; }

    toScreen(x: number, y: number): list { return [(x - this.x) * this.zoom, (y - this.y) * this.zoom]; }
}

class Scene extends Thing {
    get name(): string { return known(this).name; }

    get map(): Tilemap? { return known(this).map; }

    get camera(): Camera { return known(this).camera; }

    get objects(): list { return known(this).objects.filter((it) => !known(it).isRemoved); }

    find(what) {
        let { objects } = this;

        return objects.find(type(what) == "string" ? (it) => it.name == what : (it) => it is what);
    }

    add(what) {
        if (!(what is Object)) { return attach(this, known(this).scripts, what); }
        belongTo(this, what);
        dress(what);
        known(this).objects.push(what);
        added++;

        return what;
    }
}

class Game {
    // The scene that the game begins with.
    first: string? = null;

    get title(): string { return window.title; }

    set title(title: string) { window.setTitle(title); }

    get scene(): Scene? { return current; }

    add(script) { return attach(this, everywhere, script); }

    go(name: string, values: map = {}) { next = { ...sceneNamed(name), values }; }
}

const game = new Game();

function sceneOf(it) {
    let { owner } = known(it);

    return owner == null or owner is Scene ? owner : owner.scene;
}

// Says whose something is. Nothing can belong to two.
function belongTo(owner, it) {
    if (known(it).owner != null) {
        wrong(`can't add ${describe(it)} twice`, "make another one with `new` for every place that needs one");
    }
    known(it).owner = owner;
}

function attach(owner, scripts, script) {
    if (!(script is Script)) {
        wrong(
            `can't add ${describe(script)}`,
            owner is Scene ? "a scene takes objects and scripts" : "it takes a script, which is a class that extends `Script`",
        );
    }
    belongTo(owner, script);
    scripts.push(script);
    added++;

    return script;
}

function take(it) {
    known(it).isRemoved = true;
    hasRemoved = true;
}

// Gives an object its sprite, and the size of that if it has none of its own.
function dress(it) {
    if (it.sprite == null) {
        let [Kind, names] = classesOf(it);
        let look = Kind.sprite ?? spriteNamed(names);
        if (look != null) { it.sprite = new Sprite(look); }
    }
    if (it.sprite != null and it.width == 0 and it.height == 0) {
        it.width = it.sprite.getWidth();
        it.height = it.sprite.getHeight();
    }
}

// Keeps what is seen on the map, and in the middle of one that is smaller.
function inside(at, seen, whole) {
    if (whole == null) { return at; }

    return whole > seen ? at.clamp(0, whole - seen) : (whole - seen) / 2;
}

function aim(camera) {
    let it = aimOf(camera);
    if (it.target is Object and it.target.isRemoved) { it.target = null; }
    if (it.target != null) { camera.lookAt(it.target.x, it.target.y); }
}

// From one scene to the next

// Makes what an object of a map is in the game, without the values that were set there.
function make(object, scene) {
    const Kind = classIn(objectFile(object.kind, object.name, scene.name), object.kind);
    let it = new Kind();
    if (!(it is Object)) {
        wrong(
            `\`${object.name}\` can't be a \`${object.kind}\`, as that isn't the class of an object`,
            "write `extends Object` after its name",
        );
    }
    belongTo(scene, it);
    it.name = object.name;
    // A point, or the middle of the lower side of a box.
    it.x = object.x + object.width / 2;
    it.y = object.y + object.height;
    if (object.width > 0 or object.height > 0) {
        it.width = object.width;
        it.height = object.height;
    }
    dress(it);

    return it;
}

// Puts on a scene what its map has. An object can be linked to one that comes later, so all of them are made before
// any is told its values.
function populate(scene) {
    let objects = objectsOf(scene.map);
    let made = objects.map((object) => object.kind == "" ? object : make(object, scene));
    // Several can have one name, which then means the first of them, as in `find()`.
    let named = {};
    for (let index, object in objects) {
        if (!named.has(object.name)) { named[object.name] = made[index]; }
    }
    for (let index, object in objects) {
        if (object.kind == "") { continue; }
        let it = made[index];
        for (let name, value in object.values) {
            if (object.links.contains(name)) {
                if (!named.has(value)) {
                    wrong(
                        `\`${name}\` of \`${object.name}\` is linked to \`${value}\`, which isn't on \`${scene.name}\``,
                        "link it to another object of the map",
                    );
                }
                value = named[value];
            }
            give(it, name, value, object.name);
        }
        known(scene).objects.push(it);
    }
}

function leave() {
    let scene = current;
    current = null;
    if (scene == null) { return; }
    for (let it in known(scene).objects) { finish(it); }
    finish(scene);
}

function enter() {
    if (next == null) { return; }
    leave();
    let { name, map, file, kind, values } = next;
    const Kind = file == null ? Scene : classIn(file, kind);
    let scene = new Kind();
    if (!(scene is Scene)) { wrong(`\`${kind}\` is no scene`, "write `extends Scene` after its name"); }
    let it = known(scene);
    it.name = name;
    it.camera = new Camera();
    if (map != null) {
        it.map = new Tilemap(map);
        aimOf(it.camera).map = it.map;
        populate(scene);
    }
    for (let key, value in values) { give(scene, key, value, name); }
    // Only now, so that it is tried again if something in it was wrong and has been put right.
    next = null;
    current = scene;
    added++;
}

// Each frame

function begin(it) {
    let own = known(it);
    if (own.isRemoved) { return; }
    if (!own.hasBegun) {
        own.hasBegun = true;
        it.begin();
    }
    for (let script in own.scripts.slice(0)) { begin(script); }
}

// Begins what is new, also what that adds.
function settle() {
    while (settled != added) {
        let now = added;
        for (let it in everywhere.slice(0)) { begin(it); }
        if (current != null) {
            for (let it in known(current).objects.slice(0)) { begin(it); }
            begin(current);
        }
        settled = now;
    }
}

function finish(it) {
    let own = known(it);
    if (own.hasEnded) { return; }
    own.hasEnded = true;
    own.isRemoved = true;
    if (own.hasBegun) { it.end(); }
    for (let script in own.scripts) { finish(script); }
}

function swept(all) {
    for (let it in all.slice(0)) {
        if (known(it).isRemoved) { finish(it); } else { known(it).scripts = swept(known(it).scripts); }
    }

    return all.filter((it) => !known(it).isRemoved);
}

function sweep() {
    while (hasRemoved) {
        hasRemoved = false;
        everywhere = swept(everywhere);
        if (current != null) {
            let it = known(current);
            it.objects = swept(it.objects);
            it.scripts = swept(it.scripts);
        }
    }
}

function tick(it, dt) {
    let own = known(it);
    if (own.isRemoved) { return; }
    it.update(dt);
    if (own.scripts.isEmpty()) { return; }
    for (let script in own.scripts.slice(0)) { tick(script, dt); }
}

function meet(it, other) {
    let own = known(it);
    if (own.isRemoved or known(other).isRemoved) { return; }
    it.touch(other);
    for (let script in own.scripts.slice(0)) {
        if (!known(script).isRemoved) { script.touch(other); }
    }
}

// What one sets, such as a color, is over when it was drawn. Otherwise it would tint who comes next.
function paint(it) {
    if (known(it).isRemoved) { return; }
    canvas.push("all");
    canvas.setColor(color.white);
    it.draw();
    canvas.pop();
    for (let script in known(it).scripts) { paint(script); }
}

function update(dt) {
    settle();
    if (current == null and next == null and game.first != null) { game.go(game.first); }
    enter();
    settle();
    for (let it in everywhere.slice(0)) { tick(it, dt); }
    if (current != null) {
        tick(current, dt);
        let all = known(current).objects.slice(0);
        for (let it in all) {
            it.sprite?.update(dt);
            tick(it, dt);
        }
        for (let pair in touching(all.map((it) => [it.x, it.y, it.width, it.height]))) {
            let [one, other] = [all[pair[0]], all[pair[1]]];
            meet(one, other);
            meet(other, one);
        }
    }
    sweep();
    enter();
    settle();
    sweep();
    if (current != null) { aim(current.camera); }
}

function draw() {
    if (current != null) {
        let { map, camera } = current;
        let all = known(current).objects.map((it) => ({ y: it.y, draw: () => paint(it) }));
        canvas.push("all");
        canvas.scale(camera.zoom);
        canvas.translate(-camera.x.round(), -camera.y.round());
        if (map == null) {
            for (let it in all.sortBy((it) => it.y)) { it.draw(); }
        } else {
            map.drawSorted(all);
        }
        canvas.pop();
        paint(current);
    }
    for (let it in everywhere) { paint(it); }
}

run(update, draw);
