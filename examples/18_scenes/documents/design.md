# A cat in a garden

A cat walks through a garden and looks for gold. This page says what the game is meant to be, for everybody who works on it. What is *not* decided yet is at its end.

## What there is

- **Cat** is who plays. It walks, and looks at what it stands beside.
- **Snails** walk on the path that the map gives them.
- **Chests** have gold in them
  - once each, and
  - only for the cat.

What the cat is called depends on how much it has. That is in [the table of ranks](../data/ranks.csv), so nobody has to change `purse.gs` for another one.

| Gold | Title |
| ---: | :---- |
| 0 | Stray |
| 10 | Merchant |
| 50 | Queen |

## How something is added

1. Draw a sprite for it.
2. Make a class in `objects`.
3. Put it on the map.

```ghost
// An object of a map can have any class that extends `Object`.
export class Crow extends Object {
    fly() { this.y -= 1; }
}
```

> The garden is small on purpose. Add something that can be done in it before you add more of it.

---

### Still to do

- [x] Chests that stay open
- [ ] A second garden, behind the gate
- [ ] Rain
