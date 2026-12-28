//! The icons that the app can have in the Dock and in the taskbar. Each is the logo in another
//! light, or Wisp, Ghost's mascot, whose outline is always that of `resources/app/wisp/wisp.svg`.
//! They were drawn from the files beside them that end in `.svg`, on Apple's grid, which has room
//! around the tile.

use std::sync::OnceLock;

use rune::Pixels;
use rune_codecs::png;
use studio_core::{Picture, Settings};

use crate::files::decode;

/// How large each picture is.
const SIZE: usize = 512;
/// Where the tile begins in it, and how large it is.
const TILE: [usize; 2] = [50, 412];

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

#[cfg(test)]
mod tests {
    use super::*;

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
