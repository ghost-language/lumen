import "lumen:canvas";
import { Player } from 'player';

let player = new Player();

function update() {
  player.update();
}

function draw() {
  canvas.scale(2);
  
  player.draw();
}