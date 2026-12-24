import "lumen:keyboard";
import { Spritesheet, Animation } from "lumen:image";

export class Player {
  x;
  y;
  isMoving = false;
  previousX;
  previousY;
  speed = 1;
  size = 16;
  width;
  height;
  direction = 'down';
  sheet;
  animations;

  constructor(x = 0, y = 0) {
    this.x = x;
    this.y = y;
    this.previousX = x;
    this.previousY = y;
    this.width = this.size;
    this.height = this.size;

    // The sheet slices the image into 16x16 frames once, up front.
    this.sheet = new Spritesheet('resources/characters.png', this.size);

    let characters = [
      {
        up: [6, 7],
        right: [8, 9],
        down: [4, 5],
        left: [10, 11],
        up_idle: [1],
        right_idle: [2],
        down_idle: [0],
        left_idle: [3],
      },
      {
        up: [150, 151],
        right: [152, 153],
        down: [148, 149],
        left: [154, 155],
        up_idle: [145],
        right_idle: [146],
        down_idle: [144],
        left_idle: [147]
      }
    ];

    let character = 1;
    let frames = characters[character];

    // Durations are in seconds per frame, so the walk cycle keeps its speed
    // whatever frame rate the machine manages. Zero holds a single still pose.
    this.animations = {
      up: new Animation(this.sheet, frames.up, 0.2),
      right: new Animation(this.sheet, frames.right, 0.2),
      down: new Animation(this.sheet, frames.down, 0.2),
      left: new Animation(this.sheet, frames.left, 0.2),

      up_idle: new Animation(this.sheet, frames.up_idle, 0),
      right_idle: new Animation(this.sheet, frames.right_idle, 0),
      down_idle: new Animation(this.sheet, frames.down_idle, 0),
      left_idle: new Animation(this.sheet, frames.left_idle, 0),
    };
  }

  // current returns the animation the player's direction and movement call for.
  current() {
    if (this.isMoving) {
      return this.animations[this.direction];
    }

    return this.animations[this.direction + '_idle'];
  }

  update() {
    this.previousX = this.x;
    this.previousY = this.y;

    if (keyboard.isDown('a')) {
      this.x = this.x - this.speed;
      this.direction = 'left';
    }

    if (keyboard.isDown('d')) {
      this.x = this.x + this.speed;
      this.direction = 'right';
    }

    if (keyboard.isDown('s')) {
      this.y = this.y + this.speed;
      this.direction = 'down';
    }

    if (keyboard.isDown('w')) {
      this.y = this.y - this.speed;
      this.direction = 'up';
    }

    // Determine if the player is moving or not based on the current
    // and previous positions update `isMoving` accordingly.
    if (this.x != this.previousX or this.y != this.previousY) {
      this.isMoving = true;
    } else {
      this.isMoving = false;
    }

    // update() with no argument advances by the time the last frame took.
    this.current().update();
  }

  draw() {
    this.current().draw(this.x, this.y);
  }
}