//! The classes of objects in the game that is open, with what they look like: what an object of
//! a map can be made of. They are found with the problems, in the same thread.

use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;
use std::time::SystemTime;

use rune::{Pixels, Tx};
use studio_core::map::MapTool;
use studio_core::objects::{ObjectClass, first_frame, in_folder};

use crate::app::App;

/// A sprite that is larger isn't drawn on a map, as it is hardly one that stands there.
const MOST_SIDE: i32 = 1024;

/// What a sprite looks like, and how large it is.
#[derive(Clone)]
pub struct Face {
    pub pixels: Pixels,
    pub size: [i32; 2],
}

/// When the files of sprites were changed last.
pub type Stamps = BTreeMap<String, Option<SystemTime>>;
/// The size of a sprite and its pixels, or nothing if it can't be read.
type Drawn = Option<([i32; 2], Vec<u8>)>;

/// What a thread has found: the classes, and the sprites that weren't known as they are now.
pub struct Found {
    all: Vec<ObjectClass>,
    stamps: Stamps,
    drawn: BTreeMap<String, Drawn>,
}

impl Found {
    pub fn all(&self) -> &[ObjectClass] {
        &self.all
    }
}

#[derive(Default)]
pub struct Objects {
    pub all: Vec<ObjectClass>,
    /// By the paths of their files.
    faces: BTreeMap<String, Face>,
    stamps: Stamps,
    /// How large the sprite of each kind is, which the maps need to know.
    pub sizes: Rc<BTreeMap<String, [i32; 2]>>,
}

impl Objects {
    /// The one with a name.
    pub fn named(&self, kind: &str) -> Option<&ObjectClass> {
        self.all.iter().find(|it| it.name == kind)
    }

    /// What an object of a kind looks like.
    pub fn face(&self, kind: &str) -> Option<&Face> {
        self.faces.get(self.named(kind)?.sprite.as_ref()?)
    }

    /// When the sprites were changed that are known already.
    pub fn stamps(&self) -> Stamps {
        self.stamps.clone()
    }

    /// Takes what was found. Says whether anything is another now.
    fn take(&mut self, found: Found) -> bool {
        let Found { all, stamps, drawn } = found;
        let is_same = self.all == all && self.stamps == stamps && drawn.is_empty();
        if is_same {
            return false;
        }
        for (path, drawn) in drawn {
            let face = drawn.map(|(size, bytes)| {
                let [wide, tall] = size.map(|it| it as u32);
                Face { pixels: Pixels::from_rgba(wide, tall, bytes), size }
            });
            match face {
                Some(face) => _ = self.faces.insert(path, face),
                None => _ = self.faces.remove(&path),
            }
        }
        self.faces.retain(|path, _| stamps.contains_key(path));
        (self.all, self.stamps) = (all, stamps);
        let size = |it: &ObjectClass| Some((it.name.clone(), self.face(&it.name)?.size));
        self.sizes = Rc::new(self.all.iter().filter_map(size).collect());
        true
    }
}

/// Finds the classes of objects in the programs of a game, and reads the sprites that have changed.
pub fn find(folder: &Path, programs: &BTreeMap<String, String>, known: &Stamps) -> Found {
    let all = in_folder(folder, programs);
    let (mut stamps, mut drawn) = (Stamps::new(), BTreeMap::new());
    for path in all.iter().filter_map(|it| it.sprite.as_ref()) {
        let place = lumen::assets::tidy(&folder.join(path));
        let changed = std::fs::metadata(&place).and_then(|it| it.modified()).ok();
        if stamps.insert(path.clone(), changed).is_some() || known.get(path) == Some(&changed) {
            continue;
        }
        let image = first_frame(&place);
        let image = image.filter(|it| {
            let [wide, tall] = [it.width(), it.height()];
            wide.min(tall) > 0 && wide.max(tall) <= MOST_SIDE
        });
        drawn.insert(path.clone(), image.map(|it| ([it.width(), it.height()], it.bytes())));
    }
    Found { all, stamps, drawn }
}

impl App {
    /// Takes what was found, and says whether anything is another now.
    pub fn take_objects(&mut self, found: Found) -> bool {
        let is_new = self.objects.take(found);
        // A class that is gone can't be put down anymore.
        if self.objects.named(&self.map_art.tools.kind).is_none() {
            self.map_art.tools.kind.clear();
        }
        is_new
    }

    /// Takes what an object is made from next: a class, or nothing for a plain one.
    pub fn take_class(&mut self, kind: &str) {
        self.map_art.popup = None;
        kind.clone_into(&mut self.map_art.tools.kind);
        self.take_map_tool(MapTool::Object);
    }

    /// Finds them at once, for a picture of the window and for tests.
    pub fn find_objects_now(&mut self) {
        let Some(project) = &self.project else { return };
        let programs = project.files.iter().filter(|it| it.kind == studio_core::Kind::Code);
        let read = |it: &studio_core::File| {
            Some((it.path.clone(), std::fs::read_to_string(project.place(it)).ok()?))
        };
        let programs = programs.filter_map(read).collect();
        let found = find(&project.folder, &programs, &self.objects.stamps());
        let maps: Vec<String> =
            project.files.iter().filter(|it| it.is_map()).map(|it| it.path.clone()).collect();
        let known = self.resources.maps();
        let links = crate::resources::find(&project.folder, &programs, found.all(), &maps, &known);
        self.take_objects(found);
        self.resources.take(links);
    }

    /// The class of the object that is chosen on the map.
    pub fn class_chosen(&self) -> Option<&ObjectClass> {
        self.objects.named(&self.map()?.document.at_object()?.kind)
    }

    /// Opens the program with the class of the object that is chosen.
    pub fn open_class(&mut self, tx: &mut Tx) {
        let Some(class) = self.class_chosen().cloned() else { return };
        // Whoever goes there comes back to the map.
        if let Some(path) = self.opened().map(|it| it.file.path.clone()) {
            self.tabs.keep(&path);
        }
        self.go_and_remember(&class.path, class.at, tx);
    }
}
