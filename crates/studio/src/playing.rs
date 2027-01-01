//! The game that runs, seen in a tab instead of a window of its own.
//!
//! It has a process of its own all the same: its pictures come from there, and what somebody does
//! with the keys and the mouse goes back.

use std::time::{Duration, Instant};

use lumen::game::Event;
use lumen::input::{Button, notches};
use lumen::keys;
use lumen::live::link::Pointer;
use lumen::live::screen::Picture;
use rune::{Drag, Phase, PhysicalInput, Pixels, PointerButton, PointerMode, Tx, WheelEvent};
use studio_core::docs::Docs;

use crate::app::App;
use crate::live::Live;
use crate::new_tab;
use crate::windows::Beside;

/// What stands for a path in its tab.
pub const PLACE: &str = "game ";
/// The key of where the game is drawn.
pub const STAGE: &str = "game-stage";
/// What a line is of a wheel that counts in points.
const LINE: f32 = 20.0;

/// What a game shows.
pub struct Screen {
    pub pixels: Pixels,
    /// How large its picture is, which is what it counts in.
    pub size: [f32; 2],
    pub pointer: Pointer,
    /// Where the pointer was last, in the game.
    mouse: [f64; 2],
    /// Whether the pointer is over it.
    is_over: bool,
    /// Whether the game knows that the keys are for it.
    has_focus: bool,
    /// What was seen before the game was, which comes back once it has ended.
    before: Option<String>,
}

impl Screen {
    /// Where the picture is in some room: its corner, and how large each of its pixels is.
    pub fn fit(&self, room: [f32; 2]) -> ([f32; 2], f32) {
        let scale = (room[0] / self.size[0]).min(room[1] / self.size[1]).max(f32::MIN_POSITIVE);
        ([0, 1].map(|side| (room[side] - self.size[side] * scale) / 2.0), scale)
    }
}

impl App {
    /// Shows what the game has drawn. With the first picture it gets its tab, which it answers.
    pub fn show_picture(&mut self, picture: Picture) -> bool {
        let [width, height] = picture.size;
        let pixels = Pixels::from_rgba(width, height, picture.pixels);
        let size = [width as f32, height as f32];
        if let Some(screen) = &mut self.screen {
            (screen.pixels, screen.size) = (pixels, size);
            // Whoever closes its tab doesn't want it any more, and couldn't end it otherwise.
            if !self.windows.plays && !self.tabs.every().any(|it| it.path() == PLACE) {
                self.stop();
            }
            return false;
        }
        let before = self.tabs.shown().map(|it| it.path().to_owned());
        self.screen = Some(Screen {
            pixels,
            size,
            pointer: Pointer::default(),
            mouse: [0.0; 2],
            is_over: false,
            has_focus: false,
            before: before.filter(|it| it != PLACE),
        });
        let has_window = self.windows.plays;
        if let Some(shown) = new_tab::open_own(&Docs::default(), PLACE).filter(|_| !has_window) {
            self.show_tab(shown);
        }
        true
    }

    /// Where the game is seen.
    fn stage_window(&self) -> Option<Beside> {
        self.windows.plays.then_some(Beside::Play)
    }

    /// Gives the keys to the game.
    pub fn show_stage(&self, tx: &mut Tx) {
        let to = self.stage_window();
        if to.is_some() {
            return self.in_window(to, tx, |tx| tx.focus_when_shown(STAGE, false));
        }
        tx.focus_when_shown_in(self.tabs.scope(), STAGE, false);
    }

    /// Plays the game for a moment, for a picture of the window.
    pub fn sample_playing(&mut self) {
        self.settings.plays_in_tab = true;
        self.play();
        let start = Instant::now();
        let mut seen = 0;
        while seen < 90 && start.elapsed() < Duration::from_secs(20) {
            if let Some(picture) = self.live.as_ref().and_then(Live::picture) {
                self.show_picture(picture);
                seen += 1;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// The game has ended. Whoever watched it goes back to what they had open.
    pub fn leave_game(&mut self, tx: &mut Tx) {
        let Some(screen) = self.screen.take() else { return };
        self.in_window(self.stage_window(), tx, |tx| tx.set_pointer_mode(PointerMode::FREE));
        let is_seen = self.tabs.shown().is_some_and(|it| it.path() == PLACE);
        if let Some(before) = screen.before.filter(|_| is_seen) {
            self.go_to_tab(&before);
        }
    }

    pub fn follow_pointer(&mut self, pointer: Pointer, tx: &mut Tx) {
        if let Some(screen) = &mut self.screen {
            screen.pointer = pointer;
            let mode = screen.pointer_mode();
            self.in_window(self.stage_window(), tx, move |tx| tx.set_pointer_mode(mode));
        }
    }

    pub fn is_over_game(&mut self, is_over: bool, tx: &mut Tx) {
        if let Some(screen) = &mut self.screen {
            screen.is_over = is_over;
            tx.set_pointer_mode(screen.pointer_mode());
        }
    }

    /// The keys are for the game now, or for something else.
    pub fn focus_game(&mut self, has_focus: bool) {
        if let Some(screen) = self.screen.as_mut().filter(|it| it.has_focus != has_focus) {
            screen.has_focus = has_focus;
            self.tell_game(Event::Focused(has_focus));
        }
    }

    fn tell_game(&self, event: Event) {
        if let Some(live) = self.live.as_ref().filter(|_| self.screen.is_some()) {
            live.happened(event);
        }
    }

    /// Gives the game a key, and answers whether it is for the game. A shortcut is the editor's.
    pub fn play_key(&mut self, input: &PhysicalInput) -> bool {
        if self.screen.is_none() {
            return false;
        }
        let PhysicalInput::Key { key, mods, pressed, repeat, text, .. } = input else {
            if matches!(input, PhysicalInput::FocusLost) {
                self.focus_game(false);
            }
            return false;
        };
        let name = keys::name(*key);
        let is_modifier =
            name.is_some_and(|it| it.starts_with("Left ") || it.starts_with("Right "));
        if *pressed && mods.cmd && !is_modifier {
            return false;
        }
        // Nothing says when the window has the keys again, but one of them does.
        self.focus_game(true);
        if let Some(name) = name {
            self.tell_game(Event::Key { name, is_down: *pressed, is_repeat: *repeat });
        }
        let typed = text.iter().flat_map(|it| it.chars()).filter(|it| !it.is_control());
        let typed: String = typed.collect();
        if *pressed && !typed.is_empty() {
            self.tell_game(Event::Typed(typed));
        }
        true
    }

    /// The pointer is somewhere on the tab, which has some room.
    pub fn point_in_game(&mut self, at: [f32; 2], room: [f32; 2]) {
        let Some(screen) = &mut self.screen else { return };
        let (corner, scale) = screen.fit(room);
        let to = [0, 1].map(|side| f64::from((at[side] - corner[side]) / scale));
        let from = std::mem::replace(&mut screen.mouse, to);
        if from != to && screen.pointer != Pointer::Held {
            self.tell_game(Event::Moved { to: Some(to), by: [to[0] - from[0], to[1] - from[1]] });
        }
    }

    /// The mouse moved by so much, while the game holds it.
    pub fn turn_in_game(&mut self, by: [f32; 2]) {
        self.tell_game(Event::Moved { to: None, by: by.map(f64::from) });
    }

    pub fn press_in_game(&mut self, drag: &Drag, tx: &mut Tx) {
        self.point_in_game([drag.x, drag.y], [drag.w, drag.h]);
        let button = match tx.button() {
            PointerButton::Secondary => Button::Right,
            PointerButton::Middle => Button::Middle,
            _ => Button::Left,
        };
        let is_down = match drag.phase {
            Phase::Down => true,
            Phase::Up => false,
            Phase::Move => return,
        };
        self.focus_game(true);
        self.tell_game(Event::Button { button, is_down, clicks: drag.clicks });
    }

    pub fn turn_wheel_in_game(&mut self, wheel: WheelEvent) -> bool {
        // A wheel turns by notches, as it does in a window of the game's own.
        let turned = match (wheel.ticks_x, wheel.ticks) {
            (None, None) => [wheel.dx, wheel.dy].map(|it| f64::from(it / LINE)),
            (x, y) => [x, y].map(|it| notches(f64::from(it.unwrap_or_default()))),
        };
        self.tell_game(Event::Wheel(turned));
        self.screen.is_some()
    }
}

impl Screen {
    /// Another game shows itself here, which hasn't heard anything yet.
    pub fn begin(&mut self) {
        (self.pointer, self.has_focus) = (Pointer::default(), false);
    }

    fn pointer_mode(&self) -> PointerMode {
        let is_hidden = self.is_over && self.pointer == Pointer::Hidden;
        if is_hidden { PointerMode::hidden() } else { PointerMode::FREE }
    }
}
