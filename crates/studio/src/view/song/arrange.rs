//! The arrangement: a lane for each track, with the patterns it plays, and when.

use lumen::synth::song::TRACKS;
use lumen::synth::{BAR, BEAT, Clip};
use std::rc::Rc;

use rune::{
    Color, Cursor, Cx, Drag, El, Phase, PointerButton, PointerEvent, PointerPress, Shape, Tx, col,
    el, icon, row, text,
};
use rune_kit::{MenuItem, ScrollBar, context_menu};

use super::knob::{TINY, knob};
use super::roll::outline;
use super::screen::{Pen, mixed};
use super::{color_of, popup};
use crate::app::App;
use crate::camera::View;
use crate::icons;
use crate::parts::{grouped, is_harmful, line};
use crate::song::{Lower, SongEditor, Turned, presets};
use crate::song_act::SongAct;
use crate::theme::*;
use crate::timeline::Frame;
use crate::view::field::field;
use crate::view::keys::{Turn, turns};
use crate::view::viewport::{self, Sight};

/// How wide what a track is called is, how tall the bars over them are, and a lane.
const HEAD: f32 = 188.0;
const RULER: f32 = 22.0;
pub const LANE: f32 = 46.0;
const EDGE: f32 = 7.0;

/// What the pointer holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeldClip {
    #[default]
    Nothing,
    /// A clip, with what it was, and the tick where it was taken.
    Clip(Clip, i64),
    /// The end of one.
    End(Clip),
}

/// The key of what the tracks are scrolled in.
pub fn tracks_key(path: &str) -> String {
    format!("tracks {path}")
}

pub fn arrangement(
    app: &App,
    editor: &SongEditor,
    look: &Look,
    cx: &Cx<App>,
    layer: &mut Vec<El>,
) -> El {
    let song = editor.song();
    let heads = (0..song.tracks.len()).map(|at| head(app, editor, at, look));
    let heads = col().w(HEAD).children(heads);
    let heads = menu(app, look, heads, layer);
    let heads =
        if song.tracks.len() < TRACKS { heads.child(adds(app, look, layer)) } else { heads };
    let tall = song.tracks.len() as f32 * LANE;
    let key = tracks_key(app.shown_path());
    let scope = app.tabs.scope();
    let sizes = [&*key, "lanes", "tracks-body"].map(|it| cx.layout_size_in(&scope, it));
    if let [Some(seen), Some([wide, _]), Some([_, all])] = sizes {
        let (room, down) = ([wide, seen[1]], (all - seen[1]) / LANE);
        let long = song.length() as f32;
        editor.lanes.set_frame(Frame { room, side: 0.0, long, down, tall: LANE });
    }
    let scrolled = Rc::clone(&editor.scrolled);
    let lanes = lanes(app, editor, look).h(tall);
    let body =
        row().key("tracks-body").w_full().child(heads).child(
            col().grow(1.0).w(0.0).border_sides([0.0, 0.0, 0.0, 1.0], look.line).child(lanes),
        );
    col()
        .key("arrangement")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(
            row()
                .w_full()
                .h(RULER)
                .border_sides([1.0, 0.0, 1.0, 0.0], look.line)
                .child(el().w(HEAD))
                .child(ruler(app, editor, look)),
        )
        .child(
            col()
                .key(key)
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(rune::ScrollSpec::default())
                .on_scroll_offset(move |place| scrolled.set(place.offset[1]))
                .child(body)
                .scroll_bar_styled(look.bar()),
        )
}

/// How a level is seen, from 0 to 1, over 48 decibels.
fn height_of(level: f32) -> f32 {
    (1.0 + 20.0 * level.max(0.000_1).log10() / 48.0).clamp(0.0, 1.0)
}

/// A track's name, and how it is heard.
fn head(app: &App, editor: &SongEditor, at: usize, look: &Look) -> El {
    let track = &editor.song().tracks[at];
    let is_it = at == editor.track;
    let color = color_of(track.color);
    let level = editor.desk.seen.levels.get(at).copied().unwrap_or_default();
    let part = height_of(level[0].max(level[1]));
    let edge = look.line;
    let name = if is_it && app.art.typing.as_deref() == Some(NAME) {
        let set = move |app: &mut App, name: &str| {
            app.change_song(|it| it.edit("Rename Track", |it| it.tracks[at].name = name.into()));
        };
        el().grow(1.0).w(0.0).child(field(app, look, NAME, "Name", &track.name, set))
    } else {
        line(&track.name, SMALL, if is_it { look.ink } else { look.soft }).grow(1.0)
    };
    let it = row()
        .key(format!("track-{at}"))
        .focus_ring(RING, -RING, look.blue.ink)
        .role("button")
        .focusable(true)
        .label(track.name.clone())
        .a11y_selected(is_it)
        .w_full()
        .h(LANE)
        .pl(10.0)
        .pr(9.0)
        .gap(6.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], look.line)
        .shape_with(move |[w, h], _| {
            Shape::new()
                .rect([0.0, 1.0, 3.0, h - 2.0], color)
                .rect([w - 4.0, 4.0, 2.0, h - 8.0], edge)
                .rect([w - 4.0, 4.0 + (h - 8.0) * (1.0 - part), 2.0, (h - 8.0) * part], color)
        })
        .child(name)
        .child(mute(track.is_muted, at, look))
        .child(knob(editor, Turned::Volume(at), color, 24.0, look))
        .on_press(move |app: &mut App| app.change_song(|it| it.choose_track(at)))
        .on_secondary_press(move |app: &mut App, point: PointerPress, _: &mut Tx| {
            app.change_song(|it| it.choose_track(at));
            app.song_art.menu = Some(point);
        });
    if is_it { it.fill(look.select) } else { it.hover(look.hover) }
}

/// What is typed into while a track gets another name.
const NAME: &str = "track-name";

/// The menu of a track.
fn menu(app: &App, look: &Look, heads: El, layer: &mut Vec<El>) -> El {
    if app.song_art.menu.is_none() {
        return heads;
    }
    let rename =
        MenuItem::new("Rename").icon(&icons::PENCIL).on_select_tx(|app: &mut App, tx: &mut Tx| {
            app.song_art.menu = None;
            let name = app.song().and_then(SongEditor::track).map(|it| it.name.clone());
            app.art.begin_typing(NAME, &name.unwrap_or_default());
            tx.focus_when_shown("typed-field", true);
        });
    let act = |act: SongAct| {
        let item = MenuItem::new(act.name(app)).icon(act.icon()).danger(is_harmful(act.icon()));
        let item = item.on_select_tx(move |app: &mut App, tx: &mut Tx| {
            app.song_art.menu = None;
            act.run(app, tx);
        });
        act.can(app).then_some(item)
    };
    let menu = context_menu("track-menu", heads, app.song_art.menu)
        .min_width(200.0)
        .on_close(|app: &mut App| app.song_art.menu = None);
    let groups = [vec![Some(rename), act(SongAct::CopyPattern)], vec![act(SongAct::DeleteTrack)]];
    grouped(menu, groups).build(&look.kit, layer)
}

/// A small button that leaves a track out.
fn mute(is_muted: bool, at: usize, look: &Look) -> El {
    let (image, label) =
        if is_muted { (&icons::SILENT, "Unmute") } else { (&icons::HEARD, "Mute") };
    let ink = if is_muted { look.red.ink } else { look.muted };
    row()
        .key(format!("mute-{at}"))
        .role("switch")
        .focusable(true)
        // It stays the same, as it says itself whether it is on.
        .label("Mute")
        .help(label)
        .checked(is_muted)
        .size(22.0, 22.0)
        .center()
        .radius(6.0)
        .hover(look.select)
        .child(icon(image, 13.0).color(ink))
        .on_press(move |app: &mut App| {
            app.change_song(|it| {
                it.edit("Mute Track", |song| {
                    song.tracks[at].is_muted = !song.tracks[at].is_muted;
                });
            });
        })
}

fn adds(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let trigger = row()
        .role("button")
        .focusable(true)
        .label("Add Track")
        .w_full()
        .h(30.0)
        .pl(12.0)
        .gap(6.0)
        .items_center()
        .hover(look.hover)
        .child(icon(&icons::PLUS, 13.0).color(look.muted))
        .child(text("Add Track").font(SMALL).color(look.muted));
    let mut menu = popup(app, "add-track".to_owned(), trigger);
    for (name, _) in presets::KITS {
        menu = menu.item(MenuItem::new(*name).icon(&icons::DRUM).on_select(|app: &mut App| {
            app.song_art.popup = None;
            app.change_song(|it| it.add_track(name, presets::kit(name)));
        }));
    }
    let mut group = "";
    for preset in presets::PRESETS {
        if group != preset.group {
            menu = menu.separator();
        }
        group = preset.group;
        menu = menu.item(MenuItem::new(preset.name).on_select(move |app: &mut App| {
            app.song_art.popup = None;
            app.change_song(|it| {
                let patch = Box::new((preset.make)());
                it.add_track(preset.name, lumen::synth::Instrument::Synth(patch));
            });
        }));
    }
    menu.build(&look.kit, layer)
}

fn ruler(app: &App, editor: &SongEditor, look: &Look) -> El {
    let song = editor.song();
    let (at, size) = (editor.lanes.at[0], editor.lanes.size);
    let bar = BAR as f32;
    // As many bars apart as there is room for their numbers.
    let every =
        [1, 2, 4, 8, 16, 32].into_iter().find(|it| *it as f32 * bar * size > 34.0).unwrap_or(64);
    let first = (at / bar).floor() as u32 / every * every;
    let numbers = (0..90).filter_map(|it| {
        let number = first + it * every;
        let x = (number as f32 * bar - at) * size;
        let it = text(format!("{}", number + 1)).font(TINY).color(look.muted);
        (0.0..3_000.0).contains(&x).then(|| it.absolute(x + 4.0, 5.0))
    });
    let repeats = song.repeats;
    let here = editor.desk.seen.tick as f32;
    let (edge, ink, amber) = (look.edge, look.ink, look.amber.ink);
    let ruler = el()
        .key("song-ruler")
        .focus_ring(RING, -RING, look.blue.ink)
        .role("slider")
        .label("Click to move the playhead. Shift-drag to set the loop")
        .grow(1.0)
        .w(0.0)
        .h_full()
        .clip_rounded(0.0)
        .shape_with(move |[w, h], _| {
            let x_of = |tick: f32| (tick - at) * size;
            let mut shape = Shape::new();
            let step = bar * every as f32;
            let mut tick = (at / step).floor() * step;
            while x_of(tick) < w {
                shape = shape.rect([x_of(tick), h - 8.0, 1.0, 8.0], edge);
                tick += step;
            }
            if let Some([from, to]) = repeats {
                let (from, to) = (x_of(from as f32), x_of(to as f32));
                shape = shape.rounded_rect([from, h - 5.0, to - from, 4.0], 2.0, amber);
            }
            let x = x_of(here);
            shape.fill(vec![[x - 5.0, h - 9.0], [x + 6.0, h - 9.0], [x + 0.5, h - 1.0]], ink)
        })
        .pointer_buttons([PointerButton::Middle])
        .on_drag(|app: &mut App, drag: &mut Drag, tx: &mut Tx| {
            if viewport::pan(app, Sight::Clips, drag, tx) {
                return;
            }
            let is_part = tx.mods().shift;
            app.change_song(|editor| {
                let tick = |x: f32| editor.lanes.at[0] + x / editor.lanes.size;
                let bar = BAR as f32;
                let (from, to) = (tick(drag.start_x), tick(drag.x));
                if is_part {
                    let from_bar = (from.min(to) / bar).floor().max(0.0) * bar;
                    let to_bar = (from.max(to) / bar).ceil() * bar;
                    let part = [from_bar as u32, to_bar as u32];
                    let part = (drag.x - drag.start_x).abs().gt(&3.0).then_some(part);
                    editor.pull("Loop Region", |song| song.repeats = part);
                    if drag.phase == Phase::Up {
                        editor.settle();
                    }
                } else {
                    let step = BEAT as f32;
                    editor.go_to(f64::from((to / step).round().max(0.0) * step));
                }
            });
        })
        .children(numbers);
    let ruler = turns(ruler, |app, turn| {
        app.change_song(|it| {
            let now = it.desk.seen.tick as f32;
            let (beat, end) = (BEAT as f32, it.song().length() as f32);
            let to = match turn {
                Turn::By(steps) => ((now / beat).round() + steps) * beat,
                Turn::Other(steps) => ((now / BAR as f32).round() + steps) * BAR as f32,
                Turn::Start | Turn::Reset => 0.0,
                Turn::End => end,
            };
            it.go_to(f64::from(to.max(0.0)));
        });
    });
    viewport::listen(ruler, app, Sight::Clips)
}

struct Picture {
    lanes: Vec<Lane>,
    at: f32,
    size: f32,
    bar: f32,
    here: f32,
    ink: [Color; 5],
}

struct Lane {
    color: Color,
    is_heard: bool,
    is_it: bool,
    clips: Vec<Drawn>,
}

struct Drawn {
    clip: Clip,
    is_chosen: bool,
    is_here: bool,
    length: u32,
    /// Its notes: when, how long, and how high from 0 to 1.
    notes: Vec<[f32; 3]>,
}

fn picture(editor: &SongEditor, look: &Look) -> Picture {
    let song = editor.song();
    let seen = &editor.desk.seen;
    let lane = |(at, track): (usize, &lumen::synth::Track)| {
        let clip = |(number, clip): (usize, &Clip)| {
            let pattern = track.patterns.get(clip.pattern);
            let notes = pattern.map_or(&[][..], |it| &it.notes);
            let keys = || notes.iter().map(|it| f32::from(it.key));
            let low = keys().fold(127.0_f32, f32::min);
            let wide = (keys().fold(0.0_f32, f32::max) - low).max(6.0);
            let note = |it: &lumen::synth::Note| {
                [it.at as f32, it.length as f32, (f32::from(it.key) - low) / wide]
            };
            Drawn {
                clip: *clip,
                is_chosen: at == editor.track && editor.clip == Some(number),
                is_here: seen.is_playing
                    && (f64::from(clip.at)..f64::from(clip.end())).contains(&seen.tick),
                length: pattern.map_or(BEAT, |it| it.length).max(1),
                notes: notes.iter().map(note).collect(),
            }
        };
        Lane {
            color: color_of(track.color),
            is_heard: !track.is_muted,
            is_it: at == editor.track,
            clips: track.clips.iter().enumerate().map(clip).collect(),
        }
    };
    Picture {
        lanes: song.tracks.iter().enumerate().map(lane).collect(),
        at: editor.lanes.at[0],
        size: editor.lanes.size,
        bar: BAR as f32,
        here: seen.tick as f32,
        ink: [look.ink, look.line, look.edge, look.hover, look.page],
    }
}

fn draw(it: &Picture, [w, h]: [f32; 2]) -> Shape {
    let [ink, line, edge, hover, page] = it.ink;
    let x_of = |tick: f32| (tick - it.at) * it.size;
    let mut pen = Pen::new([w, h]);
    let wide = it.bar * it.size;
    let step = if wide > 60.0 { it.bar / 4.0 } else { it.bar };
    let mut tick = (it.at / step).floor() * step;
    while x_of(tick) < w {
        let color = if (tick / it.bar).fract() < 0.01 { line } else { line.alpha(0.03) };
        pen = pen.rect([x_of(tick), 0.0, 1.0, h], color);
        tick += step;
    }
    for (at, lane) in it.lanes.iter().enumerate() {
        let y = at as f32 * LANE;
        if lane.is_it {
            pen = pen.rect([0.0, y, w, LANE], hover);
        }
        pen = pen.rect([0.0, y + LANE - 1.0, w, 1.0], line);
        for drawn in &lane.clips {
            let clip = drawn.clip;
            let (from, to) = (x_of(clip.at as f32), x_of(clip.end() as f32));
            if to < 0.0 || from > w {
                continue;
            }
            let rect = [from + 1.0, y + 3.0, (to - from - 2.0).max(3.0), LANE - 7.0];
            let strong = if lane.is_heard { 1.0 } else { 0.35 };
            let back = mixed(page, lane.color, if drawn.is_here { 0.34 } else { 0.22 });
            pen = pen.block(rect, 5.0, back.alpha(strong));
            pen = pen.block([rect[0], rect[1], rect[2], 3.0], 1.5, lane.color.alpha(strong));
            let (top, tall) = (rect[1] + 7.0, rect[3] - 12.0);
            let mut again = 0;
            while again < clip.length {
                if again > 0 {
                    let x = x_of((clip.at + again) as f32);
                    pen = pen.rect([x, rect[1] + 4.0, 1.0, rect[3] - 7.0], lane.color.alpha(0.35));
                }
                for [when, long, high] in &drawn.notes {
                    let when = again as f32 + when;
                    if when >= clip.length as f32 {
                        break;
                    }
                    let x = x_of(clip.at as f32 + when);
                    let end = x_of(clip.at as f32 + (when + long).min(clip.length as f32));
                    let y = top + (1.0 - high) * (tall - 2.0);
                    let is_now = drawn.is_here
                        && (clip.at as f32 + when..clip.at as f32 + when + long).contains(&it.here);
                    let color = if is_now { ink } else { lane.color };
                    let rect = [x + 0.5, y, (end - x - 1.0).max(1.2), 2.4];
                    pen = pen.rect(rect, color.alpha(strong));
                }
                again += drawn.length;
            }
            if drawn.is_chosen {
                pen = outline(pen, rect, 1.5, ink);
            }
        }
    }
    let x = x_of(it.here);
    pen.rect([x - 2.0, 0.0, 5.0, h], ink.alpha(0.07))
        .rect([x, 0.0, 1.2, h], mixed(ink, edge, 0.1))
        .shape
}

fn lanes(app: &App, editor: &SongEditor, look: &Look) -> El {
    let picture = picture(editor, look);
    let cursor = if editor.lanes.is_held() { Cursor::Grabbing } else { Cursor::Default };
    let lanes = el()
        .key("lanes")
        .role("grid")
        .label("Arrangement")
        .focusable(true)
        .w_full()
        .clip_rounded(0.0)
        .shape_with(move |size, _| draw(&picture, size))
        .cursor(cursor)
        .pointer_buttons([PointerButton::Middle])
        .on_drag(drag)
        .on_secondary_press_local(|app: &mut App, at: PointerEvent, _: &mut Tx| {
            // Another press takes out what is under it, as with an eraser.
            app.change_song(|editor| {
                if let Some((track, Some(clip))) = editor.clip_at(at.x, at.y) {
                    editor.choose_track(track);
                    editor.clip = Some(clip);
                    editor.delete_clip();
                }
            });
        });
    viewport::listen(lanes, app, Sight::Clips)
}

impl SongEditor {
    /// The track at a place among the lanes, and the clip.
    fn clip_at(&self, x: f32, y: f32) -> Option<(usize, Option<usize>)> {
        let track = (y / LANE).max(0.0) as usize;
        let clips = &self.song().tracks.get(track)?.clips;
        let tick = self.lanes.at[0] + x / self.lanes.size;
        let is_it = |it: &Clip| it.at as f32 <= tick && tick < it.end() as f32;
        Some((track, clips.iter().rposition(is_it)))
    }
}

fn drag(app: &mut App, drag: &mut Drag, tx: &mut Tx) {
    if viewport::pan(app, Sight::Clips, drag, tx) {
        return;
    }
    let mods = tx.mods();
    let mut opens = false;
    app.change_song(|editor| {
        let tick = editor.lanes.at[0] + drag.x / editor.lanes.size;
        let bar = BAR;
        let step = if mods.alt { BEAT } else { bar } as i64;
        match drag.phase {
            Phase::Down => {
                editor.held_clip = HeldClip::Nothing;
                let Some((track, clip)) = editor.clip_at(drag.x, drag.y) else { return };
                editor.choose_track(track);
                let Some(number) = clip else {
                    editor.clip = None;
                    if drag.clicks >= 2 {
                        editor.add_clip((tick as u32 / bar) * bar);
                        opens = true;
                    }
                    return;
                };
                editor.clip = Some(number);
                editor.notes.clear();
                let clip = editor.song().tracks[track].clips[number];
                editor.choose_pattern(clip.pattern);
                opens = drag.clicks >= 2;
                let end = (clip.end() as f32 - tick) * editor.lanes.size;
                editor.held_clip = if end < EDGE {
                    HeldClip::End(clip)
                } else {
                    if mods.cmd {
                        editor.copy_clip();
                    }
                    HeldClip::Clip(clip, tick as i64)
                };
            }
            Phase::Move => {
                let near = |ticks: i64| (ticks as f64 / step as f64).round() as i64 * step;
                match editor.held_clip {
                    HeldClip::Clip(clip, from) => {
                        let at = (i64::from(clip.at) + near(tick as i64 - from)).max(0) as u32;
                        editor.pull_clip(|it| it.at = at);
                    }
                    HeldClip::End(clip) => {
                        let long = near(tick as i64 - i64::from(clip.at)).max(step) as u32;
                        editor.pull_clip(|it| it.length = long);
                    }
                    HeldClip::Nothing => {}
                }
            }
            Phase::Up => {
                editor.held_clip = HeldClip::Nothing;
                editor.settle();
            }
        }
    });
    if opens {
        app.song_art.lower = Lower::Notes;
    }
}
