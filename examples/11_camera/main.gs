import { Camera } from 'camera';
import { Player } from 'player';
import { World } from 'world';

let camera = new Camera();
let player = new Player();
let world = new World();

function update() {
  world.update();
  
  player.update();
  camera.update();
  camera.follow(player);
}

function draw() {
  camera.draw();
  world.draw();

  player.draw();
}