// Ten thousand pictures that fall and bounce, each an instance of a class.
import "ghost:random";
import "lumen:canvas";
import { Image } from "lumen:image";

class Bunny {
    x: number;
    y: number;
    dx: number;
    dy: number;
    turn: number = 0;

    constructor() {
        this.x = random.random() * 800;
        this.y = random.random() * 200;
        this.dx = random.random() * 200 - 100;
        this.dy = random.random() * 100;
    }

    update(delta) {
        this.dy += 400 * delta;
        this.x += this.dx * delta;
        this.y += this.dy * delta;
        if (this.x < 0) { this.x = 0; this.dx = -this.dx; }
        if (this.x > 780) { this.x = 780; this.dx = -this.dx; }
        if (this.y > 560) { this.y = 560; this.dy = -this.dy * 0.9; }
        this.turn += delta;
    }
}

let bunnies = [];
let picture = null;

function load() {
    picture = new Image("bunny.png");
    for (let i = 0; i < 10000; i++) { bunnies.push(new Bunny()); }
}

function update(delta) { for (let bunny in bunnies) { bunny.update(0.016); } }

function draw() {
    for (let bunny in bunnies) { picture.draw(bunny.x, bunny.y, bunny.turn, 1, 1, 8, 8); }
}
