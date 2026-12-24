import "ghost:math";
import "lumen:joystick";
import "lumen:keyboard";
import { Animation } from "lumen:image";

// The player character: eight-way input resolved to a facing, axis-separated
// collision against the tilemap, and dt-scaled movement so walking speed is the
// same on a 30fps laptop and a 144Hz monitor.
export class Player {
  sheet;
  width = 14;
  height = 12;
  x;
  y;
  speed = 52;
  facing = 'down';
  moving = false;
  animationTime = 0;
  stepTime = 0;
  walked;
  animations;

  constructor(sheet, tileX, tileY, tileSize, characterIndex) {
    this.sheet = sheet;
    this.x = tileX * tileSize + 1;
    this.y = tileY * tileSize + 2;

    // How far the player has walked since the last encounter roll.
    this.walked = 0;

    // characters.png holds twenty characters of twelve frames each: four idle
    // poses followed by four two-frame walks. Deriving the frames from the
    // character index means changing who the player is takes one number.
    let base = characterIndex * 12;

    // The animations belong to the player rather than to the sheet, so several
    // characters can share one sheet without sharing a set of animations.
    this.animations = {
      down_idle: new Animation(this.sheet, [base], 0),
      up_idle: new Animation(this.sheet, [base + 1], 0),
      right_idle: new Animation(this.sheet, [base + 2], 0),
      left_idle: new Animation(this.sheet, [base + 3], 0),
      down: new Animation(this.sheet, [base + 4, base + 5], 0.16),
      up: new Animation(this.sheet, [base + 6, base + 7], 0.16),
      right: new Animation(this.sheet, [base + 8, base + 9], 0.16),
      left: new Animation(this.sheet, [base + 10, base + 11], 0.16),
    };
  }

  // input reads keyboard and gamepad together and returns a direction vector.
  // Both are always polled, so a player can switch between them mid-game.
  input() {
    let x = 0;
    let y = 0;

    if (keyboard.isDown('left', 'a')) { x = x - 1; }
    if (keyboard.isDown('right', 'd')) { x = x + 1; }
    if (keyboard.isDown('up', 'w')) { y = y - 1; }
    if (keyboard.isDown('down', 's')) { y = y + 1; }

    if (joystick.isConnected(1)) {
      if (joystick.isDown(1, 'dpleft')) { x = x - 1; }
      if (joystick.isDown(1, 'dpright')) { x = x + 1; }
      if (joystick.isDown(1, 'dpup')) { y = y - 1; }
      if (joystick.isDown(1, 'dpdown')) { y = y + 1; }

      x = x + joystick.getAxis(1, 'leftx');
      y = y + joystick.getAxis(1, 'lefty');
    }

    return { x: math.clamp(x, -1, 1), y: math.clamp(y, -1, 1) };
  }

  update(dt, map, sounds) {
    let direction = this.input();

    let length = math.sqrt(direction.x * direction.x + direction.y * direction.y);
    this.moving = length > 0.1;

    if (this.moving) {
      // Normalising stops diagonal movement being faster than straight movement.
      let dx = direction.x / length * this.speed * dt;
      let dy = direction.y / length * this.speed * dt;

      let before = { x: this.x, y: this.y };

      this.moveX(dx, map);
      this.moveY(dy, map);

      this.walked = this.walked + math.distance(before.x, before.y, this.x, this.y);

      this.face(direction);

      this.animationTime = this.animationTime + dt;
      this.stepTime = this.stepTime + dt;

      if (this.stepTime > 0.32) {
        this.stepTime = 0;
        sounds.play('step');
      }
    } else {
      this.animationTime = 0;
      this.stepTime = 0.3;
    }
  }

  // face picks a sprite direction, preferring vertical only when the player is
  // moving mostly vertically. Without the bias, diagonal movement flickers
  // between two facings.
  face(direction) {
    if (math.abs(direction.x) > math.abs(direction.y)) {
      if (direction.x < 0) { this.facing = 'left'; } else { this.facing = 'right'; }

      return null;
    }

    if (direction.y < 0) { this.facing = 'up'; } else { this.facing = 'down'; }
  }

  // Movement is resolved one axis at a time: a player pressing into a wall
  // diagonally then slides along it instead of sticking.
  moveX(amount, map) {
    let target = this.x + amount;

    if (this.canOccupy(target, this.y, map)) {
      this.x = target;
    }
  }

  moveY(amount, map) {
    let target = this.y + amount;

    if (this.canOccupy(this.x, target, map)) {
      this.y = target;
    }
  }

  // canOccupy tests the four corners of the player's collision box. A box this
  // small never spans more than one tile, so the corners are enough.
  canOccupy(x, y, map) {
    let right = x + this.width - 1;
    let bottom = y + this.height - 1;

    return !map.isSolidAt(x, y)
      and !map.isSolidAt(right, y)
      and !map.isSolidAt(x, bottom)
      and !map.isSolidAt(right, bottom);
  }

  // facingPoint is the spot just in front of the player, which is what
  // interaction checks are measured against.
  facingPoint() {
    let x = this.x + this.width / 2;
    let y = this.y + this.height / 2;

    switch (this.facing) {
      case 'up' { y = y - 12; }
      case 'down' { y = y + 12; }
      case 'left' { x = x - 12; }
      case 'right' { x = x + 12; }
    }

    return { x: x, y: y };
  }

  centerX() { return this.x + this.width / 2; }
  centerY() { return this.y + this.height / 2; }

  animation() {
    if (this.moving) {
      return this.facing;
    }

    return this.facing + '_idle';
  }

  draw() {
    let current = this.animations[this.animation()];

    // The player already keeps its own clock, so the animation is driven by
    // seeking rather than by update(): the walk cycle stops dead when the
    // player does, instead of running on the spot.
    current.seek(this.animationTime);

    // The sprite is 16x16 but the collision box is smaller and sits at its feet,
    // so the sprite is drawn offset to line up with it.
    current.draw(this.x - 1, this.y - 4);
  }
}
