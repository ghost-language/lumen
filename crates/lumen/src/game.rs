//! A game that is running: its program, and what calls it.

use crate::engine::{Engine, SIZE};
use crate::gamepad::Change;
use crate::input::Button;
use crate::live::Live;
use crate::modules;
use crate::report::{Reports, Verdict};
use crate::terminal::warn;
use ghost_lang::Interpreter;
use ghost_lang::color::Profile;
use ghost_lang::fault::{Fault, Frame, Kind};
use ghost_lang::host::Value;
use ghost_lang::render::Look;
use std::io::{IsTerminal, stderr, stdout};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// The longest that a frame may seem to have taken. A game that stood still would
/// otherwise move everything through the next wall.
const MOST_DELTA: f64 = 0.25;

/// How long Ghost may use the wait for the next frame to free memory.
const TIDYING: Duration = Duration::from_millis(2);

/// Something that happened to the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// It should close.
    Close,
    /// A key went down or up.
    Key {
        /// The key.
        name: &'static str,
        /// Whether it went down.
        is_down: bool,
        /// Whether it was down already, and the system repeats it.
        is_repeat: bool,
    },
    /// Something was typed.
    Typed(String),
    /// A button of the mouse went down or up.
    Button {
        /// The button.
        button: Button,
        /// Whether it went down.
        is_down: bool,
        /// How often it did so quickly.
        clicks: u32,
    },
    /// The mouse moved.
    Moved {
        /// To where in the window, if it is not held still.
        to: Option<[f64; 2]>,
        /// How far.
        by: [f64; 2],
    },
    /// Its wheel turned, across and up.
    Wheel([f64; 2]),
    /// The window has another size.
    Resized([i32; 2]),
    /// The player uses it now, or something else.
    Focused(bool),
}

/// A game and the engine it runs in.
pub struct Game {
    pub(crate) ghost: Interpreter,
    pub(crate) engine: Rc<Engine>,
    pub(crate) reports: Reports,
    last: Instant,
    /// When the current frame should have begun.
    due: Instant,
    /// When the frames began that are counted now, and how many there were.
    counted: (Instant, i64),
    /// Whether there is a window for a report to be read in.
    has_window: bool,
    status: Option<i32>,
    /// The file that it starts with.
    main: PathBuf,
    /// Whether it began again since somebody asked.
    has_restarted: bool,
    /// Whether the file waits for something before it gets to `load()`.
    is_loading: bool,
    /// What changes it while it runs, if anything does.
    pub(crate) live: Option<Live>,
}

impl Game {
    /// Gives an engine a program, which [`Game::start`] runs.
    pub fn new(engine: Rc<Engine>, has_window: bool) -> Game {
        let ghost = interpreter(&engine, has_window);
        let now = Instant::now();
        Game {
            ghost,
            engine,
            reports: Reports::default(),
            last: now,
            due: now,
            counted: (now, 0),
            has_window,
            status: None,
            main: PathBuf::new(),
            has_restarted: false,
            is_loading: false,
            live: None,
        }
    }

    /// Runs the file of a game, and then its `load()`.
    pub fn start(&mut self, main: &Path) {
        self.run(main);
        self.tell_beginning();
    }

    fn run(&mut self, main: &Path) {
        main.clone_into(&mut self.main);
        let name = main.file_name().unwrap_or_default().to_string_lossy();
        let done = match std::fs::read_to_string(main) {
            Ok(text) => self.ghost.begin(&name, &text),
            Err(why) => Err(vec![Fault::new(
                Kind::System,
                format!("can't read `{}`: {why}", main.display()),
            )]),
        };
        if let Err(faults) = done {
            self.raise(&faults, "", false);
        }
        self.follow_exit();
        self.is_loading = !self.ghost.declares("load");
        if !self.is_loading {
            self.callback("load", &[]);
        }
        self.last = Instant::now();
    }

    /// Lets everything go on that waits for a time or an answer, such as `fetch()`.
    fn follow_waits(&mut self, delta: f64) {
        match self.ghost.turn(Duration::from_secs_f64(delta.max(0.0))) {
            Ok(has_more) => {
                if self.is_loading && self.ghost.declares("load") {
                    self.is_loading = false;
                    self.callback("load", &[]);
                }
                // Then there is none, and one that is written while the game runs is for next time.
                self.is_loading &= has_more;
            }
            Err(faults) => self.raise(&faults, "", true),
        }
        self.follow_exit();
    }

    /// Reads the game again and starts it from the beginning, in the same window.
    pub fn restart(&mut self) {
        let engine = self.engine.clone();
        let old_size = engine.canvas.borrow().view.window;
        let was_fullscreen = engine.window.is_fullscreen.get();
        self.reports.reset();
        // What the old program held goes first, while everything it uses is still there.
        self.ghost = Interpreter::new(stdout());
        engine.reset();
        self.ghost = interpreter(&engine, self.has_window);
        self.status = None;
        self.has_restarted = true;
        let main = self.main.clone();
        self.start(&main);

        // The window only changes if the game didn't ask for what it has already.
        if was_fullscreen && !engine.window.is_fullscreen.get() {
            engine.stage.set_fullscreen(false);
        }
        if old_size != SIZE && engine.canvas.borrow().view.window == SIZE {
            engine.stage.set_size(SIZE[0], SIZE[1]);
        }
    }

    /// Whether it began again since this was last asked. Its window may then have another
    /// size than it was told.
    pub fn has_restarted(&mut self) -> bool {
        std::mem::take(&mut self.has_restarted)
    }

    /// Whether it is time to close the window.
    pub fn is_over(&self) -> bool {
        !self.engine.is_running.get()
    }

    /// What the process ends with.
    pub fn status(&mut self) -> i32 {
        self.reports.flush();
        // A report that is still there was never dealt with.
        let has_failed = self.reports.has_failed || self.reports.shown.is_some();
        self.status.unwrap_or(i32::from(has_failed))
    }

    pub(crate) fn raise(&mut self, faults: &[Fault], place: &str, can_resume: bool) {
        self.reports.raise(&self.engine, &self.ghost, faults, place, can_resume);
        if self.reports.shown.is_some() {
            self.show_cursor(true);
        }
        if !self.has_window && self.reports.shown.is_some() {
            // Nobody can read it there or press a key.
            self.engine.is_running.set(false);
        }
    }

    /// A program can end itself, with a status or without.
    pub(crate) fn follow_exit(&mut self) {
        if let Some(status) = self.ghost.exit_status() {
            self.status = Some(status);
            self.engine.is_running.set(false);
        }
    }

    /// Calls a function of the game, if it has one by that name.
    pub(crate) fn callback(&mut self, name: &str, given: &[Value]) -> Value {
        if self.reports.shown.is_some() || self.is_over() || !self.ghost.declares(name) {
            return Value::Null;
        }
        let answer = self.ghost.call(name, given);
        self.follow_exit();
        answer.unwrap_or_else(|mut fault| {
            fault.trace.push(Frame::new(Some(format!("{name}()")), None));
            self.raise(&[*fault], &format!("{name}()"), name != "load");
            Value::Null
        })
    }

    /// Updates or draws the scenes of a game that has any.
    fn run_scenes(&mut self, which: usize, name: &str, given: &[Value]) {
        let scenes = self.engine.scenes.borrow();
        let Some(run) = scenes.as_ref().map(|both| both[which].clone()) else { return };
        drop(scenes);
        if self.reports.shown.is_some() || self.is_over() {
            return;
        }
        let answer = self.ghost.call_kept(&run, given);
        self.follow_exit();
        if let Err(fault) = answer {
            self.raise(&[*fault], name, true);
        }
    }

    /// Tells the game of something that happened.
    pub fn handle(&mut self, event: Event) {
        let engine = self.engine.clone();
        match event {
            Event::Close => {
                // While a report is there, nothing can object.
                if self.callback("quit", &[]) != Value::Bool(true) {
                    engine.is_running.set(false);
                }
            }
            Event::Key { name, is_down, is_repeat } => {
                engine.input.borrow_mut().keys.set(name, is_down);
                if self.reports.shown.is_some() {
                    if is_down {
                        // Not held any longer: the answer may be to start again.
                        let with_shift = {
                            let keys = &engine.input.borrow().keys;
                            keys.is_down("Left Shift") || keys.is_down("Right Shift")
                        };
                        let verdict = self.reports.key(name, with_shift, is_repeat);
                        self.follow_verdict(verdict);
                    }
                } else if is_down {
                    self.callback("keypressed", &[name.into(), is_repeat.into()]);
                } else {
                    self.callback("keyreleased", &[name.into()]);
                }
            }
            Event::Typed(text) => {
                self.callback("textinput", &[text.into()]);
            }
            Event::Button { button, is_down, clicks } => {
                engine.input.borrow_mut().buttons.set(button, is_down);
                if self.reports.shown.is_some() {
                    if button == Button::Left {
                        let verdict = self.reports.press(is_down);
                        self.follow_verdict(verdict);
                    }
                    return;
                }
                let (x, y) = engine.mouse();
                let (x, y, name) = (x.into(), y.into(), button.name().into());
                if is_down {
                    self.callback("mousepressed", &[x, y, name, clicks.into()]);
                } else {
                    self.callback("mousereleased", &[x, y, name]);
                }
            }
            Event::Moved { to, by } => {
                if let Some(to) = to {
                    engine.input.borrow_mut().mouse = to;
                }
                if self.reports.shown.is_some() {
                    let mouse = engine.input.borrow().mouse;
                    engine.stage.set_hand(self.reports.point(mouse));
                    return;
                }
                let scale = engine.canvas.borrow().view.scale();
                let (x, y) = engine.mouse();
                self.callback(
                    "mousemoved",
                    &[x.into(), y.into(), (by[0] / scale).into(), (by[1] / scale).into()],
                );
            }
            Event::Wheel([across, up]) => {
                {
                    let wheel = &mut engine.input.borrow_mut().wheel;
                    *wheel = [wheel[0] + across, wheel[1] + up];
                }
                self.reports.turn(up);
                self.callback("wheelmoved", &[number(across), number(up)]);
            }
            Event::Resized([width, height]) => {
                engine.canvas.borrow_mut().resize(width, height);
                self.callback("resize", &[width.into(), height.into()]);
            }
            Event::Focused(is_focused) => {
                engine.window.is_focused.set(is_focused);
                if !is_focused {
                    // Whatever is let go of elsewhere is never heard of here.
                    let keys = engine.input.borrow().keys.all_down();
                    for name in keys {
                        self.handle(Event::Key { name, is_down: false, is_repeat: false });
                    }
                    let mut input = engine.input.borrow_mut();
                    input
                        .buttons
                        .all_down()
                        .into_iter()
                        .for_each(|button| input.buttons.set(button, false));
                }
                self.callback("focus", &[is_focused.into()]);
            }
        }
    }

    /// Whether the game stands still for a report.
    pub fn has_report(&self) -> bool {
        self.reports.shown.is_some()
    }

    fn follow_verdict(&mut self, verdict: Verdict) {
        match verdict {
            Verdict::Undecided => {}
            Verdict::Resume => self.show_cursor(false),
            Verdict::Restart => self.restart(),
            Verdict::Quit => self.engine.is_running.set(false),
        }
    }

    /// Gives the player the cursor while there is a report, or lets the game have it
    /// again as it was.
    pub(crate) fn show_cursor(&self, has_report: bool) {
        let (stage, window) = (&self.engine.stage, &self.engine.window);
        stage.set_hand(false);
        stage.show_cursor(has_report || !self.engine.input.borrow().is_cursor_hidden);
        stage.hold_cursor(
            !has_report && window.is_grabbed.get(),
            !has_report && window.is_relative.get(),
        );
    }

    /// Runs one frame, and shows it in a window with a number of pixels. What
    /// happened since the last one has to be handled before.
    pub fn frame(&mut self, window: [u32; 2]) {
        let now = Instant::now();
        let delta = (now - self.last).as_secs_f64().min(MOST_DELTA);
        self.last = now;
        self.frame_after(delta, window);
    }

    /// Runs one frame as if so many seconds had passed since the last one.
    pub fn frame_after(&mut self, delta: f64, window: [u32; 2]) {
        let frame = catch_unwind(AssertUnwindSafe(|| self.run_frame(delta, window)));
        if let Err(panic) = frame {
            // The state it left behind is not to be relied on.
            let what = panic.downcast_ref::<&str>().map(|what| (*what).to_owned());
            let what = what.or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_default();
            let fault = Fault::new(Kind::Internal, format!("Lumen stopped unexpectedly: {what}"));
            let help = "this is a bug in Lumen, not in your game; please report it";
            let look = Look::detect(&stderr());
            let room = look.room();
            eprintln!("{room}{}{room}", self.ghost.render(&fault.with_help(help), look));
            self.reports.has_failed = true;
            self.engine.is_running.set(false);
        }
    }

    fn run_frame(&mut self, delta: f64, window: [u32; 2]) {
        self.follow_live();
        let engine = self.engine.clone();
        let changes = engine.pads.borrow_mut().poll();
        for change in changes {
            let count = (engine.pads.borrow().count() as i64).into();
            self.callback(
                if change == Change::Added { "joystickadded" } else { "joystickremoved" },
                &[count],
            );
        }

        let clock = &engine.clock;
        if self.reports.shown.is_none() {
            clock.delta.set(delta);
            clock.average.set(clock.average.get() * 0.9 + delta * 0.1);
            clock.elapsed.set(clock.elapsed.get() + delta);
            self.follow_waits(delta);
            self.callback("update", &[delta.into()]);
            self.run_scenes(0, "update()", &[delta.into()]);
        }
        if self.reports.shown.is_none() && !self.is_over() {
            {
                let mut canvas = engine.canvas.borrow_mut();
                canvas.time = clock.elapsed.get();
                canvas.begin();
            }
            self.run_scenes(1, "draw()", &[]);
            self.callback("draw", &[]);
            engine.canvas.borrow_mut().draw_bars();
        }
        if self.reports.shown.is_some() {
            self.reports.draw(&engine, window, delta);
        }
        engine.canvas.borrow_mut().end(window);
        engine.input.borrow_mut().age();
        if let Some(why) = engine.sound.trouble() {
            warn(format!("there is no sound, so the game runs without it: {why}"));
        }

        clock.frame.set(clock.frame.get() + 1);
        self.counted.1 += 1;
        let counted = self.counted.0.elapsed().as_secs_f64();
        if counted >= 0.5 {
            clock.fps.set((self.counted.1 as f64 / counted).round() as i64);
            self.counted = (Instant::now(), 0);
        }
    }

    /// When the next frame should begin. What is left until then is partly used to
    /// free memory.
    pub fn next_frame(&mut self) -> Option<Instant> {
        let fps = self.engine.clock.target_fps.get();
        let fps = if self.reports.shown.is_some() { 60 } else { fps };
        if fps <= 0 {
            return None;
        }
        // Counted from when it should have begun, or every wait that is a little too long
        // would slow the game down. What is really late is not made up for.
        let time = Duration::from_secs_f64(1.0 / fps as f64);
        let now = Instant::now();
        let next = if self.due + time * 2 < now { now } else { self.due + time };
        self.due = next;
        let spare = next.saturating_duration_since(now);
        if spare > TIDYING * 2 {
            self.ghost.collect_for(TIDYING);
        }
        Some(next)
    }

    /// Runs without a window until the game ends.
    pub fn run_headless(&mut self) -> i32 {
        while !self.is_over() {
            let size = self.engine.canvas.borrow().view.window.map(|side| side as u32);
            self.frame(size);
            if let Some(next) = self.next_frame() {
                std::thread::sleep(next.saturating_duration_since(Instant::now()));
            }
        }
        self.status()
    }
}

/// What runs the program of a game. Chance is another one each time that somebody plays, and always
/// the same without a window, where a test or an AI expects the same steps to end the same.
fn interpreter(engine: &Rc<Engine>, has_window: bool) -> Interpreter {
    let mut ghost = Interpreter::new(stdout());
    ghost.set_profile(Profile::detect(&stdout()));
    ghost.set_reports(stderr(), Look::detect(&stderr()));
    ghost.set_terminal(stdout().is_terminal());
    ghost.set_directory(&engine.folder);
    if !has_window {
        ghost.seed_random(1);
    }
    modules::register(engine, &mut ghost);
    ghost
}

/// How far a wheel turned: a whole number, unless it is one that turns smoothly.
pub fn number(turned: f64) -> Value {
    if turned.fract() == 0.0 { Value::Integer(turned as i64) } else { Value::Decimal(turned) }
}
