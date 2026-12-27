//! Pictures beside each other with a number under each, for somebody who has to say which one they
//! mean.

use studio_core::sprite::{Area, Image, Rgba};

/// How large the whole can be on a side, as an AI sees no more of a larger one.
pub const MOST: i32 = 1200;
/// How often the smallest pictures are enlarged.
pub const LARGEST: i32 = 12;
/// What is between two pictures.
const GAP: i32 = 4;
/// How tall a number is with the room over it, and how wide each of its figures with the room after
/// it. Both are twice that under pictures that are enlarged a lot.
const TALL: i32 = 7;
const WIDE: i32 = 5;
const A_LOT: i32 = 4;

const PAPER: Rgba = [38, 38, 44, 255];
const INK: Rgba = [214, 214, 222, 255];
/// What is behind a pixel that is clear: two greys in turn, as in every editor.
const CLEAR: [Rgba; 2] = [[92, 92, 100, 255], [108, 108, 116, 255]];

/// The figures from 0 to 9, three pixels wide and five tall, each row as three bits.
const FIGURES: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 3, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 2, 2, 2],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];

/// Lays a color over another.
fn over(under: Rgba, [r, g, b, a]: Rgba) -> Rgba {
    let mix = |under: u8, over: u8| {
        ((u32::from(over) * u32::from(a) + u32::from(under) * (255 - u32::from(a))) / 255) as u8
    };
    [mix(under[0], r), mix(under[1], g), mix(under[2], b), 255]
}

/// Puts a picture at a place, each of its pixels so many wide, over the two greys.
fn put(out: &mut Image, image: &Image, [left, top]: [i32; 2], zoom: i32) {
    for at in image.area().pixels() {
        let pixel = image.get(at);
        for y in 0..zoom {
            for x in 0..zoom {
                let [x, y] = [at[0] * zoom + x, at[1] * zoom + y];
                let grey = CLEAR[((x / 6 + y / 6) % 2) as usize];
                out.set([left + x, top + y], over(grey, pixel));
            }
        }
    }
}

/// How often pictures of a size can be enlarged so that all of them fit.
fn zoom([w, h]: [i32; 2], [across, down]: [i32; 2], more: i32) -> i32 {
    let fits =
        |zoom: &i32| (w * zoom + GAP) * across <= MOST && (h * zoom + GAP + more) * down <= MOST;
    (1..=LARGEST).rev().find(fits).unwrap_or(1)
}

/// One picture, as large as it can be.
pub fn enlarged(image: &Image) -> Image {
    let size = [image.width(), image.height()];
    let zoom = zoom(size, [1, 1], 0);
    let mut out = Image::new(size[0] * zoom, size[1] * zoom);
    put(&mut out, image, [0, 0], zoom);
    out
}

/// Pictures of one size with their numbers, in rows of so many.
pub fn numbered(images: &[Image], across: i32) -> Image {
    let Some(first) = images.first() else { return Image::new(1, 1) };
    let size = [first.width(), first.height()];
    let across = across.clamp(1, images.len() as i32);
    let down = (images.len() as i32 + across - 1) / across;
    let zoom = zoom(size, [across, down], TALL * 2);
    let dot = if zoom >= A_LOT { 2 } else { 1 };
    // A number needs its room, however small what is over it is.
    let room = (images.len() - 1).to_string().len() as i32 * WIDE * dot;
    let cell = [(size[0] * zoom).max(room) + GAP, size[1] * zoom + TALL * dot + GAP];
    let whole = [cell[0] * across + GAP, cell[1] * down + GAP];
    let mut out = Image::from_fn(whole[0], whole[1], |_| PAPER);
    for (at, image) in images.iter().enumerate() {
        let place = [at as i32 % across, at as i32 / across];
        let corner = [GAP + place[0] * cell[0], GAP + place[1] * cell[1]];
        put(&mut out, image, corner, zoom);
        for (place, figure) in at.to_string().bytes().enumerate() {
            let rows = FIGURES[usize::from(figure - b'0')];
            for (y, row) in rows.into_iter().enumerate() {
                for x in (0..3).filter(|x| row >> (2 - x) & 1 == 1) {
                    let left = corner[0] + (place as i32 * WIDE + x) * dot;
                    let top = corner[1] + size[1] * zoom + (2 + y as i32) * dot;
                    for [x, y] in Area::new(left, top, dot, dot).pixels() {
                        out.set([x, y], INK);
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_have_their_numbers() {
        let red = Image::from_fn(16, 16, |_| [255, 0, 0, 255]);
        let sheet = numbered(&vec![red; 12], 4);
        assert!(sheet.width() <= MOST && sheet.height() <= MOST);
        // The first one is in the corner, and its number is under it.
        assert_eq!(sheet.get([GAP, GAP]), [255, 0, 0, 255]);
        let inked = sheet.area().pixels().filter(|at| sheet.get(*at) == INK).count();
        assert!(inked > 100, "{inked} pixels of numbers");
        // What is much too large is still shown.
        let long = numbered(&vec![Image::new(8, 8); 3000], 100);
        assert_eq!(long.width() % 100, GAP);
    }

    #[test]
    fn small_pictures_are_enlarged() {
        assert_eq!(enlarged(&Image::new(16, 8)).width(), 16 * LARGEST);
        assert_eq!(enlarged(&Image::new(1000, 8)).width(), 1000);
    }
}
