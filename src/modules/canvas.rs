//! `lumen:canvas`: everything that is drawn, and how.

use crate::bind::{self, Bound};
use crate::canvas::Surface;
use crate::engine::Engine;
use crate::paint::Blend;
use crate::text::Font;
use crate::transform::Transform;
use crate::{assets, color, image, picture, shader, text};
use ghost_lang::host::{Answer, Call, Module, Value};
use std::rc::Rc;

/// Draws a shape, given as the coordinates of its corners.
fn draw(engine: &Engine, points: &[f64], is_filled: bool) -> Answer<()> {
    let mut canvas = engine.canvas.borrow_mut();
    if is_filled {
        canvas.fill_polygon(points);
    } else {
        canvas.draw_line(points, true);
    }
    Ok(())
}

/// How many corners a round shape was asked to have.
fn corners(call: &Call, index: usize) -> Answer<Option<i64>> {
    if index < call.count() { Ok(Some(call.number(index)? as i64)) } else { Ok(None) }
}

fn rectangle(is_filled: bool) -> impl Fn(&Rc<Engine>, &mut Call) -> Answer<()> {
    move |engine, call| {
        let [x, y, width, height] = call.numbers()?;
        draw(engine, &[x, y, x + width, y, x + width, y + height, x, y + height], is_filled)
    }
}

fn circle(is_filled: bool) -> impl Fn(&Rc<Engine>, &mut Call) -> Answer<()> {
    move |engine, call| {
        let ([x, y, radius], corners) = (call.numbers()?, corners(call, 3)?);
        let points = engine.canvas.borrow().ellipse(x, y, radius, radius, corners);
        draw(engine, &points, is_filled)
    }
}

fn ellipse(is_filled: bool) -> impl Fn(&Rc<Engine>, &mut Call) -> Answer<()> {
    move |engine, call| {
        let ([x, y, across, down], corners) = (call.numbers()?, corners(call, 4)?);
        let points = engine.canvas.borrow().ellipse(x, y, across, down, corners);
        draw(engine, &points, is_filled)
    }
}

fn arc(is_filled: bool) -> impl Fn(&Rc<Engine>, &mut Call) -> Answer<()> {
    move |engine, call| {
        let ([x, y, radius, start, end], corners) = (call.numbers()?, corners(call, 5)?);
        let points = engine.canvas.borrow().slice(x, y, radius, start, end, corners);
        draw(engine, &points, is_filled)
    }
}

/// Reads points, as numbers or as one list of them.
fn points(call: &Call, least: usize, example: &str) -> Answer<Vec<f64>> {
    let points = if call.count() == 1 { call.list_of_numbers(0)? } else { call.all_numbers()? };
    if points.len() >= least * 2 && points.len().is_multiple_of(2) {
        return Ok(points);
    }
    let plural = if least == 1 { "point" } else { "points" };
    let message = format!(
        "expects at least {least} {plural}, each an x and a y, got {} numbers",
        points.len()
    );
    bind::wrong(
        call,
        0,
        message,
        format!("call it as `{example}`, or with one list of those numbers"),
    )
}

/// Changes where drawing goes.
fn change(engine: &Engine, change: impl FnOnce(Transform) -> Transform) -> Answer<()> {
    engine.canvas.borrow_mut().change_transform(change);
    Ok(())
}

/// The transform the other way round, which there is none of once something has no
/// size.
pub fn inverse(engine: &Engine, call: &Call) -> Answer<Transform> {
    engine.canvas.borrow().transform().inverse().ok_or_else(|| {
        let fault = call.fault(ghost_lang::fault::Kind::Value, "can't undo the current transform");
        Box::new(fault.with_help(
            "something was scaled to 0, so there is no way back from the screen to the game",
        ))
    })
}

fn pair((x, y): (f64, f64)) -> Value {
    bind::list([x, y])
}

fn font(engine: &Engine) -> Rc<Font> {
    engine.font.borrow().clone()
}

pub fn module(engine: &Rc<Engine>) -> Module {
    let module = Bound::new(engine, Module::new("canvas"))
        .class(image::target_class(engine))
        .class(image::quad_class(engine))
        .class(shader::class(engine))
        .function("rectangle", 4, rectangle(false))
        .function("filledRectangle", 4, rectangle(true))
        .function("circle", 3..=4, circle(false))
        .function("filledCircle", 3..=4, circle(true))
        .function("ellipse", 4..=5, ellipse(false))
        .function("filledEllipse", 4..=5, ellipse(true))
        .function("arc", 5..=6, arc(false))
        .function("filledArc", 5..=6, arc(true))
        .function("polygon", 1.., |engine, call| {
            draw(engine, &points(call, 3, "canvas.polygon(x1, y1, x2, y2, x3, y3)")?, false)
        })
        .function("filledPolygon", 1.., |engine, call| {
            draw(engine, &points(call, 3, "canvas.filledPolygon(x1, y1, x2, y2, x3, y3)")?, true)
        })
        .function("line", 1.., |engine, call| {
            let points = points(call, 2, "canvas.line(x1, y1, x2, y2)")?;
            engine.canvas.borrow_mut().draw_line(&points, false);
            Ok(())
        })
        .function("point", 1.., |engine, call| {
            let points = points(call, 1, "canvas.point(x, y)")?;
            engine.canvas.borrow_mut().draw_points(&points);
            Ok(())
        });
    let module = module
        .function("clear", 0..=4, |engine, call| {
            let color = if call.count() == 0 {
                engine.canvas.borrow().background
            } else {
                color::given(call)?
            };
            engine.canvas.borrow_mut().clear(color);
            Ok(())
        })
        .function("setColor", 1..=4, |engine, call| {
            engine.canvas.borrow_mut().color = color::given(call)?;
            Ok(())
        })
        .function("getColor", 0, |engine, _| Ok(engine.canvas.borrow().color.value()))
        .function("setBackgroundColor", 1..=4, |engine, call| {
            engine.canvas.borrow_mut().background = color::given(call)?;
            Ok(())
        })
        .function("setLineWidth", 1, |engine, call| {
            engine.canvas.borrow_mut().line_width = call.number(0)?.max(0.0);
            Ok(())
        })
        .function("getLineWidth", 0, |engine, _| Ok(engine.canvas.borrow().line_width))
        .function("setPointSize", 1, |engine, call| {
            engine.canvas.borrow_mut().point_size = call.number(0)?.max(0.0);
            Ok(())
        })
        .function("setBlendMode", 1, |engine, call| {
            let names = [
                ("alpha", Blend::Alpha),
                ("add", Blend::Add),
                ("multiply", Blend::Multiply),
                ("none", Blend::None),
            ];
            let blend = bind::choice(
                call,
                0,
                &names,
                &[("additive", Blend::Add), ("replace", Blend::None)],
            )?;
            engine.canvas.borrow_mut().blend = blend;
            Ok(())
        })
        .function("setScissor", 4, |engine, call| {
            let [x, y, width, height] = call.numbers()?;
            engine.canvas.borrow_mut().set_scissor(x, y, width, height);
            Ok(())
        })
        .function("clearScissor", 0, |engine, _| {
            engine.canvas.borrow_mut().scissor = None;
            Ok(())
        })
        .function("setShader", 0..=1, |engine, call| {
            let shader = if call.is_null(0) { None } else { Some(call.object(0)?) };
            engine.canvas.borrow_mut().set_shader(shader);
            Ok(())
        })
        .function("setFont", 1, |engine, call| {
            *engine.font.borrow_mut() = call.object(0)?;
            Ok(())
        })
        .function("getFont", 0, |engine, _| Ok(Value::object(font(engine))))
        .function("resetFont", 0, |engine, _| {
            *engine.font.borrow_mut() = engine.first_font.clone();
            Ok(())
        })
        .function("print", 3..=8, |engine, call| text::print(engine, &font(engine), call))
        .function("printf", 4..=10, |engine, call| text::printf(engine, &font(engine), call));
    module
        .function("push", 0..=1, |engine, call| {
            let all = call.count() == 1
                && bind::choice(call, 0, &[("all", true), ("transform", false)], &[])?;
            engine.canvas.borrow_mut().push(all);
            Ok(())
        })
        .function("pop", 0, |engine, _| {
            engine.canvas.borrow_mut().pop();
            Ok(())
        })
        .function("origin", 0, |engine, _| {
            engine.canvas.borrow_mut().reset_transform();
            Ok(())
        })
        .function("scale", 1..=2, |engine, call| {
            let across = call.number(0)?;
            let down = call.number_or(1, across)?;
            change(engine, |transform| transform.scale(across, down))
        })
        .function("translate", 2, |engine, call| {
            let [x, y] = call.numbers()?;
            change(engine, |transform| transform.translate(x, y))
        })
        .function("rotate", 1, |engine, call| {
            let turn = call.number(0)?;
            change(engine, |transform| transform.rotate(turn))
        })
        .function("shear", 2, |engine, call| {
            let [x, y] = call.numbers()?;
            change(engine, |transform| transform.shear(x, y))
        })
        .function("toScreen", 2, |engine, call| {
            let [x, y] = call.numbers()?;
            Ok(pair(engine.canvas.borrow().transform().apply(x, y)))
        })
        .function("toWorld", 2, |engine, call| {
            let [x, y] = call.numbers()?;
            Ok(pair(inverse(engine, call)?.apply(x, y)))
        })
        .function("getVisible", 0, |engine, call| {
            inverse(engine, call)?;
            Ok(bind::list(engine.canvas.borrow().visible().unwrap_or_default()))
        })
        .function("setTarget", 0..=1, |engine, call| {
            let target = if call.is_null(0) { None } else { Some(call.object::<Surface>(0)?) };
            engine.canvas.borrow_mut().set_target(target);
            Ok(())
        })
        .function("screenshot", 1, |engine, call| {
            let path = super::filesystem::save_path(engine, call)?;
            let pixels =
                engine.canvas.borrow_mut().pixels().or_else(|why| bind::failed(call, why))?;
            let [width, height] = engine.canvas.borrow().view.window;
            let picture = picture::encode(width as u32, height as u32, &pixels)
                .or_else(|why| bind::failed(call, why))?;
            super::filesystem::make_room(&path)
                .and_then(|()| std::fs::write(&path, picture))
                .or_else(|why| bind::failed(call, assets::reason(&why)))?;
            Ok(path.to_string_lossy().into_owned())
        })
        // The window's, even if the game has a space of its own.
        .property("width", |engine| engine.canvas.borrow().size()[0])
        .property("height", |engine| engine.canvas.borrow().size()[1])
        .done()
}
