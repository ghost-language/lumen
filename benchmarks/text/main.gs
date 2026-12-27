// Words and numbers, as in the panels of a game.
import "lumen:timer";
import "lumen:canvas";

function draw() {
    for (let i = 0; i < 800; i++) { canvas.print(`Unit ${i}: ${timer.frame} of 100 HP`, i % 4 * 200, i % 60 * 10); }
}
