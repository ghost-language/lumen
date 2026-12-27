// Shapes, each in a color and a place of its own.
import "ghost:math";
import "lumen:canvas";

let time = 0;
function update(delta) { time += 0.016; }

function draw() {
    for (let i = 0; i < 4000; i++) {
        canvas.setColor(i % 255, 120, 200, 255);
        canvas.push();
        canvas.translate(i % 80 * 10, math.floor(i / 80) * 10);
        canvas.rotate(time + i);
        canvas.filledRectangle(-4, -4, 8, 8);
        canvas.pop();
        canvas.filledCircle(i % 80 * 10, math.floor(i / 80) * 10, 3);
        canvas.line(0, i, 10, i + 3);
    }
}
