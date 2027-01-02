//! What a running game shares: everything that its modules read and change.
//!
//! Modules only have a shared reference to it, so each part is in a cell. A part is
//! never borrowed across a call into the program, which may use any of them itself.

use crate::canvas::Canvas;
use crate::folders::Known;
use crate::gamepad::Pads;
use crate::input::Input;
use crate::paint::Painter;
use crate::panel::Panels;
use crate::shader::Program;
use crate::sound::Sound;
use crate::sprite::Loaded;
use crate::text::{Font, Letters, SILVER_SIZE};
use crate::{particles, tilemap};
use ghost_lang::host::Kept;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::{Rc, Weak};

/// The version of Lumen.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How large a window is before a game says anything.
pub const SIZE: [i32; 2] = [800, 600];

/// A window, or whatever stands in for one. Without one there is nothing to do.
pub trait Stage {
    /// Changes the title.
    fn set_title(&self, _title: &str) {}
    /// Asks for another size.
    fn set_size(&self, _width: i32, _height: i32) {}
    /// Fills the whole display, or stops doing that.
    fn set_fullscreen(&self, _enabled: bool) {}
    /// Whether the player can change the size.
    fn set_resizable(&self, _enabled: bool) {}
    /// Whether it has a border and a title.
    fn set_bordered(&self, _enabled: bool) {}
    /// Changes its icon.
    fn set_icon(&self, _width: u32, _height: u32, _pixels: &[u8]) {}
    /// Moves it.
    fn set_position(&self, _x: i32, _y: i32) {}
    /// Moves it to the middle of its display.
    fn center(&self) {}
    /// Makes it as large as it can be.
    fn maximize(&self) {}
    /// Puts it away.
    fn minimize(&self) {}
    /// Undoes either of those.
    fn restore(&self) {}
    /// The size of its display.
    fn desktop(&self) -> [i32; 2] {
        SIZE
    }
    /// Shows the cursor or hides it.
    fn show_cursor(&self, _shown: bool) {}
    /// Shows a hand instead of an arrow, over what can be pressed.
    fn set_hand(&self, _is_hand: bool) {}
    /// Whether the player's system is set to light colours.
    fn is_light(&self) -> bool {
        false
    }
    /// Moves the cursor.
    fn move_cursor(&self, _x: f64, _y: f64) {}
    /// Keeps the cursor inside, where the system can do that, or holds it where it is, so
    /// that only how far the mouse moves counts.
    fn hold_cursor(&self, _inside: bool, _still: bool) {}
    /// Whether the player is about to type, which a screen keyboard has to know.
    fn set_typing(&self, _enabled: bool) {}
}

/// No window at all.
pub struct Nowhere;

impl Stage for Nowhere {}

/// The passing of time, in seconds.
#[derive(Debug, Default)]
pub struct Clock {
    /// What the last frame took.
    pub delta: Cell<f64>,
    /// The same, evened out over many frames.
    pub average: Cell<f64>,
    /// How long the game has run.
    pub elapsed: Cell<f64>,
    /// How many frames there were.
    pub frame: Cell<i64>,
    /// How many there are in a second.
    pub fps: Cell<i64>,
    /// How many there should be, or 0 for as many as possible.
    pub target_fps: Cell<i64>,
}

impl Clock {
    fn reset(&self) {
        let Clock { delta, average, elapsed, frame, fps, target_fps } = self;
        [delta, average, elapsed].iter().for_each(|time| time.set(0.0));
        [frame, fps].iter().for_each(|count| count.set(0));
        target_fps.set(60);
    }
}

/// What the window is like, as far as it is known here.
#[derive(Debug)]
pub struct WindowState {
    /// What its title is.
    pub title: RefCell<String>,
    /// Whether it fills the display.
    pub is_fullscreen: Cell<bool>,
    /// Whether the player is using it.
    pub is_focused: Cell<bool>,
    /// Whether the cursor may not leave it.
    pub is_grabbed: Cell<bool>,
    /// Whether the cursor is held still.
    pub is_relative: Cell<bool>,
}

/// The engine that a game runs in.
pub struct Engine {
    /// The folder of the game.
    pub folder: PathBuf,
    /// What was found in it by a name.
    pub known: RefCell<Known>,
    /// What updates and draws the scenes of a game, once it asks for them.
    pub scenes: RefCell<Option<[Kept; 2]>>,
    /// What it draws with.
    pub canvas: RefCell<Canvas>,
    /// The sprites that were loaded, by the paths of their files.
    pub sprites: RefCell<HashMap<PathBuf, Rc<Loaded>>>,
    /// The maps, in the same way.
    pub maps: RefCell<HashMap<PathBuf, Rc<tilemap::Loaded>>>,
    /// The files of particles, in the same way.
    pub particles: RefCell<HashMap<PathBuf, Rc<particles::Loaded>>>,
    /// The shaders that are in use, by the paths of their files.
    pub shaders: RefCell<Vec<(PathBuf, Weak<RefCell<Program>>)>>,
    /// The fonts from files that are in use.
    pub fonts: RefCell<Vec<(PathBuf, Weak<RefCell<Letters>>)>>,
    /// The font that `canvas.print()` writes with.
    pub font: RefCell<Rc<Font>>,
    /// The one that is there from the start.
    pub first_font: Rc<Font>,
    /// The keyboard and the mouse.
    pub input: RefCell<Input>,
    /// The gamepads.
    pub pads: RefCell<Pads>,
    /// What it sounds like.
    pub sound: Sound,
    /// The time.
    pub clock: Clock,
    /// The window.
    pub stage: Box<dyn Stage>,
    /// What the window is like.
    pub window: WindowState,
    /// The name of the folder that it saves in.
    pub identity: RefCell<String>,
    /// What it shows in the editor.
    pub panels: Panels,
    /// Whether it goes on.
    pub is_running: Cell<bool>,
}

impl Engine {
    /// An engine for a game in a folder.
    pub fn new(
        folder: PathBuf,
        painter: Box<dyn Painter>,
        stage: Box<dyn Stage>,
        pads: Pads,
        sound: Sound,
        size: [i32; 2],
    ) -> Rc<Engine> {
        let canvas = Canvas::new(painter, size[0], size[1]);
        let first_font = Rc::new(Font::silver(SILVER_SIZE, canvas.bin()));
        let folder = std::path::absolute(&folder).unwrap_or(folder);
        let clock = Clock::default();
        clock.reset();
        Rc::new(Engine {
            folder,
            known: RefCell::default(),
            scenes: RefCell::default(),
            canvas: RefCell::new(canvas),
            sprites: RefCell::default(),
            maps: RefCell::default(),
            particles: RefCell::default(),
            shaders: RefCell::default(),
            fonts: RefCell::default(),
            font: RefCell::new(first_font.clone()),
            first_font,
            // As on every system with a keyboard, a game hears of what is typed from the
            // start.
            input: RefCell::new(Input { is_typing: true, ..Input::default() }),
            pads: RefCell::new(pads),
            sound,
            clock,
            stage,
            window: WindowState {
                title: RefCell::new("Lumen".to_owned()),
                is_fullscreen: Cell::new(false),
                is_focused: Cell::new(true),
                is_grabbed: Cell::new(false),
                is_relative: Cell::new(false),
            },
            identity: RefCell::new("lumen".to_owned()),
            panels: Panels::default(),
            is_running: Cell::new(true),
        })
    }

    /// Goes back to how a game finds it, for one that starts again in the same window.
    /// Nothing of the old one may be left that uses it.
    pub fn reset(&self) {
        // Every part is named, so that a new one is not forgotten here.
        let Engine {
            folder: _,
            known,
            scenes,
            canvas,
            sprites,
            maps,
            particles,
            shaders,
            fonts,
            font,
            first_font,
            input,
            pads: _,
            sound,
            clock,
            stage,
            window,
            identity,
            panels,
            is_running,
        } = self;
        known.borrow_mut().clear();
        *scenes.borrow_mut() = None;
        canvas.borrow_mut().reset(SIZE);
        sprites.borrow_mut().clear();
        maps.borrow_mut().clear();
        particles.borrow_mut().clear();
        shaders.borrow_mut().clear();
        fonts.borrow_mut().clear();
        *font.borrow_mut() = first_font.clone();
        let mouse = input.borrow().mouse;
        *input.borrow_mut() = Input { is_typing: true, mouse, ..Input::default() };
        sound.reset();
        clock.reset();

        let WindowState { title, is_fullscreen, is_focused: _, is_grabbed, is_relative } = window;
        "Lumen".clone_into(&mut title.borrow_mut());
        [is_fullscreen, is_grabbed, is_relative].iter().for_each(|is| is.set(false));
        stage.set_title("Lumen");
        stage.set_resizable(false);
        stage.set_bordered(true);
        stage.show_cursor(true);
        stage.set_hand(false);
        stage.hold_cursor(false, false);
        stage.set_typing(true);

        "lumen".clone_into(&mut identity.borrow_mut());
        panels.all.borrow_mut().clear();
        is_running.set(true);
    }

    /// Where the mouse is in the game's space.
    pub fn mouse(&self) -> (f64, f64) {
        let [x, y] = self.input.borrow().mouse;
        self.canvas.borrow().view.to_game(x, y)
    }
}
