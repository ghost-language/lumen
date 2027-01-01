//! How everything that can be moved and drawn larger is moved and drawn larger, whatever it is.
//!
//! - Two fingers on a trackpad move it, and pinching zooms.
//! - A wheel zooms, and moves it sideways with Shift. With the command key both zoom.
//! - The middle button moves it, and so does Space with any press where Space plays nothing.
//! - The keys that zoom are commands, for what the pointer is over or else for the page.

use lumen::input::notches;
use rune::{
    Drag, El, Key, KeyEvent, MagnifyEvent, Phase, PointerButton, Tx, WheelEvent, row, text,
};
use studio_core::Panel;

use crate::app::App;
use crate::camera::View;
use crate::commands::Command;
use crate::pages::on_page;
use crate::song::Lower;
use crate::theme::*;

/// How far an arrow key moves it.
const ARROW: f32 = 48.0;
/// How much two fingers zoom for each point they move: about twice for a hundred.
const PER_POINT: f32 = 0.007;

/// Where something is that can be moved and drawn larger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    /// What a page shows: a picture, a sprite, a map, a sheet or particles.
    Page,
    /// The panel for the preview.
    Preview,
    /// The tiles under a map.
    Tiles,
    /// The tracks of a song, and the notes under them.
    Clips,
    Notes,
}

impl Sight {
    /// The keys of its buttons: smaller, its own size, larger, and all of it.
    fn keys(self) -> [&'static str; 4] {
        match self {
            Sight::Page => ["further", "actual-size", "closer", "fit"],
            Sight::Preview => {
                ["preview-further", "preview-actual-size", "preview-closer", "preview-fit"]
            }
            Sight::Tiles => ["tiles-further", "tiles-actual-size", "tiles-closer", "tiles-fit"],
            Sight::Clips => ["clips-further", "clips-actual-size", "clips-closer", "clips-fit"],
            Sight::Notes => ["notes-further", "notes-actual-size", "notes-closer", "notes-fit"],
        }
    }

    /// Whether the keys are for the page unless the pointer is over it.
    fn is_beside(self) -> bool {
        !matches!(self, Sight::Page | Sight::Clips)
    }
}

impl App {
    fn has_view(&self, place: Sight) -> bool {
        let song = || self.song().filter(|it| !it.is_sound);
        match place {
            Sight::Page => self.camera().is_some(),
            Sight::Preview => {
                self.is_in_sight(Panel::Preview) && !self.previewing.looking.is_empty()
            }
            Sight::Tiles => {
                let has_sheet =
                    |it: &crate::maps::MapEditor| matches!(it.sheet(), Some((_, Ok(_))));
                self.map_art.is_tiles_open && self.map().is_some_and(has_sheet)
            }
            Sight::Clips => song().is_some(),
            Sight::Notes => {
                self.song_art.lower == Lower::Notes
                    && song().is_some_and(|it| it.pattern().is_some())
            }
        }
    }

    /// What the keys zoom: what the pointer is over, or else what the page shows.
    pub fn viewed(&self) -> Option<Sight> {
        let over = self.pointed.as_ref();
        let over = over.filter(|it| it.0 == Sight::Preview || it.1 == self.shown_path());
        let all = over.map(|it| it.0).into_iter().chain([Sight::Page, Sight::Clips]);
        all.into_iter().find(|it| self.has_view(*it))
    }

    /// Does something with how a place is seen, if there is something to see.
    pub fn look<T>(
        &mut self,
        place: Sight,
        tx: &mut Tx,
        act: impl FnOnce(&mut dyn View) -> T,
    ) -> Option<T> {
        let answer = match place {
            Sight::Page => act(self.camera_mut()?),
            Sight::Preview => act(self.previewing.looking.camera_mut()?),
            Sight::Tiles => act(self.map_art.looking.camera_mut()?),
            Sight::Notes => act(&mut self.song_mut()?.roll),
            Sight::Clips => {
                let key = super::song::tracks_key(self.shown_path());
                let editor = self.song_mut()?;
                // They are scrolled up and down, by their names and their bar as well.
                let before = editor.scrolled.get() / super::song::LANE;
                editor.lanes.at[1] = before;
                let answer = act(&mut editor.lanes);
                let after = editor.lanes.at[1];
                if after != before {
                    editor.scrolled.set(after * super::song::LANE);
                    tx.scroll_to_instant(key, 0.0, after * super::song::LANE);
                }
                answer
            }
        };
        Some(answer)
    }

    /// The keys that move what is seen, and those that zoom without the command key. They are
    /// for what nothing else has taken.
    pub fn view_key(&mut self, key: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(place) = self.viewed().filter(|_| self.text().is_none()) else { return false };
        if key.mods.cmd || key.mods.alt || key.mods.ctrl {
            return false;
        }
        let by = |x: f32, y: f32| move |it: &mut dyn View| it.move_by([x * ARROW, y * ARROW]);
        match &key.key {
            Key::Text(it) if it == " " => {
                self.art.is_space = true;
                Some(())
            }
            Key::Text(it) if it == "+" || it == "=" => self.look(place, tx, |it| it.closer(None)),
            Key::Text(it) if it == "-" => self.look(place, tx, |it| it.further(None)),
            Key::Text(it) if it == "0" => self.look(place, tx, |it| it.fit()),
            Key::Text(it) if it == "1" => self.look(place, tx, |it| it.usual()),
            Key::Left => self.look(place, tx, by(1.0, 0.0)),
            Key::Right => self.look(place, tx, by(-1.0, 0.0)),
            Key::Up => self.look(place, tx, by(0.0, 1.0)),
            Key::Down => self.look(place, tx, by(0.0, -1.0)),
            _ => None,
        }
        .is_some()
    }
}

/// Has something hear the wheel and the trackpad. What is in it is there at once however it is
/// zoomed, in a panel as well.
pub fn listen(it: El, app: &App, place: Sight) -> El {
    let it = it
        .instant_changes()
        .on_wheel(on_page(app, move |app: &mut App, wheel: WheelEvent, tx: &mut Tx| {
            app.look(place, tx, |view| scroll(view, wheel)).is_some()
        }))
        .on_magnify(on_page(app, move |app: &mut App, it: MagnifyEvent, tx: &mut Tx| {
            app.look(place, tx, |view| pinch(view, it)).is_some()
        }));
    if !place.is_beside() {
        return it;
    }
    it.on_hover_change(on_page(app, move |app: &mut App, is_over: bool, _: &mut Tx| {
        if is_over {
            app.pointed = Some((place, app.shown_path().to_owned()));
        } else if app.pointed.as_ref().is_some_and(|it| it.0 == place) {
            app.pointed = None;
        }
    }))
}

fn scroll(view: &mut dyn View, wheel: WheelEvent) {
    let at = [wheel.x, wheel.y];
    if wheel.mods.cmd || wheel.mods.ctrl {
        if !wheel.precise {
            view.turn(turned(wheel), at);
        } else if !wheel.momentum && wheel.dy != 0.0 {
            // What a Mac sends after the fingers are lifted would go on for too long.
            view.zoom_by((wheel.dy * PER_POINT).exp(), at);
        }
    } else if wheel.precise {
        view.move_by([wheel.dx, wheel.dy]);
    } else if wheel.mods.shift && wheel.dx == 0.0 {
        view.move_by([wheel.dy, 0.0]);
    } else if wheel.dx != 0.0 {
        // Some wheels can be pushed sideways, and Shift has the others do so.
        view.move_by([wheel.dx, 0.0]);
    } else if wheel.dy != 0.0 {
        view.turn(turned(wheel), at);
    }
}

/// How many notches a wheel has turned.
fn turned(wheel: WheelEvent) -> f32 {
    let by_hand = if wheel.dy == 0.0 { 0.0 } else { wheel.dy.signum() };
    wheel.ticks.map_or(by_hand, |it| notches(f64::from(it)) as f32)
}

fn pinch(view: &mut dyn View, pinch: MagnifyEvent) {
    let at = [pinch.x, pinch.y];
    match pinch.ticks {
        Some(lines) => view.turn(notches(f64::from(lines)) as f32, at),
        None => view.zoom_by(1.0 + pinch.delta, at),
    }
}

/// Whether a press moves what is seen, whatever it would do otherwise.
pub fn is_pan(is_space: bool, tx: &Tx) -> bool {
    is_space || tx.button() == PointerButton::Middle
}

/// Moves what is seen with the pointer.
pub fn pull(view: &mut dyn View, drag: &Drag) {
    match drag.phase {
        Phase::Down => view.hold(),
        Phase::Up => {
            view.pull(if drag.cancelled() { [0.0; 2] } else { [drag.dx, drag.dy] });
            view.let_go();
        }
        _ => view.pull([drag.dx, drag.dy]),
    }
}

/// What a drag does where there is nothing else to do with one.
pub fn drag(place: Sight) -> impl Fn(&mut App, &mut Drag, &mut Tx) + 'static {
    move |app, drag, tx| _ = app.look(place, tx, |view| pull(view, drag))
}

/// Moves what is seen if the drag began as one that does. Says whether it did.
pub fn pan(app: &mut App, place: Sight, drag: &Drag, tx: &mut Tx) -> bool {
    let begins = matches!(drag.phase, Phase::Down) && is_pan(app.art.is_space, tx);
    let pans = |view: &mut dyn View| {
        let is_it = begins || !matches!(drag.phase, Phase::Down) && view.is_held();
        if is_it {
            pull(view, drag);
        }
        is_it
    };
    app.look(place, tx, pans).unwrap_or(false)
}

/// How large it is, and the buttons to change that. Where there is little room it is only the
/// buttons.
pub fn controls(view: &dyn View, place: Sight, is_narrow: bool, look: &Look) -> El {
    let act = move |act: fn(&mut dyn View)| {
        move |app: &mut App, tx: &mut Tx| _ = app.look(place, tx, |view| act(view))
    };
    let [further, usual, closer, fit] = place.keys();
    let button = |key, command: Command, does: fn(&mut dyn View)| {
        let keys = command.keys().unwrap_or_default();
        look.icon_button(key, command.icon(), command.title(), act(does))
            .help_keys([keys.clone()])
            .shortcut_hint(keys)
    };
    let zoom = view.zoom() * 100.0;
    let zoom = if zoom < 10.0 { format!("{zoom:.1}%") } else { format!("{zoom:.0}%") };
    let actual = row()
        .key(usual)
        .role("button")
        .focusable(true)
        .label(Command::ActualSize.title())
        .help(Command::ActualSize.title())
        .help_keys(Command::ActualSize.keys())
        .shortcut_hint(Command::ActualSize.keys().unwrap_or_default())
        .h(24.0)
        // Room for the largest, so that what is beside it stays where it is.
        .min_w(52.0)
        .px(6.0)
        .center()
        .radius(CONTROL)
        .hover(look.hover)
        .on_press(act(|view| view.usual()))
        .child(text(zoom).font(SMALL).color(look.soft));
    let is_fitting = view.is_fitting();
    let mut fit = button(fit, Command::ZoomToFit, |view| view.fit()).checked(is_fitting);
    if is_fitting {
        fit = fit.fill(look.select);
    }
    row()
        .key("controls")
        .instant_changes()
        .items_center()
        .child(button(further, Command::ZoomOut, |view| view.further(None)))
        .children((!is_narrow).then_some(actual))
        .child(button(closer, Command::ZoomIn, |view| view.closer(None)))
        .child(fit)
}
