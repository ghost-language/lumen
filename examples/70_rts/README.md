# Real-time strategy

Mine ore, build a base, and destroy the other one. The [tutorial](../../docs/tutorials/rts.md) makes this game step by
step.

```bash
lumen examples/70_rts
```

![The game](../../docs/tutorials/rts/finished.png)

| | |
| --- | --- |
| select | left button, or draw a box |
| select all of a kind | double click |
| move, attack | right button |
| fight on the way | hold A |
| groups | Ctrl and a number, then the number alone |
| look around | arrow keys, the edges of the screen, or the radar |
| take back an order | right button on the sidebar |
| full screen | F11 |
| play again | R, once it is over |

## Where things are

- `data.gs` has every price and every number of the balance.
- `resources/level.txt` is the map, a character for each cell.
- `ground.gs` paints the terrain. Each tile lies where four cells meet, so coasts, cliffs and roads find their corners.
- `art.gs` is the only file that knows where the pictures are. `lumen examples/70_rts/viewer.gs` helps to find them, and
  `parade.gs` shows them in motion.

## Assets

The terrain in `ground.png` is from [Sunnyside World](https://danieldiggle.itch.io/sunnyside) by Daniel Diggle. It is
here because this is a tutorial. For a game of your own, get the pack from its page and read what the artist allows
there: this repository's license doesn't cover it.

`atlas.png` has the units, buildings, walls, effects and icons, and `panel.png` the sidebar. Both were made for this
example in the colors of Sunnyside World, and are part of Lumen like the sounds.
