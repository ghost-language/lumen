import "ghost:json";
import "ghost:math";
import "lumen:filesystem";
import { Spritesheet } from "lumen:image";

// Tilemap loads a map exported from Tiled as JSON. Layers named in
// `solidLayers` become collision: any tile placed on them blocks movement.
// Layers named in `openLayers` take it away again, which is how a bridge drawn
// over the river is walked across rather than swum.
export class Tilemap {
  width;
  height;
  tileSize;
  pixelWidth;
  pixelHeight;
  layers;
  tilesets;
  solid;

  constructor(path, solidLayers, openLayers) {
    let data = json.decode(filesystem.readAsset(path));

    this.width = data.width;
    this.height = data.height;
    this.tileSize = data.tilewidth;
    this.pixelWidth = data.width * data.tilewidth;
    this.pixelHeight = data.height * data.tileheight;
    this.layers = data.layers;
    this.tilesets = this.loadTilesets(data.tilesets);
    this.solid = this.buildCollision(data, solidLayers, openLayers);
  }

  loadTilesets(tilesets) {
    let loaded = [];

    for (let index = 0; index < tilesets.length(); index++) {
      let tileset = tilesets[index];

      loaded.push({
        sheet: new Spritesheet('resources/' + tileset.image, tileset.tilewidth, tileset.tileheight),
        firstgid: tileset.firstgid,
        lastgid: tileset.firstgid + tileset.tilecount - 1
      });
    }

    return loaded;
  }

  // buildCollision flattens the solid layers into one lookup so a movement check
  // is a single list index rather than a walk over every layer. The open layers
  // are applied afterwards, so a bridge tile always wins over the water beneath
  // it however the layers happen to be ordered in the file.
  buildCollision(data, solidLayers, openLayers) {
    let solid = [];

    for (let index = 0; index < this.width * this.height; index++) {
      solid.push(false);
    }

    for (let index = 0; index < data.layers.length(); index++) {
      let layer = data.layers[index];

      if (!this.named(layer.name, solidLayers)) {
        continue;
      }

      for (let cell = 0; cell < layer.data.length(); cell++) {
        if (layer.data[cell] != 0) {
          solid[cell] = true;
        }
      }
    }

    for (let index = 0; index < data.layers.length(); index++) {
      let layer = data.layers[index];

      if (!this.named(layer.name, openLayers)) {
        continue;
      }

      for (let cell = 0; cell < layer.data.length(); cell++) {
        if (layer.data[cell] != 0) {
          solid[cell] = false;
        }
      }
    }

    return solid;
  }

  // named reports whether a layer is in one of the lists the map was built with.
  // A missing list is an empty one: a map with no bridges passes nothing.
  named(name, names) {
    if (names == null) {
      return false;
    }

    for (let index = 0; index < names.length(); index++) {
      if (names[index] == name) {
        return true;
      }
    }

    return false;
  }

  // isSolidAt answers a world-pixel position. Anything outside the map counts as
  // solid so the player cannot walk off the edge.
  isSolidAt(x, y) {
    let tileX = math.floor(x / this.tileSize);
    let tileY = math.floor(y / this.tileSize);

    if (tileX < 0 or tileY < 0 or tileX >= this.width or tileY >= this.height) {
      return true;
    }

    return this.solid[tileX + tileY * this.width];
  }

  // tilesetFor finds which tileset a global tile id belongs to.
  tilesetFor(gid) {
    for (let index = 0; index < this.tilesets.length(); index++) {
      let tileset = this.tilesets[index];

      if (gid >= tileset.firstgid and gid <= tileset.lastgid) {
        return tileset;
      }
    }

    return null;
  }

  // draw renders every layer, but only the tiles inside `view`. A 50x50 map with
  // nine layers is 22,500 tiles; culling to the camera cuts that to a few hundred.
  draw(view) {
    let left = math.max(0, view.left);
    let top = math.max(0, view.top);
    let right = math.min(this.width - 1, view.right);
    let bottom = math.min(this.height - 1, view.bottom);

    for (let index = 0; index < this.layers.length(); index++) {
      let layer = this.layers[index];

      if (layer.type != 'tilelayer' or !layer.visible) {
        continue;
      }

      this.drawLayer(layer, left, top, right, bottom);
    }
  }

  drawLayer(layer, left, top, right, bottom) {
    for (let y = top; y <= bottom; y++) {
      let row = y * this.width;

      for (let x = left; x <= right; x++) {
        let gid = layer.data[x + row];

        if (gid == 0) {
          continue;
        }

        let tileset = this.tilesetFor(gid);

        if (tileset == null) {
          continue;
        }

        tileset.sheet.draw(gid - tileset.firstgid, x * this.tileSize, y * this.tileSize);
      }
    }
  }
}
