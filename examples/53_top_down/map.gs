import "ghost:file";
import "ghost:json";
import "ghost:math";
import "lumen:canvas";
import { Spritesheet } from "lumen:image";

export class Map {
  root;
  map;
  tilesets;

  constructor(filepath, root = 'resources') {
    this.root = root;
    this.map = this.loadMap(filepath);
    this.tilesets = this.loadTilesets();

    console.log('map loaded');
  }

  loadMap(filepath) {
    let data = file.read(filepath);

    return json.decode(data);
  }

  loadTilesets() {
    let tilesets = {};

    for (let i = 0; i < this.map.tilesets.length(); i++) {
      let tileset = this.map.tilesets[i];
      tilesets[tileset.name] = {
        sheet: new Spritesheet(this.root + '/' + tileset.image, tileset.tilewidth),
        firstgid: tileset.firstgid,
        lastgid: tileset.firstgid + tileset.tilecount,
        size: tileset.tilewidth
      };
    }

    console.log('loaded tilesets');

    return tilesets;
  }

  update() {
    // 
  }

  draw() {
    for (let i = 0; i < this.map.layers.length(); i++) {
      let layer = this.map.layers[i];

      if (layer.type == 'tilelayer') {
        this.drawTileLayer(layer);
      }
    }
  }

  // drawTileLayer draws only the tiles the camera can see. This map is 50x50
  // across six layers, so walking all of it costs 15,000 iterations a frame to
  // draw the few hundred tiles that actually fit on screen.
  //
  // canvas.getVisible() reports the visible rectangle in the coordinate space
  // being drawn in, whatever scale and translation the camera has pushed, so
  // the range below stays right without repeating the camera's arithmetic.
  drawTileLayer(layer) {
    let size = this.map.tilewidth;
    let visible = canvas.getVisible();

    let left = math.floor(visible[0] / size);
    let top = math.floor(visible[1] / size);
    let right = math.ceil((visible[0] + visible[2]) / size);
    let bottom = math.ceil((visible[1] + visible[3]) / size);

    left = math.max(0, left);
    top = math.max(0, top);
    right = math.min(layer.width - 1, right);
    bottom = math.min(layer.height - 1, bottom);

    for (let y = top; y <= bottom; y++) {
      for (let x = left; x <= right; x++) {
        let index = x + y * layer.width;
        let gid = layer.data[index];

        if (gid == 0) {
          continue;
        }

        let tileset = this.getTileset(gid);

        let frame = gid - tileset.firstgid;

        tileset.sheet.draw(frame, x * tileset.size, y * tileset.size);
      }
    }
  }

  getTileset(gid) {
    for (let tileset in this.tilesets) {
      if (gid >= tileset.firstgid and gid <= tileset.lastgid) {
        return tileset;
      }
    }

    return null;
  }
}