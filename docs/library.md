# The Library

Art and sounds that you download come as *packs*: a ZIP or a folder with many files, of which you need a few. The
*Library* keeps them beside your game, and turns what you choose into sprites, tilesets, objects and sounds.

## Add a pack

In the *Resources* panel, point at *Library*, click **+** and choose a ZIP or a folder. You can also drop it on *Library*, or
choose *File > Add Pack…*.

The pack is unpacked into `library/` in the folder of your game. It is no part of the game: it isn't in what you build and
give to others, and Git leaves it out, because most licenses don't let you pass a pack on. Somebody else who works on the
game adds the same pack.

Click a pack to see what is in it. *License* shows what you may do with it. Read it before you use something.

## Add something to your game

1. Click what you want. Hold ⇧ or ⌘ (Shift or Ctrl) to choose several, and type in *Find in Pack* to find something. Space
   plays a sound.
2. Click **Add to Game…**, press Enter or double-click it.
3. Choose what it becomes, and give it a name.

| Add as | Creates |
|---|---|
| Sprite | A sprite in `sprites/`, cut into its frames. Each row becomes an animation. |
| Tileset | A tileset in `tilesets/`, cut into its tiles |
| Object | The sprite, and a class in `objects/` that draws it. Put it on a map right away. |
| Sound or Music | The file in `sounds/` or `music/` |

Lumen finds the size of a frame in the name of the file, such as `Slime 32x32.png`, or in the image itself. Look at the
preview, and type another size if it isn't right.

What you add is a copy. Change it as you like, and ⌘Z in the *Resources* panel takes it out again. You can delete the pack
once you don't need it.

## Credits

Lumen writes down where each thing is from in `documents/credits.md`, with how the license of the pack begins. Many licenses ask for
that. When you rename a resource, its line there changes too.
