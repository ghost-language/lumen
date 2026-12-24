export class Entity {
  x = 0;
  y = 0;
  width = 0;
  height = 0;

  overlaps(other) {
    if ((this.x + this.width < other.x) or (this.x > other.x + other.width)) {
      return false;
    }

    if ((this.y + this.height < other.y) or (this.y > other.y + other.height)) {
      return false;
    }

    return true;
  }
}