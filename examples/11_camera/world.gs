import { Image } from "lumen:image";

export class World {
  rows = 20;
  cols = 20;
  grass;

  constructor() {
    this.grass = new Image('resources/grass.png');
  }

  update() {
    // 
  }

  draw() {
    for (let x = 0; x < this.rows; x++) {
      for (let y = 0; y < this.cols; y++) {
        this.grass.draw(x * 16, y * 16);
      }
    }
  }
}