//! The game as its resources, as the list of files shows it: what uses what, how something that is
//! several files is made, renamed, moved and thrown away as one, and where new ones go.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::SystemTime;

use rune::Tx;
use studio_core::map::{MAP_ENDING, Map};
use studio_core::objects::ObjectClass;
use studio_core::resources::{self, Group, Links, OTHER, OnMap, Part};
use studio_core::{Changed, Move, pack};

use crate::app::{App, Over};
use crate::explorer::{Place, Spot};

/// What the maps of a game have, and when each was changed last.
pub type Maps = BTreeMap<String, (Option<SystemTime>, OnMap)>;

/// What is known of the resources.
#[derive(Default)]
pub struct Resources {
    pub links: Links,
    maps: Maps,
}

impl Resources {
    /// The maps as they are known, for the thread that looks again.
    pub fn maps(&self) -> Maps {
        self.maps.clone()
    }

    /// Takes what was found. Says whether anything is another now.
    pub fn take(&mut self, (links, maps): (Links, Maps)) -> bool {
        let is_new = self.links != links;
        (self.links, self.maps) = (links, maps);
        is_new
    }
}

/// Finds what uses what, and reads the maps that have changed.
pub fn find(
    folder: &Path,
    programs: &BTreeMap<String, String>,
    objects: &[ObjectClass],
    maps: &[String],
    known: &Maps,
) -> (Links, Maps) {
    let read = |path: &String| {
        let place = folder.join(path);
        let changed = std::fs::metadata(&place).and_then(|it| it.modified()).ok();
        if let Some(it) = known.get(path).filter(|it| it.0 == changed) {
            return (path.clone(), it.clone());
        }
        let map = pack::read(&place).ok().and_then(|it| pack::text_of(path, it).ok());
        let map = map.and_then(|it| Map::read(&it).ok());
        let map = map.map_or_else(OnMap::default, |it| OnMap::of(path, &it));
        (path.clone(), (changed, map))
    };
    let maps: Maps = maps.iter().map(read).collect();
    let all = maps.iter().map(|(path, it)| (path.clone(), it.1.clone())).collect();
    (resources::links(programs, objects, &all), maps)
}

impl App {
    /// Whether the list shows what the game is made of. A game that isn't laid out in the folders of
    /// Lumen has only its files to show.
    pub fn sees_resources(&self) -> bool {
        !self.settings.shows_files && self.is_laid_out()
    }

    pub fn is_laid_out(&self) -> bool {
        self.project.as_ref().is_some_and(|it| it.is_laid_out())
    }

    /// What is in the list, if it shows resources.
    pub fn parts(&self) -> Option<Vec<Part>> {
        let project = self.project.as_ref().filter(|_| self.sees_resources())?;
        Some(project.resources(&self.folders, &self.resources.links))
    }

    /// Opens what most of a game is made in, as it is opened.
    pub fn open_first_groups(&mut self) {
        if self.sees_resources() {
            self.folders.extend(["scenes", "objects"].map(str::to_owned));
        }
    }

    /// The row that a file is found at. What isn't opened by itself is a part of another.
    pub fn row_of(&self, path: &str) -> Spot {
        if self.has_pack(path) {
            return Spot::folder(path);
        }
        let parts = self.parts_of(path);
        Spot::file(parts.first().map_or(path, String::as_str))
    }

    /// All files of the resource that one belongs to.
    pub fn parts_of(&self, path: &str) -> Vec<String> {
        match self.project.as_ref().filter(|_| self.sees_resources()) {
            Some(project) => project.parts_of(path),
            None => vec![path.to_owned()],
        }
    }

    /// What was changed below a resource: its other files, and what it uses.
    pub fn changed_below(&self, path: &str) -> Option<Changed> {
        let parts = self.parts_of(path);
        let used = self.resources.links.uses.get(path).into_iter().flatten();
        let all = parts.iter().chain(used).filter(|it| *it != path);
        all.filter_map(|it| self.comparing.of(it)).max()
    }

    /// Everything that goes along when something is done to these. What is pressed below its own
    /// resource is meant alone, unless it is to go elsewhere, as they are only found together.
    pub fn with_parts(&self, spots: &[Spot], goes_away: bool) -> Vec<Spot> {
        let mut all: Vec<Spot> = Vec::new();
        for spot in spots {
            let parts = if spot.is_folder { Vec::new() } else { self.parts_of(&spot.path) };
            let is_first = parts.first().is_some_and(|it| *it == spot.path);
            let files = parts.iter().filter(|_| is_first || goes_away).map(|it| Spot::file(it));
            let mut files: Vec<Spot> = files.collect();
            if files.is_empty() {
                files.push(Spot {
                    path: spot.path.clone(),
                    is_folder: spot.is_folder,
                    place: Place::Own,
                });
            }
            files.retain(|it| !all.contains(it));
            all.extend(files);
        }
        all
    }

    /// What a row is called.
    pub fn called(&self, spot: &Spot) -> String {
        match &spot.place {
            _ if !self.sees_resources() || spot.is_folder && spot.place == Place::Own => {
                spot.name().to_owned()
            }
            Place::Group => match resources::group_of(&spot.path) {
                Some(group) => group.title.to_owned(),
                None => "Other Files".to_owned(),
            },
            Place::Under(of) if self.parts_of(of).contains(&spot.path) => spot.name().to_owned(),
            _ => resources::name_of(&spot.path),
        }
    }

    /// The file that is meant with what is typed for a resource, or why there can't be one. `None` is
    /// for what is named like any file.
    pub fn resource_typed(&self, old: &Spot, typed: &str) -> Option<Result<String, String>> {
        if old.is_folder || !self.sees_resources() {
            return None;
        }
        let group = resources::group_of(&old.path)?;
        if resources::name_of(&old.path) == old.name() {
            return None;
        }
        let first = self.row_of(&old.path).path;
        let (_, ending) = first.rsplit_once('.')?;
        let typed = typed.strip_suffix(&format!(".{ending}")).unwrap_or(typed);
        let parent = first.rsplit_once('/').map_or("", |it| it.0);
        let (within, name) = typed.rsplit_once('/').unwrap_or(("", typed));
        let has_class = matches!(group.folder, "scenes" | "objects" | "scripts");
        let name = if has_class {
            if let Some(why) = resources::why_no_class(name) {
                return Some(Err(why));
            }
            lumen::folders::file_name(&lumen::folders::class_name(name))
        } else {
            name.to_owned()
        };
        let all = [parent, within, &name].into_iter().filter(|it| !it.is_empty());
        Some(Ok(format!("{}.{ending}", all.collect::<Vec<_>>().join("/"))))
    }

    /// What has to move so that the first file of a resource is found at another path.
    pub fn moves_of(&self, from: &str, to: &str) -> Vec<Move> {
        let first = self.row_of(from).path;
        let stem = |path: &str| path.rsplit_once('.').map_or(path, |it| it.0).to_owned();
        let (old, new) = (stem(&first), stem(to));
        let parts = self.parts_of(from);
        if parts.len() < 2 {
            return vec![Move { from: from.to_owned(), to: to.to_owned() }];
        }
        let it = |path: String| Move { to: format!("{new}{}", &path[old.len()..]), from: path };
        parts.into_iter().map(it).collect()
    }

    /// Whether something can be put into a folder of the resources: what it is made of has to stay
    /// where it is found.
    pub fn belongs_in(&self, spot: &Spot, folder: &str) -> bool {
        if !self.sees_resources() || folder.is_empty() || folder == OTHER {
            return true;
        }
        let Some(group) = resources::group_of(folder) else { return true };
        if resources::group_of(&spot.path) == Some(group) {
            return true;
        }
        let path = format!("{folder}/{}", spot.name());
        !spot.is_folder && resources::is_at_home(&crate::explorer::as_file(&path))
    }

    /// The folder where files of a kind go in a game that is laid out: beside the one that is seen,
    /// if that is one of them.
    pub fn home_for(&self, group: &str) -> Option<String> {
        if !self.is_laid_out() {
            return None;
        }
        let seen = self.opened().map(|it| it.file.folder());
        let is_in = |it: &&str| it.split('/').next() == Some(group);
        Some(seen.filter(is_in).unwrap_or(group).to_owned())
    }

    /// Makes a resource of a group, in one of its folders. Some are asked about first.
    pub fn begin_resource(&mut self, group: &Group, folder: &str, tx: &mut Tx) {
        let over = match group.folder {
            "scenes" => Over::NewMap,
            "sprites" => Over::NewSprite,
            "tilesets" => Over::NewTiles,
            "sounds" => Over::NewSound,
            "music" => Over::NewSong,
            "particles" => Over::NewParticles,
            "fonts" => Over::NewFont,
            _ => return self.begin_new(Some(folder.to_owned()), false, tx),
        };
        self.begin_made(over, folder, "", tx);
    }

    /// Writes the class of a scene beside its map, if there is none. Answers its path.
    pub fn make_scene_class(&mut self, map: &str) -> Result<Option<String>, String> {
        let stem = map.strip_suffix(&format!(".{MAP_ENDING}")).unwrap_or(map);
        let Some(project) = &self.project else { return Ok(None) };
        let within = stem.strip_prefix("scenes/").filter(|_| project.is_laid_out());
        let class = within.filter(|it| resources::why_no_class(it).is_none());
        let Some((_, text)) = class.and_then(|it| resources::template("scenes", it)) else {
            return Ok(None);
        };
        let path = format!("{stem}.gs");
        if project.has(&path) {
            return Ok(None);
        }
        project.make_file(&path, &text)?;
        Ok(Some(path))
    }
}
