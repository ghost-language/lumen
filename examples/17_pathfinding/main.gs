// Click somewhere, and the person in red walks there: along the paths, across the bridge and
// around the trees. The others go for walks of their own, and nobody walks through anybody. Press
// the right button to put a stone somewhere or to take it away, and the next ways go around it.
import "ghost:math";
import "lumen:color";
import "ghost:random";
import "lumen:canvas";
import "lumen:window";
import { Tilemap } from "lumen:map";

const ZOOM = 3;
const SPEED = 62;
// What is stopped of a person: the feet.
const WIDTH = 9;
const HEIGHT = 6;
// The tile of a stone.
const STONE = 44;

let island = new Tilemap("resources/island.map");

class Person {
    x;
    y;
    look;
    path = [];
    goal = null;
    rest = 0;
    // How often it has met somebody who didn't let it through.
    tries = 0;
    steps = 0;
    isLeft = false;

    constructor(x, y, look) {
        this.x = x;
        this.y = y;
        this.look = look;
    }

    goTo(x, y) {
        this.goal = [x, y];
        this.tries = 0;
        this.rest = 0;
        this.search();
    }

    // Looks for a way around everybody. If there is none, somebody is in the way who will move on,
    // or the place is in the water, and then it goes as near as it can.
    private search() {
        let taken = people.filter((it) => it != this).map((it) => it.tile);
        let isFree = (column, row) => !taken.contains([column, row]);
        this.path = this.find({ canEnter: isFree }) ?? this.find({ nearest: true });
    }

    private find(options) {
        let [x, y] = [this.goal[0] - WIDTH / 2, this.goal[1] - HEIGHT / 2];
        let costs = { path: 0.6, reeds: 3 };

        return island.findPath(this.x, this.y, WIDTH, HEIGHT, x, y, { costs: costs, ...options });
    }

    get tile() { return island.toTile(this.x + WIDTH / 2, this.y + HEIGHT / 2); }

    get isWalking() { return !this.path.isEmpty(); }

    update(dt) {
        if (this.rest > 0) {
            this.rest -= dt;
            if (this.rest <= 0 and this.isWalking) { this.search(); }

            return;
        }
        if (!this.isWalking) {
            this.steps = 0;

            return;
        }
        let { x, y } = this.path[0];
        let distance = math.distance(this.x, this.y, x, y);
        if (distance < 0.5) {
            this.path.shift();

            return;
        }
        let isInReeds = island.hasFlag("reeds", this.x, this.y, WIDTH, HEIGHT);
        let part = math.min(distance, (isInReeds ? SPEED / 2 : SPEED) * dt) / distance;
        let moved = island.move(this.x, this.y, WIDTH, HEIGHT, (x - this.x) * part, (y - this.y) * part);

        // Somebody is in the way. It looks again in a moment, and gives up after a while.
        if (people.some((it) => it != this and it.isAt(moved.x, moved.y) and !it.isAt(this.x, this.y))) {
            this.tries++;
            this.rest = random.random(0.1, 0.5);
            if (this.tries > 8) { this.path = []; }

            return;
        }
        if (x != this.x) { this.isLeft = x < this.x; }
        this.x = moved.x;
        this.y = moved.y;
        this.steps += dt;
    }

    // Whether somebody would stand on its feet there.
    isAt(x, y) { return (x - this.x).abs() < WIDTH and (y - this.y).abs() < HEIGHT; }

    draw() {
        let [x, y] = [math.round(this.x), math.round(this.y)];
        let step = math.floor(this.steps * 8) % 2;
        canvas.setColor(color.hex("#1a1c2c"));
        canvas.filledRectangle(x + 1, y + 1, 3, 5 - step);
        canvas.filledRectangle(x + 5, y + 1, 3, 4 + step);
        canvas.setColor(color.hex(this.look));
        canvas.filledRectangle(x, y - 6 + step, 9, 8);
        canvas.setColor(color.hex("#ffcd75"));
        canvas.filledRectangle(x + 1, y - 13 + step, 7, 7);
        canvas.setColor(color.hex("#5d275d"));
        canvas.filledRectangle(x, y - 15 + step, 9, 4);
        canvas.setColor(color.hex("#1a1c2c"));
        canvas.filledRectangle(x + (this.isLeft ? 2 : 6), y - 10 + step, 1, 2);
        canvas.setColor(color.white);
    }

    drawPath() {
        if (!this.isWalking) { return; }
        let corners = [{ x: this.x, y: this.y }, ...this.path];
        canvas.setColor(color.hex(this.look));
        for (let index in 1..<corners.length()) {
            let [from, to] = [corners[index - 1], corners[index]];
            let distance = math.distance(from.x, from.y, to.x, to.y);
            for (let at in 0..(distance / 6).floor()) {
                let part = at * 6 / math.max(distance, 1);
                let [x, y] = [math.lerp(from.x, to.x, part), math.lerp(from.y, to.y, part)];
                canvas.filledRectangle(math.round(x + WIDTH / 2) - 1, math.round(y + HEIGHT / 2) - 1, 2, 2);
            }
        }
        let end = corners.last();
        canvas.circle(end.x + WIDTH / 2, end.y + HEIGHT / 2, 5);
        canvas.setColor(color.white);
    }
}

let people = [];
let hero = null;
let camera = { x: 0, y: 0 };

function load() {
    window.setTitle("Pathfinding");
    let start = island.getObject("start");
    hero = new Person(start.x, start.y, "#b13e53");
    people = [hero];
    for (let look in ["#3b5dc9", "#f4b41b", "#566c86"]) {
        let [x, y] = anywhere();
        people.push(new Person(x - WIDTH / 2, y - HEIGHT / 2, look));
    }
    follow(1);
}

// The middle of a tile where somebody can stand.
function anywhere() {
    while (true) {
        let column = random.integer(0, island.getColumns() - 1);
        let row = random.integer(0, island.getRows() - 1);
        let [x, y] = [(column + 0.5) * island.getTileWidth(), (row + 0.5) * island.getTileHeight()];
        if (!island.isSolid(x - WIDTH / 2, y - HEIGHT / 2, WIDTH, HEIGHT)) { return [x, y]; }
    }
}

function mousepressed(x, y, button) {
    let [toX, toY] = [x / ZOOM + camera.x, y / ZOOM + camera.y];
    if (button == "left") {
        hero.goTo(toX, toY);

        return;
    }
    let [column, row] = island.toTile(toX, toY);
    let there = island.getTile("Things", column, row);
    let isTaken = people.some((it) => it.tile == [column, row]);
    if (there == STONE) {
        island.setTile("Things", column, row, null);
    } else if (there == null and !isTaken and !island.isSolid(toX, toY)) {
        island.setTile("Things", column, row, STONE);
    }
}

function update(dt) {
    for (let person in people) {
        let wasWalking = person.isWalking;
        person.update(dt);
        if (person == hero or person.isWalking) { continue; }
        if (wasWalking) {
            person.rest = random.random(0.5, 3);
        } else if (person.rest <= 0) {
            person.goTo(...anywhere());
        }
    }
    follow(math.min(1, dt * 6));
}

// The camera goes after the person in red, and stays on the island.
function follow(part) {
    let [wide, tall] = [window.width / ZOOM, window.height / ZOOM];
    let x = math.clamp(hero.x - wide / 2, 0, math.max(0, island.getWidth() - wide));
    let y = math.clamp(hero.y - tall / 2, 0, math.max(0, island.getHeight() - tall));
    camera.x += (x - camera.x) * part;
    camera.y += (y - camera.y) * part;
}

function draw() {
    canvas.push();
    canvas.scale(ZOOM);
    canvas.translate(-camera.x, -camera.y);
    // Trees and people are drawn from the back to the front, by where their feet are. The ways are
    // on the ground, behind all of them.
    let things = people.map((it) => ({ y: it.y + HEIGHT, draw: () => it.draw() }));
    let ways = people.map((it) => ({ y: 0, draw: () => it.drawPath() }));
    island.drawSorted([...ways, ...things]);
    canvas.pop();
}
