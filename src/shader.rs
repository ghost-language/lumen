//! What a game can change about how a pixel gets its colour.
//!
//! A game writes one function in WGSL, `paint`, and maybe a `struct Numbers` with
//! what it wants to tell it. Lumen has the rest: the texture, the time, and the
//! function's way into the GPU.

use crate::bind::{self, Bound};
use crate::color::Color;
use crate::engine::Engine;
use crate::paint::ShaderId;
use ghost_lang::fault::Kind;
use ghost_lang::host::{Answer, Call, Class, nearest};
use rune_wgsl::{Scalar, StructLayout, Type};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// What every shader is compiled with. A game's own part goes in front of it, so
/// that the lines in a message about it are the game's.
pub const PRELUDE: &str = r#"
struct Pixel {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
}

struct LumenFrame { time: f32, a: f32, b: f32, c: f32 }

@group(0) @binding(0) var lumen_texture: texture_2d<f32>;
@group(0) @binding(1) var lumen_sampler: sampler;
@group(1) @binding(0) var<uniform> lumen_frame: LumenFrame;

@vertex
fn lumen_corner(@location(0) at: vec2f, @location(1) uv: vec2f, @location(2) color: vec4f) -> Pixel {
    return Pixel(vec4f(at, 0.0, 1.0), uv, color);
}
"#;

/// What only a game's shader is given.
const FOR_GAMES: &str = r#"
fn texel(uv: vec2f) -> vec4f {
    return textureSample(lumen_texture, lumen_sampler, uv);
}

fn texture_size() -> vec2f {
    return vec2f(textureDimensions(lumen_texture));
}

fn time() -> f32 {
    return lumen_frame.time;
}

@fragment
fn lumen_paint(pixel: Pixel) -> @location(0) vec4f {
    return paint(pixel);
}
"#;

const NUMBERS: &str = "\n@group(1) @binding(1) var<uniform> numbers: Numbers;\n";

/// A shader from a file.
pub struct Shader {
    path: String,
    id: ShaderId,
    /// How the numbers of the game are laid out, if it has any.
    layout: Option<StructLayout>,
    numbers: RefCell<Vec<u8>>,
    version: Cell<u64>,
}

/// What is wrong with a shader, and on which line of the file.
#[derive(Debug, PartialEq)]
struct Mistake {
    line: Option<u32>,
    message: String,
}

/// Puts a game's part together with the rest, and checks the whole.
fn assemble(source: &str) -> Result<(String, Option<StructLayout>), Mistake> {
    // Whether there are numbers has to be known before the rest can use them, so a
    // module that has them is read twice.
    let without = format!("{source}\n{PRELUDE}{FOR_GAMES}");
    let with = format!("{without}{NUMBERS}");
    let lines = source.lines().count() as u32;
    let has_numbers = source
        .split(|character: char| !character.is_alphanumeric() && character != '_')
        .any(|word| word == "Numbers");
    let module = if has_numbers { with } else { without };
    let checked = rune_wgsl::parse_and_validate(&module).map_err(|why| {
        let line = why.span.map(|span| span.line).filter(|line| *line <= lines);
        let message = if why.message.contains("paint") && line.is_none() {
            "it needs a function `paint(pixel: Pixel) -> vec4f`".to_owned()
        } else {
            why.message.to_string()
        };
        Mistake { line, message }
    })?;
    let layout = has_numbers.then(|| rune_wgsl::struct_layout(&checked, "Numbers")).flatten();
    Ok((module, layout))
}

impl Shader {
    /// What the painter calls it.
    pub fn id(&self) -> ShaderId {
        self.id
    }

    /// Changes each time one of its numbers does.
    pub fn version(&self) -> u64 {
        self.version.get()
    }

    /// The game's numbers, as the shader lays them out.
    pub fn numbers(&self) -> Vec<u8> {
        self.numbers.borrow().clone()
    }

    fn send(&self, call: &Call) -> Answer<()> {
        let name = call.string(0)?;
        let fields = self.layout.as_ref().map_or(&[][..], |layout| &layout.fields);
        let Some(field) = fields.iter().find(|field| *field.name == *name) else {
            let fault = call.fault_about(
                0,
                Kind::Name,
                format!("can't find `{name}` in the `Numbers` of `{}`", self.path),
            );
            return Err(Box::new(match nearest(name, fields.iter().map(|field| &*field.name)) {
                Some(meant) => fault.with_help(format!("did you mean `{meant}`?")),
                None => fault.with_help(format!(
                    "declare it there, as in `struct Numbers {{ {name}: f32 }}`"
                )),
            }));
        };
        let (count, scalar) = match &field.ty {
            Type::Scalar(scalar) => (1, *scalar),
            Type::Vec(count, scalar) => (usize::from(*count), *scalar),
            _ => {
                let help =
                    "a number is an `f32`, `i32` or `u32`, or a `vec2`, `vec3` or `vec4` of them";
                return bind::wrong(
                    call,
                    0,
                    format!("can't set `{name}`, which is not made of numbers"),
                    help,
                );
            }
        };
        let given = match call.try_object::<Color>(1) {
            Some(color) => color.0.map(|channel| f64::from(channel) / 255.0).to_vec(),
            None if count == 1 => vec![call.number(1)?],
            None => call.list_of_numbers(1)?,
        };
        if given.len() != count {
            let wanted = if count == 1 {
                "a number".to_owned()
            } else {
                format!("a list of {count} numbers")
            };
            return Err(call.refuse(1, &wanted));
        }
        let mut numbers = self.numbers.borrow_mut();
        for (index, number) in given.into_iter().enumerate() {
            let bytes = match scalar {
                Scalar::I32 => (number as i32).to_ne_bytes(),
                Scalar::U32 => (number as u32).to_ne_bytes(),
                _ => (number as f32).to_ne_bytes(),
            };
            let start = field.offset as usize + index * 4;
            numbers[start..start + 4].copy_from_slice(&bytes);
        }
        self.version.set(self.version.get() + 1);
        Ok(())
    }
}

/// The class of shaders.
pub fn class(engine: &Rc<Engine>) -> Class<Shader> {
    let class = Class::<Shader>::new("Shader", "a shader")
        .text(|shader| format!("Shader: {}", shader.path));
    Bound::new(engine, class)
        .made_by(1, |engine, call| {
            let source =
                String::from_utf8_lossy(&crate::assets::read(engine, call, 0)?).into_owned();
            let path = call.string(0)?.to_owned();
            let (module, layout) = assemble(&source).map_err(|mistake| {
                let place = mistake.line.map_or(path.clone(), |line| format!("{path}:{line}"));
                let fault = call.fault_about(
                    0,
                    Kind::Value,
                    format!("can't use `{place}`: {}", mistake.message),
                );
                Box::new(
                    match mistake.line.and_then(|line| source.lines().nth(line as usize - 1)) {
                        Some(line) => fault.with_help(format!("that line is `{}`", line.trim())),
                        None => fault,
                    },
                )
            })?;
            let id = engine.canvas.borrow_mut().painter().make_shader(&module);
            let id = id.or_else(|why| bind::failed(call, why))?;
            let size = layout.as_ref().map_or(0, |layout| layout.size as usize);
            if size > crate::paint::gpu::MOST_NUMBERS {
                let help = format!("they can take up to {} bytes", crate::paint::gpu::MOST_NUMBERS);
                return bind::wrong(call, 0, "can't use a shader with this many `Numbers`", help);
            }
            Ok(Shader {
                path,
                id,
                layout,
                numbers: RefCell::new(vec![0; size]),
                version: Cell::new(0),
            })
        })
        .method("send", 2, |_, shader, call| shader.send(call))
        .done()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shader_is_put_together() {
        let (_, layout) =
            assemble("fn paint(pixel: Pixel) -> vec4f { return texel(pixel.uv) * pixel.color; }")
                .unwrap();
        assert!(layout.is_none());

        let source = "struct Numbers { amount: f32, tint: vec4f }
            fn paint(pixel: Pixel) -> vec4f { return numbers.tint * numbers.amount * sin(time()); }";
        let layout = assemble(source).unwrap().1.unwrap();
        let fields: Vec<_> =
            layout.fields.iter().map(|field| (&*field.name, field.offset)).collect();
        assert_eq!(fields, [("amount", 0), ("tint", 16)]);
    }

    #[test]
    fn a_mistake_is_on_the_line_of_the_file() {
        let mistake =
            assemble("fn paint(pixel: Pixel) -> vec4f {\n    return nothing;\n}").unwrap_err();
        assert_eq!(mistake.line, Some(2), "{mistake:?}");
        let mistake = assemble("fn other() {}").unwrap_err();
        assert_eq!(mistake.message, "it needs a function `paint(pixel: Pixel) -> vec4f`");
    }
}
