import canvas, { Shader } from "lumen:canvas";
import "lumen:color";
import { Image } from "lumen:image";
import "lumen:mouse";
import "lumen:window";

// A shader decides the color of every pixel that is drawn while it is set. Lumen
// gives it the texture and the time, and `send()` whatever else it asks for.
let water = new Shader('resources/water.wgsl');
let outline = new Shader('resources/outline.wgsl');
let player = new Image('resources/player.png');

function draw() {
  canvas.setShader(water);
  water.send('size', [window.width, window.height]);
  canvas.filledRectangle(0, 0, window.width, window.height);

  canvas.setShader(outline);
  outline.send('color', [1, 0.8, 0.3, 1]);
  player.draw(mouse.x, mouse.y, 0, 12, 12, 8, 8);

  canvas.setShader();
  canvas.setColor(color.white);
  canvas.print('Move the mouse', 10, 10);
}
