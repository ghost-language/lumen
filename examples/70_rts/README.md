# Real-time strategy

Mine ore, build a base, and destroy the other one. The [tutorial](../../docs/tutorials/rts.md) makes this game step by
step.

```bash
lumen examples/70_rts
```

It needs Lumen 1.0.0-beta.2 or newer. With an older one, it stops with *A tilemap has no method `setAutoTile`*.
To run it with the Lumen in this repository, use `make run EXAMPLE=70_rts`.

![The game](../../docs/tutorials/rts/finished.png)

| | |
| --- | --- |
| select | left button, or draw a box |
| select all of a kind | double click |
| move, attack | right button |
| fight on the way | hold A |
| groups | Ctrl and a number, then the number alone |
| look around | arrow keys, the edges of the screen, or the radar |
| zoom | the wheel |
| turn a gate | R, while placing it |
| take back an order | right button on the sidebar |
| full screen | F11 |
| play again | R, once it is over |

## Where things are

- `data.gs` has every price and every number of the balance.
- `resources` was made in Lumen Studio: `battlefield.map` is the island, `ground.tiles` and `walls.tiles` are its
  tilesets, and `blue`, `red` and `effects` have a sprite for everything that moves. There is a `.sound` for each sound,
  and `march.song` is the music.
- `plan.gs` reads from the sprites how large a building is, where its door is and where it burns.
- `tuning.gs` has the knobs that Lumen Studio shows beside the game.

## Assets

The terrain in `ground.png` is from [Sunnyside World](https://danieldiggle.itch.io/sunnyside) by Daniel Diggle. It is
here because this is a tutorial. For a game of your own, get the pack from its page and read what the artist allows
there: this repository's license doesn't cover it.

Everything else, from the tanks to the music, was made for this example and is part of Lumen. The soldiers are the
exception: they are drawn over [Small 8-direction
Characters](https://axulart.itch.io/small-8-direction-characters) by AxulArt, which is under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), and were changed.
