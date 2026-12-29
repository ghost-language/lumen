//! A picture that can be moved and drawn larger or smaller. Its buttons are in the toolbar,
//! where they hide nothing of it.

use rune::{Cursor, El, ImageFilter, Pixels, PointerButton, el};

use crate::app::App;
use crate::camera::Camera;
use crate::theme::*;
use crate::view::viewport::{self, Sight};

/// A picture on its ground.
pub fn picture(app: &App, pixels: &Pixels, camera: &Camera, look: &Look) -> El {
    let [left, top, across, down] = camera.place();
    let zoom = camera.zoom();
    let filter = if zoom >= 1.0 { ImageFilter::Nearest } else { ImageFilter::Linear };
    let layer = || el().absolute(0.0, 0.0).size(across, down);
    let shown = el()
        .key("picture")
        .role("image")
        .absolute(left, top)
        .size(across, down)
        .child(layer().pixels_tile(&look.checks, [16.0, 16.0]).image_filter(ImageFilter::Nearest))
        .child(layer().pixels(pixels).image_filter(filter));
    let stage = el()
        .key("stage")
        .label("Preview")
        .w_full()
        .h_full()
        .clip_rounded(BLOCK)
        .focusable(true)
        .cursor(if camera.is_held() { Cursor::Grabbing } else { Cursor::Grab })
        .pointer_buttons([PointerButton::Middle])
        .on_drag(viewport::drag(Sight::Page))
        .child(shown);
    viewport::listen(stage, app, Sight::Page)
}
