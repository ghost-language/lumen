//! A song or a sound that is open: what plays it, and everything it is made of.

mod arrange;
mod device;
pub mod knob;
mod roll;
pub mod screen;
mod steps;

use lumen::synth::BAR;
use lumen::synth::song::SCALES;
use rune::{Color, Cx, Drag, El, Icon, Phase, Shape, Tx, col, el, icon, row, text};
use rune_kit::{Menu, MenuItem};

use super::sprite::{FIELD, Number, bar, divider, number};
use super::viewport::{self, Sight};
use crate::app::App;
use crate::icons;
use crate::parts::{line, told};
use crate::song::make::{self, Sort};
use crate::song::{Lower, SongEditor, Turned};
use crate::theme::*;
use crate::view::keys::{Turn, across, roams, turns};
pub use arrange::{HeldClip, LANE, tracks_key};
use knob::knob;
pub use roll::Held;

/// The colours that a track can have.
pub const COLORS: [u32; 8] =
    [0x56a8ff, 0x55cf86, 0xf2c144, 0xff8a3d, 0xff6b6b, 0xf277cf, 0xa68bfa, 0x46cdc0];

pub fn color_of(color: u8) -> Color {
    Color::srgb(COLORS[usize::from(color) % COLORS.len()])
}

/// The least that is left of the arrangement when the lower part is pulled up.
const LEAST: f32 = 96.0;
/// A page that is less wide than this has fewer buttons over the notes.
const NARROW: f32 = 720.0;

/// A menu that opens from something, until something else is pressed.
fn popup(app: &App, key: String, trigger: El) -> Menu {
    let is_open = app.song_art.popup.as_ref() == Some(&key);
    let closing = key.clone();
    Menu::new(key.clone())
        .trigger(trigger)
        .open(is_open)
        .on_toggle(move |app: &mut App| {
            let is_open = app.song_art.popup.as_ref() == Some(&key);
            app.song_art.popup = (!is_open).then(|| key.clone());
        })
        .on_close(move |app: &mut App| {
            if app.song_art.popup.as_ref() == Some(&closing) {
                app.song_art.popup = None;
            }
        })
}

/// A small button that opens a list.
fn small_button(words: &str, label: &str, look: &Look) -> El {
    row()
        .role("button")
        .focusable(true)
        .label(format!("{label}: {words}"))
        .help(label.to_owned())
        .h(20.0)
        .pl(7.0)
        .pr(4.0)
        .gap(3.0)
        .items_center()
        .radius(6.0)
        .hover(look.hover)
        .child(line(words, SMALL, look.soft))
        .child(icon(&icons::CHEVRON_DOWN, 10.0).color(look.muted).a11y_hidden())
}

/// A button that stays pressed while something is on.
fn toggle(
    look: &Look,
    key: &'static str,
    image: &'static Icon,
    label: &str,
    is_on: bool,
    act: impl Fn(&mut SongEditor) + 'static,
) -> El {
    super::sprite::toggle(look, key, image, label, is_on, move |app, _| app.change_song(&act))
}

pub fn page(app: &App, editor: &SongEditor, look: &Look, cx: &Cx<App>, layer: &mut Vec<El>) -> El {
    let [_, room] = cx.layout_size_in(&app.tabs.scope(), "song").unwrap_or([900.0, 700.0]);
    let page = col()
        .key("song")
        .w_full()
        .h_full()
        .children(editor.upkeep.bar.as_ref().map(|it| bar(it, look)))
        .child(transport(app, editor, look, layer));
    let page = if editor.is_sound {
        let accent = look.blue.ink;
        page.child(steps::steps(editor, look, accent))
            .child(whole(editor, look, accent))
            .child(device::device(app, editor, look, accent))
    } else {
        let most = (room - 40.0 - LEAST - FIELD).max(150.0);
        let tall = app.song_art.tall.unwrap_or(room * 0.5).clamp(150.0, most);
        page.child(arrange::arrangement(app, editor, look, cx, layer))
            .child(lower(app, editor, look, cx, layer).h(tall))
    };
    page.child(status(app, editor, look))
}

/// The whole of a sound, as it goes, and where it is played now. A press plays from there.
fn whole(editor: &SongEditor, look: &Look, accent: Color) -> El {
    let (shape, long) = (editor.shape.1.clone(), editor.shape.2.max(0.001));
    let seen = &editor.desk.seen;
    let ticks = long * editor.song().speed() as f32;
    let part = if seen.is_playing { (seen.tick as f32 / ticks).min(1.0) } else { 0.0 };
    let ink = look.ink;
    let it = el()
        .key("whole-sound")
        .focus_ring(RING, -RING, look.blue.ink)
        .role("slider")
        .label("Playhead")
        .w_full()
        .h(56.0)
        .cursor(rune::Cursor::Pointer)
        .shape_with(move |[w, h], _| {
            let wide = (w - 24.0) / shape.len().max(1) as f32;
            let mut drawn = Shape::new();
            // As many bars as there is room for, each of the loudest that is in it.
            let each = (3.0 / wide).ceil().max(1.0) as usize;
            for (at, those) in shape.chunks(each).enumerate() {
                let high = those.iter().flatten().fold(0.0_f32, |most, it| most.max(it.abs()));
                let from = at * each;
                let tall = (high * (h - 14.0)).max(1.5);
                let is_done = (from as f32) < part * shape.len() as f32;
                let color = accent.alpha(if is_done || part == 0.0 { 1.0 } else { 0.4 });
                let bar = wide * each as f32 - 1.2;
                let rect = [12.0 + from as f32 * wide, (h - tall) / 2.0, bar, tall];
                drawn = drawn.rounded_rect(rect, (bar / 2.0).min(tall / 2.0), color);
            }
            if part > 0.0 {
                drawn = drawn.rect([12.0 + part * (w - 24.0), 4.0, 1.5, h - 8.0], ink);
            }
            drawn
        })
        .on_drag(move |app: &mut App, drag: &mut Drag, _: &mut Tx| {
            let part = ((drag.x - 12.0) / (drag.w - 24.0).max(1.0)).clamp(0.0, 1.0);
            app.change_song(|it| {
                it.go_to(f64::from(part * ticks));
                if drag.phase == Phase::Down {
                    it.desk.play();
                }
            });
        });
    turns(it, move |app, turn| {
        app.change_song(|it| {
            let now = it.desk.seen.tick as f32;
            let to = match turn {
                Turn::By(steps) => now + steps * ticks * 0.05,
                Turn::Other(steps) => now + steps * ticks * 0.01,
                Turn::Start | Turn::Reset => 0.0,
                Turn::End => ticks,
            };
            it.go_to(f64::from(to.clamp(0.0, ticks)));
        });
    })
}

/// What is under the arrangement, with its two tabs.
fn lower(app: &App, editor: &SongEditor, look: &Look, cx: &Cx<App>, layer: &mut Vec<El>) -> El {
    let art = &app.song_art;
    let tab = |lower: Lower, name: &'static str, image: &'static Icon| {
        let is_it = art.lower == lower;
        let ink = if is_it { look.ink } else { look.muted };
        let it = row()
            .key(name)
            .role("tab")
            .focusable(true)
            .label(name)
            .a11y_selected(is_it)
            .h(24.0)
            .px(9.0)
            .gap(6.0)
            .items_center()
            .radius(6.0)
            .child(icon(image, 13.0).color(ink))
            .child(text(name).font(SMALL).color(ink))
            .on_press(move |app: &mut App| app.song_art.lower = lower);
        if is_it { look.raise(it, 6.0) } else { it.hover(look.hover) }
    };
    let name = editor.track().map_or("", |it| &it.name);
    let color = editor.track().map_or(look.soft, |it| color_of(it.color));
    let head = row()
        .w_full()
        .h(34.0)
        .px(8.0)
        .gap(3.0)
        .items_center()
        .child(
            roams(row().key("lower-tabs"))
                .role("tablist")
                .label("Track editor")
                .gap(3.0)
                .children([
                    tab(Lower::Notes, "Notes", &icons::GRID),
                    tab(Lower::Instrument, "Instrument", &icons::GENERAL),
                ])
                .shrink_by(0.0),
        )
        .child(divider(look))
        .child(el().size(8.0, 8.0).radius(4.0).fill(color).mr(4.0))
        .child(line(name, SMALL, look.soft));
    let head = match art.lower {
        Lower::Notes => {
            let is_narrow = app.page_width() < NARROW;
            let zoom = viewport::controls(&editor.roll, Sight::Notes, is_narrow, look);
            head.child(el().grow(1.0))
                .children(roll::tools(app, editor, look, layer))
                .child(divider(look))
                .child(zoom)
        }
        Lower::Instrument if editor.pads().is_some() => {
            head.children(device::head(app, editor, look, layer))
        }
        Lower::Instrument => {
            head.child(el().grow(1.0)).children(device::head(app, editor, look, layer))
        }
    };
    let grip = el()
        .key("lower-grip")
        .role("separator")
        .label("Resize Track Editor")
        .w_full()
        .h(5.0)
        .cursor(rune::Cursor::ResizeNs)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .on_drag(|app: &mut App, drag: &mut Drag, _: &mut Tx| {
            let tall = app.song_art.tall.unwrap_or(0.0);
            match drag.phase {
                Phase::Down => {}
                _ if tall > 0.0 => app.song_art.tall = Some((tall - drag.dy).max(120.0)),
                _ => {}
            }
        });
    let inside = match art.lower {
        Lower::Notes => roll::roll(app, editor, look, cx),
        Lower::Instrument => device::device(app, editor, look, color),
    };
    col().key("lower").w_full().min_h(0.0).child(grip).child(head).child(inside)
}

/// The band over everything: what plays it, how fast, and in which key.
fn transport(app: &App, editor: &SongEditor, look: &Look, layer: &mut Vec<El>) -> El {
    let song = editor.song();
    let is_playing = editor.desk.seen.is_playing;
    let (image, name) = if is_playing { (&icons::STOP, "Stop") } else { (&icons::PLAY, "Play") };
    let play = row()
        .key("play-song")
        .role("button")
        .focusable(true)
        .label(name)
        .help(name)
        .help_keys(["Space"])
        .size(30.0, 26.0)
        .center()
        .radius(CONTROL)
        .fill(if is_playing { look.select } else { look.hover })
        .hover(look.select)
        .child(icon(image, 13.0).color(if is_playing { look.ink } else { look.green.ink }))
        .on_press(|app: &mut App| app.change_song(SongEditor::play_or_stop));
    let is_repeating = editor.is_repeating();
    let mut left = row()
        .gap(3.0)
        .items_center()
        .child(play)
        .children((!editor.is_sound).then(|| {
            look.icon_button("song-start", &icons::FIRST, "Go to Start", |app, _| {
                app.change_song(|it| it.go_to(0.0));
            })
        }))
        .child(toggle(look, "song-loop", &icons::LOOP, "Loop", is_repeating, |it| {
            it.turn_repeating();
        }))
        .child(divider(look));
    if editor.is_sound {
        for sort in Sort::ALL {
            left = left.child(chip(sort.name(), look).on_press(move |app: &mut App| {
                app.make_sound(|_, seed| make::make(sort, seed), sort.name());
            }));
        }
        left = left
            .child(divider(look))
            .child(look.icon_button("any-sound", &icons::RANDOM, "Random Sound", |app, _| {
                app.make_sound(|_, seed| make::any(seed), "Random Sound");
            }))
            .child(look.icon_button("like-sound", &icons::WAND, "Mutate Sound", |app, _| {
                app.make_sound(make::like, "Mutate Sound");
            }));
    } else {
        let field = |key, name, value: f32, range, wide, unit| Number {
            key,
            name,
            value: value.round() as i32,
            range,
            wide,
            unit,
        };
        let tempo = field("song-tempo", "Tempo", song.tempo, [20, 400], 74.0, " bpm");
        left = left
            .child(number(app, look, tempo, |app, value| {
                app.change_song(|it| it.pull("Tempo", |song| song.tempo = value as f32));
            }))
            .child(scales(app, editor, look, layer))
            .child(divider(look))
            .child(place(editor, look));
    }
    let whole = knob(editor, Turned::Whole, look.soft, 24.0, look);
    let mut right = row().gap(6.0).items_center().child(whole);
    if editor.is_sound {
        right = right.child(look.icon_button(
            "export-wav",
            &icons::EXPORT,
            "Export as WAV",
            |app, _| app.export_wav(),
        ));
    }
    row()
        .key("transport")
        .role("toolbar")
        .label("Playing")
        .w_full()
        .min_h(40.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .child(across("row of ways to play", left).grow(1.0).w(0.0))
        .child(right)
}

/// Where it is: the bar and the beat, and after how long that is.
fn place(editor: &SongEditor, look: &Look) -> El {
    let beats = editor.desk.seen.tick / f64::from(lumen::synth::BEAT);
    let seconds = beats * 60.0 / f64::from(editor.song().tempo.max(1.0));
    let place = format!("{}.{}", (beats / 4.0) as u32 + 1, (beats % 4.0) as u32 + 1);
    let time = format!("{}:{:02}", (seconds / 60.0) as u32, seconds as u32 % 60);
    let mono = rune::TextStyle::new(12.0, 500.0).mono().lh(16.0);
    row()
        .key("song-place")
        .gap(8.0)
        .px(6.0)
        .items_center()
        .child(text(place).font(mono).color(look.ink))
        .child(text(time).font(mono).color(look.muted))
}

fn chip(name: &'static str, look: &Look) -> El {
    row()
        .key(name)
        .role("button")
        .focusable(true)
        .label(name)
        .h(22.0)
        .px(7.5)
        .items_center()
        .radius(11.0)
        .border(1.0, look.line)
        .hover(look.select)
        .child(text(name).font(SMALL).color(look.soft))
}

/// The key a song is in, and its scale.
fn scales(app: &App, editor: &SongEditor, look: &Look, layer: &mut Vec<El>) -> El {
    let song = editor.song();
    let keys = lumen::synth::file::KEYS;
    let root = small_button(keys[usize::from(song.root) % 12], "Key", look);
    let mut roots = popup(app, "song-root".to_owned(), root);
    for (at, key) in keys.iter().enumerate() {
        roots = roots.item(MenuItem::new(*key).radio(at == usize::from(song.root)).on_select(
            move |app: &mut App| {
                app.song_art.popup = None;
                app.change_song(|it| it.edit("Key", |song| song.root = at as u8));
            },
        ));
    }
    let name = SCALES.get(usize::from(song.scale)).map_or("", |it| it.0);
    let mut scales = popup(app, "song-scale".to_owned(), small_button(name, "Scale", look));
    for (at, (name, _)) in SCALES.iter().enumerate() {
        scales = scales.item(MenuItem::new(*name).radio(at == usize::from(song.scale)).on_select(
            move |app: &mut App| {
                app.song_art.popup = None;
                app.change_song(|it| it.edit("Scale", |song| song.scale = at as u8));
            },
        ));
    }
    let roots = roots.build(&look.kit, layer);
    let scales = scales.build(&look.kit, layer);
    row().items_center().child(roots).child(scales)
}

/// The line at the very bottom.
fn status(app: &App, editor: &SongEditor, look: &Look) -> El {
    let word = |words: String| text(words).font(SMALL).color(look.muted);
    let mut left = row().grow(1.0).w(0.0).gap(12.0).items_center();
    let trouble = editor.desk.trouble.as_ref();
    if let Some(note) = app.art.note.as_ref().or(trouble) {
        left = left.child(line(&told(note), SMALL, look.red.ink).key("note").role("alert"));
    } else if let Some(said) = &app.art.said {
        left = left.child(line(said, SMALL, look.soft).key("said").role("status"));
    } else {
        let octave = app.song_art.octave;
        let words =
            format!("Play notes with the Z and Q rows. Octave {octave}, change it with - and =.");
        let words = line(&words, SMALL, look.muted);
        left = left.child(icon(&icons::KEYBOARD, 13.0).color(look.muted)).child(words);
    }
    let chosen = editor.notes.len();
    let right = if chosen > 0 {
        format!("{chosen} {}", if chosen == 1 { "note" } else { "notes" })
    } else if editor.is_sound {
        format!("{:.2} s", editor.shape.2)
    } else {
        let bars = editor.song().length().div_ceil(BAR);
        format!("{} tracks, {bars} bars", editor.song().tracks.len())
    };
    row()
        .key("status")
        .w_full()
        .h(FIELD)
        .px(12.0)
        .gap(12.0)
        .items_center()
        .fill(look.shell)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .child(left)
        .child(word(right))
}
