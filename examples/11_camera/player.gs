import "lumen:keyboard";
import { Image } from "lumen:image";

export class Player {
  x = 0;
  y = 0;
  width = 16;
  height = 16;
  speed = 2;
  sprite;

  constructor() {
    this.sprite = new Image('resources/player.png');
  }

  update() {
    if (keyboard.isDown('s')) {
      this.y = this.y + this.speed;
    }

    if (keyboard.isDown('w')) {
      this.y = this.y - this.speed;
    }

    if (keyboard.isDown('a')) {
      this.x = this.x - this.speed;
    }

    if (keyboard.isDown('d')) {
      this.x = this.x + this.speed;
    }
  }

  draw() {
    this.sprite.draw(this.x, this.y);
  }
}