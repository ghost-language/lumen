import "lumen:canvas";
import "lumen:window";
import { Player } from 'player';

// Scale the canvas by 4x
let scale = 4;

// Create a new player object at the center of the screen
let player = new Player(
  (window.width / 2) / scale - 8,
  (window.height / 2) / scale - 8
);

function update() {
  player.update();
}

function draw() {
  canvas.scale(2);
  canvas.print('51_player_animations', 5, 5);
  canvas.print('FPS: ' + window.fps.toString(), 5, 20);

  canvas.scale(scale);
  player.draw();
}