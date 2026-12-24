import "lumen:canvas";
import "lumen:color";
import "lumen:keyboard";
import { Entity } from 'entity';

export class Player extends Entity {
  x;
  y;
  size = 16;
  width;
  height;
  speed = 4;
  damaged = false;

  constructor(x = 0, y = 0) {
    this.x = x;
    this.y = y;
    this.width = this.size;
    this.height = this.size;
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

  onCollision(other) {
    if (this.overlaps(other)) {
      this.damaged = true;
    } else {
      this.damaged = false;
    }
  }

  draw() {
    canvas.setColor(color.white);

    if (this.damaged) {
      canvas.setColor(color.rgb(255, 0, 0));
    }

    canvas.filledRectangle(this.x, this.y, this.size, this.size);
  }
}
