import "lumen:canvas";
import "lumen:color";
import "lumen:timer";
import "lumen:window";

import * from 'ui';

// The field heads-up display: the party's health at a glance, the purse, and an
// optional debug readout. The inventory now lives in the field menu, so this is
// only what should stay on screen while walking around.
export class Hud {
  font;
  smallFont;

  constructor(bodyFont, labelFont) {
    this.font = bodyFont;
    this.smallFont = labelFont;
  }

  draw(party, showDebug) {
    canvas.setFont(this.smallFont);

    this.drawParty(party);
    this.drawGold(party);

    if (showDebug) {
      this.drawDebug();
    }

    canvas.resetFont();
  }

  // drawParty is a compact stack of name-and-bar rows in the top-left corner.
  drawParty(party) {
    let left = 14;
    let width = 180;
    let rowHeight = 38;

    drawPanel(left, 14, width, party.members.length() * rowHeight + 16);

    for (let index = 0; index < party.members.length(); index++) {
      let member = party.members[index];
      let y = 22 + index * rowHeight;

      let nameColor = theme.text;

      if (!member.isAlive()) {
        nameColor = theme.bad;
      }

      canvas.setColor(nameColor);
      canvas.print(member.name, left + 12, y);

      canvas.setColor(theme.dim);
      let health = member.health.toString();
      canvas.print(health, left + width - 12 - this.smallFont.getWidth(health), y);

      let fraction = member.healthFraction();

      drawBar(left + 12, y + 24, width - 24, 5, fraction, barColor(fraction));
    }
  }

  drawGold(party) {
    let y = 14 + party.members.length() * 38 + 24;

    canvas.setColor(theme.accent);
    canvas.filledCircle(26, y + 8, 7);

    canvas.setColor(color.rgb(150, 110, 20));
    canvas.setLineWidth(2);
    canvas.circle(26, y + 8, 7);

    canvas.setColor(theme.text);
    canvas.print(party.gold.toString(), 42, y);
  }

  drawDebug() {
    canvas.setColor(theme.good);
    canvas.print('fps ' + window.fps.toString(), window.width - 120, 16);
    canvas.print('dt  ' + (timer.averageDelta * 1000).round(1).toString() + 'ms', window.width - 120, 38);
    canvas.print('x' + window.scale.round(2).toString(), window.width - 120, 60);
  }
}
