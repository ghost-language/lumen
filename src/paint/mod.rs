//! Where drawing ends up. The engine writes down a [`Frame`], and a [`Painter`]
//! turns it into pixels.
//!
//! This is all that the rest of Lumen knows about the GPU. [`gpu`] paints with it,
//! through Rune, and [`software`] without it, for a machine that has no screen.

pub mod gpu;
pub mod software;

/// A picture that a painter keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextureId(pub u32);

/// A shader that a painter keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ShaderId(pub u32);

/// Red, green, blue and alpha.
pub type Rgba = [u8; 4];

/// How the pixels of a texture are read between two of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    /// The nearest pixel, which is what pixel art needs.
    #[default]
    Nearest,
    /// A mix of the four around it.
    Linear,
}

/// How what is drawn is mixed with what is there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Blend {
    /// Covers it, as far as it is opaque.
    #[default]
    Alpha,
    /// Adds to it.
    Add,
    /// Multiplies it.
    Multiply,
    /// Replaces it.
    None,
}

/// A rectangle of whole pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    /// The left edge.
    pub x: i32,
    /// The top edge.
    pub y: i32,
    /// How wide it is.
    pub width: i32,
    /// How tall it is.
    pub height: i32,
}

impl Area {
    /// The part of it inside a surface of a size, as left, top, right and bottom.
    /// It is `None` if nothing is.
    pub fn inside(self, width: u32, height: u32) -> Option<[u32; 4]> {
        let clamp = |at: i64, most: u32| at.clamp(0, i64::from(most)) as u32;
        let (x, y) = (i64::from(self.x), i64::from(self.y));
        let left = clamp(x, width);
        let top = clamp(y, height);
        let right = clamp(x + i64::from(self.width), width);
        let bottom = clamp(y + i64::from(self.height), height);
        (left < right && top < bottom).then_some([left, top, right, bottom])
    }
}

/// A corner of a triangle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    /// Where it is, in pixels from the top left of what is drawn into.
    pub position: [f32; 2],
    /// Which part of the texture is there, from 0 to 1.
    pub uv: [f32; 2],
    /// What the texture is multiplied by.
    pub color: Rgba,
}

/// Triangles that are drawn in the same way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draw {
    /// The texture to draw into, or `None` for the screen.
    pub target: Option<TextureId>,
    /// The texture to draw with, or `None` for plain colour.
    pub texture: Option<TextureId>,
    /// How to mix the two.
    pub blend: Blend,
    /// The only part that may change.
    pub scissor: Option<Area>,
    /// Which of the frame's [`Shade`]s to draw with.
    pub shade: Option<usize>,
    /// The first of its indices.
    pub start: u32,
    /// Where they end.
    pub end: u32,
}

/// One thing that a frame does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Fills a surface with a colour.
    Clear {
        /// The texture, or `None` for the screen.
        target: Option<TextureId>,
        /// The colour.
        color: Rgba,
    },
    /// Draws triangles.
    Draw(Draw),
}

/// A shader and what it is given.
#[derive(Clone, Debug, PartialEq)]
pub struct Shade {
    /// Which one.
    pub shader: ShaderId,
    /// The seconds the game has run for.
    pub time: f32,
    /// The game's own numbers, laid out as the shader declares them.
    pub numbers: Vec<u8>,
}

/// Everything that is drawn before the painter is next asked for something.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    /// The corners.
    pub vertices: Vec<Vertex>,
    /// Which corners make up each triangle.
    pub indices: Vec<u32>,
    /// What to do, in order.
    pub steps: Vec<Step>,
    /// The shaders that the steps use.
    pub shades: Vec<Shade>,
}

impl Frame {
    /// Empties it, keeping the memory it has.
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        self.steps.clear();
        self.shades.clear();
    }
}

/// Turns frames into pixels.
pub trait Painter {
    /// Keeps a picture. Without pixels it is one to draw into, which starts out
    /// transparent.
    fn make_texture(
        &mut self,
        width: u32,
        height: u32,
        pixels: Option<&[u8]>,
    ) -> Result<TextureId, String>;

    /// Changes a part of a picture.
    fn change_texture(&mut self, texture: TextureId, at: [u32; 2], size: [u32; 2], pixels: &[u8]);

    /// Changes how a picture is read between its pixels.
    fn set_filter(&mut self, texture: TextureId, filter: Filter);

    /// Lets go of a picture.
    fn drop_texture(&mut self, texture: TextureId);

    /// Keeps a shader, given as a whole module in WGSL.
    fn make_shader(&mut self, module: &str) -> Result<ShaderId, String>;

    /// Lets go of a shader.
    fn drop_shader(&mut self, shader: ShaderId);

    /// Changes the size of the screen, which empties it.
    fn resize(&mut self, width: u32, height: u32);

    /// Draws a frame onto the screen and the textures. Nobody sees it yet.
    fn paint(&mut self, frame: &Frame);

    /// Shows the screen in the window, if there is one. The window has a size of
    /// its own when a display packs several pixels into one.
    fn show(&mut self, window: [u32; 2]);

    /// What is on the screen.
    fn pixels(&mut self) -> Result<Vec<u8>, String>;

    /// Whether to wait for the display before showing a frame.
    fn set_vsync(&mut self, _enabled: bool) {}

    /// What paints, for a report.
    fn describe(&self) -> String;
}
