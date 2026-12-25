# Shader

A small program that decides the color of each pixel: for light, water, outlines, or a flash when somebody is hit.

```ghost
import canvas, { Shader } from "lumen:canvas";

let gray = new Shader("gray.wgsl");

function draw() {
    gray.send("amount", 0.5);
    canvas.setShader(gray);
    // What is drawn here goes through it.
    canvas.setShader();
}
```

It comes from `lumen:canvas`. The file is written in [WGSL](https://www.w3.org/TR/WGSL/) and has one function,
`paint`:

```wgsl
struct Numbers { amount: f32 }

fn paint(pixel: Pixel) -> vec4f {
    let color = texel(pixel.uv) * pixel.color;
    let gray = dot(color.rgb, vec3f(0.3, 0.6, 0.1));
    return vec4f(mix(color.rgb, vec3f(gray), numbers.amount), color.a);
}
```

| In a shader | What it is |
| --- | --- |
| `pixel.position` | where the pixel is, in pixels of the window or target |
| `pixel.uv` | where it is in the picture, from 0 to 1 |
| `pixel.color` | the color of the canvas, as four numbers from 0 to 1 |
| `texel(uv)` | the color of the picture at a place |
| `texture_size()` | how large the picture is |
| `time()` | how long the game has been running, in seconds |
| `numbers` | what the game sent, which `struct Numbers` lists |

To put one over the whole screen, draw the game on a `Target` first, and then draw that.

### `new Shader(path: string)`

Loads one. A mistake in it is reported as one in Ghost is, with its line.

### `send(name: string, value: number | list | Color)`

Sets one of its `Numbers`: a number, a list of numbers for a vector or a matrix, or a color.
