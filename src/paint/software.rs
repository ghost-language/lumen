//! Paints without a GPU, by the same rules as one: a pixel belongs to a triangle
//! if its centre is inside, and one on an edge that two triangles share belongs to
//! exactly one of them.
//!
//! It is what a game is drawn with where there is no screen, and what the tests
//! compare pictures with, because it gives the same pixels on every machine.
//! It cannot run shaders.

use super::{Blend, Draw, Filter, Frame, Painter, Rgba, ShaderId, Step, TextureId, Vertex};
use std::collections::HashMap;

struct Picture {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    filter: Filter,
}

impl Picture {
    fn new(width: u32, height: u32) -> Picture {
        Picture {
            width,
            height,
            pixels: vec![0; width as usize * height as usize * 4],
            filter: Filter::Nearest,
        }
    }

    fn at(&self, x: i64, y: i64) -> Rgba {
        let x = x.clamp(0, i64::from(self.width) - 1) as usize;
        let y = y.clamp(0, i64::from(self.height) - 1) as usize;
        let index = (y * self.width as usize + x) * 4;
        [self.pixels[index], self.pixels[index + 1], self.pixels[index + 2], self.pixels[index + 3]]
    }

    /// The colour at a point, from 0 to 255.
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let (x, y) = (u * self.width as f32, v * self.height as f32);
        if self.filter == Filter::Nearest {
            return self.at(x.floor() as i64, y.floor() as i64).map(f32::from);
        }
        let (x, y) = (x - 0.5, y - 0.5);
        let (left, top) = (x.floor(), y.floor());
        let (right_share, bottom_share) = (x - left, y - top);
        let (left, top) = (left as i64, top as i64);
        let corners = [
            (self.at(left, top), (1.0 - right_share) * (1.0 - bottom_share)),
            (self.at(left + 1, top), right_share * (1.0 - bottom_share)),
            (self.at(left, top + 1), (1.0 - right_share) * bottom_share),
            (self.at(left + 1, top + 1), right_share * bottom_share),
        ];
        let mut mixed = [0.0; 4];
        for (color, share) in corners {
            for (sum, channel) in mixed.iter_mut().zip(color) {
                *sum += f32::from(channel) * share;
            }
        }
        mixed
    }
}

/// The painter that needs nothing but memory.
pub struct Software {
    screen: Picture,
    textures: HashMap<TextureId, Picture>,
    next: u32,
}

impl Software {
    /// A painter with a black screen of a size.
    pub fn new(width: u32, height: u32) -> Software {
        Software { screen: Picture::new(width, height), textures: HashMap::new(), next: 0 }
    }

    fn draw(&mut self, frame: &Frame, draw: &Draw) {
        // Out of the map while it is drawn into, so that the texture can be read.
        let mut own = draw.target.and_then(|target| self.textures.remove(&target));
        let onto = match (draw.target, &mut own) {
            (None, _) => &mut self.screen,
            (Some(_), Some(picture)) => picture,
            (Some(_), None) => return,
        };
        let texture = draw.texture.map(|texture| self.textures.get(&texture));
        // A texture that is gone, or is being drawn into, shows nothing.
        if !matches!(texture, Some(None)) {
            let whole = [0, 0, onto.width, onto.height];
            let bounds = match draw.scissor {
                Some(area) => area.inside(onto.width, onto.height),
                None => Some(whole),
            };
            if let Some(bounds) = bounds {
                for corners in
                    frame.indices[draw.start as usize..draw.end as usize].as_chunks::<3>().0
                {
                    let corners = [0, 1, 2].map(|corner| frame.vertices[corners[corner] as usize]);
                    fill(onto, texture.flatten(), draw.blend, bounds, corners);
                }
            }
        }
        if let (Some(target), Some(picture)) = (draw.target, own) {
            self.textures.insert(target, picture);
        }
    }
}

/// How many steps a GPU divides a pixel into.
const STEPS: f32 = 256.0;

/// Which side of a line a point is on, and how far.
fn side(from: [i64; 2], to: [i64; 2], point: [i64; 2]) -> i64 {
    (to[0] - from[0]) * (point[1] - from[1]) - (to[1] - from[1]) * (point[0] - from[0])
}

/// Whether a pixel exactly on an edge belongs to the triangle.
fn owns_edge(from: [i64; 2], to: [i64; 2]) -> bool {
    let is_top = from[1] == to[1] && to[0] > from[0];
    let is_left = to[1] < from[1];
    is_top || is_left
}

fn fill(
    onto: &mut Picture,
    texture: Option<&Picture>,
    blend: Blend,
    bounds: [u32; 4],
    mut corners: [Vertex; 3],
) {
    let fixed =
        |vertex: &Vertex| vertex.position.map(|at| (at.clamp(-1e6, 1e6) * STEPS).round() as i64);
    let mut points = [fixed(&corners[0]), fixed(&corners[1]), fixed(&corners[2])];
    let mut area = side(points[0], points[1], points[2]);
    if area == 0 {
        return;
    }
    if area < 0 {
        points.swap(1, 2);
        corners.swap(1, 2);
        area = -area;
    }
    let steps = STEPS as i64;
    let span = |axis: usize| {
        let all = [points[0][axis], points[1][axis], points[2][axis]];
        let least = all.iter().min().unwrap().div_euclid(steps);
        let most = all.iter().max().unwrap().div_euclid(steps) + 1;
        (least, most)
    };
    let ((left, right), (top, bottom)) = (span(0), span(1));
    let left = left.max(i64::from(bounds[0]));
    let top = top.max(i64::from(bounds[1]));
    let right = right.min(i64::from(bounds[2]));
    let bottom = bottom.min(i64::from(bounds[3]));
    if left >= right || top >= bottom {
        return;
    }

    // The edge opposite each corner.
    let edges = [(points[1], points[2]), (points[2], points[0]), (points[0], points[1])];
    let least = edges.map(|(from, to)| if owns_edge(from, to) { 0 } else { 1 });
    let across = edges.map(|(from, to)| -(to[1] - from[1]) * steps);
    let one_color = corners[0].color == corners[1].color && corners[1].color == corners[2].color;
    let width = onto.width as usize;
    for y in top..bottom {
        let middle = [left * steps + steps / 2, y * steps + steps / 2];
        let mut sides = edges.map(|(from, to)| side(from, to, middle));
        for x in left..right {
            if sides.iter().zip(least).all(|(side, least)| *side >= least) {
                let shares = sides.map(|side| side as f32 / area as f32);
                let mix = |of: [f32; 3]| of[0] * shares[0] + of[1] * shares[1] + of[2] * shares[2];
                let color: [f32; 4] = if one_color {
                    corners[0].color.map(f32::from)
                } else {
                    std::array::from_fn(|channel| {
                        mix([0, 1, 2].map(|corner| f32::from(corners[corner].color[channel])))
                    })
                };
                let source = match texture {
                    None => color,
                    Some(texture) => {
                        let u = mix([corners[0].uv[0], corners[1].uv[0], corners[2].uv[0]]);
                        let v = mix([corners[0].uv[1], corners[1].uv[1], corners[2].uv[1]]);
                        let sample = texture.sample(u, v);
                        std::array::from_fn(|channel| sample[channel] * color[channel] / 255.0)
                    }
                };
                let index = (y as usize * width + x as usize) * 4;
                put(&mut onto.pixels[index..index + 4], source, blend);
            }
            for (side, step) in sides.iter_mut().zip(across) {
                *side += step;
            }
        }
    }
}

/// Mixes a colour into a pixel.
fn put(pixel: &mut [u8], source: [f32; 4], blend: Blend) {
    if blend == Blend::Alpha && source[3] == 0.0 {
        return;
    }
    // Without the instruction for it, rounding would take longer than all the rest.
    let whole = |value: f32| (value + 0.5) as u8;
    if source[3] == 255.0 && matches!(blend, Blend::Alpha | Blend::None) {
        pixel.copy_from_slice(&source.map(whole));
        return;
    }
    let alpha = source[3] / 255.0;
    for (channel, there) in pixel.iter_mut().enumerate() {
        let (new, old) = (source[channel], f32::from(*there));
        let mixed = match (blend, channel) {
            (Blend::Alpha, 3) => new + old * (1.0 - alpha),
            (Blend::Alpha, _) => new * alpha + old * (1.0 - alpha),
            (Blend::Add | Blend::Multiply, 3) => old,
            (Blend::Add, _) => new * alpha + old,
            (Blend::Multiply, _) => new * old / 255.0,
            (Blend::None, _) => new,
        };
        *there = whole(mixed);
    }
}

impl Painter for Software {
    fn make_texture(
        &mut self,
        width: u32,
        height: u32,
        pixels: Option<&[u8]>,
    ) -> Result<TextureId, String> {
        let mut picture = Picture::new(width, height);
        if let Some(pixels) = pixels {
            picture.pixels.copy_from_slice(pixels);
        }
        self.next += 1;
        self.textures.insert(TextureId(self.next), picture);
        Ok(TextureId(self.next))
    }

    fn change_texture(&mut self, texture: TextureId, at: [u32; 2], size: [u32; 2], pixels: &[u8]) {
        let Some(picture) = self.textures.get_mut(&texture) else {
            return;
        };
        let row = size[0] as usize * 4;
        for (line, pixels) in pixels.chunks_exact(row).enumerate() {
            let start = ((at[1] as usize + line) * picture.width as usize + at[0] as usize) * 4;
            picture.pixels[start..start + row].copy_from_slice(pixels);
        }
    }

    fn set_filter(&mut self, texture: TextureId, filter: Filter) {
        if let Some(picture) = self.textures.get_mut(&texture) {
            picture.filter = filter;
        }
    }

    fn drop_texture(&mut self, texture: TextureId) {
        self.textures.remove(&texture);
    }

    fn make_shader(&mut self, _module: &str) -> Result<ShaderId, String> {
        self.next += 1;
        Ok(ShaderId(self.next))
    }

    fn drop_shader(&mut self, _shader: ShaderId) {}

    fn resize(&mut self, width: u32, height: u32) {
        self.screen = Picture::new(width, height);
    }

    fn paint(&mut self, frame: &Frame) {
        for step in &frame.steps {
            match step {
                Step::Clear { target, color } => {
                    let picture = match target {
                        None => Some(&mut self.screen),
                        Some(target) => self.textures.get_mut(target),
                    };
                    if let Some(picture) = picture {
                        picture
                            .pixels
                            .as_chunks_mut::<4>()
                            .0
                            .iter_mut()
                            .for_each(|pixel| pixel.copy_from_slice(color));
                    }
                }
                Step::Draw(draw) => self.draw(frame, draw),
            }
        }
    }

    fn show(&mut self, _window: [u32; 2]) {}

    fn pixels(&mut self) -> Result<Vec<u8>, String> {
        Ok(self.screen.pixels.clone())
    }

    fn describe(&self) -> String {
        "software".to_owned()
    }
}
