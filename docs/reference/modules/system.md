# lumen:system

The computer that the game runs on.

### `os: string`

`"darwin"` for a Mac, `"windows"` or `"linux"`.

### `processorCount: number`

How many things it can do at once.

### `openUrl(address: string)`

Opens an address in the browser. It has to begin with `http://` or `https://`.

### `getClipboardText(): string`

What was copied last.

### `setClipboardText(text: string)`

Copies some text, such as the code of a level.

### `getPowerInfo(): list`

The battery, as `[state, percent, seconds]`: `"battery"`, `"charging"`, `"charged"`, `"nobattery"` or `"unknown"`, how full it is, and how long it lasts. A number that isn't known is -1.
