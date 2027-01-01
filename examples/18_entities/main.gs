// Objects of a map become entities: the kind of an object is the name of a class, and the class says how it looks and what
// an object can set. Open `resources/garden.map` in Lumen Studio, choose the Object tool and put down more of them.
import "lumen:color";
import "lumen:canvas";
import "lumen:window";
import { Tilemap } from "lumen:map";
import { Sprite } from "lumen:image";
import { Cat, Sign, Chest, Snail } from "./entities";

const ZOOM = 4;
// Every class that an object of the map can have as its kind.
const KINDS = { Cat, Chest, Sign, Snail };

// This is all that links an object, a class and a sprite.
function make(object) {
  let Kind = KINDS[object.kind];
  let entity = new Kind({ ...object, values: { ...Kind.values, ...object.values } });
  if (Kind.sprite != null) { entity.sprite = new Sprite(Kind.sprite); }

  return entity;
}

let map = new Tilemap("resources/garden.map");
let everybody = map.getObjects().map(make);
let cat = everybody.find((it) => it is Cat);

function find(name) { return everybody.find((it) => it.name == name); }

function load() { window.setTitle("Entities"); }

function update(dt) {
  for (let it in everybody) { it.update(dt, { map, cat, find }); }
}

function draw() {
  canvas.push();
  canvas.scale(ZOOM);
  canvas.translate(
    (window.width / ZOOM / 2 - cat.x).round(), (window.height / ZOOM / 2 - cat.y).round(),
  );
  map.drawSorted(everybody.map((it) => ({ y: it.y, draw: () => it.draw() })));
  canvas.pop();

  let words = `Gold: ${cat.gold}`;
  for (let it in everybody) {
    if (it is Sign and it.isNear(cat)) { words = it.text; }
  }
  canvas.setColor(color.hex("#1a1c2c"));
  canvas.filledRectangle(0, window.height - 48, window.width, 48);
  canvas.setColor(color.white);
  canvas.print(words, 20, window.height - 32);
}
