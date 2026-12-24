// A sprite from Lumen's editor has its frames, how long each is shown, and
// animations with names. Open `resources/cat.sprite` in the editor while this
// runs, change it and save it, and the cat here changes too.
import "lumen:canvas";
import "lumen:color";
import "lumen:keyboard";
import "lumen:window";
import { Sprite } from "lumen:image";

const SCALE = 8;

let cat = new Sprite("resources/cat.sprite");

function load() {
  window.setTitle("Sprites");
  cat.play("sway");
}

function keypressed(key) {
  if (key == "Space") {
    if (cat.isPlaying()) {
      cat.pause();
    } else {
      cat.play();
    }
  }
  if (key == "Up") { cat.setSpeed(cat.getSpeed() * 2); }
  if (key == "Down") { cat.setSpeed(cat.getSpeed() / 2); }
}

function update(dt) {
  cat.update(dt);
}

function draw() {
  let [width, height] = window.getDimensions();
  canvas.setBackgroundColor(color.hex("#29366f"));

  // The middle of its feet is where it is drawn.
  let [x, y] = [width / 2, height / 2 + 130];
  canvas.setColor(color.hex("#3b5dc9"));
  canvas.filledRectangle(0, y - 24, width, height);
  canvas.setColor(color.white);
  cat.draw(x, y, 0, SCALE, SCALE, cat.getWidth() / 2, cat.getHeight());

  canvas.print("Space stops it, and Up and Down change how fast it is", 16, 16);
}
