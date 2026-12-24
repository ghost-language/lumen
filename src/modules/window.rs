//! `lumen:window`: the window, and the space that a game draws in.

use crate::bind::{self, Bound};
use crate::engine::Engine;
use crate::image::Image;
use ghost_lang::host::{Answer, Call, Module};
use std::rc::Rc;

fn set_size(engine: &Engine, call: &Call) -> Answer<()> {
    let (width, height) = (bind::pixels(call, 0)?, bind::pixels(call, 1)?);
    if width < 0 || height < 0 {
        let help = "a window needs a width and a height above zero, or 0 to keep the one it has";
        return bind::wrong(call, 0, format!("can't make a window of {width}x{height}"), help);
    }
    let mut canvas = engine.canvas.borrow_mut();
    let [old_width, old_height] = canvas.view.window;
    let size =
        [if width == 0 { old_width } else { width }, if height == 0 { old_height } else { height }];
    if size != [old_width, old_height] {
        // What the window makes of it comes later. Until then it is stretched.
        canvas.resize(size[0], size[1]);
        engine.stage.set_size(size[0], size[1]);
    }
    Ok(())
}

fn set_fullscreen(engine: &Engine, enabled: bool) {
    if engine.window.is_fullscreen.replace(enabled) != enabled {
        engine.stage.set_fullscreen(enabled);
    }
}

pub fn module(engine: &Rc<Engine>) -> Module {
    Bound::new(engine, Module::new("window"))
        .function("setTitle", 1, |engine, call| {
            let title = call.string(0)?;
            engine.stage.set_title(title);
            title.clone_into(&mut engine.window.title.borrow_mut());
            Ok(())
        })
        .function("setMode", 2..=3, |engine, call| {
            let fullscreen = if call.count() == 3 {
                call.boolean(2)?
            } else {
                engine.window.is_fullscreen.get()
            };
            set_size(engine, call)?;
            set_fullscreen(engine, fullscreen);
            Ok(())
        })
        .function("setSize", 2, |engine, call| set_size(engine, call))
        .function("setLogicalSize", 2, |engine, call| {
            let (width, height) = (bind::pixels(call, 0)?, bind::pixels(call, 1)?);
            if width <= 0 || height <= 0 {
                let message = format!("can't draw in a space of {width}x{height}");
                return bind::wrong(
                    call,
                    0,
                    message,
                    "the space needs a width and a height above zero",
                );
            }
            let mut canvas = engine.canvas.borrow_mut();
            canvas.view.set_logical(Some([width, height]));
            canvas.reset_transform();
            Ok(())
        })
        .function("clearLogicalSize", 0, |engine, _| {
            let mut canvas = engine.canvas.borrow_mut();
            canvas.view.set_logical(None);
            canvas.reset_transform();
            Ok(())
        })
        .function("getLogicalSize", 0, |engine, _| {
            Ok(bind::list(engine.canvas.borrow().view.size()))
        })
        .function("setPixelPerfect", 1, |engine, call| {
            let mut canvas = engine.canvas.borrow_mut();
            canvas.view.set_pixel_perfect(call.boolean(0)?);
            canvas.reset_transform();
            Ok(())
        })
        .function("setFullscreen", 1, |engine, call| {
            set_fullscreen(engine, call.boolean(0)?);
            Ok(())
        })
        .function("toggleFullscreen", 0, |engine, _| {
            let enabled = !engine.window.is_fullscreen.get();
            set_fullscreen(engine, enabled);
            Ok(enabled)
        })
        .function("setResizable", 1, |engine, call| {
            engine.stage.set_resizable(call.boolean(0)?);
            Ok(())
        })
        .function("setBorderless", 1, |engine, call| {
            engine.stage.set_bordered(!call.boolean(0)?);
            Ok(())
        })
        .function("setVsync", 1, |engine, call| {
            engine.canvas.borrow_mut().painter().set_vsync(call.boolean(0)?);
            Ok(())
        })
        .function("setIcon", 1, |engine, call| {
            let picture = call.object::<Image>(0)?.picture.clone();
            let [width, height] = picture.size();
            engine.stage.set_icon(width, height, &picture.pixels.borrow());
            Ok(())
        })
        .function("setPosition", 2, |engine, call| {
            engine.stage.set_position(bind::pixels(call, 0)?, bind::pixels(call, 1)?);
            Ok(())
        })
        .function("center", 0, |engine, _| {
            engine.stage.center();
            Ok(())
        })
        .function("maximize", 0, |engine, _| {
            engine.stage.maximize();
            Ok(())
        })
        .function("minimize", 0, |engine, _| {
            engine.stage.minimize();
            Ok(())
        })
        .function("restore", 0, |engine, _| {
            engine.stage.restore();
            Ok(())
        })
        .function("getDesktopDimensions", 0, |engine, _| Ok(bind::list(engine.stage.desktop())))
        .function("getDimensions", 0, |engine, _| {
            Ok(bind::list(engine.canvas.borrow().view.window))
        })
        .property("fps", |engine| engine.clock.fps.get())
        .property("width", |engine| engine.canvas.borrow().view.size()[0])
        .property("height", |engine| engine.canvas.borrow().view.size()[1])
        .property("title", |engine| engine.window.title.borrow().clone())
        .property("scale", |engine| engine.canvas.borrow().view.scale())
        .property("fullscreen", |engine| engine.window.is_fullscreen.get())
        .property("focused", |engine| engine.window.is_focused.get())
        .done()
}
