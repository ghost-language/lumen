import { Image } from "lumen:image";

export class Spritesheet {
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