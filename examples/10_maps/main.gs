// A map from Lumen's editor knows what is in the way, so a game only has to say
// where somebody wants to go. Open `resources/island.map` in the editor while this
// runs, change it and save it, and the island here changes too. H shows the box
// that is stopped.
import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import "lumen:keyboard";
import "lumen:window";
import { Tilemap } from "lumen:map";

const ZOOM = 4;
const SPEED = 62;

let island = new Tilemap("resources/island.map");
let start = island.getObject("start");

// Where its feet are: that is all of it that is stopped.
let person = { x: start.x, y: start.y, width: 9, height: 6, steps: 0, isLeft: false };
let camera = { x: 0, y: 0 };
let hasBox = false;

function load() {
  window.setTitle("Maps");
  look(1);
}

function keypressed(key) {
  if (key == "H") { hasBox = !hasBox; }
}

function update(dt) {
  let [x, y] = [0, 0];
  if (keyboard.isDown("left", "a")) { x -= 1; }
  if (keyboard.isDown("right", "d")) { x += 1; }
  if (keyboard.isDown("up", "w")) { y -= 1; }
  if (keyboard.isDown("down", "s")) { y += 1; }

  if (x == 0 and y == 0) {
    person.steps = 0;
  } else {
    let speed = SPEED * dt / math.sqrt(x * x + y * y);
    // What a tile is was said in the editor, by a flag with a name.
    if (island.hasFlag("reeds", person.x, person.y, person.width, person.height)) {
      speed = speed / 2;
    }
    let { width, height } = person;
    let moved = island.move(person.x, person.y, width, height, x * speed, y * speed);
    person.x = moved.x;
    person.y = moved.y;
    person.steps += dt;
    if (x != 0) { person.isLeft = x < 0; }
  }
  look(math.min(1, dt * 6));
}

// The camera goes after the person, and stays on the island.
function look(part) {
  let [wide, tall] = [window.width / ZOOM, window.height / ZOOM];
  let x = math.clamp(person.x - wide / 2, 0, math.max(0, island.getWidth() - wide));
  let y = math.clamp(person.y - tall / 2, 0, math.max(0, island.getHeight() - tall));
  camera.x += (x - camera.x) * part;
  camera.y += (y - camera.y) * part;
}

function draw() {
  canvas.push();
  canvas.scale(ZOOM);
  canvas.translate(-camera.x, -camera.y);
  // Trees and people are drawn from the back to the front, by where their feet are.
  island.drawSorted([{ y: person.y + person.height, draw: drawPerson }]);
  if (hasBox) {
    canvas.setColor(color.hex("#ff4d6d"));
    canvas.rectangle(person.x, person.y, person.width, person.height);
    canvas.setColor(color.white);
  }
  canvas.pop();

  let [middle, bottom] = [person.x + person.width / 2, person.y + person.height / 2];
  for (let it in island.getObjects()) {
    if (it.values.says and isIn(it, middle, bottom)) { say(it.values.says); }
  }
}

function isIn(it, x, y) {
  return x >= it.x and y >= it.y and x < it.x + it.width and y < it.y + it.height;
}

function drawPerson() {
  let [x, y] = [math.round(person.x), math.round(person.y)];
  let step = math.floor(person.steps * 8) % 2;
  canvas.setColor(color.hex("#1a1c2c"));
  canvas.filledRectangle(x + 1, y + 1, 3, 5 - step);
  canvas.filledRectangle(x + 5, y + 1, 3, 4 + step);
  canvas.setColor(color.hex("#b13e53"));
  canvas.filledRectangle(x, y - 6 + step, 9, 8);
  canvas.setColor(color.hex("#ffcd75"));
  canvas.filledRectangle(x + 1, y - 13 + step, 7, 7);
  canvas.setColor(color.hex("#5d275d"));
  canvas.filledRectangle(x, y - 15 + step, 9, 4);
  canvas.setColor(color.hex("#1a1c2c"));
  let eye = 6;
  if (person.isLeft) { eye = 2; }
  canvas.filledRectangle(x + eye, y - 10 + step, 1, 2);
  canvas.setColor(color.white);
}

function say(words) {
  let [wide, tall] = window.getDimensions();
  canvas.setColor(color.hex("#1a1c2c"));
  canvas.filledRectangle(0, tall - 48, wide, 48);
  canvas.setColor(color.white);
  canvas.print(words, 20, tall - 32);
}
