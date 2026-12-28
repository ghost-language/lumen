# Chat

Ask a language model about your game, or have it write code, find bugs and play the game. You choose the
provider, and you review every change. On Windows and Linux, use Ctrl instead of ⌘.

Open the chat with ⌃⌘I (Ctrl+Alt+I on Windows and Linux) or the button in the toolbar.

## Add a provider

Choose a provider in the Chat panel, or in *Settings* under *Chat*. You can add as many as you like and
switch between their models at any time.

| Provider | How to connect |
|---|---|
| Claude Code | Nothing, if Claude Code is on your computer and you are signed in there. See [Claude Code](#claude-code). |
| Anthropic | API key. For a Claude subscription, use Claude Code. |
| OpenAI | Your ChatGPT plan with *Continue with ChatGPT*, or an API key |
| Google | API key. There is a free tier. |
| OpenRouter | *Sign In with OpenRouter*, or an API key |
| Ollama | Nothing. Start Ollama and download a model first. |
| Custom Endpoint | The address of any server with an OpenAI-compatible or Anthropic-compatible API, such as LM Studio |

Keys are stored in your keychain, never in the folder of a game. Messages go straight from your computer to
the provider, which bills you for them.

Ollama gives models a short memory by default, which is too little for the chat. Set *Context length* in the
settings of Ollama to at least 32K, and choose a model that supports tools.

## Claude Code

If you use [Claude Code](https://claude.com/claude-code), choose it in the list. Lumen Studio finds the program
on your computer and starts it in the folder of your game. If it is somewhere unusual, enter its path under
*Program*.

It is your own Claude Code, with its models, settings, skills and MCP servers, and it also gets the
[tools of Lumen](mcp.md) to check, play and draw your game. It uses the plan or key that you use in the terminal,
and counts toward the same limits. Lumen Studio never sees your login. If you aren't signed in, or your
login has expired, sign in with a terminal first:

```bash
claude auth login
```

A few things are different from the other providers:

- **It can run commands.** It asks before each one, unless your settings of Claude Code allow it. Changes that a
  command makes to files of your game are listed and can be undone. What it does elsewhere can't be.
- **It asks before it changes anything else.** Changes to your game don't need permission, as you can undo them.
  Hidden files and files outside of the game do.
- **Its own commands work.** Type `/` and the name, such as `/cost` or the name of a skill.
- **A game has to be trusted.** The hooks, MCP servers and other settings in the folder of a game are only used once
  you have trusted that folder: run `claude` there and confirm. Until then, Claude Code is only told what is in
  `CLAUDE.md` or `AGENTS.md`.

*Plan* and *Ask* change no files here either. Commands that you have allowed in the settings of Claude Code still run.

## Ask something

Type a message and press Return. Use ⇧Return for a new line. While the model works, you can send more: it
reads them before its next step. Press Escape or click *Stop* to stop it.

The model always knows your game and the open file. To add more context:

- Type `#` and the name of a file, or `#problems` or `#selection`
- Drop files on the panel, or paste an image
- Right-click a file, a tab or a selection and choose *Add to Chat*
- Click *Fix in Chat* on an error

Three modes decide what the model can do:

| Mode | |
|---|---|
| Agent | Reads and changes files, checks the code and plays the game |
| Plan | Looks at your game and writes a plan without changing anything |
| Ask | Answers questions without changing anything |

The model asks before it plays your game or deletes a file. You can allow this for one chat, or for all of
them in *Settings* under *Chat*.

## Review the changes

Changed files are listed above the message box. Click one, or *View Changes*, to compare it with what it was.
*Keep* accepts the changes and *Undo* reverts them, for one file or for all.

To go back further, move the pointer over one of your messages and click *Restore Checkpoint*. The messages
after it are gone, and files are what they were before it. *Edit Message* does the same once you send the new
message.

Your files are saved before a message is sent. Undo and Restore work until you close the game or the app, so
use Git or another backup for anything older.

## Long chats

A model can only remember so much. Type `/compact` to replace the conversation with a summary, or `/clear` to
start a new chat. The chats of a game are listed under *Chats* at the top of the panel, and are stored on your
computer.

## Instructions for your game

Create a file named `AGENTS.md` in the folder of your game to tell every model how you work, such as how you
name things or which files to leave alone. Claude Code reads `CLAUDE.md` as well.

## Use another AI app

Claude Code in a terminal, Codex, VS Code and others can work on your game with the [MCP server](mcp.md), which has
the same tools.
