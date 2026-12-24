import "lumen:canvas";
import { Image } from "lumen:image";

class Spritesheet {
  sprite;
  size;

  constructor(path, size) {
    this.sprite = new Image(path);
    this.size = size;
  }

  draw(x, y, frame) {
    let columns = this.sprite.getWidth() / this.size;
    
    let sx = (frame % columns) * this.size;
    let sy = (frame / columns).floor() * this.size;

    this.sprite.clip(sx, sy, this.size).draw(x, y);
  }
}

let spritesheet = new Spritesheet('resources/tilemap.png', 16);

function draw() {
  canvas.scale(6);

  spritesheet.draw(0, 0, 0);
  spritesheet.draw(16, 0, 1);
  spritesheet.draw(32, 0, 2);
  spritesheet.draw(48, 0, 3);
}