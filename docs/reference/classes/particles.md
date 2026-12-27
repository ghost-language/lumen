# Particles

A particle system: many small shapes or images that move and fade, for effects such as fire, smoke, rain, sparks and explosions.

```ghost
import { Particles } from "lumen:canvas";
import "lumen:color";

let fire = new Particles({
    rate: 200,
    lifetime: [0.4, 0.9],
    spread: 0.6,
    speed: [60, 120],
    shape: "glow",
    sizes: [24, 0],
    colors: [color.yellow, color.red, color.red.withAlpha(0)],
    blendMode: "add",
});

function update(dt) {
    fire.setPosition(400, 300);
    fire.update(dt);
}

function draw() {
    fire.draw();
}
```

Import it from `lumen:canvas`. Lumen moves the particles and draws them in one batch, which is much faster than an instance
of your own class for each of them.

Particles that were made in Lumen Studio's particle editor are in a `.particles` file:

```ghost
import { Particles } from "lumen:canvas";

let fire = new Particles("fire.particles");
```

A setting that differs between particles is either a number, or a list of the lowest and the highest value, such as
`[60, 120]`. `sizes` and `colors` change over the lifetime of each particle: `[24, 0]` shrinks it to nothing. To choose when
each value is reached, write it as a pair with a time from 0 to 1: `[[0, 4], [0.2, 24], [1, 0]]` grows quickly, then shrinks.

| Setting | Default | Description |
| --- | --- | --- |
| `shape` | `"square"` | `"square"`, `"circle"`, or `"glow"` for a circle with a soft edge |
| `image` | `null` | An `Image` or a `Sprite` to draw instead of the shape |
| `animation` | the sprite's | The name of the sprite's animation to show. `null` is the first one in its file |
| `playback` | `"loop"` | `"loop"` repeats the animation, `"lifetime"` plays it once over the lifetime, and `"random"` shows one random frame per particle |
| `rate` | `50` | The number of new particles per second |
| `burst` | `50` | The number of particles that `emit()` creates |
| `max` | `10000` | The most particles at a time |
| `lifetime` | `[0.5, 1]` | How long a particle lives, in seconds |
| `area` | `[0, 0]` | The width and height of the area where particles appear, centered on the position |
| `direction` | up | The direction that particles move in, in radians: 0 is right, and `math.pi / 2` is down |
| `spread` | a full circle | The angle that particles spread over, centered on the direction |
| `speed` | `[50, 100]` | The speed at the start, in pixels per second |
| `gravity` | `[0, 0]` | The acceleration to the right and down, in pixels per second squared |
| `drag` | `0` | How quickly particles slow down |
| `turbulence` | `0` | How strongly swirling air pushes particles around, in pixels per second |
| `turbulenceSize` | `50` | The size of the swirls, in pixels |
| `rotation` | `0` | The rotation at the start, in radians |
| `spin` | `0` | The rotation speed, in radians per second |
| `sizes` | the image's width, or `4` | The width in pixels, over the lifetime |
| `sizeVariation` | `0` | How much smaller a particle can be, from 0 to 1 |
| `colors` | white, then transparent | The colors over the lifetime |
| `blendMode` | `"alpha"` | The blend mode, as in `canvas.setBlendMode()`. `"add"` makes fire and light glow |
| `trail` | `0` | How long a particle's path stays visible, in seconds |
| `trailWidth` | `1` | The width of the trail at the particle: `1` is as wide as the particle, and `0.5` half as wide |
| `subEmitter` | `null` | Other `Particles` that appear where each particle ends, such as the sparks of a firework |

## Sprites

Every particle can show a sprite. `playback` says which of its frames:

```ghost
import { Particles } from "lumen:canvas";
import { Sprite } from "lumen:image";

let leaves = new Particles({
    image: new Sprite("leaf.sprite"),
    animation: "flutter",
    playback: "loop",
    lifetime: [2, 4],
});
```

Set `playback` to `"lifetime"` for a sprite of something that ends, such as a puff of smoke, and to `"random"` for a sprite
whose frames are different versions of the same thing, such as leaves or debris. An animated sprite is as fast to draw as
a still image.

## Trails

`trail` draws the path behind each particle, for sparks, comets and falling stars. It has the particle's color, and gets
thinner and more transparent towards its end. When a particle ends, its trail shrinks into that place.
A trail takes about as long to draw as ten particles, so use them for hundreds of particles rather than for many thousands.

## Particles from particles

A sub-emitter creates particles where others end. Each time, as many appear as its `burst` says. Its `rate` isn't used.

```ghost
import { Particles } from "lumen:canvas";
import "lumen:color";

let sparks = new Particles({
    burst: 40,
    speed: [20, 160],
    drag: 2,
    trail: 0.15,
    colors: [color.yellow, color.red.withAlpha(0)],
});

let rockets = new Particles({
    rate: 1,
    lifetime: 1.2,
    spread: 0.4,
    speed: 300,
    gravity: [0, 120],
    subEmitter: sparks,
});
```

`rockets` draws and moves the sparks as well. It uses a copy, so changing `sparks` later has no effect on it. The sparks
can have a sub-emitter of their own.

## Methods

### `new Particles(source: string | map = {}, settings: map = {})`

Creates a particle system that starts to emit with the next `update()`. `source` is a map of settings, or the path of a
`.particles` file. With a file, `settings` replaces some of what it says. While the game runs from Lumen Studio, saving the
file changes the particles that exist already.

### `set(settings: map)`

Changes some of the settings, and keeps the others.

### `setPosition(x: number, y: number)`

Moves the point that new particles come from. Particles that exist already stay where they are, so a moving point leaves a trail.

### `emit(count?: number)`

Creates a number of particles at once, such as for an explosion. Without an argument, it creates as many as `burst` says.
This also works after `stop()`.

### `update(seconds?: number)`

Moves the particles and creates new ones. Without an argument, it uses the duration of the last frame.

### `draw()`

Draws the particles. The current transform applies to them, and the drawing color tints them.

### `start()`

Starts to emit new particles.

### `stop()`

Stops emitting. Particles that exist already live on until their time is up.

### `clear()`

Removes all particles.

### `isEmitting(): boolean`

Returns whether new particles are created over time.

### `getCount(): number`

Returns the number of particles that exist now, including those of the sub-emitter.
