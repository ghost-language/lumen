// Who and what can stand on a map. The kind of an object there is the name of one of these classes. Lumen Studio reads
// `sprite` and `values`: it draws the sprite on the map, and has a field for each value.
import "ghost:math";
import "lumen:keyboard";

export abstract class Entity {
  // What it looks like, or `null` for what isn't seen.
  static sprite = null;
  // What an object can set, and what is meant if it doesn't.
  static values = {};

  name;
  x;
  y;
  sprite = null;

  // An object of the map, with all values that its class has.
  constructor(object) {
    this.name = object.name;
    // Where its feet are: a point, or the middle of the lower side of a box.
    this.x = object.x + object.width / 2;
    this.y = object.y + object.height;
  }

  update(dt, game = null) { this.sprite?.update(dt); }

  draw() {
    let { sprite } = this;
    sprite?.draw(
      math.round(this.x), math.round(this.y), 0, 1, 1, sprite.getWidth() / 2, sprite.getHeight(),
    );
  }

  isNear(other) { return math.abs(this.x - other.x) < 14 and math.abs(this.y - other.y) < 9; }
}

// The one that is moved with the arrows.
export class Cat extends Entity {
  static sprite = "resources/cat.sprite";

  gold = 0;

  update(dt, { map }) {
    super.update(dt);
    let across = (keyboard.isDown("right") ? 1 : 0) - (keyboard.isDown("left") ? 1 : 0);
    let down = (keyboard.isDown("down") ? 1 : 0) - (keyboard.isDown("up") ? 1 : 0);
    // Only its feet are stopped by what is in the way.
    let moved = map.move(this.x - 7, this.y - 5, 14, 5, across * 70 * dt, down * 70 * dt);
    this.x = moved.x + 7;
    this.y = moved.y + 5;
  }
}

// Goes to and fro, and takes gold from whoever gets in its way.
export class Snail extends Entity {
  static sprite = "resources/snail.sprite";
  static values = {
    // How fast it is, in pixels a second.
    speed: 8,
    // How far it goes before it turns, in pixels.
    distance: 48,
    // It stays where it is.
    isAsleep: false,
  };

  private values;
  private start;
  private way = 1;

  constructor(object) {
    super(object);
    this.values = object.values;
    this.start = this.x;
  }

  update(dt, { cat }) {
    if (this.values.isAsleep) { return; }
    super.update(dt);
    this.x += this.way * this.values.speed * dt;
    if (this.x > this.start + this.values.distance) { this.way = -1; }
    if (this.x < this.start) { this.way = 1; }
    if (this.isNear(cat)) { cat.gold = 0; }
  }

  draw() {
    let { sprite } = this;
    sprite.draw(
      math.round(this.x), math.round(this.y), 0, this.way, 1, sprite.getWidth() / 2, sprite.getHeight(),
    );
  }
}

export class Chest extends Entity {
  static sprite = "resources/chest.sprite";
  static values = {
    gold: 10,
    // Another chest that has to be open before this one is.
    after: null,
  };

  isOpen = false;
  private values;

  constructor(object) {
    super(object);
    this.values = object.values;
  }

  update(dt, { cat, find }) {
    if (this.isOpen or !this.isNear(cat)) { return; }
    let { gold, after } = this.values;
    if (after != null and !find(after).isOpen) { return; }
    this.isOpen = true;
    this.sprite.play("open");
    cat.gold += gold;
  }
}

// Something to read, for a part of the map that is drawn with tiles. It has no sprite, so it is a box on the map.
export class Sign extends Entity {
  static values = { text: "" };

  text;

  constructor(object) {
    super(object);
    this.text = object.values.text;
  }

  isNear(other) { return math.abs(this.x - other.x) < 24 and math.abs(this.y - other.y) < 24; }
}
