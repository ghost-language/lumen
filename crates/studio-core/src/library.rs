//! The library of a game: packs that somebody got elsewhere, as they came. Nothing in a pack is a
//! part of the game. What is taken from one becomes a resource, and the credits say from where.

use std::fs;
use std::path::{Component, Path};

use crate::edit::write_file;
use crate::map::{TILES_ENDING, TilesFile};
use crate::project::Kind;
use crate::resources;
use crate::sprite::{Animation, Area, ENDING, Image, Sprite, SpriteFile, Way};
use crate::zip;

/// The folder that packs are in.
pub use lumen::folders::LIBRARY;

/// What keeps the library out of Git. Most licenses don't allow passing the files on, which is what
/// a public repository does.
const IGNORED: &str = "# Most packs can't be passed on, so they stay out of Git.\n*\n";
/// A pack with more files than this is probably no pack.
const MOST: usize = 30_000;
/// A license that is longer than this is no text to read.
const MOST_TEXT: u64 = 200_000;
/// Where the credits are written.
pub const CREDITS: &str = "documents/credits.md";
/// The sides that a frame has as a rule.
const SIDES: [i32; 9] = [8, 16, 24, 32, 48, 64, 80, 96, 128];
/// What is fainter than this isn't seen by whoever cuts a sheet.
const FAINT: u8 = 20;
/// A file of a pack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// Its path in the pack.
    pub path: String,
    /// What it is.
    pub kind: Kind,
    /// How many bytes it has.
    pub size: u64,
}

impl Item {
    /// Its folder in the pack, which is empty for one that is in none.
    pub fn folder(&self) -> &str {
        self.path.rsplit_once('/').map_or("", |it| it.0)
    }

    /// Its name without its folder and its ending.
    pub fn stem(&self) -> &str {
        let name = self.path.rsplit('/').next().unwrap_or_default();
        name.rsplit_once('.').map_or(name, |it| it.0)
    }
}

/// A pack that is in the library.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pack {
    /// Its folder in the game, such as `library/pixel-forest`.
    pub folder: String,
    /// Its files, in the order that somebody would count them.
    pub items: Vec<Item>,
    /// What it says about what may be done with it: the path of the file, and its text.
    pub license: Option<(String, String)>,
}

impl Pack {
    /// Its name, as somebody would write it.
    pub fn name(&self) -> String {
        name_of(&self.folder)
    }
}

/// The name of a pack by its folder: `library/pixel-forest` is *Pixel Forest*.
pub fn name_of(folder: &str) -> String {
    let name = folder.rsplit('/').next().unwrap_or_default();
    let words = name.split(['-', '_', ' ']).filter(|it| !it.is_empty());
    let capital = |word: &str| {
        let mut letters = word.chars();
        letters.next().map_or_else(String::new, |it| it.to_uppercase().chain(letters).collect())
    };
    words.map(capital).collect::<Vec<String>>().join(" ")
}

/// Whether a path is the folder of a pack.
pub fn is_pack(path: &str) -> bool {
    let name = path.strip_prefix(LIBRARY).and_then(|it| it.strip_prefix('/'));
    name.is_some_and(|it| !it.is_empty() && !it.contains(['/', '.']))
}

/// A name for a folder or a file, out of any words: `Axe 1 (wood)` is `axe-1-wood`.
pub fn slug(words: &str) -> String {
    let mut name = String::new();
    for letter in words.chars() {
        if letter.is_alphanumeric() {
            name.extend(letter.to_lowercase());
        } else if !name.is_empty() && !name.ends_with('-') {
            name.push('-');
        }
    }
    name.trim_end_matches('-').to_owned()
}

/// A name for what comes from a file, without the size of its frames: `Axe 1 64x32` is `axe-1`.
pub fn tidy(stem: &str) -> String {
    let is_size = |word: &&str| size_in(word).is_none();
    let parts = stem.split([' ', '_', '-', '(', ')', '[', ']']);
    let name = slug(&parts.filter(is_size).collect::<Vec<_>>().join(" "));
    if name.is_empty() { slug(stem) } else { name }
}

/// The name of a download without what was counted in it: `Foes v1.2 (1)` is `Foes`.
fn without_version(mut name: &str) -> &str {
    let is_digits = |it: &str| !it.is_empty() && it.chars().all(|it| it.is_ascii_digit());
    let is_version = |word: &str| {
        let counted = word.strip_prefix('(').and_then(|it| it.strip_suffix(')'));
        let number = word.strip_prefix(['v', 'V']).unwrap_or(word);
        let has_sign = number.len() < word.len() || number.contains('.');
        counted.is_some_and(is_digits) || has_sign && number.split('.').all(is_digits)
    };
    while let Some((rest, last)) = name.trim_end().rsplit_once([' ', '_', '-'])
        && is_version(last)
        && !rest.trim().is_empty()
    {
        name = rest;
    }
    name
}

/// Puts a pack into the library: a ZIP, or a folder. Answers its folder in the game.
pub fn take_in(game: &Path, source: &Path) -> Result<String, String> {
    let shown = source.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let wrong = |why: String| format!("can't add `{shown}`: {why}");
    let is_folder = source.is_dir();
    let mut files = if is_folder {
        let mut files = Vec::new();
        read_folder(source, "", &mut files).map_err(wrong)?;
        files
    } else {
        let bytes = fs::read(source).map_err(|why| wrong(why.to_string()))?;
        zip::read(&bytes).map_err(wrong)?
    };
    files.retain(|(name, _)| is_wanted(name));
    without_outer_folder(&mut files);
    if files.is_empty() {
        return Err(wrong("there is nothing in it".to_owned()));
    }
    let stem = if is_folder { &*shown } else { shown.rsplit_once('.').map_or(&*shown, |it| it.0) };
    let stem = without_version(stem);
    let name = Some(slug(stem)).filter(|it| !it.is_empty()).unwrap_or_else(|| "pack".to_owned());
    let library = game.join(LIBRARY);
    let is_free = |name: &String| !library.join(name).exists();
    let others = (2..).map(|at| format!("{name}-{at}"));
    let name = std::iter::once(name.clone()).chain(others).find(is_free).unwrap_or(name);
    let place = library.join(&name);
    let write = || -> std::io::Result<()> {
        let is_new = !library.exists();
        fs::create_dir_all(&library)?;
        if is_new {
            fs::write(library.join(".gitignore"), IGNORED)?;
        }
        // It is there all at once, and not half of it if something goes wrong.
        let part = library.join(format!(".{name}.part"));
        _ = fs::remove_dir_all(&part);
        let written = files.iter().try_for_each(|(name, bytes)| {
            let file = part.join(name);
            fs::create_dir_all(file.parent().unwrap_or(&part))?;
            fs::write(file, bytes)
        });
        let moved = written.and_then(|()| fs::rename(&part, &place));
        if moved.is_err() {
            _ = fs::remove_dir_all(&part);
        }
        moved
    };
    write().map_err(|why| wrong(why.to_string()))?;
    Ok(format!("{LIBRARY}/{name}"))
}

/// Whether a file of an archive belongs to what somebody made, and stays in the folder of the pack.
fn is_wanted(name: &str) -> bool {
    let path = Path::new(name);
    let is_inside = path.components().all(|it| matches!(it, Component::Normal(_)));
    let is_system = |it: &str| it.starts_with('.') || it == "__MACOSX" || it == "Thumbs.db";
    // A `\\` or a `:` would be a part of the path on Windows.
    is_inside && !name.contains(['\\', ':']) && !name.split('/').any(is_system)
}

/// Takes away the folders that everything is in, as most archives have one.
fn without_outer_folder(files: &mut [zip::Entry]) {
    while let Some(outer) = files.first().and_then(|it| it.0.split_once('/')).map(|it| it.0) {
        let outer = format!("{outer}/");
        if !files.iter().all(|it| it.0.starts_with(&outer)) {
            return;
        }
        for (name, _) in files.iter_mut() {
            name.drain(..outer.len());
        }
    }
}

fn read_folder(from: &Path, before: &str, files: &mut Vec<zip::Entry>) -> Result<(), String> {
    let entries = fs::read_dir(from).map_err(|why| why.to_string())?;
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else { continue };
        // A link isn't followed, as it may lead back to where it is.
        let Ok(about) = entry.metadata() else { continue };
        let path = format!("{before}{name}");
        if !is_wanted(&path) {
            continue;
        }
        if about.is_dir() {
            read_folder(&entry.path(), &format!("{path}/"), files)?;
        } else if about.is_file() {
            files.push((path, fs::read(entry.path()).map_err(|why| why.to_string())?));
        }
        if files.len() > MOST {
            return Err(format!("it has more than {MOST} files"));
        }
    }
    Ok(())
}

/// Reads which files a pack has. `folder` is its folder in the game.
pub fn open(game: &Path, folder: &str) -> Result<Pack, String> {
    let (root, mut items) = (game.join(folder), Vec::new());
    let mut folders = vec![String::new()];
    while let Some(before) = folders.pop() {
        let entries = match fs::read_dir(root.join(&before)) {
            Ok(entries) => entries,
            // One that can't be read is left out, but there has to be a pack.
            Err(why) if before.is_empty() => return Err(format!("can't read `{folder}`: {why}")),
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            let Ok(about) = entry.metadata() else { continue };
            let path = format!("{before}{name}");
            if !is_wanted(&path) || items.len() > MOST {
                continue;
            }
            if about.is_dir() {
                folders.push(format!("{path}/"));
            } else if about.is_file() {
                items.push(Item { kind: Kind::of(&name), size: about.len(), path });
            }
        }
    }
    items.sort_by_cached_key(|it| (counted(it.folder()), counted(&it.path)));
    let license = license_of(&root, &items);
    Ok(Pack { folder: folder.to_owned(), items, license })
}

/// A path to sort by: `Item 2` comes before `Item 10`.
fn counted(path: &str) -> String {
    let (mut key, mut digits) = (String::new(), String::new());
    for letter in path.chars().chain(['\0']) {
        if letter.is_ascii_digit() {
            digits.push(letter);
            continue;
        }
        if !digits.is_empty() {
            let digits = std::mem::take(&mut digits);
            key.push_str(&format!("{:0>12}", digits.trim_start_matches('0')));
        }
        key.extend(letter.to_lowercase());
    }
    key
}

/// The text that says what may be done with a pack. One that is called a license comes first, and
/// then whatever tells of the pack.
fn license_of(root: &Path, items: &[Item]) -> Option<(String, String)> {
    let rank = |it: &Item| {
        let name = it.path.rsplit('/').next()?.to_lowercase();
        let is_text = name.ends_with(".txt") || name.ends_with(".md") || !name.contains('.');
        let words = ["license", "licence", "terms", "credits", "readme", "read me"];
        let at = words.iter().position(|word| name.contains(word));
        // Any text at the top is most likely about the pack.
        let at = at.or((it.folder().is_empty() && name.ends_with(".txt")).then_some(words.len()))?;
        (is_text && it.size <= MOST_TEXT).then_some((at, it.path.matches('/').count()))
    };
    let (_, item) = items.iter().filter_map(|it| Some((rank(it)?, it))).min_by_key(|it| it.0)?;
    let text = String::from_utf8_lossy(&fs::read(root.join(&item.path)).ok()?).into_owned();
    Some((item.path.clone(), text.replace('\r', "").trim().to_owned()))
}

/// Where the size of a frame is from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// The name of the file says it, as in `Axe 64x32.png`.
    Name,
    /// It is the smallest grid that no drawing crosses.
    Guess,
    /// It is one frame.
    Whole,
    /// Somebody typed it.
    Typed,
}

/// A size in a name, such as `64x32`.
fn size_in(word: &str) -> Option<[i32; 2]> {
    let (wide, tall) = word.split_once(['x', 'X', '×'])?;
    let wide: String = wide.chars().rev().take_while(char::is_ascii_digit).collect();
    let wide: String = wide.chars().rev().collect();
    let tall: String = tall.chars().take_while(char::is_ascii_digit).collect();
    let size = [wide.parse().ok()?, tall.parse().ok()?];
    size.iter().all(|it| (4..=1024).contains(it)).then_some(size)
}

/// How large a frame of a sheet is, by its name or by what is drawn on it.
pub fn frame_of(stem: &str, image: &Image) -> ([i32; 2], How) {
    let whole = size_of(image);
    let fits = |size: &[i32; 2]| whole[0] % size[0] == 0 && whole[1] % size[1] == 0;
    let words = stem.split([' ', '_', '-', '(', ')', '[', ']']);
    if let Some(size) = words.filter_map(size_in).rfind(fits) {
        return (size, if size == whole { How::Whole } else { How::Name });
    }
    if let Some(size) = grid_of(image) {
        return (size, How::Guess);
    }
    // A strip of squares, which are too close to each other for a grid to be seen.
    let [wide, tall] = whole;
    if (8..=128).contains(&tall) && wide >= 2 * tall && wide % tall == 0 && wide / tall <= 32 {
        return ([tall, tall], How::Guess);
    }
    (whole, How::Whole)
}

/// The smallest grid that nothing drawn crosses, with frames that are square or twice as long as
/// wide. None if there is only one that fits everything.
fn grid_of(image: &Image) -> Option<[i32; 2]> {
    let [wide, tall] = [image.width(), image.height()];
    let is_drawn = |x: i32, y: i32| image.get([x, y])[3] > FAINT;
    // Drawn on both sides of a line is what crosses it.
    let is_crossed_across = |x: i32| (0..tall).any(|y| is_drawn(x - 1, y) && is_drawn(x, y));
    let is_crossed_down = |y: i32| (0..wide).any(|x| is_drawn(x, y - 1) && is_drawn(x, y));
    let sides = |whole: i32, is_crossed: &dyn Fn(i32) -> bool| -> Vec<i32> {
        let is_free = |side: &i32| {
            let step = usize::try_from(*side).unwrap_or(1);
            whole % side == 0 && !(*side..whole).step_by(step).any(is_crossed)
        };
        SIDES.into_iter().chain([whole]).filter(|it| *it <= whole).filter(is_free).collect()
    };
    let [across, down] = [sides(wide, &is_crossed_across), sides(tall, &is_crossed_down)];
    let all = across.iter().flat_map(|w| down.iter().map(move |h| [*w, *h]));
    let is_usual = |[w, h]: &[i32; 2]| w == h || *w == h * 2 || *h == w * 2;
    let size = all.filter(is_usual).min_by_key(|[w, h]| (w * h, w != h))?;
    // Small things apart from each other fit a grid that is too small as well. So most frames have
    // to have something on them, or nothing is known.
    let count = (wide / size[0]) * (tall / size[1]);
    let frames = rows_of(image, size).iter().sum::<usize>();
    (count > 1 && frames * 2 >= usize::try_from(count).unwrap_or(0)).then_some(size)
}

/// How many frames each row of a sheet has, up to the last one with something on it.
pub fn rows_of(image: &Image, [wide, tall]: [i32; 2]) -> Vec<usize> {
    if wide < 1 || tall < 1 {
        return Vec::new();
    }
    let columns = image.width() / wide;
    let is_used = |x: i32, y: i32| {
        let area = Area::new(x * wide, y * tall, wide, tall);
        area.pixels().any(|at| image.get(at)[3] > 0)
    };
    let used = |y: i32| (0..columns).rev().find(|x| is_used(*x, y)).map_or(0, |x| x + 1);
    (0..image.height() / tall).map(|y| usize::try_from(used(y)).unwrap_or(0)).collect()
}

/// A sprite out of a sheet, with an animation for each row that has more than one frame. Frames at
/// the end of a row with nothing on them are left out.
pub fn sprite_of(image: &Image, size: [i32; 2], name: &str) -> Sprite {
    let rows = rows_of(image, size);
    let columns = usize::try_from(image.width() / size[0].max(1)).unwrap_or(1);
    let mut sprite = Sprite::from_image(image.clone());
    if !sprite.split(size[0], size[1]) {
        return sprite;
    }
    for (at, used) in rows.iter().enumerate().rev() {
        let end = ((at + 1) * columns).min(sprite.frames.len());
        let from = at * columns + used;
        // One has to stay, also if nothing is drawn at all.
        if from < end && end - from < sprite.frames.len() {
            sprite.remove_frames(from..end);
        }
    }
    let filled: Vec<usize> = rows.into_iter().filter(|it| *it > 0).collect();
    let mut from = 0;
    for (at, count) in filled.iter().enumerate() {
        let name = if filled.len() > 1 { format!("row-{}", at + 1) } else { name.to_owned() };
        if *count > 1 {
            let color = Animation::COLORS[at % Animation::COLORS.len()];
            let to = from + count - 1;
            sprite.animations.push(Animation { name, from, to, way: Way::Forward, color });
        }
        from += count;
    }
    sprite
}

/// The credits with what was taken from a pack: `added` are the files of the game, each with the
/// one of the pack that it was made of. What somebody wrote there stays as it is.
pub fn credited(credits: &str, pack: &Pack, added: &[(String, String)]) -> String {
    let heading = format!("## {}", pack.name());
    let line = |(file, from): &(String, String)| format!("- `{file}` from `{from}`");
    let mut lines: Vec<String> = credits.trim_end().lines().map(str::to_owned).collect();
    if lines.is_empty() {
        lines.push("# Credits".to_owned());
    }
    let from = lines.iter().position(|it| it.trim_end() == heading).unwrap_or_else(|| {
        lines.extend([String::new(), heading]);
        let mut at = lines.len() - 1;
        if let Some((file, text)) = &pack.license {
            let first = text.lines().map(str::trim).find(|it| !it.is_empty());
            let first = first.map_or(String::new(), |it| format!(" It begins: “{}”", cut(it)));
            let said = format!("What may be done with it is in `{}/{file}`.{first}", pack.folder);
            lines.extend([String::new(), said]);
            at = lines.len() - 3;
        }
        lines.push(String::new());
        at
    });
    let after = lines[from + 1..].iter().position(|it| it.starts_with('#'));
    let mut end = after.map_or(lines.len(), |it| from + 1 + it);
    while after.is_some() && end > from + 1 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    for it in added.iter().map(line).filter(|it| !lines[from..].contains(it)).collect::<Vec<_>>() {
        lines.insert(end, it);
        end += 1;
    }
    lines.join("\n") + "\n"
}

/// A line that isn't too long to be read at a glance.
fn cut(line: &str) -> String {
    let most = 120;
    if line.chars().count() <= most {
        return line.to_owned();
    }
    line.chars().take(most).collect::<String>().trim_end().to_owned() + "…"
}

/// What something of a pack becomes in the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum As {
    /// A sprite, with its frames and animations.
    Sprite,
    /// A tileset.
    Tileset,
    /// An entity, and a sprite with its name that it looks like.
    Entity,
    /// A sound.
    Sound,
    /// A piece of music.
    Music,
    /// Anything else, which goes where the others of its kind are.
    Same(&'static str),
}

impl As {
    /// What one is called.
    pub fn title(self) -> &'static str {
        match self {
            As::Sprite => "Sprite",
            As::Tileset => "Tileset",
            As::Entity => "Entity",
            As::Sound => "Sound",
            As::Music => "Music",
            As::Same(folder) => resources::group_of(folder).map_or("File", |it| it.one),
        }
    }

    /// The folder that it goes to.
    pub fn folder(self) -> &'static str {
        match self {
            As::Sprite => "sprites",
            As::Tileset => "tilesets",
            As::Entity => "entities",
            As::Sound => "sounds",
            As::Music => "music",
            As::Same(folder) => folder,
        }
    }

    /// Whether it is made of a picture that is taken apart.
    pub fn is_cut(self) -> bool {
        matches!(self, As::Sprite | As::Tileset | As::Entity)
    }
}

impl Item {
    fn ending(&self) -> String {
        self.path.rsplit_once('.').map_or_else(String::new, |it| it.1.to_ascii_lowercase())
    }

    /// What it can become, the likeliest first. There is nothing for what Lumen can't use.
    pub fn ways(&self) -> &'static [As] {
        match &*self.ending() {
            "png" | "jpg" | "jpeg" | "gif" => &[As::Sprite, As::Tileset, As::Entity],
            ENDING => &[As::Sprite, As::Entity],
            TILES_ENDING => &[As::Tileset],
            "wav" | "ogg" | "mp3" | "sound" => &[As::Sound, As::Music],
            "song" => &[As::Music, As::Sound],
            "particles" => &[As::Same("particles")],
            "wgsl" => &[As::Same("shaders")],
            "font" | "ttf" | "otf" => &[As::Same("fonts")],
            _ => &[],
        }
    }

    /// Whether it is a picture that says nothing of its frames.
    pub fn is_picture(&self) -> bool {
        self.ways().contains(&As::Tileset) && self.ways().contains(&As::Sprite)
    }
}

/// Something that is to be taken from a pack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Take {
    /// Its path in the pack.
    pub path: String,
    /// What it becomes.
    pub way: As,
    /// What it is called in the game, without an ending.
    pub name: String,
    /// How large a frame or a tile is, if it is a picture.
    pub size: [i32; 2],
}

/// Puts what was chosen into the game, and the credits with it. A picture is read by `decode`.
/// Answers the files that were made. If one can't be made, none is.
pub fn take(
    game: &Path,
    pack: &Pack,
    all: &[Take],
    decode: impl Fn(&[u8]) -> Result<Image, String>,
) -> Result<Vec<String>, String> {
    let (mut made, mut added) = (Vec::new(), Vec::new());
    for it in all {
        let done = make(game, pack, it, &decode, &mut made);
        if let Err(why) = done {
            made.iter().for_each(|it| _ = fs::remove_file(game.join(it)));
            return Err(format!("can't add `{}`: {why}", it.path));
        }
        added.extend(made.last().map(|file: &String| (file.clone(), it.path.clone())));
    }
    let credits = fs::read_to_string(game.join(CREDITS)).unwrap_or_default();
    let credits = credited(&credits, pack, &added);
    write_file(&game.join(CREDITS), credits.as_bytes())
        .map_err(|why| format!("can't write `{CREDITS}`: {why}"))?;
    Ok(made)
}

/// Makes the files of one. What it is made of comes last.
fn make(
    game: &Path,
    pack: &Pack,
    it: &Take,
    decode: &impl Fn(&[u8]) -> Result<Image, String>,
    made: &mut Vec<String>,
) -> Result<(), String> {
    let from = game.join(&pack.folder).join(&it.path);
    let mut bytes = fs::read(from).map_err(|why| why.to_string())?;
    let mut ending = it.path.rsplit_once('.').map_or("", |it| it.1).to_ascii_lowercase();
    let is_picture = !matches!(&*ending, ENDING | TILES_ENDING);
    let mut put = |path: String, bytes: &[u8]| {
        let place = game.join(&path);
        if place.exists() {
            return Err(format!("`{path}` already exists"));
        }
        write_file(&place, bytes).map_err(|why| format!("can't write `{path}`: {why}"))?;
        made.push(path);
        Ok(())
    };
    let mut folder = it.way.folder();
    if it.way == As::Entity {
        let (path, text) = resources::template("entities", &it.name).ok_or("it has no name")?;
        put(path, text.as_bytes())?;
        folder = As::Sprite.folder();
    }
    if it.way == As::Tileset && is_picture {
        bytes = TilesFile::new(it.size, decode(&bytes)?).bytes()?;
        TILES_ENDING.clone_into(&mut ending);
    } else if it.way.is_cut() && is_picture {
        let image = decode(&bytes)?;
        let sprite = sprite_of(&image, it.size, &it.name);
        // One picture stays as it is, and can be changed with any other program.
        if sprite.frames.len() > 1 || [sprite.width, sprite.height] != size_of(&image) {
            bytes = SpriteFile::new(sprite).write()?;
            ENDING.clone_into(&mut ending);
        }
    }
    put(format!("{folder}/{}.{ending}", it.name), &bytes)
}

fn size_of(image: &Image) -> [i32; 2] {
    [image.width(), image.height()]
}

/// A name that nothing has yet where something goes, as code finds it by its name alone: this one,
/// or the same with a number. `taken` are the files of the game.
pub fn free_name<'a>(name: &str, way: As, taken: impl Iterator<Item = &'a str> + Clone) -> String {
    let folders: &[&str] = match way {
        As::Entity => &["entities", "sprites"],
        As::Sound | As::Music => &["sounds", "music"],
        _ => &[way.folder()],
    };
    let is_taken = |name: &str| {
        let has = |path: &str| {
            let (folder, rest) = path.split_once('/').unwrap_or_default();
            let file = rest.rsplit('/').next().unwrap_or_default();
            let stem = file.rsplit_once('.').map_or(file, |it| it.0);
            folders.contains(&folder) && stem.eq_ignore_ascii_case(name)
        };
        taken.clone().any(has)
    };
    let others = (2..).map(|at| format!("{name}-{at}"));
    std::iter::once(name.to_owned()).chain(others).find(|it| !is_taken(it)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use crate::sprite::Rgba;

    use super::*;

    const INK: Rgba = [20, 20, 20, 255];

    /// A sheet with a dot of 4 by 4 in the middle of some frames.
    fn sheet(frame: [i32; 2], rows: &[i32], columns: i32) -> Image {
        let size = [columns * frame[0], rows.len() as i32 * frame[1]];
        Image::from_fn(size[0], size[1], |[x, y]| {
            let is_used = x / frame[0] < rows[(y / frame[1]) as usize];
            let [x, y] = [x % frame[0] - frame[0] / 2, y % frame[1] - frame[1] / 2];
            let is_dot = (-6..6).contains(&x) && (-6..6).contains(&y);
            if is_used && is_dot { INK } else { [0; 4] }
        })
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let folder =
            std::env::temp_dir().join(format!("lumen-library-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_zip_becomes_a_pack() {
        let game = folder("zip");
        let files = [
            ("Forest Pack/License.txt", "You may use it.\r\nYou may not sell it."),
            ("Forest Pack/Art/Item 10.png", "b"),
            ("Forest Pack/Art/Item 2.png", "a"),
            ("Forest Pack/.DS_Store", ""),
            ("__MACOSX/Forest Pack/._a", ""),
            ("../out.txt", "never"),
            ("Forest Pack/../../out.txt", "never"),
        ];
        let files: Vec<zip::Entry> =
            files.iter().map(|it| (it.0.to_owned(), it.1.as_bytes().to_vec())).collect();
        let source = game.join("Forest_Pack (v1.2).zip");
        fs::write(&source, zip::write(&files).unwrap()).unwrap();
        assert_eq!(take_in(&game, &source).unwrap(), "library/forest-pack-v1-2");
        assert_eq!(take_in(&game, &source).unwrap(), "library/forest-pack-v1-2-2");
        assert!(fs::read_to_string(game.join("library/.gitignore")).unwrap().contains("\n*\n"));
        assert!(!game.parent().unwrap().join("out.txt").exists());
        let pack = open(&game, "library/forest-pack-v1-2").unwrap();
        let paths: Vec<&str> = pack.items.iter().map(|it| &*it.path).collect();
        assert_eq!(paths, ["License.txt", "Art/Item 2.png", "Art/Item 10.png"]);
        assert_eq!(pack.name(), "Forest Pack V1 2");
        let (file, text) = pack.license.unwrap();
        assert_eq!((&*file, &*text), ("License.txt", "You may use it.\nYou may not sell it."));
        // A folder does as well, and something else doesn't.
        fs::create_dir_all(game.join("Plain/a")).unwrap();
        fs::write(game.join("Plain/a/b.png"), "x").unwrap();
        assert_eq!(take_in(&game, &game.join("Plain")).unwrap(), "library/plain");
        assert!(game.join("library/plain/b.png").exists());
        fs::write(game.join("no.zip"), "no").unwrap();
        let why = take_in(&game, &game.join("no.zip")).unwrap_err();
        assert!(why.starts_with("can't add `no.zip`: it is damaged"), "{why}");
        assert!(!game.join("library/no").exists());
        fs::remove_dir_all(game).unwrap();
    }

    #[test]
    fn a_frame_is_as_large_as_the_name_says_or_the_drawings_allow() {
        let of = |stem: &str, image: &Image| frame_of(stem, image);
        let wide = sheet([64, 32], &[8], 8);
        assert_eq!(of("Axe 1 64x32", &wide), ([64, 32], How::Name));
        assert_eq!(of("axe_64x32-export", &wide), ([64, 32], How::Name));
        // A size that doesn't fit is about something else.
        assert_eq!(of("Axe 60x60", &sheet([32, 32], &[4, 3], 4)), ([32, 32], How::Guess));
        assert_eq!(of("Slime", &sheet([24, 24], &[6, 4, 2], 6)).0, [24, 24]);
        // What fills everything has no grid to be seen.
        let full = Image::from_fn(160, 100, |_| INK);
        assert_eq!(of("Banner", &full), ([160, 100], How::Whole));
        let strip = Image::from_fn(96, 16, |_| INK);
        assert_eq!(of("Water", &strip), ([16, 16], How::Guess));
        assert_eq!(of("Chest", &sheet([32, 32], &[1], 1)).1, How::Whole);
    }

    #[test]
    fn each_row_is_an_animation() {
        let sprite = sprite_of(&sheet([32, 32], &[4, 0, 2, 1], 4), [32, 32], "slime");
        assert_eq!(([sprite.width, sprite.height], sprite.frames.len()), ([32, 32], 7));
        let all: Vec<_> = sprite.animations.iter().map(|it| (&*it.name, it.from, it.to)).collect();
        assert_eq!(all, [("row-1", 0, 3), ("row-2", 4, 5)]);
        assert!((0..7).all(|it| !sprite.flatten(it, sprite.area()).is_clear()));
        let one = sprite_of(&sheet([32, 32], &[3], 4), [32, 32], "torch");
        assert_eq!((one.frames.len(), &*one.animations[0].name), (3, "torch"));
        let whole = sprite_of(&sheet([32, 32], &[1], 1), [32, 32], "chest");
        assert_eq!((whole.frames.len(), whole.animations.len()), (1, 0));
        let empty = sprite_of(&Image::new(64, 32), [32, 32], "none");
        assert!(!empty.frames.is_empty());
    }

    #[test]
    fn a_name_is_made_of_any_words() {
        assert_eq!(tidy("Axe 1 64x32"), "axe-1");
        assert_eq!(tidy("UI_TravelBook_Icon (24x24)"), "ui-travelbook-icon");
        assert_eq!(tidy("32x32"), "32x32");
        assert_eq!(name_of("library/pixel-forest"), "Pixel Forest");
        assert!(is_pack("library/forest") && !is_pack("library/a/b") && !is_pack("library/a.gs"));
    }

    #[test]
    fn a_pack_is_called_what_its_download_is_without_the_version() {
        let all =
            ["Foes v1.2 (1)", "foes_1.0.3", "Foes-v2", "Foes 16x16", "Foes 2", "v1.0", "a (b)"];
        let names = ["Foes", "foes", "Foes", "Foes 16x16", "Foes 2", "v1.0", "a (b)"];
        assert_eq!(all.map(without_version), names);
    }

    #[test]
    fn what_is_taken_is_a_part_of_the_game() {
        let game = folder("take");
        let place = game.join("library/foes/Art");
        fs::create_dir_all(&place).unwrap();
        let png = |image: &Image| crate::sprite::png(image).unwrap();
        fs::write(place.join("Slime.png"), png(&sheet([32, 32], &[4, 2], 4))).unwrap();
        fs::write(place.join("Chest.png"), png(&sheet([32, 32], &[1], 1))).unwrap();
        fs::write(place.join("Step.wav"), "sound").unwrap();
        let pack = open(&game, "library/foes").unwrap();
        let of = |path: &str, way, name: &str| Take {
            path: path.to_owned(),
            way,
            name: name.to_owned(),
            size: [32, 32],
        };
        let decode = |bytes: &[u8]| crate::sprite::from_png(bytes);
        let all = [
            of("Art/Slime.png", As::Entity, "slime"),
            of("Art/Chest.png", As::Sprite, "chest"),
            of("Art/Slime.png", As::Tileset, "goo"),
            of("Art/Step.wav", As::Sound, "step"),
        ];
        let made = take(&game, &pack, &all, decode).unwrap();
        let slime = ["entities/slime.gs", "sprites/slime.sprite"];
        assert_eq!(made[..2], slime);
        assert_eq!(made[2..], ["sprites/chest.png", "tilesets/goo.tiles", "sounds/step.wav"]);
        let class = fs::read_to_string(game.join("entities/slime.gs")).unwrap();
        assert!(class.contains("export class Slime extends Entity"), "{class}");
        let sprite = SpriteFile::read(&fs::read(game.join(slime[1])).unwrap()).unwrap().sprite;
        assert_eq!((sprite.frames.len(), sprite.animations.len()), (6, 2));
        let credits = fs::read_to_string(game.join(CREDITS)).unwrap();
        assert!(credits.contains("## Foes\n\n- `sprites/slime.sprite` from `Art/Slime.png`\n"));
        // Nothing is written over, and nothing is left of what went wrong.
        let again =
            [of("Art/Step.wav", As::Sound, "other"), of("Art/Chest.png", As::Sprite, "chest")];
        let why = take(&game, &pack, &again, decode).unwrap_err();
        assert_eq!(why, "can't add `Art/Chest.png`: `sprites/chest.png` already exists");
        assert!(!game.join("sounds/other.wav").exists());
        let there = ["sprites/foes/chest.png", "sounds/step.wav", "sprites/chest-2.png"];
        let free = |name: &str, way| free_name(name, way, there.into_iter());
        assert_eq!(free("chest", As::Sprite), "chest-3");
        assert_eq!(free("step", As::Music), "step-2");
        assert_eq!(free("chest", As::Tileset), "chest");
        fs::remove_dir_all(game).unwrap();
    }

    #[test]
    fn credits_say_what_is_from_where() {
        let license = Some(("License.txt".to_owned(), "\nFree for games.\nMore".to_owned()));
        let pack = Pack { folder: "library/forest".into(), license, ..Pack::default() };
        let of = |file: &str, from: &str| (file.to_owned(), from.to_owned());
        let first = credited("", &pack, &[of("sprites/axe.sprite", "Art/Axe.png")]);
        assert_eq!(
            first,
            "# Credits\n\n## Forest\n\nWhat may be done with it is in `library/forest/License.txt`. \
             It begins: “Free for games.”\n\n- `sprites/axe.sprite` from `Art/Axe.png`\n"
        );
        let other = Pack { folder: "library/town".into(), ..Pack::default() };
        let both = credited(&first, &other, &[of("sounds/step.ogg", "step.ogg")]);
        assert!(both.ends_with("\n\n## Town\n\n- `sounds/step.ogg` from `step.ogg`\n"), "{both}");
        // Another from the first goes to the others of it, and the same one only once.
        let more = [of("sprites/axe.sprite", "Art/Axe.png"), of("sprites/bow.png", "Art/Bow.png")];
        let all = credited(&both, &pack, &more);
        assert!(
            all.contains("`Art/Axe.png`\n- `sprites/bow.png` from `Art/Bow.png`\n\n## Town"),
            "{all}"
        );
        assert_eq!(all.matches("axe.sprite").count(), 1);
    }
}
