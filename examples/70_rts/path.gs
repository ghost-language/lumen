// The way from one cell to another. Lumen finds it, and the game says who gets through where.

import { world } from "./world";

// After looking at this many cells it gives up, and goes as near as it can. A way around others is
// short or there is none: they stand where everybody wants to be.
const ENOUGH = 4000;
const ENOUGH_AROUND = 1000;

// The cells to go through, with the next one last, so that `pop()` takes it. If there is no
// way, it leads as near as possible. With `avoidsUnits` it goes around everybody.
export function findPath(unit, goal, avoidsUnits = false) {
    let start = unit.cell;
    // Whoever is somewhere too narrow already, as a wall was built there, may get out.
    let isStuck = !world.fits(start, unit);

    let canEnter = (column, row) => {
        let cell = world.cell(column, row);
        let fits = isStuck ? world.isOpen(cell, unit) : world.fits(cell, unit);
        return fits and (!avoidsUnits or cell == goal or world.blocker(unit, cell) == null);
    };

    let [from, to] = [start, goal].map((it) => [world.column(it), world.row(it)]);
    let path = world.gridFor(unit).findPath(...from, ...to, {
        canEnter: canEnter,
        nearest: true,
        limit: avoidsUnits ? ENOUGH_AROUND : ENOUGH,
    });
    return path.map(([column, row]) => world.cell(column, row)).reverse();
}
