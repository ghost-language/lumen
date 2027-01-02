//! Puts a game that was made in folders of its own into those of Lumen. This only says what goes
//! where: moving it, and changing what names it, is the same as for anything else that moves.

use std::collections::{BTreeMap, HashSet};
use std::fs;

use crate::moves::{Left, Move, Moves};
use crate::objects::{tokens, uses_scenes};
use crate::resources::{GROUPS, Group, group_of, home_of};
use crate::{File, Kind, Project};

/// Folders that only say that there is something in them, so nothing is lost without their names.
const PLAIN: [&str; 8] =
    ["resources", "resource", "assets", "asset", "res", "media", "content", "data"];
/// The same for code.
const OF_CODE: [&str; 6] = ["src", "source", "code", "lib", "scripts", "game"];
/// Folders of notes, which go to the documents with all that is in them.
const NOTES: [&str; 3] = ["docs", "doc", "documentation"];
/// Folders that are no part of the game, and stay as they are.
const STAYS: [&str; 10] = [
    "tests",
    "test",
    "tools",
    "screenshots",
    "build",
    "dist",
    "target",
    "node_modules",
    "library",
    "examples",
];

/// What a folder is called that has the same name as a group, in other words.
fn words_of(group: &str) -> &'static [&'static str] {
    match group {
        "scenes" => &["scenes", "maps", "levels", "map", "level", "rooms"],
        // What the folder was called in 2.0.0-beta.1.
        "objects" => &["objects", "entities"],
        "scripts" => &OF_CODE,
        "sprites" => &[
            "sprites", "sprite", "images", "image", "img", "art", "gfx", "graphics", "pictures",
            "textures",
        ],
        "tilesets" => &["tilesets", "tileset", "tiles", "sprites", "images", "art", "maps"],
        "sounds" => &["sounds", "sound", "audio", "sfx"],
        "music" => &["music", "songs", "sounds", "sound", "audio", "bgm"],
        "particles" => &["particles", "effects"],
        "shaders" => &["shaders", "shader"],
        "fonts" => &["fonts", "font"],
        "documents" => &["documents"],
        _ => &[],
    }
}

/// What has to be done to have a game in the folders of Lumen.
#[derive(Debug, Default)]
pub struct Plan {
    /// What goes where.
    pub moves: Moves,
    /// How many files go into each group, in the order of the groups.
    pub counts: Vec<(&'static Group, usize)>,
    /// How many paths change in the files of the game.
    pub edits: usize,
    /// Places in the code that put a path together in a way that can't be changed for somebody.
    pub left: Vec<Left>,
}

impl Project {
    /// Says what goes where. Nothing is done yet.
    pub fn plan(&self) -> Plan {
        let mut taken: HashSet<String> =
            self.files.iter().map(|it| it.path.to_lowercase()).collect();
        let (mut moves, mut counts) = (Vec::new(), BTreeMap::<usize, usize>::new());
        let mut count = |folder: &str, by: usize| {
            let at = GROUPS.iter().position(|it| it.folder == folder).unwrap_or_default();
            *counts.entry(at).or_default() += by;
        };
        // All notes go together, so that the links between them stay.
        let has_documents = self.folders.iter().any(|it| it == "documents");
        let notes = NOTES.iter().find(|it| self.folders.iter().any(|own| own == *it));
        let notes = notes.filter(|_| !has_documents).copied();
        if let Some(from) = notes {
            moves.push(Move { from: from.to_owned(), to: "documents".to_owned() });
            let within = format!("{from}/");
            count("documents", self.files.iter().filter(|it| it.path.starts_with(&within)).count());
        }
        let has_scenes = self.has_code_of_scenes();
        for file in &self.files {
            let first = file.path.split('/').next().unwrap_or_default();
            if notes == Some(first) {
                continue;
            }
            let Some(home) = self.belongs(file, has_scenes) else { continue };
            let to = within(home, &file.path);
            // Two with the same name keep the folder that told them apart.
            let choices = [format!("{home}/{to}"), format!("{home}/{}", file.path)];
            let to = choices.into_iter().find(|it| !taken.contains(&it.to_lowercase()));
            let Some(to) = to else { continue };
            taken.insert(to.to_lowercase());
            count(home, 1);
            moves.push(Move { from: file.path.clone(), to });
        }
        let moves = Moves::from(moves).from_beta();
        let (edits, mut left) = self.look_for(&moves);
        left.extend(self.named_outside(&moves));
        let counts = counts.into_iter().map(|(at, many)| (&GROUPS[at], many)).collect();
        Plan { moves, counts, edits: edits.len(), left }
    }

    /// Whether anything of the game is in none of the folders, and could be.
    pub fn has_to_organize(&self) -> bool {
        self.files.iter().any(|it| !self.stays(it))
    }

    fn stays(&self, file: &File) -> bool {
        let first = file.path.split('/').next().unwrap_or_default();
        let is_known = file.kind != Kind::Other || home_of(file.name()) != "data";
        let is_told = file.is_page() && file.folder().is_empty();
        file.path == "main.gs"
            || group_of(&file.path).is_some()
            || STAYS.contains(&first)
            || !is_known
            || is_told
    }

    /// Whether the game is made with `lumen:scene`.
    fn has_code_of_scenes(&self) -> bool {
        let code = self.files.iter().filter(|it| it.kind == Kind::Code);
        code.filter_map(|it| fs::read_to_string(self.place(it)).ok()).any(|it| uses_scenes(&it))
    }

    /// The group that a file goes to. `None` if it stays where it is.
    fn belongs(&self, file: &File, has_scenes: bool) -> Option<&'static str> {
        let path = &*file.path;
        let (folder, name) = (file.folder(), file.name());
        let first = path.split('/').next().unwrap_or_default();
        if path == "main.gs" || group_of(path).is_some() || STAYS.contains(&first) {
            return None;
        }
        let (stem, ending) = name.rsplit_once('.')?;
        // README, LICENSE and the like are found where everybody looks for them.
        let is_shouted = stem.chars().all(|it| !it.is_lowercase());
        let is_text = matches!(&*ending.to_ascii_lowercase(), "md" | "txt" | "pdf");
        if is_text && (is_shouted || stem.to_lowercase().contains("license")) {
            // The license of a font is beside the font.
            let beside = self.files.iter().filter(|it| it.folder() == folder && it.path != path);
            let of_art = beside.map(|it| home_of(it.name())).find(|it| *it != "documents");
            return if folder.is_empty() { None } else { of_art };
        }
        let is_data = matches!(
            &*ending.to_ascii_lowercase(),
            "json" | "csv" | "tsv" | "toml" | "yaml" | "yml" | "xml" | "ini" | "txt"
        );
        let home = match home_of(name) {
            // What it extends can be another class there, so the folder says it.
            "scripts" if has_scenes && first == "entities" => "objects",
            "scripts" => self.home_of_code(file),
            // What a program reads is data, and what somebody reads isn't called `.txt` in a game.
            _ if is_data => "data",
            "data" => return None,
            "sounds" if is_music(folder) => "music",
            // The picture that tiles are cut from goes with them.
            "sprites" if self.has_tiles(path) => "tilesets",
            it => it,
        };
        Some(home)
    }

    /// Where the tools of a game, which aren't written in Ghost, name a folder that is gone afterwards: the
    /// first place in each of them.
    fn named_outside(&self, moves: &Moves) -> Vec<Left> {
        const TOOLS: [&str; 8] = ["py", "sh", "js", "ts", "rb", "lua", "ps1", "bat"];
        let first = |path: &str| path.split_once('/').map(|it| format!("{}/", it.0));
        let stay = self.files.iter().filter(|it| moves.of(&it.path).is_none());
        let stay: HashSet<String> = stay.filter_map(|it| first(&it.path)).collect();
        let gone = self.files.iter().filter_map(|it| first(&it.path));
        let gone: HashSet<String> = gone.filter(|it| !stay.contains(it)).collect();
        let is_tool = |it: &&File| {
            let ending = it.path.rsplit_once('.').map_or("", |it| it.1);
            it.name() == "Makefile" || TOOLS.contains(&ending)
        };
        let named = |it: &File| {
            let text = fs::read_to_string(self.place(it)).ok()?;
            let is_it = |line: &str| gone.iter().any(|it| line.contains(&**it));
            let (at, line) = text.lines().enumerate().find(|it| is_it(it.1))?;
            Some(Left { file: it.path.clone(), line: at + 1, words: line.trim().to_owned() })
        };
        self.files.iter().filter(is_tool).filter_map(named).collect()
    }

    /// A class that is a scene or an object already goes to the others.
    fn home_of_code(&self, file: &File) -> &'static str {
        let program = fs::read_to_string(self.place(file)).unwrap_or_default();
        let all = tokens(&program);
        let mut pairs = all.windows(2).filter(|it| it[0].words == "extends");
        pairs
            .find_map(|it| match &*it[1].words {
                "Scene" => Some("scenes"),
                "Object" | "Entity" => Some("objects"),
                _ => None,
            })
            .unwrap_or("scripts")
    }

    fn has_tiles(&self, path: &str) -> bool {
        let stem = path.rsplit_once('.').map_or(path, |it| it.0);
        let tiles = format!("{stem}.tiles");
        Kind::of(path) == Kind::Picture && self.files.iter().any(|it| it.path == tiles)
    }
}

/// Whether the folders of a sound say that it is music.
fn is_music(folder: &str) -> bool {
    folder.split('/').any(|it| matches!(&*it.to_lowercase(), "music" | "songs" | "bgm" | "ost"))
}

/// Where a file is inside of its group: where it was, without the folders that say the same as the group.
fn within<'a>(group: &str, path: &'a str) -> &'a str {
    let is_said = |folder: &str| {
        let folder = &*folder.to_lowercase();
        PLAIN.contains(&folder) || words_of(group).contains(&folder)
    };
    let mut rest = path;
    while let Some((folder, after)) = rest.split_once('/') {
        if !is_said(folder) {
            break;
        }
        rest = after;
    }
    rest
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game in a folder of its own, with these files.
    fn game(name: &str, files: &[(&str, &str)]) -> Project {
        let folder = std::env::temp_dir().join(format!("lumen-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        for (path, text) in files {
            let place = folder.join(path);
            fs::create_dir_all(place.parent().unwrap()).unwrap();
            fs::write(place, text).unwrap();
        }
        Project::open(&folder).unwrap()
    }

    /// Everything that is in a game, with what is in it.
    fn all(game: &Project) -> BTreeMap<String, String> {
        let game = Project::open(&game.folder).unwrap();
        let read = |it: &File| (it.path.clone(), fs::read_to_string(game.place(it)).unwrap());
        game.files.iter().map(read).collect()
    }

    #[test]
    fn a_game_is_put_into_the_folders_and_back() {
        let files = [
            (
                "main.gs",
                "import { Foe } from \"fighting/foe\";\nnew Tilemap(\"resources/town.map\");\n",
            ),
            (
                "fighting/foe.gs",
                "import { Walk } from \"walk\";\nimport { Hud } from \"ui/hud\";\n\
                 function of(it) { return new Sprite(`resources/foes/${it}.sprite`); }\n\
                 let any = new Sprite(`resources/${it}`);\n",
            ),
            ("fighting/walk.gs", "export class Walk {}\n"),
            ("ui/hud.gs", "export class Hud {}\n"),
            ("title.gs", "export class Title extends Scene {}\n"),
            ("resources/town.map", "{\"layers\": [{\"tileset\": \"ground.tiles\"}]}"),
            ("resources/ground.tiles", "{\"image\": \"ground.png\"}"),
            ("resources/ground.png", ""),
            ("resources/foes/bat.sprite", ""),
            ("resources/foes/orc.sprite", ""),
            ("resources/images/hat.png", ""),
            ("art/hat.png", ""),
            ("resources/music/town.ogg", ""),
            ("resources/hit.wav", ""),
            ("resources/items.json", "[\"resources/images/hat.png\"]"),
            ("resources/fonts/tiny.ttf", ""),
            ("resources/fonts/OFL.txt", ""),
            ("docs/plan.md", "![Hat](../art/hat.png) [Ideas](ideas.md)"),
            ("docs/ideas.md", ""),
            ("README.md", "[Plan](docs/plan.md)"),
            ("tools/make.py", "import os\nopen('resources/ground.png')\n"),
            ("screenshots/one.png", ""),
        ];
        let game = game("organize", &files);
        let before = all(&game);
        let plan = game.plan();
        let edits = game.edits_after(&plan.moves);
        game.put_all_elsewhere(&plan.moves).unwrap();
        crate::write_edits(&game.folder, &edits).unwrap();
        let after = all(&game);
        let paths: Vec<&str> = after.keys().map(|it| &**it).collect();
        assert_eq!(
            paths,
            [
                "README.md",
                "data/items.json",
                "documents/ideas.md",
                "documents/plan.md",
                "fonts/OFL.txt",
                "fonts/tiny.ttf",
                "main.gs",
                "music/town.ogg",
                "scenes/title.gs",
                "scenes/town.map",
                "screenshots/one.png",
                "scripts/fighting/foe.gs",
                "scripts/fighting/walk.gs",
                "scripts/ui/hud.gs",
                "sounds/hit.wav",
                "sprites/foes/bat.sprite",
                "sprites/foes/orc.sprite",
                "sprites/hat.png",
                "sprites/resources/images/hat.png",
                "tilesets/ground.png",
                "tilesets/ground.tiles",
                "tools/make.py",
            ]
        );
        assert_eq!(
            after["main.gs"],
            "import { Foe } from \"scripts/fighting/foe\";\nnew Tilemap(\"scenes/town.map\");\n"
        );
        let foe = &after["scripts/fighting/foe.gs"];
        assert!(foe.contains("from \"walk\"") && foe.contains("from \"scripts/ui/hud\""), "{foe}");
        assert!(foe.contains("`sprites/foes/${it}.sprite`"), "{foe}");
        assert_eq!(after["data/items.json"], "[\"sprites/resources/images/hat.png\"]");
        assert!(after["scenes/town.map"].contains("../tilesets/ground.tiles"));
        assert!(after["documents/plan.md"].contains("(../sprites/hat.png) [Ideas](ideas.md)"));
        assert_eq!(after["README.md"], "[Plan](documents/plan.md)");
        // What can be anything is left to whoever made it.
        let left: Vec<(&str, usize)> = plan.left.iter().map(|it| (&*it.file, it.line)).collect();
        assert_eq!(left, [("scripts/fighting/foe.gs", 4), ("tools/make.py", 2)]);
        assert!(!game.folder.join("resources").exists() && !game.folder.join("art").exists());
        let counts: Vec<String> =
            plan.counts.iter().map(|(group, many)| format!("{} {many}", group.title)).collect();
        assert_eq!(counts[..3], ["Scenes 2", "Scripts 3", "Sprites 4"]);

        // It is laid out now, so there is nothing more to do.
        let now = Project::open(&game.folder).unwrap();
        assert!(now.is_laid_out() && now.plan().moves.all().is_empty());
        let back = plan.moves.back();
        let edits = now.edits_after(&back);
        now.put_all_elsewhere(&back).unwrap();
        crate::write_edits(&now.folder, &edits).unwrap();
        assert_eq!(all(&now), before);
        fs::remove_dir_all(&game.folder).unwrap();
    }

    #[test]
    fn a_game_of_the_first_beta_gets_the_names_of_now_and_back() {
        let files = [
            ("main.gs", "import { game } from \"lumen:scene\";\ngame.first = \"harbor\";\n"),
            (
                "entities/foes/foe.gs",
                "import { Entity } from \"lumen:scene\";\n\
                 // Everybody that bites. An Entity of its own.\n\
                 export abstract class Foe extends Entity {\n  prey: Entity? = null;\n  \
                 all() { return this.scene?.entities; }\n}\n",
            ),
            (
                "entities/orc.gs",
                "import { Foe } from \"foes/foe\";\nexport class Orc extends Foe {\n  \
                 entities = 1;\n  own() { return this.entities; }\n}\n",
            ),
            (
                "scenes/harbor.gs",
                "import { Entity, Scene } from \"lumen:scene\";\n\
                 import { Orc } from \"../entities/orc\";\nexport class Harbor extends Scene {\n  \
                 begin() { print(this.entities.length(), this.find(Orc) is Entity); }\n}\n",
            ),
            ("scenes/harbor.map", "{\"layers\": [{\"name\": \"Entities\", \"objects\": []}]}"),
            ("scripts/entity.gs", "export class Entity {}\nlet own = new Entity();\n"),
        ];
        let game = game("from-beta", &files);
        let before = all(&game);
        assert!(game.is_laid_out() && game.has_to_organize());
        let plan = game.plan();
        let edits = game.edits_after(&plan.moves);
        game.put_all_elsewhere(&plan.moves).unwrap();
        crate::write_edits(&game.folder, &edits).unwrap();
        let after = all(&game);
        let foe = &after["objects/foes/foe.gs"];
        assert!(
            foe.contains("import { Object } from") && foe.contains("extends Object {"),
            "{foe}"
        );
        assert!(foe.contains("prey: Object?") && foe.contains("scene?.objects"), "{foe}");
        // A name that the game gave to something itself stays.
        assert_eq!(after["objects/orc.gs"], before["entities/orc.gs"]);
        assert_eq!(after["scripts/entity.gs"], before["scripts/entity.gs"]);
        assert_eq!(after["scenes/harbor.map"], before["scenes/harbor.map"]);
        let harbor = &after["scenes/harbor.gs"];
        assert!(
            harbor.contains("{ Object, Scene }") && harbor.contains("../objects/orc"),
            "{harbor}"
        );
        assert!(harbor.contains("this.objects.length(), this.find(Orc) is Object"), "{harbor}");
        assert!(!game.folder.join("entities").exists());

        let now = Project::open(&game.folder).unwrap();
        assert!(now.is_laid_out() && !now.has_to_organize());
        let back = plan.moves.back();
        let edits = now.edits_after(&back);
        now.put_all_elsewhere(&back).unwrap();
        crate::write_edits(&now.folder, &edits).unwrap();
        assert_eq!(all(&now), before);
        fs::remove_dir_all(&game.folder).unwrap();
    }
}
