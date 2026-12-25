# lumen:filesystem

What a game saves, in a folder that is all its own, and the files it comes with.

```ghost
import "ghost:json";
import "lumen:filesystem";

let progress = { level: 1, coins: 0 };

function load() {
    filesystem.setIdentity("meadow");
    let saved = filesystem.read("save.json");
    if (saved != null) { progress = json.decode(saved); }
}

function quit() {
    filesystem.write("save.json", json.encode(progress));
}
```

A game is often somewhere that it can't write to, so saves go into the folder that the system has for them:
`~/Library/Application Support/lumen/` on a Mac, `%AppData%\lumen\` on Windows, and `~/.local/share/lumen/` on Linux.
Paths are in there, and none can lead out of it.

## Saving

### `setIdentity(name: string)`

What the folder of this game is called. Say it once in `load()`, before anything is read.

### `write(path: string, text: string)`

Writes a file, and makes the folders that it is in. The old one stays whole until the new one is complete.

### `append(path: string, text: string)`

Adds to the end of a file, or begins it.

### `read(path: string): string?`

What is in a file, or `null` if there is none, which is so when somebody plays for the first time.

### `exists(path: string): boolean`

Whether there is such a file or folder.

### `remove(path: string)`

Removes a file, or a folder that is empty. If there is none, nothing happens.

### `createDirectory(path: string)`

Makes a folder.

### `getDirectoryItems(path: string = ""): list`

The names of what is in a folder, in order.

### `getSaveDirectory(): string`

Where all of it is, for showing to somebody.

## What the game comes with

### `readAsset(path: string): string`

What is in a file beside the game's code, such as a level or what people say.

```ghost
import "ghost:json";
import "lumen:filesystem";

function loadLevel(name) {
    return json.decode(filesystem.readAsset(`levels/${name}.json`));
}
```
