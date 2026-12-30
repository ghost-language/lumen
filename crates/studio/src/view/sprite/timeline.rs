//! The layers and frames, under the canvas. A row is a layer, a column is a frame, and where they
//! meet is what is drawn on that layer in that frame.

use std::ops::Range;

use rune::{
    Color, Cursor, Drag, El, Phase, PointerPress, ScrollPos, Shape, Tx, col, el, icon, row, text,
};
use rune_kit::{ScrollBar, TextInput, context_menu};
use studio_core::sprite::{Animation, Blend, Picked, Spot, Way};

use super::{FIELD, Number, act_button, divider, drop_down, number, offered, popup_menu, srgb};
use crate::act::{self, Act};
use crate::app::App;
use crate::art::{Editor, Listed, Popup};
use crate::icons;
use crate::pages::on_page;
use crate::parts::{Off, grouped, line};
use crate::theme::*;
use crate::view::keys::{presses, roams};

/// How tall a layer is, how wide a frame is, and how wide the names are.
const ROW: f32 = 26.0;
const FRAME: f32 = 26.0;
const NAMES: f32 = 196.0;
/// How far a layer is in for each group it is in.
const STEP: f32 = 13.0;
/// How tall the band with the buttons is, and the one of the animations.
const HEAD: f32 = 34.0;
const TAGS: f32 = 20.0;
/// How tall it is at least.
const LEAST: f32 = 110.0;
/// How many frames after one that was gone to by its number are in sight.
const AFTER: usize = 3;
/// How many frames or rows are made at a time while it is scrolled.
const BLOCK: usize = 8;

pub fn timeline(app: &App, editor: &Editor, look: &Look, most: f32, layer: &mut Vec<El>) -> El {
    let (document, sprite) = (&editor.document, editor.sprite());
    let wide = (NAMES + sprite.frames.len() as f32 * FRAME + 20.0).max(app.page_width() - 2.0);
    let mut table = roams(col().key("timeline-table").w(wide));
    let here = format!("cel {} {}", document.layer(), document.frame());
    table = table.focus_group_active(here);
    if !sprite.animations.is_empty() {
        table = table.child(tags(app, editor, look));
    }
    let mut top = col().sticky_top(0.0);
    top = top.child(numbers(editor, look));
    table = table.child(top);
    // The uppermost layer is the first one.
    let listed = (0..sprite.layers.len()).rev().filter(|at| sprite.is_listed(*at));
    let rows = in_sight(editor.sight[1], sprite.layers.len());
    // A layer in a closed group is found at the group, which stands right over what is in it.
    let shown = (document.layer()..sprite.layers.len()).find(|at| sprite.is_listed(*at));
    for (row, at) in listed.enumerate() {
        table = table.child(track(app, editor, look, at, rows.contains(&row)));
        if shown == Some(at) && editor.play.is_none() {
            // Going to a cel brings it out from under the names and the numbers.
            let top = if sprite.animations.is_empty() { 0.0 } else { TAGS };
            // Whoever looks for a frame by its number sees some of those after it as well.
            let left = sprite.frames.len() - 1 - document.frame();
            let after = if app.art.going.is_some() { left.min(AFTER) } else { 0 };
            let here = el()
                .key(format!("here {} {}", at, document.frame()))
                .absolute(document.frame() as f32 * FRAME, top + row as f32 * ROW - 4.0)
                .size(NAMES + (1 + after) as f32 * FRAME, 2.0 * ROW);
            let name = format!("here {} {}", at, document.frame());
            table = table.child(here.on_mount_any(move |tx| tx.scroll_into_view(name.clone())));
        }
    }
    let scroll = el()
        .key("timeline-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll_xy()
        .on_scroll_offset_state(on_page(app, |app: &mut App, at: ScrollPos, tx: &mut Tx| {
            // In steps, so that most of the way nothing has to be made again.
            let part = |at: f32, room: f32, size: f32| {
                let first = (at / size / BLOCK as f32).max(0.0) as usize * BLOCK;
                [first, (room / size).ceil() as usize + BLOCK]
            };
            let sight = [
                part(at.offset[0], at.viewport[0], FRAME),
                part(at.offset[1], at.viewport[1], ROW),
            ];
            let Some(editor) = app.sprite_mut() else { return };
            if std::mem::replace(&mut editor.sight, sight) == sight {
                tx.live_only();
            }
        }))
        .child(table)
        .scroll_bars_xy_styled(look.bar(), look.bar());
    let body = menus(app, look, scroll, layer);
    col()
        .key("timeline")
        .w_full()
        .h(app.art.timeline.clamp(LEAST, most.max(LEAST)))
        .fill(look.page)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .child(buttons(app, editor, look, layer))
        .child(body)
        .child(edge(most))
}

/// Which of all the frames or rows are made. The others are only the room that they take.
fn in_sight([first, count]: [usize; 2], all: usize) -> Range<usize> {
    first.min(all)..(first + count).min(all)
}

/// Its upper edge, which makes it taller.
fn edge(most: f32) -> El {
    el().key("timeline-edge")
        .pin(Some(0.0), Some(-3.0), Some(0.0), None)
        .h(6.0)
        .role("separator")
        .label("Resize Timeline")
        .cursor(Cursor::ResizeNs)
        .hit()
        .on_drag(move |app: &mut App, drag: &mut Drag, _: &mut Tx| {
            if matches!(drag.phase, Phase::Down) {
                drag.data = app.art.timeline;
            }
            app.art.timeline = (drag.data - drag.dy).clamp(LEAST, most.max(LEAST));
        })
}

fn buttons(app: &App, editor: &Editor, look: &Look, layer: &mut Vec<El>) -> El {
    let (document, sprite) = (&editor.document, editor.sprite());
    let art = &app.art;
    let button = |key, act| act_button(app, look, key, act, false);
    let is_playing = editor.play.is_some();
    let name = if is_playing { "Pause" } else { "Play" };
    let image = if is_playing { &icons::PAUSE } else { &icons::PLAY };
    let play = look
        .icon_button("play-frames", image, name, |app, tx| Act::Play.run(app, tx))
        .help_keys(Act::Play.keys())
        .off(!Act::Play.can(app));
    // A little narrower than the names, so that all of the middle has room where both sides are open.
    let left = row()
        .w(NAMES - 12.0)
        .items_center()
        .child(button("new-layer", Act::NewLayer))
        .child(button("new-group", Act::NewGroup))
        .child(button("copy-layer", Act::CopyLayer))
        .child(button("merge", Act::MergeDown))
        .child(button("delete-layer", Act::DeleteLayer));
    let time = sprite.frames[document.frame()].time;
    let time = Number {
        key: "time",
        name: "Frame duration",
        value: time as i32,
        range: [1, 60_000],
        wide: 68.0,
        unit: "ms",
    };
    // Keys and menus do the rest where there is no room for all of it.
    let has_room = app.page_width() > 860.0;
    let wide = |key, act| has_room.then(|| button(key, act));
    let middle = row()
        .items_center()
        .children(wide("to-start", Act::ToStart))
        .child(button("frame-back", Act::LastFrame))
        .child(play)
        .child(button("frame-on", Act::NextFrame))
        .children(wide("to-end", Act::ToEnd))
        .child(divider(look))
        .child(button("new-frame", Act::NewFrame))
        .children(wide("new-empty", Act::EmptyFrame))
        .child(button("delete-frame", Act::DeleteFrame))
        .child(button("animation", Act::Animation))
        .child(divider(look))
        .child(number(app, look, time, |app, value| {
            app.change_sprite(|editor, _| {
                let frames = editor.document.frames();
                editor.document.edit("Frame Duration", |sprite| {
                    sprite.frames[frames].iter_mut().for_each(|it| it.time = value as u32);
                });
            });
        }));
    let at = document.layer();
    let shown = &sprite.layers[at];
    let blend = drop_down(look, shown.blend.title(), "Blend mode");
    let mut blends = popup_menu(app, "blend-menu", Popup::Blend, blend.key("blend"));
    for blend in Blend::ALL {
        let item = super::choice(blend.title(), move |app, _| {
            app.change_sprite(|editor, _| {
                let at = editor.document.layer();
                editor.document.edit("Blend Mode", |sprite| sprite.layers[at].blend = blend);
            });
        });
        blends = blends.item(item.radio(blend == shown.blend));
    }
    let opacity = Number {
        key: "layer-opacity",
        name: "Layer opacity",
        value: (i32::from(shown.opacity) * 100 + 127) / 255,
        range: [0, 100],
        wide: 60.0,
        unit: "%",
    };
    let right = row()
        .pl(8.0)
        .gap(4.0)
        .items_center()
        .child(blends.build(&look.kit, layer))
        .child(number(app, look, opacity, |app, value| {
            app.change_sprite(|editor, _| {
                let at = editor.document.layer();
                let opacity = (value * 255 / 100) as u8;
                editor.document.edit("Layer Opacity", |sprite| sprite.layers[at].opacity = opacity);
            });
        }))
        .child(divider(look))
        .child(act_button(app, look, "onion", Act::Onion, art.onion.is_some()))
        .child(act_button(app, look, "small-button", Act::Preview, art.is_previewed))
        .child(look.icon_button("close-timeline", &icons::CLOSE, "Hide Timeline", |app, tx| {
            Act::Timeline.run(app, tx);
        }));
    row()
        .key("timeline-head")
        .w_full()
        .h(HEAD)
        .pl(6.0)
        .pr(5.0)
        .items_center()
        .fill(look.shell)
        .border_sides([0.0, 0.0, 1.0, 0.0], look.line)
        .child(left)
        .child(
            row()
                .key("timeline-tools")
                .grow(1.0)
                .w(0.0)
                .scroll_x()
                .scroll_fade(rune::ScrollFade::strength(20.0))
                .child(middle),
        )
        .child(right)
}

/// The place in the corner, over the names.
fn corner(look: &Look, tall: f32) -> El {
    row()
        .w(NAMES)
        .h(tall)
        .items_center()
        .fill(look.page)
        .border_sides([0.0, 1.0, 0.0, 0.0], look.line)
        .sticky_left(0.0)
}

/// The animations, over their frames.
fn tags(app: &App, editor: &Editor, look: &Look) -> El {
    let sprite = editor.sprite();
    let tag = |(at, it): (usize, &Animation)| {
        let Animation { name, from, to, color, .. } = it;
        let color = srgb(*color);
        let is_asked = app.art.animation == Some(at);
        let wide = (to - from + 1) as f32 * FRAME;
        row()
            .key(format!("tag {at}"))
            .role("button")
            .focusable(true)
            .label(format!("Animation {name}"))
            .help(format!("{name}\nDouble-click to edit"))
            .checked(is_asked)
            // It can be pressed over the whole band, and is drawn a little smaller.
            .absolute(NAMES + *from as f32 * FRAME + 1.0, 0.0)
            .size(wide - 2.0, TAGS)
            .hover_group_pointer()
            .child(
                row()
                    .absolute(0.0, 3.0)
                    .w_full()
                    .h(TAGS - 4.0)
                    .px(6.0)
                    .items_center()
                    .radius(4.0)
                    .clip_rounded(4.0)
                    .fill(color.alpha(if is_asked { 0.4 } else { 0.22 }))
                    .group_fill(color.alpha(0.34))
                    .child(line(name, KEY, look.ink)),
            )
            .on_press({
                let from = *from;
                move |app: &mut App| {
                    app.change_sprite(|editor, art| {
                        editor.document.go_to_frame(from);
                        art.ask_animation(editor.sprite(), at);
                    });
                }
            })
    };
    row()
        .key("tags")
        .h(TAGS)
        .w_full()
        .child(corner(look, TAGS))
        .child(el().w(sprite.frames.len() as f32 * FRAME + 20.0))
        .children(sprite.animations.iter().enumerate().map(tag))
}

/// The numbers of the frames. A press goes there, and a drag picks some.
fn numbers(editor: &Editor, look: &Look) -> El {
    let (document, sprite) = (&editor.document, editor.sprite());
    let picked = document.frames();
    let frames = in_sight(editor.sight[0], sprite.frames.len());
    let number = |at: usize| {
        let go = move |app: &mut App, _: &mut Tx| pick(app, (at, at as i32), None, true);
        let is_seen = document.frame() == at;
        let is_picked = document.picked().is_some() && picked.contains(&at);
        let color = if is_seen { look.ink } else { look.muted };
        let fill = match (is_seen, is_picked) {
            (true, _) => look.select,
            (_, true) => look.hover,
            _ => Color::TRANSPARENT,
        };
        let it = row()
            .key(format!("frame {at}"))
            .focus_ring(RING, -RING, look.blue.ink)
            .role("button")
            .label(format!("Frame {}", at + 1))
            .a11y_selected(is_seen || is_picked)
            .w(FRAME)
            .h(ROW - 4.0)
            .center()
            .fill(fill)
            .hover(look.hover)
            .child(text((at + 1).to_string()).font(KEY).color(color))
            .on_drag(move |app: &mut App, drag: &mut Drag, _: &mut Tx| {
                let to = at as i32 + ((drag.start_x + drag.dx) / FRAME).floor() as i32;
                pick(app, (at, to), None, matches!(drag.phase, Phase::Down));
            })
            .on_secondary_press(move |app: &mut App, point: PointerPress, _: &mut Tx| {
                app.change_sprite(|editor, _| {
                    if !editor.document.frames().contains(&at) {
                        editor.document.go_to_frame(at);
                    }
                });
                app.art.menu = Some((Listed::Frame, point));
            });
        presses(it, go)
    };
    row()
        .key("numbers")
        .w_full()
        .fill(look.page)
        .border_sides([0.0, 0.0, 1.0, 0.0], look.line)
        .child(corner(look, ROW - 4.0))
        .child(before(&frames))
        .children(frames.map(number))
}

/// The room of the frames before the first that is made.
fn before(frames: &Range<usize>) -> El {
    el().w(frames.start as f32 * FRAME).h(1.0)
}

/// Picks frames from one to another, on some layers or on all of them.
fn pick(app: &mut App, (from, to): (usize, i32), layers: Option<(usize, i32)>, is_first: bool) {
    app.change_sprite(|editor, art| {
        let sprite = editor.sprite();
        let to = to.clamp(0, sprite.frames.len() as i32 - 1) as usize;
        let listed: Vec<usize> =
            (0..sprite.layers.len()).rev().filter(|at| sprite.is_listed(*at)).collect();
        let (one, other) = match layers {
            Some((row, by)) => {
                let one = listed.iter().position(|at| *at == row).unwrap_or(0) as i32;
                (one as usize, (one + by).clamp(0, listed.len() as i32 - 1) as usize)
            }
            None => (0, listed.len() - 1),
        };
        let ids = listed[one.min(other)..=one.max(other)].iter().map(|at| sprite.layers[*at].id);
        let picked = Picked { layers: ids.collect(), from: from.min(to), to: from.max(to) };
        let is_one = picked.from == picked.to && (layers.is_none() || picked.layers.len() == 1);
        art.animation = None;
        if is_first {
            if editor.play.is_some() {
                editor.play_or_stop();
            }
            editor.document.settle();
        }
        editor.document.pick(None);
        editor.document.go_to_frame(to);
        if let Some((row, _)) = layers {
            editor.document.go_to_layer(row);
        }
        editor.document.pick((!is_one).then_some(picked));
    });
}

/// A layer, with what is drawn on it in each frame.
fn track(app: &App, editor: &Editor, look: &Look, at: usize, is_in_sight: bool) -> El {
    let (document, sprite) = (&editor.document, editor.sprite());
    let it = &sprite.layers[at];
    let is_here = document.layer() == at;
    let back = if is_here { look.hover } else { Color::TRANSPARENT };
    let frames = in_sight(editor.sight[0], sprite.frames.len());
    let room = before(&frames);
    let cells = frames.filter(|_| is_in_sight).map(|frame| cell(editor, look, at, frame));
    row()
        .key(format!("track {}", it.id))
        .w_full()
        .h(ROW)
        .fill(back)
        .child(name(app, editor, look, at))
        .child(room)
        .children(cells)
}

fn name(app: &App, editor: &Editor, look: &Look, at: usize) -> El {
    let (document, sprite) = (&editor.document, editor.sprite());
    let it = &sprite.layers[at];
    let is_here = document.layer() == at;
    let is_seen = sprite.is_seen(at);
    let small = |key: &str, is_on: bool, images: [&'static rune::Icon; 2], names: [&str; 2]| {
        let image = images[usize::from(!is_on)];
        row()
            .key(key.to_owned())
            .role("button")
            .focusable(true)
            .label(format!("{} {}", names[usize::from(!is_on)], it.name))
            .help(names[usize::from(!is_on)].to_owned())
            .size(20.0, 20.0)
            .center()
            .radius(5.0)
            .hover(look.select)
            .child(icon(image, 13.0).color(if is_on { look.muted } else { look.faint }))
    };
    let eye =
        small("eye", it.is_visible, [&icons::EYE, &icons::EYE_OFF], ["Hide Layer", "Show Layer"])
            .on_press(move |app: &mut App| {
                app.change_sprite(|editor, _| {
                    let is_seen = editor.sprite().layers[at].is_visible;
                    editor.document.edit(act::seen(!is_seen), |sprite| {
                        sprite.layers[at].is_visible = !is_seen;
                    });
                });
            });
    let lock = small(
        "lock",
        !it.is_locked,
        [&icons::LOCK_OPEN, &icons::LOCK],
        ["Lock Layer", "Unlock Layer"],
    );
    let lock = if it.is_locked { lock } else { lock.group_opacity(0.0, 1.0) };
    let turn = if it.is_locked { "Unlock Layer" } else { "Lock Layer" };
    let lock = lock.on_press(move |app: &mut App| {
        app.change_sprite(|editor, _| {
            editor.document.edit(turn, |sprite| {
                sprite.layers[at].is_locked = !sprite.layers[at].is_locked;
            });
        });
    });
    let color = if !is_seen {
        look.muted
    } else if is_here {
        look.ink
    } else {
        look.soft
    };
    let key = format!("layer {}", it.id);
    let words = match &app.art.typing {
        Some(typed) if *typed == key => TextInput::new(&app.art.words)
            .label("Layer name")
            .text_style(SMALL)
            .height(20.0)
            .width(None)
            .on_edit(|app: &mut App| &mut app.art.words)
            .on_key_preview(move |app: &mut App, key, tx: &mut Tx| {
                match key.key {
                    rune::Key::Enter => rename(app, at),
                    rune::Key::Escape => app.art.typing = None,
                    _ => return false,
                }
                tx.blur();
                true
            })
            .build(&look.kit)
            .key("layer-field")
            .on_focus_within_change(move |app: &mut App, is_in, _: &mut Tx| {
                if !is_in {
                    rename(app, at);
                }
            })
            .grow(1.0),
        _ => line(&it.name, SMALL, color).grow(1.0),
    };
    let mut start = row().w(sprite.depth(at) as f32 * STEP);
    if it.is_group {
        let image = if it.is_open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
        let name = if it.is_open { "Collapse Group" } else { "Expand Group" };
        start = row().pl(sprite.depth(at) as f32 * STEP).child(
            row()
                .key("fold")
                .role("button")
                .focusable(true)
                .label(name)
                .size(16.0, 20.0)
                .center()
                .child(icon(image, 12.0).color(look.muted))
                .on_press(move |app: &mut App| {
                    app.change_sprite(|editor, _| {
                        editor.document.edit(name, |sprite| {
                            sprite.layers[at].is_open = !sprite.layers[at].is_open;
                        });
                    });
                }),
        );
    }
    let ground = if is_here { look.select } else { look.page };
    let id = it.id;
    corner(look, ROW)
        .key(key.clone())
        .focus_ring(RING, -RING, look.blue.ink)
        .role("button")
        .focusable(true)
        .label(it.name.clone())
        .a11y_selected(is_here)
        .pl(5.0)
        .pr(5.0)
        .gap(3.0)
        .fill(look.page)
        .child(el().absolute(0.0, 0.0).w_full().h_full().fill(ground).a11y_hidden())
        .hover_group_pointer()
        .child(eye)
        .child(start)
        .child(words)
        .child(lock)
        .on_press(move |app: &mut App| {
            app.change_sprite(|editor, _| {
                editor.document.pick(None);
                editor.document.go_to_layer(at);
            });
        })
        .on_double_press(move |app: &mut App, tx: &mut Tx| {
            let words = app.sprite().map(|it| it.sprite().layers[at].name.clone());
            app.art.begin_typing(&key, &words.unwrap_or_default());
            tx.focus_when_shown("layer-field", false);
        })
        .on_secondary_press(move |app: &mut App, point: PointerPress, _: &mut Tx| {
            app.change_sprite(|editor, _| editor.document.go_to_layer(at));
            app.art.menu = Some((Listed::Layer, point));
        })
        .on_drag(move |app: &mut App, drag: &mut Drag, _: &mut Tx| {
            // One that is pulled goes over the one it is pulled to, or under it.
            let by = (drag.dy / ROW).round() as i32;
            if matches!(drag.phase, Phase::Up) && !drag.cancelled() && by != 0 {
                move_layer(app, id, by);
            }
        })
}

fn rename(app: &mut App, at: usize) {
    if app.art.typing.take().is_none() {
        return;
    }
    let name = app.art.words.text.trim().to_owned();
    app.change_sprite(|editor, _| {
        if !name.is_empty() && at < editor.sprite().layers.len() {
            editor.document.edit("Rename Layer", |sprite| sprite.layers[at].name = name);
        }
    });
}

fn move_layer(app: &mut App, id: u32, by: i32) {
    app.change_sprite(|editor, _| {
        let sprite = editor.sprite();
        let listed: Vec<usize> =
            (0..sprite.layers.len()).rev().filter(|at| sprite.is_listed(*at)).collect();
        let Some(from) = listed.iter().position(|at| sprite.layers[*at].id == id) else { return };
        let to = (from as i32 + by).clamp(0, listed.len() as i32 - 1) as usize;
        let beside = &sprite.layers[listed[to]];
        let (beside, is_group) = (beside.id, beside.is_group);
        let spot = match by < 0 {
            true => Spot::Above,
            false if is_group => Spot::Into,
            false => Spot::Below,
        };
        editor.document.edit("Move Layer", |sprite| _ = sprite.move_layer(id, beside, spot));
    });
}

fn cell(editor: &Editor, look: &Look, at: usize, frame: usize) -> El {
    let (document, sprite) = (&editor.document, editor.sprite());
    let id = sprite.cel_id(at, frame);
    let is_group = sprite.layers[at].is_group;
    let is_here = document.layer() == at && document.frame() == frame;
    let is_picked = document.picked().is_some_and(|it| {
        (it.from..=it.to).contains(&frame) && it.layers.contains(&sprite.layers[at].id)
    });
    let same = |other: Option<usize>| {
        id.is_some() && other.is_some_and(|other| sprite.cel_id(at, other) == id)
    };
    let (from, to) = (same(frame.checked_sub(1)), {
        let next = Some(frame + 1).filter(|it| *it < sprite.frames.len());
        same(next)
    });
    // The blue can be read on the page, so the page's color can be seen on the blue, in every theme.
    let color = if is_here { look.page } else { look.soft };
    let (x, y) = (FRAME / 2.0, ROW / 2.0);
    let mut shape = Shape::new();
    // Cels that are one have a line between them.
    let link =
        |shape: Shape, from: f32, to: f32| shape.rect([from, y - 1.0, to - from, 2.0], look.muted);
    if from {
        shape = link(shape, 0.0, x);
    }
    if to {
        shape = link(shape, x, FRAME);
    }
    if id.is_some() {
        shape = shape.rounded_rect([x - 4.0, y - 4.0, 8.0, 8.0], 4.0, color);
    } else if !is_group {
        shape = shape.rounded_rect([x - 1.5, y - 1.5, 3.0, 3.0], 1.5, look.faint);
    }
    let fill = match (is_here, is_picked) {
        (true, _) => look.blue.ink,
        (_, true) => look.blue.back,
        _ if document.frame() == frame => look.hover,
        _ => Color::TRANSPARENT,
    };
    let it = el()
        .key(format!("cel {at} {frame}"))
        // The one that is chosen is as blue as a ring.
        .focus_ring(RING, -RING, if is_here { look.ink } else { look.blue.ink })
        .role("gridcell")
        .label(format!("{}, frame {}", sprite.layers[at].name, frame + 1))
        .a11y_selected(is_here)
        .size(FRAME, ROW)
        .border_sides([0.0, 1.0, 1.0, 0.0], look.line)
        .child(el().absolute(1.0, 1.0).size(FRAME - 3.0, ROW - 3.0).radius(4.0).fill(fill))
        .child(el().absolute(0.0, 0.0).size(FRAME, ROW).shape(shape))
        .hover(look.hover)
        .on_drag(move |app: &mut App, drag: &mut Drag, tx: &mut Tx| {
            let over = |at: f32, size: f32| (at / size).floor() as i32;
            let to = frame as i32 + over(drag.start_x + drag.dx, FRAME);
            let down = over(drag.start_y + drag.dy, ROW);
            // From a cel that was picked, all of them are moved, or copied with Command.
            if matches!(drag.phase, Phase::Down) {
                drag.data = f32::from(u8::from(is_here && !is_picked && id.is_some()));
            }
            if drag.data == 1.0 {
                if matches!(drag.phase, Phase::Up) && !drag.cancelled() && to != frame as i32 {
                    move_cel(app, at, frame, to, tx.mods().cmd);
                }
                return;
            }
            if !drag.cancelled() {
                pick(app, (frame, to), Some((at, down)), matches!(drag.phase, Phase::Down));
            }
        })
        .on_secondary_press(move |app: &mut App, point: PointerPress, _: &mut Tx| {
            app.change_sprite(|editor, _| {
                if !is_picked {
                    editor.document.pick(None);
                    editor.document.go_to_frame(frame);
                    editor.document.go_to_layer(at);
                }
            });
            app.art.menu = Some((Listed::Cel, point));
        });
    presses(it, move |app, _| pick(app, (frame, frame as i32), Some((at, 0)), true))
}

fn move_cel(app: &mut App, layer: usize, from: usize, to: i32, is_copy: bool) {
    app.change_sprite(|editor, _| {
        let to = to.clamp(0, editor.sprite().frames.len() as i32 - 1) as usize;
        let name = if is_copy { "Duplicate Cel" } else { "Move Cel" };
        editor.document.edit(name, |sprite| sprite.move_cel((layer, from), (layer, to), is_copy));
        editor.document.go_to_frame(to);
    });
}

/// The menu of what was pressed with the right button, and the page of an animation.
fn menus(app: &App, look: &Look, scroll: El, layer: &mut Vec<El>) -> El {
    let Some((listed, point)) = app.art.menu else { return asked(app, look, scroll) };
    let groups: &[&[Act]] = match listed {
        Listed::Layer => &[
            &[Act::NewLayer, Act::NewGroup, Act::CopyLayer],
            &[Act::HideLayer, Act::MergeDown],
            &[Act::DeleteLayer],
        ],
        Listed::Frame => &[
            &[Act::NewFrame, Act::EmptyFrame, Act::LinkedFrame],
            &[Act::Animation, Act::Reverse],
            &[Act::DeleteFrame],
        ],
        Listed::Cel => &[
            &[Act::Cut, Act::Copy, Act::Paste],
            &[Act::Link, Act::Unlink],
            &[Act::Animation, Act::Reverse],
            &[Act::Delete],
        ],
    };
    let menu = context_menu("cel-menu", scroll, Some(point))
        .min_width(220.0)
        .on_close(|app: &mut App| app.art.menu = None);
    let groups = groups.iter().map(|group| group.iter().map(|act| offered(app, *act)));
    grouped(menu, groups).build(&look.kit, layer)
}

/// What is asked about an animation, under the layers.
fn asked(app: &App, look: &Look, scroll: El) -> El {
    let editor = app.sprite();
    let asked = app.art.animation.and_then(|at| Some((at, editor?.sprite().animations.get(at)?)));
    let Some((at, it)) = asked else { return scroll };
    let field = TextInput::new(&app.art.words)
        .label("Animation name")
        .text_style(SMALL)
        .height(FIELD)
        .width(Some(150.0))
        .on_edit(|app: &mut App| &mut app.art.words)
        .on_change(move |app: &mut App, _: &mut Tx| {
            let name = app.art.words.text.trim().to_owned();
            if !name.is_empty() {
                change(app, at, |it| it.name = name);
            }
        })
        .build(&look.kit)
        .key("animation-name");
    let ways = Way::ALL.map(|way| {
        let is_it = it.way == way;
        let button = row()
            .key(way.name())
            .role("radio")
            .focusable(true)
            .label(way.title())
            .checked(is_it)
            .h(FIELD)
            .px(9.0)
            .items_center()
            .radius(6.0)
            .child(text(way.title()).font(SMALL).color(if is_it { look.ink } else { look.muted }))
            .on_press(move |app: &mut App| change(app, at, |it| it.way = way));
        if is_it { look.raise(button, 6.0) } else { button.hover(look.hover) }
    });
    let bar = row()
        .key("animation-page")
        .w_full()
        .h(HEAD)
        .px(10.0)
        .gap(8.0)
        .items_center()
        .fill(look.shell)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .child(el().size(10.0, 10.0).radius(5.0).fill(srgb(it.color)))
        .child(field)
        .child(
            roams(row().key("ways"))
                .role("radiogroup")
                .label("Direction")
                .gap(8.0)
                .items_center()
                .children(ways),
        )
        .child(el().grow(1.0))
        .child(look.icon_button(
            "delete-animation",
            &icons::DELETE,
            "Delete Animation",
            move |app, _| {
                app.art.animation = None;
                app.change_sprite(|editor, _| {
                    editor.document.edit("Delete Animation", |sprite| {
                        if at < sprite.animations.len() {
                            sprite.animations.remove(at);
                        }
                    });
                });
            },
        ))
        .child(look.icon_button("close-animation", &icons::CLOSE, "Done", |app, _| {
            app.art.animation = None;
        }));
    col().w_full().grow(1.0).min_h(0.0).child(scroll).child(bar)
}

fn change(app: &mut App, at: usize, change: impl FnOnce(&mut Animation)) {
    app.change_sprite(|editor, _| {
        editor.document.edit("Animation", |sprite| {
            if let Some(it) = sprite.animations.get_mut(at) {
                change(it);
            }
        });
    });
}
