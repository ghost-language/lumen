import { Spritesheet } from 'spritesheet';

export class Map {
  layers = [];
  spritesheet;

  constructor(spritesheet, size) {
    this.spritesheet = new Spritesheet(spritesheet, size);
  }

  addLayer(layer) {
    this.layers.push(layer);
  }

  draw() {
    for (let i = 0; i < this.layers.length(); i++) {
      for (let row = 0; row < this.layers[i].length(); row++) {
        for (let col = 0; col < this.layers[i][row].length(); col++) {
          let tile = this.layers[i][row][col];
          let x = col * this.spritesheet.size;
          let y = row * this.spritesheet.size;

          this.spritesheet.draw(x, y, tile);
        }
      }
    }
  }
}