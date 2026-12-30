//! How particles look, how many there are and how they move, beside those that are seen.

use std::f32::consts::{PI, TAU};
use std::rc::Rc;

use lumen::paint::Blend;
use lumen::particles::{Range, SHAPES, Settings};
use rune::{Cursor, Drag, El, Phase, ScrollSpec, Shape, Tx, col, el, row, text};
use rune_kit::{Menu, MenuItem, NumberField, NumberFieldState, ScrollBar, ScrubPhase};
use studio_core::sprite::ENDING;

use crate::app::App;
use crate::commands::Command;
use crate::icons;
use crate::particles::{PLAYBACKS, ParticleEditor, Shows};
use crate::parts::{line, sentence};
use crate::theme::*;
use crate::view::keys::{Turn, turns};
use crate::view::song::screen::arc;
use crate::view::sprite::{FIELD, drop_down};

/// How wide it is, and what is in it.
const WIDE: f32 = 276.0;
const PAD: f32 = 12.0;
const NAME: f32 = 90.0;
const GAP: f32 = 5.0;
const ROOM: f32 = WIDE - 1.0 - 2.0 * PAD - NAME;
const HALF: f32 = (ROOM - GAP) / 2.0;
/// How large the dial of the direction is.
const DIAL: f32 = 58.0;

/// A number that can be typed or pulled.
#[derive(Clone, Copy, Default)]
pub struct Value {
    pub key: &'static str,
    pub name: &'static str,
    /// What it does, where the name isn't enough.
    pub help: &'static str,
    pub value: f32,
    pub range: [f32; 2],
    pub wide: f32,
    pub before: &'static str,
    pub unit: &'static str,
    pub decimals: u8,
    /// How far a step goes, or 0 for a whole one.
    pub step: f64,
}

pub fn value(
    app: &App,
    look: &Look,
    it: Value,
    set: impl Fn(&mut ParticleEditor, f32) + Clone + 'static,
) -> El {
    let Value { key, name, help, value, range: [least, most], wide, before, unit, decimals, step } =
        it;
    let round = 10_f64.powi(i32::from(decimals));
    let shown = Some((f64::from(value) * round).round() / round);
    let new = NumberFieldState::new(shown);
    // Two pages can have the same field, and only one of them has the keys.
    let place = format!("{} {key}", app.tabs.scope());
    let state = app.art.numbers.get(&place).unwrap_or(&new);
    let (scrub, commit) = (set.clone(), set);
    let within = move |value: f64| (value as f32).clamp(least, most);
    let mut field = NumberField::new(state)
        .label(name)
        .controlled_value(shown)
        .allow_empty(false)
        .step(if step > 0.0 { step } else { 1.0 })
        .decimals(decimals)
        .range(f64::from(least)..=f64::from(most))
        .scrub_whole_field(true)
        .select_all_on_focus(true)
        .text_style(SMALL)
        .height(FIELD)
        .width(Some(wide))
        .on_edit_opt(move |app: &mut App| {
            let new = || NumberFieldState::new(shown);
            Some(app.art.numbers.entry(place.clone()).or_insert_with(new))
        })
        .on_scrub(move |app: &mut App, value, phase: ScrubPhase, _: &mut Tx| {
            app.change_particles(|it| {
                scrub(it, within(value));
                if matches!(phase, ScrubPhase::Ended | ScrubPhase::Cancelled) {
                    it.settle();
                }
            });
        })
        .on_commit(move |app: &mut App, value| {
            if let Some(value) = value {
                app.change_particles(|it| {
                    commit(it, within(value));
                    it.settle();
                });
            }
        });
    if !before.is_empty() {
        field = field.prefix(before);
    }
    if !unit.is_empty() {
        field = field.suffix(unit);
    }
    let field = field.build(&look.kit).key(key).label(name);
    let field = field.help(if help.is_empty() { name } else { help });
    // Return is done with it, so that the keys are those of the page again.
    field.chain_on_key_preview(|_: &mut App, key: &rune::KeyEvent, tx: &mut Tx| {
        let is_done = key.key == rune::Key::Enter;
        if is_done {
            tx.blur();
        }
        is_done
    })
}

/// A name with what it is beside it.
fn named(look: &Look, name: &str, inside: impl IntoIterator<Item = El>) -> El {
    row()
        .w_full()
        .h(29.0)
        .items_center()
        .child(row().w(NAME).child(line(name, SMALL, look.soft)))
        .child(row().w(ROOM).gap(GAP).items_center().children(inside))
}

fn section(look: &Look, name: &'static str, is_first: bool) -> El {
    let it = col().key(name).w_full().px(PAD).pt(8.0).pb(8.0);
    let it = if is_first { it } else { it.border_sides([1.0, 0.0, 0.0, 0.0], look.line) };
    it.child(row().h(24.0).items_center().child(text(name).font(HEADING).color(look.soft)))
}

/// What is done to the particles once something is chosen in a list.
type Set = Box<dyn Fn(&mut ParticleEditor)>;

/// Changes a setting, as a step with that name.
fn step<T: Clone + 'static>(name: &'static str, to: T, set: fn(&mut Settings, T)) -> Set {
    Box::new(move |it| it.edit(name, |settings| set(settings, to.clone())))
}

/// A list that opens from a button, with the one that is chosen marked.
struct List<'a> {
    app: &'a App,
    look: &'a Look,
    layer: &'a mut Vec<El>,
    /// What else the next one has, under everything.
    more: Vec<MenuItem>,
}

impl List<'_> {
    fn build(
        &mut self,
        key: &'static str,
        name: &str,
        now: &str,
        all: impl IntoIterator<Item = (String, bool, Set)>,
    ) -> El {
        self.build_wide(key, name, now, ROOM, all)
    }

    fn build_wide(
        &mut self,
        key: &'static str,
        name: &str,
        now: &str,
        wide: f32,
        all: impl IntoIterator<Item = (String, bool, Set)>,
    ) -> El {
        let trigger = drop_down(self.look, now, name).key(format!("{key}-button")).w(wide);
        let mut menu = Menu::new(key)
            .label(name.to_owned())
            .trigger(trigger)
            .min_width(ROOM)
            .open(self.app.particle_art.popup == Some(key))
            .on_toggle(move |app: &mut App| {
                let is_open = app.particle_art.popup == Some(key);
                app.particle_art.popup = (!is_open).then_some(key);
            })
            .on_close(move |app: &mut App| {
                if app.particle_art.popup == Some(key) {
                    app.particle_art.popup = None;
                }
            });
        for (words, is_it, set) in all {
            menu = menu.item(MenuItem::new(words).radio(is_it).on_select(move |app: &mut App| {
                app.particle_art.popup = None;
                app.change_particles(&set);
            }));
        }
        let more = std::mem::take(&mut self.more);
        if !more.is_empty() {
            menu = more.into_iter().fold(menu.separator(), |menu, it| menu.item(it));
        }
        menu.build(&self.look.kit, self.layer)
    }
}

/// How the blend modes are called where pictures are drawn.
const BLENDS: [(&str, Blend); 4] = [
    ("Normal", Blend::Alpha),
    ("Add", Blend::Add),
    ("Multiply", Blend::Multiply),
    ("Replace", Blend::None),
];

pub fn inspector(app: &App, editor: &ParticleEditor, look: &Look, layer: &mut Vec<El>) -> El {
    let inside = col()
        .w_full()
        .child(appearance(app, editor, look, layer))
        .child(emission(app, editor, look, layer))
        .child(motion(app, editor, look))
        .child(trail(app, editor, look))
        .child(rotation(app, editor, look));
    col()
        .key("particle-settings")
        .w(WIDE)
        .h_full()
        .fill(look.shell)
        .border_sides([0.0, 0.0, 0.0, 1.0], look.line)
        .scroll(ScrollSpec::default())
        .child(inside)
        .scroll_bar_styled(look.bar())
}

fn appearance(app: &App, editor: &ParticleEditor, look: &Look, layer: &mut Vec<El>) -> El {
    let settings = editor.settings();
    let mut list = List { app, look, layer, more: Vec::new() };
    let image = settings.image.as_deref();
    let name_of = |path: &str| path.rsplit_once('/').map_or(path, |it| it.1).to_owned();
    let now = image.map_or_else(|| "None".to_owned(), name_of);
    let show = |to: Option<Shows>| -> Set { Box::new(move |it| it.show_image(to.clone())) };
    let mut images = vec![("None".to_owned(), image.is_none(), show(None))];
    for (name, _) in editor.inside.iter().filter(|it| it.0.to_lowercase().ends_with(".png")) {
        let is_it = image == Some(name);
        images.push((name.clone(), is_it, show(Some(Shows::Named(name.clone())))));
    }
    for (path, named) in app.images_for_particles() {
        let is_it = image == Some(&*named);
        // A sprite is worked on by itself, and is shown as it is there. A picture is copied.
        let is_sprite = path.ends_with(ENDING);
        let place = app.project.as_ref().map(|it| it.folder.join(&path)).unwrap_or_default();
        let (name, to) = (name_of(&path), Shows::Named(named));
        let set: Set = Box::new(move |it| {
            let bytes = if is_sprite { None } else { std::fs::read(&place).ok() };
            let copy = bytes.map(|bytes| Shows::Copy(name.clone(), Rc::new(bytes)));
            it.show_image(Some(copy.unwrap_or_else(|| to.clone())));
        });
        images.push((path, is_it, set));
    }
    let import = MenuItem::new("Import Image…").on_select_tx(|app: &mut App, tx| {
        app.particle_art.popup = None;
        app.ask_for_image("Choose an Image for the Particles", tx, |app, taken| {
            match studio_core::sprite::png(&taken.image) {
                Ok(bytes) => {
                    let to = Shows::Copy(format!("{}.png", taken.stem()), Rc::new(bytes));
                    app.change_particles(|it| it.show_image(Some(to)));
                }
                Err(why) => app.art.note = Some(why.to_string()),
            }
        });
    });
    list.more = vec![import];
    if Command::EditOutside.can(app) {
        list.more.push(Command::EditOutside.item(app));
    }
    let mut part = section(look, "Appearance", true).child(named(
        look,
        "Image",
        [list.build("particle-image", "Image", &now, images)],
    ));
    let (animations, is_moving) = editor.animations();
    if image.is_none() {
        let shape = |it: &(&'static str, lumen::canvas::Shape)| {
            let (name, shape) = *it;
            let set = step("Shape", shape, |it, to| it.shape = to);
            (sentence(name), settings.shape == shape, set)
        };
        let now = SHAPES.iter().find(|it| it.1 == settings.shape);
        let now = now.map_or_else(String::new, |it| sentence(it.0));
        let shapes = SHAPES.iter().map(shape);
        part =
            part.child(named(look, "Shape", [list.build("particle-shape", "Shape", &now, shapes)]));
    }
    if let (Some(first), true) = (animations.first(), is_moving) {
        let now = settings.animation.as_ref().unwrap_or(first).clone();
        let animation = |it: &String| {
            let name = it.clone();
            let set = step("Animation", name, |it, to| it.animation = Some(to));
            (it.clone(), *it == now, set)
        };
        let all = animations.iter().map(animation);
        let all = list.build("particle-animation", "Animation", &now, all);
        part = part.child(named(look, "Animation", [all]));
    }
    if is_moving {
        let now = PLAYBACKS.iter().find(|it| it.1 == settings.playback).map_or("", |it| it.0);
        let all = PLAYBACKS.map(|(name, to)| {
            let set = step("Playback", to, |it, to| it.playback = to);
            (name.to_owned(), settings.playback == to, set)
        });
        let all = list.build("particle-playback", "Playback", now, all);
        part = part.child(named(look, "Playback", [all]));
    }
    let now = BLENDS.iter().find(|it| it.1 == settings.blend).map_or("", |it| it.0);
    let blends = BLENDS.map(|(name, to)| {
        let set = step("Blend Mode", to, |it, to| it.blend = to);
        (name.to_owned(), settings.blend == to, set)
    });
    let blends = list.build("particle-blend", "Blend mode", now, blends);
    let less = Value {
        key: "size-variation",
        name: "Size variation",
        help: "How much smaller a particle can be",
        value: settings.size_variation * 100.0,
        range: [0.0, 100.0],
        wide: ROOM,
        unit: "%",
        ..Value::default()
    };
    let less = value(app, look, less, |it, to| {
        it.pull("Size Variation", |it| it.size_variation = to / 100.0);
    });
    part.child(named(look, "Blend mode", [blends])).child(named(look, "Size variation", [less]))
}

/// The least and the most of something. Neither goes past the other.
fn between(
    app: &App,
    editor: &ParticleEditor,
    look: &Look,
    keys: [&'static str; 2],
    about: Value,
    scale: f32,
    of: fn(&mut Settings) -> &mut Range,
) -> [El; 2] {
    let now = *of(&mut editor.settings().clone());
    [0, 1].map(|side| {
        let it = Value {
            key: keys[side],
            name: ["Minimum", "Maximum"][side],
            value: now[side] * scale,
            wide: HALF,
            ..about
        };
        let step = about.name;
        value(app, look, it, move |it, to| {
            it.pull(step, |it| {
                let range = of(it);
                range[side] = to / scale;
                range[1 - side] =
                    if side == 0 { range[1].max(range[0]) } else { range[0].min(range[1]) };
            });
        })
    })
}

/// Two numbers that belong together, such as a width and a height.
fn both(
    app: &App,
    editor: &ParticleEditor,
    look: &Look,
    parts: [(&'static str, &'static str, &'static str); 2],
    about: Value,
    of: fn(&mut Settings) -> &mut [f32; 2],
) -> [El; 2] {
    let now = *of(&mut editor.settings().clone());
    [0, 1].map(|side| {
        let (key, before, name) = parts[side];
        let it = Value { key, name, before, value: now[side], wide: HALF, ..about };
        let step = about.name;
        value(app, look, it, move |it, to| it.pull(step, |it| of(it)[side] = to))
    })
}

fn emission(app: &App, editor: &ParticleEditor, look: &Look, layer: &mut Vec<El>) -> El {
    let settings = editor.settings();
    let whole = |key, name, value, most, unit| Value {
        key,
        name,
        value,
        range: [0.0, most],
        wide: ROOM,
        unit,
        ..Value::default()
    };
    let rate = whole("rate", "New particles per second", settings.rate, 100_000.0, " /s");
    let rate = Value { decimals: 1, ..rate };
    let rate = value(app, look, rate, |it, to| it.pull("Rate", |it| it.rate = to));
    let burst = whole("burst", "Particles per burst", settings.burst as f32, 100_000.0, "");
    let burst = value(app, look, burst, |it, to| it.pull("Burst", |it| it.burst = to as usize));
    let most = whole("most", "Most particles at a time", settings.max as f32, 1_000_000.0, "");
    let most = Value { range: [1.0, 1_000_000.0], step: 100.0, ..most };
    let most = value(app, look, most, |it, to| it.pull("Limit", |it| it.max = to as usize));
    let life = Value {
        name: "Lifetime",
        range: [0.01, 600.0],
        unit: " s",
        decimals: 2,
        step: 0.05,
        ..Value::default()
    };
    let life =
        between(app, editor, look, ["life-least", "life-most"], life, 1.0, |it| &mut it.lifetime);
    let area = Value { name: "Area", range: [0.0, 10_000.0], ..Value::default() };
    let parts = [("area-width", "W ", "Width"), ("area-height", "H ", "Height")];
    let area = both(app, editor, look, parts, area, |it| &mut it.area);
    section(look, "Emission", false)
        .child(named(look, "Rate", [rate]))
        .child(named(look, "Burst", [burst]))
        .child(named(look, "Lifetime", life))
        .child(named(look, "Area", area))
        .child(named(look, "Limit", [most]))
        .child(sub_emitter(app, editor, look, layer))
}

/// The other particles that begin where one of these ends, with a way there.
fn sub_emitter(app: &App, editor: &ParticleEditor, look: &Look, layer: &mut Vec<El>) -> El {
    const KEY: &str = "particle-below";
    let chosen = editor.settings().sub_emitter.as_deref();
    let now = chosen.map_or("None", |it| it.rsplit_once('/').map_or(it, |it| it.1));
    let set = |to: Option<String>| step("Sub-Emitter", to, |it, to| it.sub_emitter = to);
    let none = ("None".to_owned(), chosen.is_none(), set(None));
    let others = app.others_for_particles().into_iter().map(|(path, named)| {
        let is_it = chosen == Some(&*named);
        (path, is_it, set(Some(named)))
    });
    let wide = if chosen.is_some() { ROOM - GAP - 24.0 } else { ROOM };
    let mut list = List { app, look, layer, more: Vec::new() };
    let list = list.build_wide(KEY, "Sub-emitter", now, wide, std::iter::once(none).chain(others));
    let open = chosen.map(|_| {
        look.icon_button("open-below", &icons::PENCIL, "Edit Sub-Emitter", |app, _| {
            app.open_sub_emitter();
        })
    });
    named(look, "Sub-emitter", std::iter::once(list).chain(open))
}

/// The way that each has gone.
fn trail(app: &App, editor: &ParticleEditor, look: &Look) -> El {
    let settings = editor.settings();
    let long = Value {
        key: "trail",
        name: "Trail duration",
        help: "How long the trail stays visible",
        value: settings.trail,
        range: [0.0, 60.0],
        wide: ROOM,
        unit: " s",
        decimals: 2,
        step: 0.05,
        ..Value::default()
    };
    let long = value(app, look, long, |it, to| it.pull("Trail", |it| it.trail = to));
    let part = section(look, "Trail", false).child(named(look, "Duration", [long]));
    if settings.trail <= 0.0 {
        return part;
    }
    let wide = Value {
        key: "trail-width",
        name: "Trail width",
        help: "Compared with the particle",
        value: settings.trail_width * 100.0,
        range: [1.0, 1_000.0],
        wide: ROOM,
        unit: "%",
        step: 5.0,
        ..Value::default()
    };
    let wide =
        value(app, look, wide, |it, to| it.pull("Trail Width", |it| it.trail_width = to / 100.0));
    part.child(named(look, "Width", [wide]))
}

fn motion(app: &App, editor: &ParticleEditor, look: &Look) -> El {
    let settings = editor.settings();
    let turn = |key, name, value: f32, range| Value {
        key,
        name,
        value: value.to_degrees(),
        range,
        wide: ROOM - 4.0,
        unit: "°",
        ..Value::default()
    };
    let direction = turn("direction", "Direction", settings.direction, [-360.0, 360.0]);
    let direction = value(app, look, direction, |it, to| {
        it.pull("Direction", |it| it.direction = to.to_radians());
    });
    let spread = turn("spread", "Spread", settings.spread, [0.0, 360.0]);
    let spread =
        value(app, look, spread, |it, to| it.pull("Spread", |it| it.spread = to.to_radians()));
    let small = |name: &str, field: El| {
        row()
            .w_full()
            .h(29.0)
            .items_center()
            .child(row().w(56.0).child(line(name, SMALL, look.muted)))
            .child(el().grow(1.0).w(0.0).child(field.w_full()))
    };
    let ways = row().w_full().gap(14.0).items_center().pb(2.0).child(dial(settings, look)).child(
        col().grow(1.0).w(0.0).child(small("Direction", direction)).child(small("Spread", spread)),
    );
    let speed = Value { name: "Speed", range: [0.0, 10_000.0], step: 5.0, ..Value::default() };
    let speed =
        between(app, editor, look, ["speed-least", "speed-most"], speed, 1.0, |it| &mut it.speed);
    let pull =
        Value { name: "Gravity", range: [-10_000.0, 10_000.0], step: 5.0, ..Value::default() };
    let parts = [("gravity-x", "X ", "To the right"), ("gravity-y", "Y ", "Down")];
    let pull = both(app, editor, look, parts, pull, |it| &mut it.gravity);
    let drag = Value {
        key: "drag",
        name: "Drag",
        help: "How quickly particles slow down",
        value: settings.drag,
        range: [0.0, 100.0],
        wide: ROOM,
        decimals: 1,
        step: 0.1,
        ..Value::default()
    };
    let drag = value(app, look, drag, |it, to| it.pull("Drag", |it| it.drag = to));
    let strength = Value {
        key: "turbulence",
        name: "Turbulence",
        help: "How strongly swirling air pushes particles",
        value: settings.turbulence,
        range: [0.0, 10_000.0],
        wide: ROOM,
        ..Value::default()
    };
    let strength =
        value(app, look, strength, |it, to| it.pull("Turbulence", |it| it.turbulence = to));
    let size = (settings.turbulence > 0.0).then(|| {
        let size = Value {
            key: "swirl-size",
            name: "Swirl size",
            value: settings.turbulence_size,
            range: [1.0, 10_000.0],
            wide: ROOM,
            unit: " px",
            ..Value::default()
        };
        let size =
            value(app, look, size, |it, to| it.pull("Swirl Size", |it| it.turbulence_size = to));
        named(look, "Swirl size", [size])
    });
    section(look, "Motion", false)
        .child(ways)
        .child(named(look, "Speed", speed))
        .child(named(look, "Gravity", pull))
        .child(named(look, "Drag", [drag]))
        .child(named(look, "Turbulence", [strength]))
        .children(size)
}

fn rotation(app: &App, editor: &ParticleEditor, look: &Look) -> El {
    let turns = 180.0 / PI;
    let angle = Value { name: "Angle", range: [-360.0, 360.0], unit: "°", ..Value::default() };
    let angle = between(app, editor, look, ["angle-least", "angle-most"], angle, turns, |it| {
        &mut it.rotation
    });
    let spin = Value {
        name: "Spin",
        range: [-7_200.0, 7_200.0],
        unit: "°/s",
        step: 5.0,
        ..Value::default()
    };
    let spin =
        between(app, editor, look, ["spin-least", "spin-most"], spin, turns, |it| &mut it.spin);
    section(look, "Rotation", false)
        .child(named(look, "Angle", angle))
        .child(named(look, "Spin", spin))
}

/// Where particles go, which is pulled around.
fn dial(settings: &Settings, look: &Look) -> El {
    let (direction, spread) = (settings.direction, settings.spread);
    let (ink, edge, back) = (look.blue.ink, look.edge, look.page);
    let shape = move |[w, _]: [f32; 2], _| {
        let middle = [w / 2.0; 2];
        let far = w / 2.0 - 1.0;
        let ring = |by: f32| [middle[0] - by, middle[1] - by, by * 2.0, by * 2.0];
        let mut shape = Shape::new().rounded_rect(ring(far), far, back).stroke(
            arc(middle, far, [0.0, 1.0]),
            1.0,
            edge,
        );
        let reach = far - 3.0;
        let point =
            |angle: f32, by: f32| [middle[0] + angle.cos() * by, middle[1] + angle.sin() * by];
        let steps = 48;
        let turn = |at: usize| direction + spread * (at as f32 / steps as f32 - 0.5);
        if spread >= TAU - 0.01 {
            shape = shape.rounded_rect(ring(reach), reach, ink.alpha(0.22));
        } else if spread > 0.01 {
            let mut wedge = vec![middle];
            wedge.extend((0..=steps).map(|at| point(turn(at), reach)));
            shape = shape.fill(wedge, ink.alpha(0.28));
        }
        let tip = point(direction, reach - 3.0);
        shape.line(middle, tip, 2.0, rune::LineCap::Round, ink).rounded_rect(
            [tip[0] - 3.5, tip[1] - 3.5, 7.0, 7.0],
            3.5,
            ink,
        )
    };
    let it = el()
        .key("direction-dial")
        .role("slider")
        .label("Direction")
        .help("Drag to set the direction. Hold Shift for steps of 15°.")
        .size(DIAL, DIAL)
        .radius(DIAL / 2.0)
        .cursor(Cursor::Pointer)
        .shape_with(shape)
        .on_drag(|app: &mut App, drag: &mut Drag, tx: &mut Tx| {
            let is_stepped = tx.mods().shift;
            let [x, y] = [drag.x - drag.w / 2.0, drag.y - drag.h / 2.0];
            app.change_particles(|it| {
                if x.hypot(y) > 4.0 {
                    let angle = y.atan2(x).to_degrees();
                    let step = if is_stepped { 15.0 } else { 1.0 };
                    let angle = ((angle / step).round() * step).to_radians();
                    it.pull("Direction", |it| it.direction = angle);
                }
                if drag.phase == Phase::Up {
                    it.settle();
                }
            });
        });
    turns(it, |app, turn| {
        app.change_particles(|it| {
            let now = it.settings().direction.to_degrees().round();
            let angle = match turn {
                // On the screen it goes round with the clock, and up is less.
                Turn::By(steps) => now - steps,
                Turn::Other(steps) => ((now / 15.0).round() - steps) * 15.0,
                Turn::Start => 0.0,
                Turn::End => 180.0,
                Turn::Reset => -90.0,
            };
            let angle = (angle + 180.0).rem_euclid(360.0) - 180.0;
            it.pull("Direction", |it| it.direction = angle.to_radians());
            it.settle();
        });
    })
}
