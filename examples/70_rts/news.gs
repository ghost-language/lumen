// What the player is told, one line at a time, and what they hear.

import "lumen:canvas";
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
    if (news.left > 0) { canvas.print(news.text, 6, 2); }
}
