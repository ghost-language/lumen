//! An instrument. It is made of ten parts, five that make the sound and five effects, and one of
//! them is seen at a time, with its four knobs under it.

use rune::{Color, Cursor, Drag, El, Phase, Tx, col, el, row, text};
use rune_kit::MenuItem;

use lumen::synth::patch::{FILTER_AT, LOUDNESS_AT, MOTION_AT, filter, loudness, motion, wave};
use lumen::synth::{Instrument, Kind, Unit};

use super::knob::knob;
use super::screen::{self, Ink, Now};
use super::{popup, small_button};
use crate::app::App;
use crate::parts::line;
use crate::song::{Part, SongEditor, Turned, presets};
use crate::theme::*;
use crate::view::keys::{across, roams};

/// How tall the tabs are, what is written on the screen, and the knobs under it.
const TABS: f32 = 44.0;
const WORDS: f32 = 30.0;
const KNOBS: f32 = 74.0;
const KNOB: f32 = 48.0;

/// A tab for each part, with a lamp that turns it on and off.
fn tabs(app: &App, editor: &SongEditor, look: &Look, accent: Color) -> El {
    let chosen = app.song_art.part;
    let tab = |part: Part| {
        let (is_it, is_on) = (part == chosen, editor.is_on(part));
        let ink = if is_it {
            look.ink
        } else if is_on {
            look.soft
        } else {
            look.muted
        };
        // It is full while the part is on and empty while it isn't, so that no color is needed.
        let light = el().size(16.0, 5.0).radius(2.5);
        let light = if is_on { light.fill(accent) } else { light.border(1.0, look.muted) };
        let mut lamp =
            row().key(format!("lamp-{part:?}")).size(30.0, 20.0).center().radius(10.0).child(light);
        if part.has_switch() {
            lamp = lamp
                .role("switch")
                .focusable(true)
                .label(part.name())
                .help(if is_on { "Turn Off" } else { "Turn On" })
                .checked(is_on)
                .hover(look.select)
                .on_press(move |app: &mut App| {
                    app.song_art.part = part;
                    app.change_song(|editor| editor.switch(part));
                });
        }
        let it = col()
            .key(format!("part-{part:?}"))
            .role("tab")
            .focusable(true)
            .label(part.name())
            .help(part.does())
            .a11y_selected(is_it)
            .grow(1.0)
            .w(0.0)
            .h(TABS - 6.0)
            .items_center()
            .justify_center()
            .radius(CONTROL)
            .child(line(part.name(), SMALL, ink))
            .child(lamp)
            .on_press(move |app: &mut App| app.song_art.part = part);
        if is_it { look.raise(it, CONTROL) } else { it.hover(look.hover) }
    };
    let mut all = roams(row())
        .role("tablist")
        .label("Parts of the instrument")
        .w_full()
        .h(TABS)
        .gap(2.0)
        .items_center();
    for part in Part::all() {
        if part == Part::Effect(Kind::Drive) {
            all = all.child(super::divider(look));
        }
        all = all.child(tab(part));
    }
    all
}

/// The words of a part, over what is drawn: a press chooses one.
fn words(editor: &SongEditor, part: Part, look: &Look) -> El {
    let mut all = roams(row()).h(WORDS).px(8.0).gap(1.0).items_center();
    let dials = part.dials().iter().enumerate();
    let choices = dials.filter_map(|(at, dial)| match dial.unit {
        Unit::Choice(words) => Some((at, dial, words)),
        _ => None,
    });
    let mut is_first = true;
    for (dial, about, choices) in choices {
        if !is_first {
            all = all.child(el().grow(1.0));
        }
        is_first = false;
        let turned = Turned::Dial(part, dial);
        let value = editor.value(turned) as usize;
        let mut group = row()
            .key(format!("words-{dial}"))
            .role("radiogroup")
            .label(about.name)
            .gap(1.0)
            .items_center();
        for (at, word) in choices.iter().enumerate() {
            let is_it = at == value;
            let it = row()
                .key(format!("word-{dial}-{at}"))
                .role("radio")
                .focusable(true)
                .label(format!("{}: {word}", about.name))
                .help(about.does)
                .checked(is_it)
                .h(20.0)
                .px(8.0)
                .items_center()
                .radius(6.0)
                .child(text(*word).font(SMALL).color(if is_it { look.ink } else { look.muted }))
                .on_press(move |app: &mut App| {
                    app.change_song(|editor| {
                        editor.turn(turned, at as f32);
                        editor.settle();
                    });
                });
            let it = if is_it { look.raise(it, 6.0) } else { it.hover(look.hover) };
            group = group.child(it);
        }
        all = all.child(group);
    }
    if is_first {
        all = all.child(text(part.does()).font(SMALL).color(look.muted).ml(6.0));
    }
    across("row of words", all).w_full()
}

/// Which dials the pointer pulls on the screen of a part: across, and up.
fn pulled(part: Part) -> [usize; 2] {
    match part {
        Part::Section(LOUDNESS_AT) => [loudness::DECAY, loudness::SUSTAIN],
        Part::Section(FILTER_AT) => [filter::CUTOFF, filter::PEAK],
        Part::Section(MOTION_AT) => [motion::TIME, motion::SLIDE],
        Part::Section(_) => [wave::SHAPE, wave::LEVEL],
        Part::Effect(Kind::Drive) => [2, 1],
        Part::Effect(Kind::Crush | Kind::Tape | Kind::Reverb) => [1, 0],
        Part::Effect(Kind::Echo) => [4, 2],
    }
}

/// Hears the screen being pulled.
fn pulls(it: El, part: Part) -> El {
    it.cursor(Cursor::Move).on_drag(move |app: &mut App, drag: &mut Drag, _: &mut Tx| {
        app.change_song(|editor| {
            if drag.phase == Phase::Up {
                return editor.settle();
            }
            // Only once it is moved: a press alone changes nothing.
            if (drag.x - drag.start_x).hypot(drag.dy) < 0.5 && drag.phase == Phase::Down {
                return;
            }
            let places = [drag.x / drag.w.max(1.0), 1.0 - drag.y / drag.h.max(1.0)];
            for (at, place) in pulled(part).into_iter().zip(places) {
                let dial = part.dials()[at];
                let place = place.clamp(0.0, 1.0);
                // Tones are where they are drawn.
                let is_tone = dial.unit == Unit::Hertz && dial.high >= 20_000.0;
                let value = if is_tone { screen::tone_at(place) } else { dial.at(place) };
                editor.turn(Turned::Dial(part, at), value);
            }
        });
    })
}

/// The part that is chosen, as what it does.
fn drawn(editor: &SongEditor, part: Part, look: &Look, accent: Color) -> El {
    let now = Now::of(editor);
    let values = editor.values(part).to_vec();
    let first = editor.values(Part::Section(0)).to_vec();
    let ink = Ink::new(look, if editor.is_on(part) { accent } else { look.faint });
    let picture = el()
        .key(format!("screen-{part:?}"))
        .role("img")
        .label(part.name())
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .shape_with(move |size, _| screen::draw(part, &values, &first, &now, ink, size));
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .radius(BLOCK)
        .border(1.0, look.line)
        .clip_rounded(BLOCK)
        .child(words(editor, part, look))
        .child(pulls(picture, part))
}

/// The four knobs under the screen, each with what it is called and what it is on.
fn knobs(editor: &SongEditor, part: Part, look: &Look, accent: Color) -> El {
    let dials = part.dials().iter().enumerate().filter(|it| !it.1.is_word());
    let is_on = editor.is_on(part);
    let color = if is_on { accent } else { look.muted };
    let four = dials.map(|(at, dial)| {
        let turned = Turned::Dial(part, at);
        let said = col()
            .w(76.0)
            .shrink()
            .child(line(dial.name, HEADING, if is_on { look.ink } else { look.muted }))
            .child(line(&dial.write(editor.value(turned)), SMALL, look.muted));
        row()
            .grow(1.0)
            .w(0.0)
            .px(4.0)
            .gap(8.0)
            .items_center()
            .justify_center()
            .child(knob(editor, turned, color, KNOB, look).shrink_by(0.0))
            .child(said)
    });
    row().w_full().h(KNOBS).items_center().children(four)
}

/// The instruments to begin with, and the drums of a kit to choose one from.
pub fn head(app: &App, editor: &SongEditor, look: &Look, layer: &mut Vec<El>) -> Vec<El> {
    let mut all = Vec::new();
    if let Some(pads) = editor.pads() {
        let mut drums = Vec::new();
        for (at, pad) in pads.iter().enumerate() {
            let is_it = at == editor.pad;
            let ink = if is_it { look.ink } else { look.muted };
            let key = pad.key;
            let pad = row()
                .key(format!("pad-{at}"))
                .role("tab")
                .focusable(true)
                .label(pad.name.clone())
                .a11y_selected(is_it)
                .h(24.0)
                .px(8.0)
                .items_center()
                .radius(6.0)
                .child(text(pad.name.clone()).font(SMALL).color(ink));
            let pad = if is_it { look.raise(pad, 6.0) } else { pad.hover(look.hover) };
            drums.push(pad.on_press(move |app: &mut App| {
                app.change_song(|editor| {
                    editor.pad = at;
                    editor.strike(key);
                });
            }));
        }
        let row = roams(row()).role("tablist").label("Drums");
        all.push(
            across("row of drums", row.px(6.0).gap(2.0).items_center().children(drums))
                .grow(1.0)
                .w(0.0),
        );
        return all;
    }
    let trigger = small_button("Instruments", "Choose Instrument", look);
    let mut menu = popup(app, "presets".to_owned(), trigger);
    let mut group = "";
    for preset in presets::PRESETS {
        if !group.is_empty() && group != preset.group {
            menu = menu.separator();
        }
        group = preset.group;
        menu = menu.item(MenuItem::new(preset.name).on_select(move |app: &mut App| {
            app.song_art.popup = None;
            app.change_song(|editor| {
                editor.change_patch("Change Instrument", |it| *it = (preset.make)());
                if matches!(editor.track().map(|it| &it.instrument), Some(Instrument::Synth(_))) {
                    editor.strike(60);
                }
            });
        }));
    }
    all.push(menu.build(&look.kit, layer));
    all
}

/// The whole instrument.
pub fn device(app: &App, editor: &SongEditor, look: &Look, accent: Color) -> El {
    let part = app.song_art.part;
    col()
        .key("device")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(8.0)
        .child(tabs(app, editor, look, accent))
        .child(drawn(editor, part, look, accent))
        .child(knobs(editor, part, look, accent))
}
