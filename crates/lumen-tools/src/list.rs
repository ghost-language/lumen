//! What tools there are, as an AI is told of them.

/// A tool, and how it is called.
pub struct Tool {
    /// What it is known by.
    pub name: &'static str,
    /// What it is called where somebody reads it.
    pub title: &'static str,
    /// What it does and when to use it, for the AI.
    pub about: &'static str,
    /// What it takes, as a JSON Schema.
    pub takes: &'static str,
    /// Whether it leaves every file as it is.
    pub only_reads: bool,
}

/// Every tool.
pub const TOOLS: &[Tool] = &[
    Tool {
        name: "search_docs",
        title: "Search Documentation",
        about: "Search the documentation of Lumen (the game engine), Ghost (its language) and \
                Lumen Studio (its editor). Use it before writing code with a function you are not \
                sure of: Ghost looks like JavaScript but differs from it.",
        takes: r#"{"type": "object", "properties": {
            "query": {"type": "string", "description": "What to look for, such as `draw text`, `Tilemap` or `list.filter`"}
        }, "required": ["query"]}"#,
        only_reads: true,
    },
    Tool {
        name: "read_docs",
        title: "Read Documentation",
        about: "Read a page of the documentation, or one function of it. Without `page` it lists \
                all pages. Start with `ghost/tour.md` for the language and \
                `lumen/guides/first-game.md` for the engine. The formats of maps, tilesets, sounds, \
                songs and particles, which are all JSON, are at the end of `editor/maps.md`, \
                `editor/sounds.md` and `editor/particles.md`.",
        takes: r#"{"type": "object", "properties": {
            "page": {"type": "string", "description": "A page such as `lumen:canvas`, `Sprite` or `ghost/tour.md`, or a function such as `canvas.print`"}
        }}"#,
        only_reads: true,
    },
    Tool {
        name: "create_game",
        title: "Create Game",
        about: "Create a new game: a folder with a `main.gs` and a first scene, in Lumen's folders.",
        takes: r#"{"type": "object", "properties": {
            "name": {"type": "string", "description": "The name of its folder"},
            "start": {"type": "string", "enum": ["empty", "player"], "description": "`empty` has a scene with nothing in it, `player` a scene with a map and a cat to move with the arrow keys, which is an entity with a sprite. `empty` if left out"}
        }, "required": ["name"]}"#,
        only_reads: false,
    },
    Tool {
        name: "check_game",
        title: "Check Game",
        about: "Find mistakes in a game without running it: syntax errors, unknown names, wrong \
                arguments, and sprites, maps and sounds that can't be read. Use it after every \
                change to a file.",
        takes: r#"{"type": "object", "properties": {
            "game": {"type": "string", "description": "The folder of the game. Only needed if there are several"}
        }}"#,
        only_reads: true,
    },
    Tool {
        name: "format_code",
        title: "Format Code",
        about: "Format a Ghost program in the standard style, in its file.",
        takes: r#"{"type": "object", "properties": {
            "path": {"type": "string", "description": "The `.gs` file"},
            "game": {"type": "string", "description": "The folder of the game that `path` is in, if there are several"}
        }, "required": ["path"]}"#,
        only_reads: false,
    },
    Tool {
        name: "play_game",
        title: "Play Game",
        about: "Run a game without a window, use its keyboard and mouse, and see what it prints, \
                its errors, and pictures of its window. Time only passes during steps, at 60 frames \
                a second, so take a picture, look at it, and go on with `continue`. Without \
                `steps` it runs for a second and takes a picture. The game restarts with the \
                current files unless `continue` is true. There is no sound.",
        takes: r#"{"type": "object", "properties": {
            "steps": {"type": "array", "description": "What to do, in order. Up to 60 seconds of game time and 8 pictures at once", "items": {"type": "object", "properties": {
                "action": {"type": "string", "enum": ["wait", "press", "down", "up", "type", "move", "click", "drag", "scroll", "picture"], "description": "`press` holds a key for `seconds`, or for a moment. `down` and `up` hold it over several steps. `picture` shows the window"},
                "key": {"type": "string", "description": "A key such as `Space`, `Left`, `A`, `Return` or `Escape`. For `press` also several at once, such as `Right+Space`"},
                "seconds": {"type": "number", "description": "For how long, with `wait`, `press` and `click`"},
                "text": {"type": "string", "description": "What to `type`"},
                "x": {"type": "number", "description": "A position in the window, in pixels of the picture"},
                "y": {"type": "number", "description": "The same from the top. For `scroll` how far, positive for up"},
                "toX": {"type": "number", "description": "Where a `drag` ends"},
                "toY": {"type": "number", "description": "Where a `drag` ends"},
                "button": {"type": "string", "enum": ["left", "right", "middle"]}
            }, "required": ["action"]}},
            "continue": {"type": "boolean", "description": "Go on with the game that is running instead of starting again"},
            "game": {"type": "string", "description": "The folder of the game. Only needed if there are several"}
        }}"#,
        only_reads: false,
    },
    Tool {
        name: "view_file",
        title: "View Sprite, Image or Map",
        about: "See a sprite with all its frames, an image, a tileset with the number of each tile, \
                or a map. Look at a tileset before you write a map with it. All other files of a \
                game are text.",
        takes: r#"{"type": "object", "properties": {
            "path": {"type": "string", "description": "A `.sprite`, `.png`, `.tiles` or `.map` file"},
            "x": {"type": "integer", "description": "Only a part of a map: its left column"},
            "y": {"type": "integer", "description": "The top row of that part"},
            "width": {"type": "integer", "description": "How many tiles across"},
            "height": {"type": "integer", "description": "How many tiles down"},
            "game": {"type": "string", "description": "The folder of the game that `path` is in, if there are several"}
        }, "required": ["path"]}"#,
        only_reads: true,
    },
    Tool {
        name: "read_sprite",
        title: "Read Sprite",
        about: "Read a sprite or a small PNG as text: a letter for each pixel and the color of each \
                letter, as `write_sprite` takes it.",
        takes: r#"{"type": "object", "properties": {
            "path": {"type": "string", "description": "A `.sprite`, `.tiles` or `.png` file"},
            "layer": {"type": "string", "description": "Only this layer. All of them together if left out"},
            "game": {"type": "string", "description": "The folder of the game that `path` is in, if there are several"}
        }, "required": ["path"]}"#,
        only_reads: true,
    },
    Tool {
        name: "write_sprite",
        title: "Draw Sprite",
        about: "Draw a sprite, with frames and animations, and see the result. It replaces what the \
                sprite or the layer had. A `.sprite` can be edited in Lumen Studio and is loaded with \
                `new Sprite(path)`; a `.png` has a single frame, and a `.tiles` too: that is the image of a \
                tileset, with all tiles. Small sprites of 8 to 32 pixels \
                with few colors look best.",
        takes: r##"{"type": "object", "properties": {
            "path": {"type": "string", "description": "A file that ends with `.sprite`, `.tiles` or `.png`"},
            "palette": {"type": "object", "description": "A color for each letter in `rows`, such as {\"a\": \"#ff8800\"}. `.` is transparent", "additionalProperties": {"type": "string"}},
            "frames": {"type": "array", "items": {"type": "object", "properties": {
                "rows": {"type": "array", "items": {"type": "string"}, "description": "One text for each row, with a letter for each pixel. All rows and frames have the same size"},
                "duration": {"type": "integer", "description": "How long the frame is shown, in milliseconds. 100 if left out"}
            }, "required": ["rows"]}},
            "animations": {"type": "array", "items": {"type": "object", "properties": {
                "name": {"type": "string"},
                "from": {"type": "integer", "description": "The first frame, counted from 0"},
                "to": {"type": "integer", "description": "The last frame"},
                "direction": {"type": "string", "enum": ["forward", "backward", "ping-pong"]}
            }, "required": ["name"]}},
            "layer": {"type": "string", "description": "The layer to draw on, if the sprite has several. A new name adds a layer on top"},
            "game": {"type": "string", "description": "The folder of the game that `path` is in, if there are several"}
        }, "required": ["path", "palette", "frames"]}"##,
        only_reads: false,
    },
    Tool {
        name: "read_resource",
        title: "Read Map, Tileset or Particles",
        about: "Read the JSON of a `.map`, a `.tiles` or a `.particles`, and what is inside of the \
                file. These are archives as soon as they have something inside, so don't read \
                them as text.",
        takes: r#"{"type": "object", "properties": {
            "path": {"type": "string", "description": "A `.map`, `.tiles` or `.particles` file"},
            "game": {"type": "string", "description": "The folder of the game that `path` is in, if there are several"}
        }, "required": ["path"]}"#,
        only_reads: true,
    },
    Tool {
        name: "write_resource",
        title: "Write Map, Tileset or Particles",
        about: "Write the JSON of a `.map`, a `.tiles` or a `.particles`, and copy files into it: \
                an image into a tileset or particles, tilesets into a map that other maps don't \
                use. What was inside stays there. `read_docs` has the formats at the end of \
                `editor/maps.md` and `editor/particles.md`.",
        takes: r#"{"type": "object", "properties": {
            "path": {"type": "string", "description": "A file that ends with `.map`, `.tiles` or `.particles`"},
            "text": {"type": "string", "description": "The JSON of all of it. What is there stays if left out"},
            "add": {"type": "array", "items": {"type": "string"}, "description": "Files of the game to copy into it. The image of a tileset becomes its image; others are used by the name of the file"},
            "game": {"type": "string", "description": "The folder of the game that `path` is in, if there are several"}
        }, "required": ["path"]}"#,
        only_reads: false,
    },
];

/// What an AI has to know before it uses any of them.
pub const ADVICE: &str = "\
Lumen is a 2D game engine. A game is a folder with a `main.gs`, written in Ghost, and is made of \
scenes and entities in folders with fixed names: `scenes`, `entities`, `scripts`, `sprites`, \
`tilesets`, `sounds`, `music`, `particles`, `shaders`, `fonts`, `data` and `documents`. Folders \
inside them are free. The name is the link: the class `IronGate` in `entities/iron-gate.gs` looks \
like `sprites/iron-gate.sprite`, and an object of a map with the kind `IronGate` becomes one. Make \
what is new that way, and a class for each thing instead of one long `main.gs`. Read \
`lumen/guides/scenes.md` for it. A game that has other folders, or only functions in `main.gs` \
such as `update(dt)` and `draw()`, works too: keep to what it does, and don't rearrange it unasked.

Ghost looks like JavaScript but isn't: statements end with `;`, variables are made with `let` or \
`const`, functions with `function`, and what Lumen has is imported, such as \
`import \"lumen:canvas\";`. Read `ghost/tour.md` and `lumen/guides/first-game.md` with \
`read_docs` before you write a program, and look up what you use with `search_docs`.

Edit programs as files. After a change, use `check_game`, and then `play_game` to try it and look \
at the pictures. Draw with `write_sprite`, and look at sprites, tilesets and maps with \
`view_file`. Changed files show up in Lumen Studio by themselves.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_tool_takes_is_a_schema() {
        for tool in TOOLS {
            let takes = rune_json::parse_owned(tool.takes);
            let takes = takes.unwrap_or_else(|why| panic!("{}: {why}", tool.name));
            assert_eq!(takes.get("type").and_then(|it| it.as_str()), Some("object"));
            let fields = takes.get("properties").and_then(|it| it.as_object()).unwrap();
            let needed = takes.get("required").and_then(|it| it.as_array()).unwrap_or_default();
            for name in needed.iter().filter_map(|it| it.as_str()) {
                assert!(fields.iter().any(|it| it.0 == name), "{} needs `{name}`", tool.name);
            }
        }
    }

    #[test]
    fn every_step_is_told_of() {
        let play = TOOLS.iter().find(|it| it.name == "play_game").unwrap();
        for name in lumen::steps::NAMES {
            assert!(play.takes.contains(&format!("\"{name}\"")), "nothing about `{name}`");
        }
    }

    #[test]
    fn the_pages_that_are_named_are_there() {
        let all = [ADVICE].into_iter().chain(TOOLS.iter().map(|it| it.about));
        for text in all {
            for word in text.split('`').filter(|it| it.ends_with(".md")) {
                assert!(crate::docs::all().find(word).is_some(), "there is no page `{word}`");
            }
        }
    }
}
