// What the player is told, one line at a time, and what they hear.

import "lumen:canvas";
import "lumen:color";
import { Source } from "lumen:audio";

const SOUNDS = {
    click: new Source("resources/click.wav"),
    shot: new Source("resources/shot.wav"),
    blast: new Source("resources/blast.wav"),
    ready: new Source("resources/ready.wav"),
    alarm: new Source("resources/alarm.wav"),
};

let news = { text: "", left: 0 };

export function play(name) { SOUNDS[name].play(); }

export function tell(text, sound = null) {
    news = { text, left: 3 };
    if (sound != null) { play(sound); }
}

export function updateNews(dt) { news.left -= dt; }

export function drawNews() {
    if (news.left <= 0) { return; }
    let width = canvas.getFont().getWidth(news.text) + 14;
    canvas.setColor(24, 20, 37, 0.75);
    canvas.filledRectangle(6, 6, width, 20);
    canvas.setColor(color.white);
    canvas.print(news.text, 13, 6);
}
