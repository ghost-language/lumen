//! Sprites: what they are made of, everything that can be drawn on them, and their files.
//!
//! None of it knows of a window. A test puts strokes in and looks at the pixels that come out.

mod adjust;
mod blend;
mod document;
pub mod draw;
mod float;
mod format;
pub mod gif;
mod image;
mod lattice;
mod model;
pub mod palette;
mod slices;
mod stroke;
mod tools;

pub use adjust::{Adjust, Outline, from_hsv, inverted, light, replaced, to_hsv};
pub use blend::Blend;
pub use document::{Clip, Document, Picked, Touch, change_cel};
pub use draw::{Brush, Flood, MOST_SIZE, Tip, line, pattern};
pub use float::{Grip, Held, Place};
pub use format::{ABOUT, ENDING, SHEET, SpriteFile, color, from_png, hex, png};
pub use image::{Area, CLEAR, Image, Join, Mask, Rgba};
pub use lattice::Lattice;
pub use model::{
    Animation, Begin, Cel, Frame, Id, Layer, MOST_SIDE, Spot, Sprite, USUAL_TIME, Way,
};
pub use slices::{Reference, Slice};
pub use stroke::{Again, Chance, Ink, Paint, Stroke};
pub use tools::{Tool, Tools};
