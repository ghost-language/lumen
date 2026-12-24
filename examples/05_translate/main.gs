import "lumen:canvas";
import "lumen:color";

class Player {
  x = 100;
  y = 100;

  update() {
    // 
  }

  draw() {
    canvas.setColor(color.white);
    canvas.filledRectangle(this.x, this.y, 10, 10);
  }
}

class Camera {
  x = 0;
  y = 0;

  update() {
    this.x = this.x - 1;
    this.y = this.y - 1;
  }
}

let camera = new Camera();
let player = new Player();

function update() {
  camera.update();
  player.update();
}

function draw() {
  canvas.scale(2);
  canvas.translate(camera.x, camera.y);

  player.draw();
}
