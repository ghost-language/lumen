//! Looks for ways on maps that are made at random, and walks them as a game does. Somebody else
//! goes over the same map pixel by pixel, and has to get to the same places.

mod common;

use std::fs;
use std::path::Path;

/// How many tiles the maps have across and down, and how large they are.
const SIZE: [usize; 2] = [16, 12];
const TILE: usize = 8;

const GAME: &str = r#"
import "ghost:math";
import "ghost:random";
import { Tilemap } from "lumen:map";

// Whether a box gets somewhere a pixel at a time.
function canReach(map, size, from, to) {
    let known = { [from[1] * 1000 + from[0]]: true };
    let open = [from];
    while (!open.isEmpty()) {
        let [x, y] = open.pop();
        if (x == to[0] and y == to[1]) { return true; }
        for (let beside in [[x + 1, y], [x - 1, y], [x, y + 1], [x, y - 1]]) {
            let it = beside[1] * 1000 + beside[0];
            if (known.has(it)) { continue; }
            known[it] = true;
            if (!map.isSolid(beside[0], beside[1], size, size)) { open.push(beside); }
        }
    }
    return false;
}

// Goes from one place to the next, and answers whether it got to the last.
function walk(map, size, from, path) {
    let [x, y] = from;
    for (let to in path) {
        for (let frame in 0..400) {
            let far = math.distance(x, y, to.x, to.y);
            if (far < 0.01) { break; }
            let step = math.min(far, 1.7) / far;
            let moved = map.move(x, y, size, size, (to.x - x) * step, (to.y - y) * step);
            x = moved.x;
            y = moved.y;
        }
        if (math.distance(x, y, to.x, to.y) > 0.01) { return false; }
    }
    return true;
}

function spot(map, size) {
    for (let i in 0..200) {
        let it = [random.integer(0, 128 - size), random.integer(0, 96 - size)];
        if (!map.isSolid(it[0], it[1], size, size)) { return it; }
    }
    throw new Error("the map is full");
}

function check(file, size, share, kinds, options) {
    let found = 0;
    for (let round in 1..25) {
        let map = new Tilemap(file);
        for (let column in 0..<16) {
            for (let row in 0..<12) {
                if (random.random() < share) { map.setTile("ground", column, row, random.integer(1, kinds)); }
            }
        }
        let [from, to] = [spot(map, size), spot(map, size)];
        let path = map.findPath(from[0], from[1], size, size, to[0], to[1], options);
        let about = `${file}, size ${size}, round ${round}, from ${from} to ${to}: ${path}`;
        if ((path != null) != canReach(map, size, from, to)) { throw new Error(`wrong: ${about}`); }
        if (path == null) { continue; }
        found++;
        if (!walk(map, size, from, path)) { throw new Error(`stuck: ${about}`); }
        if (!(options.diagonals ?? true)) {
            let [x, y] = from;
            for (let it in path) {
                if ((it.x - x).abs() > 0.001 and (it.y - y).abs() > 0.001) { throw new Error(`slanted: ${about}`); }
                [x, y] = [it.x, it.y];
            }
        }
    }
    if (found < 5) { throw new Error(`only ${found} of ${file} with size ${size} have a way`); }
}

function load() {
    for (let size in [1, 5, 8]) {
        check("whole.map", size, 0.35, 1, {});
        check("shaped.map", size, 0.3, 3, {});
    }
    check("whole.map", 12, 0.12, 1, {});
    check("whole.map", 5, 0.35, 1, { diagonals: false });
    check("shaped.map", 5, 0.3, 3, { diagonals: false });
}
"#;

/// Writes a map with nothing on it, and its tileset, of which three tiles are solid.
fn make(folder: &Path, name: &str, shapes: &str) {
    let [across, down] = SIZE;
    let row = format!("\"{}\"", "0 ".repeat(across).trim());
    let rows = vec![row; down].join(", ");
    let sides = format!(r#""tileWidth": {TILE}, "tileHeight": {TILE}"#);
    let map = format!(
        r#"{{ "version": 1, "width": {across}, "height": {down}, {sides}, "layers": [
            {{ "name": "ground", "type": "tiles", "tileset": "{name}.tiles", "rows": [{rows}] }}
        ] }}"#
    );
    let tiles = format!(
        r#"{{ "version": 1, "image": "ground.png", {sides}, "solid": [1, 2, 3],
            "shapes": {{ {shapes} }} }}"#
    );
    fs::write(folder.join(format!("{name}.map")), map).unwrap();
    fs::write(folder.join(format!("{name}.tiles")), tiles).unwrap();
}

#[test]
fn whoever_follows_a_path_gets_there() {
    let folder = std::env::temp_dir().join(format!("lumen-paths-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let picture = here.join("../lumen-cli/tests/everything/player.png");
    fs::copy(picture, folder.join("ground.png")).unwrap();
    make(&folder, "whole", "");
    make(&folder, "shaped", r#""2": "0,8 8,0 8,8", "3": "0,4 8,4 8,8 0,8""#);
    fs::write(folder.join("main.gs"), GAME).unwrap();
    common::play(&folder.join("main.gs"), 7, 2);
    fs::remove_dir_all(&folder).unwrap();
}
