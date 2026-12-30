//! The icons that the app can have in the Dock and in the taskbar. Each is the logo in another
//! light, or Wisp, Ghost's mascot, whose outline is always that of `resources/app/wisp/wisp.svg`.
//! They were drawn from the files beside them that end in `.svg`, on Apple's grid, which has room
//! around the tile.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use rune::Pixels;
use rune_codecs::png;
use studio_core::{Picture, Settings};

use crate::files::decode;

/// How large each picture is.
const SIZE: usize = 512;
/// Where the tile begins in it, and how large it is.
const TILE: [usize; 2] = [50, 412];

/// Gives an app on a Mac the icon in a file, as pasting one in *Get Info* does, or its own one again
/// without a file. That is a program for `osascript`, as only `unsafe` code can ask AppKit from here.
const KEEP: &str = r#"
ObjC.import("AppKit");
function run([app, file]) {
    const icon = file ? $.NSImage.alloc.initWithContentsOfFile(file) : $();
    if (file && icon.isNil()) throw new Error("the picture can't be read");
    if (!$.NSWorkspace.sharedWorkspace.setIconForFileOptions(icon, app, 0)) {
        throw new Error("the app can't be changed");
    }
}
"#;
/// Where a Mac keeps the icon that somebody gave to an app.
const GIVEN: &str = "Icon\r";

/// One of them.
pub struct AppIcon {
    pub name: &'static str,
    /// As a PNG.
    bytes: &'static [u8],
    /// As it is drawn in the app, once it was.
    drawn: OnceLock<Pixels>,
}

macro_rules! icons {
    ($($name:literal $file:literal,)*) => {
        [$(AppIcon {
            name: $name,
            bytes: include_bytes!(concat!("../../../resources/app/icons/", $file, ".png")),
            drawn: OnceLock::new(),
        }),*]
    };
}

/// How many there are with the logo. Those after them have Wisp.
pub const SUNS: usize = 10;

/// The first is the one that the app comes with.
pub static ALL: [AppIcon; SUNS + 9] = icons! {
    "Graphite" "graphite",
    "Daylight" "daylight",
    "Amber" "amber",
    "Dusk" "dusk",
    "Midnight" "midnight",
    "Eclipse" "eclipse",
    "Horizon" "horizon",
    "Pixel" "pixel",
    "Blueprint" "blueprint",
    "Spectrum" "spectrum",
    "Wisp" "wisp",
    "Daybreak" "daybreak",
    "Ember" "ember",
    "Haunt" "haunt",
    "Phantom" "phantom",
    "Moonlight" "moonlight",
    "Pumpkin" "pumpkin",
    "Ectoplasm" "ectoplasm",
    "Neon" "neon",
};

/// The one that was chosen.
pub fn chosen(settings: &Settings) -> &'static AppIcon {
    let named = |name: &String| ALL.iter().find(|it| it.name == name);
    settings.app_icon.as_ref().and_then(named).unwrap_or(&ALL[0])
}

impl AppIcon {
    pub fn is_standard(&self) -> bool {
        self.name == ALL[0].name
    }

    /// The system shows it from now on: on a Mac at once, and elsewhere in windows that open later.
    pub fn show(&self) {
        let shown = if cfg!(target_os = "macos") {
            rune::set_app_icon(self.bytes)
        } else {
            // Room around the tile would only make it small there.
            self.tile().and_then(|it| {
                let bytes = png::encode_rgba8(it.width, it.height, &it.pixels);
                rune::set_app_icon(bytes.map_err(|why| why.to_string())?)
            })
        };
        if let Err(why) = shown {
            eprintln!("the icon can't be shown: {why}");
        }
    }

    /// The app itself has it from now on, so that it also looks like this while it isn't running. Only
    /// a Mac can do that: it shows the icon of the app then, not the one from [`AppIcon::show`].
    pub fn keep(&'static self) {
        /// How often one was chosen, and who is writing one.
        static CHOSEN: AtomicUsize = AtomicUsize::new(0);
        static WRITES: Mutex<()> = Mutex::new(());

        let Some(app) = this_app() else { return };
        let turn = CHOSEN.fetch_add(1, Ordering::SeqCst) + 1;
        // It takes a moment, and nothing waits for it.
        std::thread::spawn(move || {
            let _one = WRITES.lock();
            // Whoever goes through them quickly only gets the last one.
            if CHOSEN.load(Ordering::SeqCst) == turn
                && let Err(why) = self.write(&app)
            {
                eprintln!("the icon only stays while the app runs: {why}");
            }
        });
    }

    /// Does so where the app has lost it, as it does when a new version takes its place.
    pub fn keep_again(&'static self) {
        if this_app().is_some_and(|app| !app.join(GIVEN).exists()) {
            self.keep();
        }
    }

    fn write(&self, app: &Path) -> Result<(), String> {
        let mut script = Command::new("/usr/bin/osascript");
        script.args(["-l", "JavaScript", "-e", KEEP]).arg(app);
        let file = std::env::temp_dir().join(format!("lumen-icon-{}.png", std::process::id()));
        if !self.is_standard() {
            std::fs::write(&file, self.bytes).map_err(|why| why.to_string())?;
            script.arg(&file);
        }
        let done = script.output();
        _ = std::fs::remove_file(&file);
        let done = done.map_err(|why| why.to_string())?;
        if done.status.success() {
            return Ok(());
        }
        Err(String::from_utf8_lossy(&done.stderr).trim().to_owned())
    }

    /// The tile without the room around it.
    fn tile(&self) -> Result<Picture, String> {
        let whole = decode(self.bytes)?;
        let [from, size] = TILE;
        let line = |y: usize| {
            let start = (y * SIZE + from) * 4;
            &whole.pixels[start..start + size * 4]
        };
        let pixels = (from..from + size).flat_map(line).copied().collect();
        Ok(Picture { width: size as u32, height: size as u32, pixels })
    }

    /// The tile as it is drawn in the app, half as large as it is. It is only made once.
    pub fn picture(&self) -> &Pixels {
        self.drawn.get_or_init(|| {
            let whole = self.tile().expect("the app comes with it");
            let (wide, half) = (TILE[1], TILE[1] / 2);
            let mut pixels = Vec::with_capacity(half * half * 4);
            for (x, y) in (0..half).flat_map(|y| (0..half).map(move |x| (x, y))) {
                let four = [(0, 0), (1, 0), (0, 1), (1, 1)];
                let four = four.map(|(dx, dy)| ((2 * y + dy) * wide + 2 * x + dx) * 4);
                let part = |at: usize, part: usize| u32::from(whole.pixels[at + part]);
                // What can't be seen has no say in the colour.
                let seen: u32 = four.iter().map(|at| part(*at, 3)).sum();
                for color in 0..3 {
                    let sum: u32 = four.iter().map(|at| part(*at, color) * part(*at, 3)).sum();
                    pixels.push((sum / seen.max(1)) as u8);
                }
                pixels.push((seen / 4) as u8);
            }
            Pixels::from_rgba(half as u32, half as u32, pixels)
        })
    }
}

/// The app that this program is in, on a Mac.
fn this_app() -> Option<PathBuf> {
    let program = std::env::current_exe().ok().filter(|_| cfg!(target_os = "macos"))?;
    app_of(&program).map(Path::to_owned)
}

/// The app that a program is in: `Lumen Studio.app/Contents/MacOS/Lumen-Studio`.
fn app_of(program: &Path) -> Option<&Path> {
    let inside = program.parent().filter(|it| it.ends_with("Contents/MacOS"))?;
    inside.ancestors().nth(2).filter(|it| it.extension().is_some_and(|it| it == "app"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_program_in_an_app_has_one() {
        let app = |program: &str| app_of(Path::new(program)).map(|it| it.display().to_string());
        let lumen = "/Applications/Lumen Studio.app";
        assert_eq!(app(&format!("{lumen}/Contents/MacOS/Lumen-Studio")).as_deref(), Some(lumen));
        assert_eq!(app("/code/lumen/target/debug/Lumen-Studio"), None);
        assert_eq!(app("/code/Contents/MacOS/Lumen-Studio"), None);
        assert_eq!(app("Lumen-Studio"), None);
    }

    /// It is asked of a real app, but one that is made for this.
    #[cfg(target_os = "macos")]
    #[test]
    fn an_app_keeps_the_one_it_is_given() {
        let folder = std::env::temp_dir().join(format!("lumen-app-icon-{}", std::process::id()));
        let app = folder.join("Some.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        ALL[SUNS].write(&app).unwrap();
        assert!(app.join(GIVEN).exists());
        ALL[0].write(&app).unwrap();
        assert!(!app.join(GIVEN).exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn each_is_a_tile_with_room_around_it() {
        for it in &ALL {
            let whole = decode(it.bytes).unwrap();
            assert_eq!([whole.width, whole.height], [SIZE as u32; 2], "{}", it.name);
            let seen = |x: usize, y: usize| whole.pixels[(y * SIZE + x) * 4 + 3];
            assert_eq!((seen(4, 4), seen(SIZE / 2, TILE[0] + 4)), (0, 255), "{}", it.name);
            it.picture();
        }
    }

    #[test]
    fn wisp_is_always_drawn_the_same() {
        let read = |name: &str| {
            let place = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/app/");
            std::fs::read_to_string(format!("{place}{name}.svg")).unwrap()
        };
        let wisp = read("wisp/wisp");
        let outline = wisp.split(" d=\"").nth(1).and_then(|it| it.split('"').next()).unwrap();
        for it in &ALL[SUNS..] {
            assert!(
                read(&format!("icons/{}", it.name.to_lowercase())).contains(outline),
                "{}",
                it.name
            );
        }
    }

    #[test]
    fn one_that_nobody_knows_is_the_first() {
        let named =
            |name: &str| Settings { app_icon: Some(name.to_owned()), ..Settings::default() };
        assert_eq!(chosen(&named("Pixel")).name, "Pixel");
        assert!(chosen(&named("Moon")).is_standard() && chosen(&Settings::default()).is_standard());
    }
}
