// The way from one cell to another: A*, which looks at the most promising cell first.

import "ghost:math";
import { WAYS, world } from "./world";

const DIAGONAL = 1.4;

// After looking at this many cells it gives up, and goes as near as it can.
const ENOUGH = 1500;

// The cells that are still to be looked at. The one with the lowest score is always first:
// the two below entry `n` are at `2n + 1` and `2n + 2`, and neither is lower than it.
class Heap {
    private cells = [];
    private scores = [];

    isEmpty() { return this.cells.isEmpty(); }

    push(cell, score) {
        let { cells, scores } = this;
        let at = cells.length();
        cells.push(cell);
        scores.push(score);
        while (at > 0) {
            let above = ((at - 1) / 2).floor();
            if (scores[above] <= score) { break; }
            cells[at] = cells[above];
            scores[at] = scores[above];
            at = above;
        }
        cells[at] = cell;
        scores[at] = score;
    }

    pop() {
        let { cells, scores } = this;
        let first = cells[0];
        let cell = cells.pop();
        let score = scores.pop();
        let count = cells.length();
        if (count == 0) { return first; }
        let at = 0;
        while (at * 2 + 1 < count) {
            let below = at * 2 + 1;
            if (below + 1 < count and scores[below + 1] < scores[below]) { below++; }
            if (scores[below] >= score) { break; }
            cells[at] = cells[below];
            scores[at] = scores[below];
            at = below;
        }
        cells[at] = cell;
        scores[at] = score;
        return first;
    }
}

// How long the way would be with nothing on it. It is never more than the real one.
function guess(cell, goal) {
    let across = (world.column(cell) - world.column(goal)).abs();
    let down = (world.row(cell) - world.row(goal)).abs();
    return math.max(across, down) + (DIAGONAL - 1) * math.min(across, down);
}

// The cells to go through, with the next one last, so that `pop()` takes it. If there is no
// way, it leads as near as possible. With `avoidsUnits` it goes around everybody.
export function findPath(unit, goal, avoidsUnits = false) {
    let start = unit.cell;
    let costs = {};
    let before = {};
    let isDone = {};
    let looked = 0;
    let open = new Heap();
    let nearest = start;
    let least = guess(start, goal);
    costs[start] = 0;
    open.push(start, least);

    while (!open.isEmpty() and looked < ENOUGH) {
        let cell = open.pop();
        if (cell == goal) {
            nearest = goal;
            break;
        }
        if (isDone.has(cell)) { continue; }
        isDone[cell] = true;
        looked++;

        let left = guess(cell, goal);
        if (left < least) {
            nearest = cell;
            least = left;
        }

        for (let [across, down] in WAYS) {
            let column = world.column(cell) + across;
            let row = world.row(cell) + down;
            if (!world.has(column, row)) { continue; }
            let beside = world.cell(column, row);
            if (beside != goal) {
                if (!world.isOpen(beside, unit)) { continue; }
                if (avoidsUnits and world.units[beside] != null) { continue; }
            }
            let isDiagonal = across != 0 and down != 0;
            // Nobody squeezes through between two corners.
            let hasRoom = world.isOpen(cell + across, unit) and world.isOpen(beside - across, unit);
            if (isDiagonal and !hasRoom) { continue; }
            let cost = costs[cell] + (isDiagonal ? DIAGONAL : 1);
            if (cost < (costs[beside] ?? math.infinity)) {
                costs[beside] = cost;
                before[beside] = cell;
                open.push(beside, cost + guess(beside, goal));
            }
        }
    }

    let path = [];
    let cell = nearest;
    while (cell != start) {
        path.push(cell);
        cell = before[cell];
    }
    // The goal may be a rock or a building. Then the way ends beside it.
    if (!path.isEmpty() and !world.isOpen(path[0], unit)) { path.removeAt(0); }
    return path;
}
