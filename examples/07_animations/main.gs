import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import "lumen:window";
import { Image } from "lumen:image";

class Spritesheet {
  sprite;
  size;
  animations = {};
  currentFrame = 0;

  constructor(path, size) {
    this.sprite = new Image(path);
    this.size = size;
  }

  draw(x, y, frame) {
    // Determine the X and Y offset based on the frame, size, and the height and width of the sprite
    let width = this.sprite.getWidth() / 2;
    let sy = (frame / width).floor() * this.size;
    let sx = (frame % width).floor() * this.size;

    this.sprite.clip(sx, sy, this.size).draw(x, y);
  }

  addAnimation(name, frames) {
    this.animations[name] = frames;
  }

  play(animation, x, y, speed = 0.1) {
    // this.currentFrame = 0
    this.currentFrame = this.currentFrame + speed;
    this.currentFrame = this.currentFrame % this.animations[animation].length();
    
    this.draw(x, y, this.animations[animation][math.floor(this.currentFrame)]);
  }
}

let x = 5;
let y = 5;
let size = 48;
let spritesheet = new Spritesheet('resources/player_walk.png', size);
spritesheet.addAnimation('run', [0, 1, 2, 3, 4, 5, 6, 7]);

function draw() {
  canvas.scale(4);

  canvas.setColor(color.rgb(127, 127, 127));
  canvas.rectangle(x, y, size, size / 2);
  canvas.rectangle(x, y, size / 2, size);

  canvas.setColor(color.white);
  canvas.rectangle(x, y, size, size);

  spritesheet.play('run', x, y, 0.15);
  canvas.print('FPS: ' + window.fps.toString(), 5, 58);
}


