# MCP server

`lumen mcp` lets an AI app work on your game. It looks things up in this documentation, finds mistakes, plays the game and
looks at it, and draws sprites. It works with every app that supports the Model Context Protocol, such as Claude Code,
Codex and VS Code.

## Setup

Install the `lumen` command first, then add the server to your app. The app starts the server by itself.

**Claude Code**: run this in the folder of your game.

```bash
claude mcp add lumen -- lumen mcp
```

**Codex**

```bash
codex mcp add lumen -- lumen mcp
```

**VS Code**: create `.vscode/mcp.json` in the folder of your game.

```json
{
  "servers": {
    "lumen": { "type": "stdio", "command": "lumen", "args": ["mcp"] }
  }
}
```

**Other apps** usually have a file with `mcpServers`:

```json
{
  "mcpServers": {
    "lumen": { "command": "lumen", "args": ["mcp", "/path/to/your/game"] }
  }
}
```

The server works in the folder it is started in, or in the one after `mcp`. That can be a game or a folder with several. If an
app can't find `lumen`, use the full path. It is `~/.lumen/bin/lumen` after the install script, and
`/Applications/Lumen Studio.app/Contents/MacOS/lumen` in the app for the Mac.

## Tools

| Tool | What it does |
|---|---|
| `search_docs` | Searches the documentation of Lumen, Ghost and Lumen Studio |
| `read_docs` | Reads a page or one function |
| `create_game` | Creates a new game |
| `check_game` | Finds mistakes in programs, sprites, maps and sounds without running the game. `lumen check` does the same |
| `format_code` | Formats a program |
| `play_game` | Plays the game with keys and mouse, and returns what it prints, its errors and pictures |
| `view_file` | Shows a sprite, an image, a tileset with its numbers or a map |
| `read_sprite` | Reads a sprite as text |
| `write_sprite` | Draws a sprite with frames and animations, or the image of a tileset |
| `read_resource` | Reads a map, a tileset or particles, and says what is inside of the file |
| `write_resource` | Writes a map, a tileset or particles, and copies images and tilesets into the file |

Programs, sounds and songs are text files, which the app edits itself. If the game is open in Lumen Studio, you
see every change right away.

## Playing

The game runs without a window or sound, and time only passes while the AI does something. So it can take a picture, look
at it, and decide what to press next. The same steps always lead to the same result. The game uses the same saved files as
when you play it yourself.

## Security

The server has no network access and opens no port. Its tools only write files inside of its folder. `play_game` runs the game's
code, and that isn't kept to the folder: like any program, a game can read other files and start other programs. So most
apps ask you before they use it.
