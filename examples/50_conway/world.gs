import "ghost:random";
import "lumen:canvas";
import "lumen:color";
import "lumen:keyboard";
import "lumen:window";

export class World {
  resolution;
  rows;
  columns;
  grid;

  load() {
    this.resolution = 10;
    this.rows = (window.height / this.resolution) / 2;
    this.columns = (window.width / this.resolution) / 2;

    this.grid = this.generateGrid();

    this.grid = this.spawnLife(this.grid);
  }

  generateGrid() {
    let grid = [];

    let rows = 0 .. this.rows;
    let columns = 0 .. this.columns;

    for (let i in columns) {
      grid[i] = rows;
    }

    return grid;
  }

  spawnLife(grid) {
    random.seed();
    
    let rows = 0 .. this.rows;
    let columns = 0 .. this.columns;

    for (let i in columns) {
      let row = [];

      for (let j in rows) {
        row[j] = random.random(1).round();
      }

      grid[i] = row;
    }

    return grid;
  }

  update() {
    if (keyboard.isDown('space')) {
      let grid = this.generateGrid();

      this.grid = this.spawnLife(grid);
    }

    let next = this.generateGrid();
    next = this.spawnLife(next);

    for (let i = 0; i < this.columns; i++) {
      for (let j = 0; j < this.rows; j++) {
        let status = this.grid[i][j];
        let sum = 0;

        let neighbors = this.countNeighbors(i, j);

        // Rule 2
        // Default status
        next[i][j] = status;

        // Rule 0
        if (status == 0 and neighbors == 3) {
          next[i][j] = 1;
        }

        // Rule 1
        if (status == 1 and (neighbors < 2 or neighbors > 3)) {
          next[i][j] = 0;
        }
      }
    }

    this.grid = next;
  }

  draw() {
    let rows = 0 .. this.rows;
    let columns = 0 .. this.columns;

    for (let i = 0; i < this.columns; i++) {
      for (let j = 0; j < this.rows; j++) {
        let x = i * this.resolution;
        let y = j * this.resolution;

        if (this.grid[i][j] == 1) {
          canvas.setColor(color.white);
          canvas.filledRectangle(x, y, this.resolution, this.resolution);
          // canvas.setColor(color.black)
          // canvas.rectangle(x, y, this.resolution, this.resolution)
        }
      }
    }
  }

  countNeighbors(x, y) {
    let sum = 0;

    for (let i = -1; i < 2; i++) {
      for (let j = -1; j < 2; j++) {
        let column = (x + i + this.columns) % this.columns;
        let row = (y + j + this.rows) % this.rows;

        sum = sum + this.grid[column][row];
      }
    }

    sum = sum - this.grid[x][y];

    return sum;
  }
}