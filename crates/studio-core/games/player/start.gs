import { Scene } from "lumen:scene";

// The scene that the game begins with, as `main.gs` says. Who is in it is on its map, `start.map`.
export class Start extends Scene {
    begin() {
        this.camera.zoom = 2;
    }
}
