import "lumen:canvas";
import "lumen:color";

export class Enemy {
  x = 175;
  y = 100;
  size = 50;
  width;
  height;

  constructor() {
    this.width = this.size;
    this.height = this.size;
  }

  update() {
    // 
  }

  draw() {
    canvas.setColor(color.rgb(255, 0, 0));
    canvas.rectangle(this.x, this.y, this.size, this.size);
  }
}