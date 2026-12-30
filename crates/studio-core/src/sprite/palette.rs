//! Lists of colours to draw with.

use std::collections::HashMap;

use super::adjust::{light, to_hsv};
use super::format::{color, hex};
use super::image::{Image, Rgba};
use super::model::Sprite;

/// How many colours one can have.
pub const MOST_COLORS: usize = 1024;
/// A picture with more colours than this was not drawn with a palette.
const MOST_DRAWN: usize = 256;

/// Those that come with the editor, each with who made it.
pub const PRESETS: [(&str, &str, &str); 7] = [
    (
        "Sweetie 16",
        "GrafxKid",
        "1a1c2c 5d275d b13e53 ef7d57 ffcd75 a7f070 38b764 257179 29366f 3b5dc9 41a6f6 73eff7 \
         f4f4f4 94b0c2 566c86 333c57",
    ),
    (
        "PICO-8",
        "Lexaloffle",
        "000000 1d2b53 7e2553 008751 ab5236 5f574f c2c3c7 fff1e8 ff004d ffa300 ffec27 00e436 \
         29adff 83769c ff77a8 ffccaa",
    ),
    (
        "DB16",
        "DawnBringer",
        "140c1c 442434 30346d 4e4a4e 854c30 346524 d04648 757161 597dce d27d2c 8595a1 6daa2c \
         d2aa99 6dc2ca dad45e deeed6",
    ),
    (
        "DB32",
        "DawnBringer",
        "000000 222034 45283c 663931 8f563b df7126 d9a066 eec39a fbf236 99e550 6abe30 37946e \
         4b692f 524b24 323c39 3f3f74 306082 5b6ee1 639bff 5fcde4 cbdbfc ffffff 9badb7 847e87 \
         696a6a 595652 76428a ac3232 d95763 d77bba 8f974a 8a6f30",
    ),
    (
        "Endesga 32",
        "Endesga",
        "be4a2f d77643 ead4aa e4a672 b86f50 733e39 3e2731 a22633 e43b44 f77622 feae34 fee761 \
         63c74d 3e8948 265c42 193c3e 124e89 0099db 2ce8f5 ffffff c0cbdc 8b9bb4 5a6988 3a4466 \
         262b44 181425 ff0044 68386c b55088 f6757a e8b796 c28569",
    ),
    ("Game Boy", "Nintendo", "0f380f 306230 8bac0f 9bbc0f"),
    ("Grays", "eight steps", "000000 242424 494949 6d6d6d 929292 b6b6b6 dbdbdb ffffff"),
];

/// The colours of one that comes with the editor.
pub fn preset(at: usize) -> Vec<Rgba> {
    PRESETS.get(at).map_or(Vec::new(), |it| it.2.split(' ').filter_map(color).collect())
}

/// The colours of a picture in the order they come in, as many as there can be.
pub fn of_image(image: &Image) -> Vec<Rgba> {
    let mut all = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for at in image.area().pixels() {
        let color = image.get(at);
        if color[3] > 0 && seen.insert(color) {
            all.push(color);
            if all.len() == MOST_COLORS {
                break;
            }
        }
    }
    all
}

/// By what colours are put in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Around the wheel, and the greys first.
    Hue,
    /// From dark to light.
    Light,
    /// The other way around.
    Reverse,
}

/// Puts colours in order.
pub fn sort(colors: &mut [Rgba], order: Order) {
    match order {
        Order::Light => colors.sort_by(|one, other| light(*one).total_cmp(&light(*other))),
        Order::Reverse => colors.reverse(),
        Order::Hue => {
            let key = |color: Rgba| {
                let [hue, saturation, _] = to_hsv(color);
                // Hues that look the same are together, and go from dark to light.
                if saturation < 0.12 { -1.0 } else { (hue / 24.0).round().rem_euclid(15.0) }
            };
            colors.sort_by(|one, other| {
                key(*one).total_cmp(&key(*other)).then(light(*one).total_cmp(&light(*other)))
            });
        }
    }
}

/// The colour of a list that is nearest to one. It stays as clear as it was.
pub fn nearest(colors: &[Rgba], to: Rgba) -> Rgba {
    let far = |it: &Rgba| {
        let part = |at: usize| (i32::from(it[at]) - i32::from(to[at])).pow(2);
        // How much the eye makes of each.
        2 * part(0) + 4 * part(1) + 3 * part(2)
    };
    let near = colors.iter().min_by_key(|it| far(it));
    near.map_or(to, |it| [it[0], it[1], it[2], to[3]])
}

/// Changes every colour to the nearest of a list, and remembers which that was.
pub fn snapping(colors: Vec<Rgba>) -> impl Fn(Rgba) -> Rgba {
    let known = std::cell::RefCell::new(HashMap::new());
    move |was| {
        if was[3] == 0 {
            return was;
        }
        *known.borrow_mut().entry(was).or_insert_with(|| nearest(&colors, was))
    }
}

/// Reads a list from a file: `.hex` with a colour in each line, or `.gpl` as GIMP writes it.
pub fn read(text: &str) -> Result<Vec<Rgba>, String> {
    let is_gimp = text.starts_with("GIMP Palette");
    let line = |line: &str| {
        if is_gimp {
            let mut parts = line.split_whitespace().map(str::parse::<u8>);
            let mut part = || parts.next()?.ok();
            return Some([part()?, part()?, part()?, 255]);
        }
        // JASC files have the parts of a colour in a line too, and other lines before.
        color(line.trim_start_matches(';')).or_else(|| {
            let parts: Vec<u8> = line.split_whitespace().filter_map(|it| it.parse().ok()).collect();
            <[u8; 3]>::try_from(parts).ok().map(|[r, g, b]| [r, g, b, 255])
        })
    };
    let colors: Vec<Rgba> = text.lines().filter_map(line).take(MOST_COLORS).collect();
    if colors.is_empty() { Err("it has no colors".to_owned()) } else { Ok(colors) }
}

/// A list as a `.hex` file.
pub fn write(colors: &[Rgba]) -> String {
    colors.iter().map(|it| hex(*it).trim_start_matches('#').to_owned() + "\n").collect()
}

/// The palette for a sprite that has none: the colors that are in it.
pub fn colors_of(sprite: &Sprite) -> Vec<Rgba> {
    let colors = of_image(&sprite.flatten(0, sprite.area()));
    let first = preset(0);
    // What was only begun to be drawn with a palette keeps all of it.
    let is_begun = colors.iter().all(|it| first.contains(it));
    let is_drawn = (1..=MOST_DRAWN).contains(&colors.len()) && !is_begun;
    if is_drawn { colors } else { first }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_whole() {
        let counts: Vec<usize> = (0..PRESETS.len()).map(|at| preset(at).len()).collect();
        assert_eq!(counts, [16, 16, 16, 32, 32, 4, 8]);
        assert!(preset(99).is_empty());
    }

    #[test]
    fn colors_are_put_in_order() {
        let [red, dark, blue, grey] =
            [[255, 0, 0, 255], [90, 0, 0, 255], [0, 0, 255, 255], [128, 128, 128, 255]];
        let mut all = [red, blue, grey, dark];
        sort(&mut all, Order::Hue);
        assert_eq!(all, [grey, dark, red, blue]);
        sort(&mut all, Order::Light);
        assert_eq!(all, [dark, blue, red, grey]);
        assert_eq!(nearest(&all, [250, 20, 0, 7]), [255, 0, 0, 7]);
        assert_eq!(snapping(all.to_vec())([0, 0, 200, 255]), blue);
    }

    #[test]
    fn files_of_colors_are_read() {
        let all = vec![[255, 0, 0, 255], [1, 2, 3, 255]];
        assert_eq!(read(&write(&all)).as_ref(), Ok(&all));
        let gimp = "GIMP Palette\nName: a\nColumns: 0\n# x\n255   0   0\tred\n  1 2 3\n";
        assert_eq!(read(gimp).as_ref(), Ok(&all));
        assert_eq!(read("JASC-PAL\r\n0100\r\n2\r\n255 0 0\r\n1 2 3\r\n").as_ref(), Ok(&all));
        assert!(read("hello there").is_err());
        let image = Image::from_fn(3, 1, |[x, _]| all[(x % 2) as usize]);
        assert_eq!(of_image(&image), all);
    }
}
