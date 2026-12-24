import "lumen:canvas";
import { Map } from 'map';

let map = new Map('resources/map.json');

function update() {
  map.update();
}

function draw() {
  canvas.scale(4);
  
  map.draw();
}