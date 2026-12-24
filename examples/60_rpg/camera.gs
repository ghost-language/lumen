import "ghost:math";
import "ghost:random";
import "lumen:canvas";
import "lumen:window";

// The camera is just a transform: it translates the world so the target sits in
// the middle of the screen, and scales it up so 16-pixel tiles are legible.
// Everything drawn between attach() and detach() is in world coordinates.
export class Camera {
  x = 0;
  y = 0;
  zoom;
  bounds = null;
  shake = 0;
  shakeAmount = 0;

  constructor(zoom) {
    this.zoom = zoom;
  }

  // setBounds stops the camera showing anything outside the map.
  setBounds(width, height) {
    this.bounds = { width: width, height: height };
  }

  // follow eases the camera toward a target instead of snapping to it. The
  // easing is scaled by dt so the feel does not change with the frame rate.
  follow(target, dt) {
    let desired = this.desiredPosition(target);

    // 1 - pow(0.001, dt) approaches the target by the same proportion each
    // second regardless of how many frames that second was split into.
    let ease = 1 - math.pow(0.001, dt);

    this.x = math.lerp(this.x, desired.x, ease);
    this.y = math.lerp(this.y, desired.y, ease);

    this.clampToBounds();
  }

  // snapTo puts the camera on the target at once, for the moments when there is
  // nothing to ease across: the party is somewhere else now, and easing there
  // would fly the whole map past the player on the way.
  snapTo(target) {
    let desired = this.desiredPosition(target);

    this.x = desired.x;
    this.y = desired.y;

    this.clampToBounds();
  }

  // desiredPosition is where the camera would sit with the target centred.
  desiredPosition(target) {
    let viewWidth = window.width / this.zoom;
    let viewHeight = window.height / this.zoom;

    return {
      x: target.x + target.width / 2 - viewWidth / 2,
      y: target.y + target.height / 2 - viewHeight / 2
    };
  }

  // clampToBounds stops the camera showing anything past the edge of the map.
  clampToBounds() {
    if (this.bounds == null) {
      return null;
    }

    let viewWidth = window.width / this.zoom;
    let viewHeight = window.height / this.zoom;

    this.x = math.clamp(this.x, 0, math.max(0, this.bounds.width - viewWidth));
    this.y = math.clamp(this.y, 0, math.max(0, this.bounds.height - viewHeight));
  }

  // knock starts a screen shake, used when something lands a hit.
  knock(amount, duration) {
    this.shakeAmount = amount;
    this.shake = duration;
  }

  update(dt) {
    if (this.shake > 0) {
      this.shake = math.max(0, this.shake - dt);
    }
  }

  attach() {
    let offsetX = 0;
    let offsetY = 0;

    if (this.shake > 0) {
      offsetX = (random.random() - 0.5) * 2 * this.shakeAmount;
      offsetY = (random.random() - 0.5) * 2 * this.shakeAmount;
    }

    canvas.push();
    canvas.scale(this.zoom);

    // Rounding to whole pixels keeps a pixel-art tileset from shimmering as the
    // camera slides between them.
    canvas.translate(math.round(-this.x + offsetX), math.round(-this.y + offsetY));
  }

  detach() {
    canvas.pop();
  }

  // visibleTiles returns the range of tiles on screen, so the map only draws
  // what the player can actually see.
  visibleTiles(tileSize) {
    return {
      left: math.floor(this.x / tileSize) - 1,
      top: math.floor(this.y / tileSize) - 1,
      right: math.ceil((this.x + window.width / this.zoom) / tileSize) + 1,
      bottom: math.ceil((this.y + window.height / this.zoom) / tileSize) + 1
    };
  }
}
