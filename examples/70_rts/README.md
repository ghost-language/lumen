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
- `art.gs` is the only file that knows where the pictures are. `lumen examples/70_rts/viewer.gs` helps to find them, and
  `parade.gs` shows them all.

## Assets

The game is made for the [RTS Micro Asset](https://iknowkingrabbit.itch.io/rts-micro-asset) by Aleksandr Makarov
(IKnowKingRabbit). The pack can't be passed on, so it isn't here: `atlas.png` is a stand-in on the same grid, and the
first chapter of the tutorial says how to change to the real one. The stand-in and the sounds were made for this example.
