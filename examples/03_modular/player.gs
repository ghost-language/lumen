import "lumen:canvas";
import "lumen:color";
import "lumen:keyboard";

export class Player {
  x;
  y;
  size = 14;
  speed = 4;

  constructor(x = 0, y = 0) {
    this.x = x;
    this.y = y;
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
    canvas.setColor(color.white);
    canvas.filledRectangle(this.x, this.y, this.size, this.size);
  }
}
