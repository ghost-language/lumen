//! The window that a game runs in, through Rune.

use crate::engine::{Engine, Nowhere, SIZE, Stage};
use crate::game::{Event, Game};
use crate::gamepad::Pads;
use crate::input::{Button, notches};
use crate::keys;
use crate::live::link::{self, Pointer};
use crate::live::screen::{Picture, Screen};
use crate::paint::Painter;
use crate::paint::gpu::Gpu;
use crate::paint::software::Software;
use crate::sound::Sound;
use crate::steps;
use crate::terminal::warn;
#[cfg(target_os = "macos")]
use rune_objc::app_kit::NSCursor;
use rune_window::application::ApplicationHandler;
use rune_window::cursor::CursorIcon;
use rune_window::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use rune_window::error::ExternalError;
use rune_window::event::{
    DeviceEvent, DeviceId, ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent,
};
use rune_window::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use rune_window::icon::Icon;
use rune_window::keyboard::PhysicalKey;
use rune_window::platform::macos::WindowAttributesExtMacOS;
use rune_window::window::{CursorGrabMode, Fullscreen, Theme, Window, WindowAttributes, WindowId};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Once};
use std::time::{Duration, Instant};

/// How quickly one click has to follow another to belong to it, and how near.
const CLICK_TIME: Duration = Duration::from_millis(500);
const CLICK_DISTANCE: f64 = 4.0;
/// What is between two frames of a game in the editor that wants as many as there can be.
const LEAST_WAIT: Duration = Duration::from_millis(2);

/// Runs the game that starts with a file, and answers what the process ends with. If it
/// `watches`, or an editor plays it, it goes over to files that are saved while it runs.
pub fn run(main: &Path, watches: bool) -> Result<i32, String> {
    let watches = watches || std::env::var_os(link::ADDRESS).is_some();
    let folder = match main.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder.to_owned(),
        _ => PathBuf::from("."),
    };
    let headless = std::env::var("LUMEN_HEADLESS").ok().filter(|how| !["", "0"].contains(&&**how));
    if let Ok(word) = std::env::var(steps::STEPS) {
        return steps::run(main, folder, word, headless.as_deref().is_some_and(|how| how != "gpu"));
    }
    if Screen::is_wanted() {
        return run_in_editor(main, folder, headless.is_some());
    }
    if let Some(how) = headless {
        return run_headless(main, folder, how == "gpu", watches);
    }
    let events = EventLoop::new().map_err(|why| format!("can't open a window: {why}"))?;
    let main = main.to_owned();
    let mut player = Player { main, folder, watches, open: None, status: 0, trouble: None };
    events.run_app(&mut player).map_err(|why| why.to_string())?;
    match player.trouble {
        Some(why) => Err(why),
        None => Ok(player.status),
    }
}

fn run_headless(
    main: &Path,
    folder: PathBuf,
    uses_gpu: bool,
    watches: bool,
) -> Result<i32, String> {
    let [width, height] = SIZE.map(|side| side as u32);
    let painter: Box<dyn Painter> = if uses_gpu {
        Box::new(Gpu::new(None, width, height).map_err(|why| format!("can't use the GPU: {why}"))?)
    } else {
        Box::new(Software::new(width, height))
    };
    // A gamepad that happens to be there should not play.
    let engine =
        Engine::new(folder, painter, Box::new(Nowhere), Pads::none(), Sound::new(true), SIZE);
    let mut game = Game::new(engine, false);
    if watches {
        game.watch();
    }
    game.start(main);
    Ok(game.run_headless())
}

/// Runs a game that the editor shows, instead of a window. In a test it `is_bare`, without the
/// GPU, gamepads and sound.
fn run_in_editor(main: &Path, folder: PathBuf, is_bare: bool) -> Result<i32, String> {
    let [width, height] = SIZE.map(|side| side as u32);
    let software = || Box::new(Software::new(width, height));
    let (painter, pads): (Box<dyn Painter>, _) = if is_bare {
        (software(), Pads::none())
    } else {
        let painter: Box<dyn Painter> = match Gpu::new(None, width, height) {
            Ok(gpu) => Box::new(gpu),
            Err(why) => {
                warn(format!("the GPU can't be used, so the game runs without shaders: {why}"));
                software()
            }
        };
        let (pads, trouble) = Pads::new();
        if let Some(why) = trouble {
            warn(format!("gamepads can't be used: {why}"));
        }
        (painter, pads)
    };
    let stage = Seen::default();
    let sound = Sound::new(is_bare);
    let engine = Engine::new(folder, painter, Box::new(stage.clone()), pads, sound, SIZE);
    let mut game = Game::new(engine.clone(), true);
    game.watch();
    let screen = Screen::find().map_err(|why| format!("can't find the editor: {why}"))?;
    game.start(main);
    let mut told = Pointer::default();
    while !game.is_over() {
        let size = engine.canvas.borrow().view.window.map(|side| side as u32);
        game.frame(size);
        let pixels = engine.canvas.borrow_mut().pixels()?;
        // Nobody could close a game whose editor is gone.
        if !screen.show(Picture { size, pixels }) {
            break;
        }
        if stage.pointer() != told {
            told = stage.pointer();
            game.tell_pointer(told);
        }
        let next = game.next_frame().unwrap_or_else(|| Instant::now() + LEAST_WAIT);
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    Ok(game.status())
}

/// What stands in for the window of a game that is seen in the editor. It is as large as the
/// game says, and the editor makes it fit.
#[derive(Clone, Default)]
struct Seen(Rc<Look>);

#[derive(Default)]
struct Look {
    is_hidden: Cell<bool>,
    is_hand: Cell<bool>,
    is_held: Cell<bool>,
}

impl Seen {
    fn pointer(&self) -> Pointer {
        match &*self.0 {
            it if it.is_held.get() => Pointer::Held,
            it if it.is_hidden.get() => Pointer::Hidden,
            it if it.is_hand.get() => Pointer::Hand,
            _ => Pointer::Arrow,
        }
    }
}

impl Stage for Seen {
    fn desktop(&self) -> [i32; 2] {
        [1920, 1080]
    }

    fn show_cursor(&self, shown: bool) {
        self.0.is_hidden.set(!shown);
    }

    fn set_hand(&self, is_hand: bool) {
        self.0.is_hand.set(is_hand);
    }

    fn hold_cursor(&self, _: bool, still: bool) {
        self.0.is_held.set(still);
    }
}

/// The window, as a game sees it.
struct Frame(Arc<Window>, Rc<Hiding>);

/// When to hide the cursor on a Mac. A window there only gives it a picture that can't be seen,
/// and macOS brings its own back now and then, as when the menu bar comes out. So the cursor
/// itself is hidden, but only while it is over the window and the window has the keys: anywhere
/// else, somebody needs it.
#[derive(Default)]
struct Hiding {
    is_wanted: Cell<bool>,
    is_inside: Cell<bool>,
    is_focused: Cell<bool>,
    is_hidden: Cell<bool>,
}

impl Hiding {
    /// Whether the cursor has to be hidden now, or shown, if that is not how it is already. macOS
    /// counts how often it is hidden, so it may only hear of changes.
    fn change(&self) -> Option<bool> {
        let hides = self.is_wanted.get() && self.is_inside.get() && self.is_focused.get();
        (self.is_hidden.replace(hides) != hides).then_some(hides)
    }

    /// Notes something that it depends on, and follows it.
    fn note(&self, what: &Cell<bool>, is: bool) {
        what.set(is);
        if let Some(hides) = self.change() {
            hide_cursor(hides);
        }
    }
}

#[cfg(target_os = "macos")]
fn hide_cursor(hides: bool) {
    if hides { NSCursor::hide() } else { NSCursor::unhide() }
}

/// The window does all of it elsewhere.
#[cfg(not(target_os = "macos"))]
fn hide_cursor(_: bool) {}

impl Stage for Frame {
    fn set_title(&self, title: &str) {
        self.0.set_title(title);
    }

    fn set_size(&self, width: i32, height: i32) {
        // If it is granted at once, no event says so, but the game has it already.
        _ = self.0.request_inner_size(LogicalSize::new(f64::from(width), f64::from(height)));
    }

    fn set_fullscreen(&self, enabled: bool) {
        self.0.set_fullscreen(enabled.then_some(Fullscreen::Borderless(None)));
    }

    fn set_resizable(&self, enabled: bool) {
        self.0.set_resizable(enabled);
    }

    fn set_bordered(&self, enabled: bool) {
        self.0.set_decorations(enabled);
    }

    fn set_icon(&self, width: u32, height: u32, pixels: &[u8]) {
        match Icon::from_rgba(pixels.to_vec(), width, height) {
            Ok(icon) => self.0.set_window_icon(Some(icon)),
            Err(why) => warn(format!("can't use that image as an icon: {why}")),
        }
    }

    fn set_position(&self, x: i32, y: i32) {
        self.0.set_outer_position(LogicalPosition::new(f64::from(x), f64::from(y)));
    }

    fn center(&self) {
        let Some(monitor) = self.0.current_monitor().or_else(|| self.0.primary_monitor()) else {
            return;
        };
        let (all, from, own) = (monitor.size(), monitor.position(), self.0.outer_size());
        let middle = |from: i32, all: u32, own: u32| from + (all as i32 - own as i32) / 2;
        let (x, y) = (middle(from.x, all.width, own.width), middle(from.y, all.height, own.height));
        self.0.set_outer_position(PhysicalPosition::new(x, y));
    }

    fn maximize(&self) {
        self.0.set_maximized(true);
    }

    fn minimize(&self) {
        self.0.set_minimized(true);
    }

    fn restore(&self) {
        self.0.set_minimized(false);
        self.0.set_maximized(false);
    }

    fn desktop(&self) -> [i32; 2] {
        let Some(monitor) = self.0.current_monitor().or_else(|| self.0.primary_monitor()) else {
            return SIZE;
        };
        let size = monitor.size().to_logical::<f64>(monitor.scale_factor());
        [size.width.round() as i32, size.height.round() as i32]
    }

    fn show_cursor(&self, shown: bool) {
        self.0.set_cursor_visible(shown);
        self.1.note(&self.1.is_wanted, !shown);
    }

    fn set_hand(&self, is_hand: bool) {
        self.0.set_cursor_icon(if is_hand { CursorIcon::Pointer } else { CursorIcon::Default });
    }

    fn is_light(&self) -> bool {
        self.0.theme() == Some(Theme::Light)
    }

    fn move_cursor(&self, x: f64, y: f64) {
        // Not every system lets a program do that.
        _ = self.0.set_cursor_position(LogicalPosition::new(x, y));
    }

    fn hold_cursor(&self, inside: bool, still: bool) {
        /// Once is enough, as a game can ask for it in every frame.
        static TOLD: Once = Once::new();
        if let Err(why) = hold(inside, still, |mode| self.0.set_cursor_grab(mode)) {
            TOLD.call_once(|| warn(format!("can't hold the cursor: {why}")));
        }
    }

    fn set_typing(&self, enabled: bool) {
        self.0.set_ime_allowed(enabled);
    }
}

/// Holds the cursor with what `grab` can do.
fn hold(
    inside: bool,
    still: bool,
    grab: impl Fn(CursorGrabMode) -> Result<(), ExternalError>,
) -> Result<(), ExternalError> {
    if still {
        return grab(CursorGrabMode::Locked).or_else(|_| grab(CursorGrabMode::Confined));
    }
    if !inside {
        return grab(CursorGrabMode::None);
    }
    grab(CursorGrabMode::Confined).or_else(|why| {
        // It may have been held still until now. A cursor that gets out is better than one that
        // doesn't move, with which nothing can be pointed at.
        grab(CursorGrabMode::None)?;
        // Not every system can do that, and a Mac is one that can't.
        if matches!(why, ExternalError::NotSupported(_)) { Ok(()) } else { Err(why) }
    })
}

/// What Rune tells of everything that happens.
struct Player {
    main: PathBuf,
    folder: PathBuf,
    watches: bool,
    open: Option<Open>,
    status: i32,
    trouble: Option<String>,
}

/// A game in its window.
struct Open {
    window: Arc<Window>,
    game: Game,
    engine: std::rc::Rc<Engine>,
    /// How large the window was last, in the units that a game uses.
    size: [i32; 2],
    mouse: Option<[f64; 2]>,
    hiding: Rc<Hiding>,
    /// The last click: with what, when, where, and how many there were.
    click: Option<(Button, Instant, [f64; 2], u32)>,
    next: Option<Instant>,
}

impl Open {
    fn new(
        events: &ActiveEventLoop,
        main: &Path,
        folder: PathBuf,
        watches: bool,
    ) -> Result<Open, String> {
        let size = LogicalSize::new(f64::from(SIZE[0]), f64::from(SIZE[1]));
        // As every window until a game asks for another kind.
        // On the full screen of a Mac, the menu bar and the Dock would come out over a game whenever the
        // mouse is at an edge, where many games scroll.
        let attributes = WindowAttributes::new()
            .with_title("Lumen")
            .with_inner_size(size)
            .with_resizable(false)
            .with_borderless_game(true);
        let window = events
            .create_window(attributes)
            .map_err(|why| format!("can't open a window: {why}"))?;
        let window = Arc::new(window);
        // The picture has the size that the game counts in, not that of the display's pixels.
        let [width, height] = SIZE.map(|side| side as u32);
        let painter = Gpu::new(Some(window.clone()), width, height);
        let painter = painter.map_err(|why| format!("can't use the GPU: {why}"))?;
        let (pads, trouble) = Pads::new();
        if let Some(why) = trouble {
            warn(format!("gamepads can't be used: {why}"));
        }
        let hiding = Rc::new(Hiding::default());
        let engine = Engine::new(
            folder,
            Box::new(painter),
            Box::new(Frame(window.clone(), hiding.clone())),
            pads,
            Sound::new(false),
            SIZE,
        );
        let mut game = Game::new(engine.clone(), true);
        if watches {
            game.watch();
        }
        game.start(main);
        Ok(Open { window, game, engine, size: SIZE, mouse: None, hiding, click: None, next: None })
    }

    /// Tells the game of a size that it did not ask for itself.
    fn follow_size(&mut self) {
        let pixels = self.window.inner_size();
        if pixels.width == 0 || pixels.height == 0 {
            // It was put away.
            return;
        }
        let size = pixels.to_logical::<f64>(self.window.scale_factor());
        let size = [size.width.round().max(1.0) as i32, size.height.round().max(1.0) as i32];
        if self.game.has_restarted() {
            self.size = self.engine.canvas.borrow().view.window;
        }
        if size != self.size {
            self.size = size;
            self.game.handle(Event::Resized(size));
        }
    }

    fn type_text(&mut self, text: &str) {
        let text: String = text.chars().filter(|character| !character.is_control()).collect();
        if !text.is_empty() && self.engine.input.borrow().is_typing {
            self.game.handle(Event::Typed(text));
        }
    }

    fn handle_key(&mut self, key: KeyEvent) {
        let is_down = key.state == ElementState::Pressed;
        if let PhysicalKey::Code(code) = key.physical_key
            && let Some(name) = keys::name(code)
        {
            self.game.handle(Event::Key { name, is_down, is_repeat: key.repeat });
        }
        if is_down && let Some(text) = key.text {
            self.type_text(&text);
        }
    }

    fn handle_button(&mut self, button: MouseButton, is_down: bool) {
        let button = match button {
            MouseButton::Left => Button::Left,
            MouseButton::Right => Button::Right,
            MouseButton::Middle => Button::Middle,
            MouseButton::Back => Button::Back,
            MouseButton::Forward => Button::Forward,
            MouseButton::Other(_) => return,
        };
        let place = self.engine.input.borrow().mouse;
        let mut clicks = 1;
        if is_down {
            if let Some((last, time, at, count)) = self.click
                && last == button
                && time.elapsed() < CLICK_TIME
                && (at[0] - place[0]).hypot(at[1] - place[1]) < CLICK_DISTANCE
            {
                clicks = count + 1;
            }
            self.click = Some((button, Instant::now(), place, clicks));
        }
        self.game.handle(Event::Button { button, is_down, clicks });
    }

    fn handle(&mut self, event: WindowEvent) {
        let scale = self.window.scale_factor();
        match event {
            WindowEvent::CloseRequested => self.game.handle(Event::Close),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.follow_size(),
            WindowEvent::Focused(is_focused) => {
                self.hiding.note(&self.hiding.is_focused, is_focused);
                self.game.handle(Event::Focused(is_focused));
            }
            WindowEvent::CursorEntered { .. } => self.hiding.note(&self.hiding.is_inside, true),
            WindowEvent::CursorLeft { .. } => self.hiding.note(&self.hiding.is_inside, false),
            // What was down before the window had the keyboard is not for the game.
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } => self.handle_key(event),
            WindowEvent::Ime(Ime::Commit(text)) => self.type_text(&text),
            WindowEvent::CursorMoved { position, .. } => {
                // It is also heard of outside, while a button is held.
                let size = self.window.inner_size();
                let is_inside = (0.0..f64::from(size.width)).contains(&position.x)
                    && (0.0..f64::from(size.height)).contains(&position.y);
                self.hiding.note(&self.hiding.is_inside, is_inside);
                let position = position.to_logical::<f64>(scale);
                let to = [position.x, position.y];
                let from = self.mouse.replace(to).unwrap_or(to);
                if !self.engine.window.is_relative.get() || self.game.has_report() {
                    self.game.handle(Event::Moved {
                        to: Some(to),
                        by: [to[0] - from[0], to[1] - from[1]],
                    });
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                self.handle_button(button, state == ElementState::Pressed);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let turned = match delta {
                    MouseScrollDelta::LineDelta(x, y) => [x, y].map(|it| notches(f64::from(it))),
                    // A touchpad counts in pixels, of which a line has about this many.
                    MouseScrollDelta::PixelDelta(by) => [by.x / scale / 20.0, by.y / scale / 20.0],
                };
                self.game.handle(Event::Wheel(turned));
            }
            _ => {}
        }
    }
}

impl ApplicationHandler for Player {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.open.is_some() {
            return;
        }
        match Open::new(events, &self.main, self.folder.clone(), self.watches) {
            Ok(open) => self.open = Some(open),
            Err(why) => {
                self.trouble = Some(why);
                events.exit();
            }
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let Some(open) = &mut self.open {
            open.handle(event);
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let Some(open) = &mut self.open
            && let DeviceEvent::MouseMotion { delta: (x, y) } = event
            && open.engine.window.is_relative.get()
            && open.engine.window.is_focused.get()
        {
            open.game.handle(Event::Moved { to: None, by: [x, y] });
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let Some(open) = &mut self.open else { return };
        if !open.game.is_over() && open.next.is_none_or(|next| Instant::now() >= next) {
            open.follow_size();
            let pixels = open.window.inner_size();
            open.window.pre_present_notify();
            open.game.frame([pixels.width.max(1), pixels.height.max(1)]);
            open.next = open.game.next_frame();
        }
        if open.game.is_over() {
            self.status = open.game.status();
            events.exit();
            return;
        }
        events.set_control_flow(open.next.map_or(ControlFlow::Poll, ControlFlow::WaitUntil));
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        // Everything that draws in the window goes before the window does.
        self.open = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune_window::error::NotSupportedError;

    /// A system that can only do some of it, and how it holds the cursor.
    struct System {
        can: &'static [CursorGrabMode],
        now: Cell<CursorGrabMode>,
        why: fn() -> ExternalError,
    }

    impl System {
        fn new(can: &'static [CursorGrabMode]) -> System {
            let why = || ExternalError::NotSupported(NotSupportedError::new());
            System { can, now: Cell::new(CursorGrabMode::None), why }
        }

        fn hold(&self, inside: bool, still: bool) -> Result<CursorGrabMode, ExternalError> {
            hold(inside, still, |mode| {
                if mode != CursorGrabMode::None && !self.can.contains(&mode) {
                    return Err((self.why)());
                }
                self.now.set(mode);
                Ok(())
            })?;
            Ok(self.now.get())
        }
    }

    #[test]
    fn a_cursor_that_cant_be_kept_inside_still_moves() {
        let mac = System::new(&[CursorGrabMode::Locked]);
        assert_eq!(mac.hold(true, false).unwrap(), CursorGrabMode::None);
        assert_eq!(mac.hold(true, true).unwrap(), CursorGrabMode::Locked);
        assert_eq!(mac.hold(true, false).unwrap(), CursorGrabMode::None);
    }

    #[test]
    fn a_cursor_is_held_as_the_game_asks() {
        let system = System::new(&[CursorGrabMode::Confined, CursorGrabMode::Locked]);
        assert_eq!(system.hold(true, false).unwrap(), CursorGrabMode::Confined);
        assert_eq!(system.hold(false, true).unwrap(), CursorGrabMode::Locked);
        assert_eq!(system.hold(false, false).unwrap(), CursorGrabMode::None);
    }

    #[test]
    fn a_failure_to_keep_the_cursor_inside_is_told() {
        let system = System { why: || ExternalError::Ignored, ..System::new(&[]) };
        assert!(system.hold(true, false).is_err());
        assert_eq!(system.now.get(), CursorGrabMode::None);
    }

    #[test]
    fn the_cursor_is_hidden_only_over_a_window_with_the_keys() {
        let hiding = Hiding::default();
        hiding.is_wanted.set(true);
        assert_eq!(hiding.change(), None);
        hiding.is_focused.set(true);
        assert_eq!(hiding.change(), None);
        hiding.is_inside.set(true);
        assert_eq!(hiding.change(), Some(true));

        // Each of the three brings it back.
        for what in [&hiding.is_wanted, &hiding.is_focused, &hiding.is_inside] {
            what.set(false);
            assert_eq!(hiding.change(), Some(false));
            what.set(true);
            assert_eq!(hiding.change(), Some(true));
        }
    }

    #[test]
    fn only_changes_are_told() {
        let hiding = Hiding::default();
        [&hiding.is_wanted, &hiding.is_focused, &hiding.is_inside]
            .iter()
            .for_each(|it| it.set(true));
        assert_eq!(hiding.change(), Some(true));
        assert_eq!(hiding.change(), None);
        hiding.is_inside.set(false);
        assert_eq!(hiding.change(), Some(false));
        hiding.is_focused.set(false);
        assert_eq!(hiding.change(), None);
    }
}
