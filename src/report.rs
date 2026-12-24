//! Failures of a game. It runs in a window of its own, often where nobody has a
//! terminal open, so each is reported twice: in writing, and on the screen.

mod icons;
mod letters;
mod pen;
mod shell;

use crate::clipboard;
use crate::color::Color;
use crate::engine::Engine;
use crate::terminal::{note, warn};
use ghost_lang::Interpreter;
use ghost_lang::color::Profile;
use ghost_lang::fault::Fault;
use ghost_lang::render::Look;
use letters::Letters;
use shell::{Facts, Reply, Shell};
use std::collections::HashSet;
use std::io::stderr;

/// The sizes that the design is made for: a window that is smaller has smaller letters,
/// and a much larger one larger letters.
const LEAST: [f32; 2] = [500.0, 340.0];
const MOST: [f32; 2] = [1600.0, 1000.0];

/// The report on the screen.
pub struct Shown {
    facts: Facts,
    /// What makes it the same as another.
    summary: String,
    shell: Shell,
    /// How many of the design's pixels one of the window's is.
    zoom: f32,
}

/// Every failure so far.
#[derive(Default)]
pub struct Reports {
    /// The one that the game stands still for.
    pub shown: Option<Shown>,
    /// The ones that the player let pass, which do not stop the game again.
    dismissed: HashSet<String>,
    last: String,
    repeats: u64,
    /// Whether the game ended on one.
    pub has_failed: bool,
    letters: Option<Letters>,
}

/// What the player decided about a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing yet.
    Undecided,
    /// The game goes on.
    Resume,
    /// It starts from the beginning.
    Restart,
    /// The window closes.
    Quit,
}

impl Reports {
    /// Reports what ended a call of `place`, and stops the game for it.
    pub fn raise(
        &mut self,
        engine: &Engine,
        ghost: &Interpreter,
        faults: &[Fault],
        place: &str,
        can_resume: bool,
    ) {
        let Some(summary) = self.write(ghost, faults) else { return };
        self.has_failed |= !can_resume;
        if self.shown.is_some() || self.dismissed.contains(&summary) {
            return;
        }
        let facts = Facts {
            problems: faults.iter().map(|fault| ghost.parts(fault)).collect(),
            text: ghost.render_all(faults, Profile::Plain),
            place: place.to_owned(),
            can_resume,
            title: engine.window.title.borrow().clone(),
            time: engine.clock.elapsed.get(),
        };
        let shell = Shell::new(engine.stage.is_light(), &facts);
        self.shown = Some(Shown { facts, summary, shell, zoom: 1.0 });
    }

    /// Reports something that doesn't stop the game, and answers what makes it the same as
    /// another.
    pub fn write(&mut self, ghost: &Interpreter, faults: &[Fault]) -> Option<String> {
        let summary = faults.first()?.summary(ghost.sources());
        if summary == self.last {
            self.repeats += 1;
        } else {
            self.flush();
            let look = Look::detect(&stderr());
            let room = look.room();
            eprintln!("{room}{}{room}", ghost.render_all(faults, look));
            self.last.clone_from(&summary);
        }
        Some(summary)
    }

    /// Whether the game can go on after the report that is shown.
    pub fn can_resume(&self) -> bool {
        self.shown.as_ref().is_none_or(|shown| shown.facts.can_resume)
    }

    /// Goes on after the program was changed. Whatever failed before may not any more, and
    /// if it does that is worth another report.
    pub fn forgive(&mut self) {
        self.flush();
        self.last.clear();
        self.dismissed.clear();
        self.shown = None;
    }

    /// Forgets everything that failed, for a game that starts again.
    pub fn reset(&mut self) {
        self.flush();
        // The letters are the same in the next one.
        *self = Reports { letters: self.letters.take(), ..Reports::default() };
    }

    /// Says how often the last failure came again.
    pub fn flush(&mut self) {
        match self.repeats {
            0 => {}
            1 => note("that happened once more"),
            times => note(&format!("that happened {times} more times")),
        }
        self.repeats = 0;
    }

    /// A key went down while there is a report.
    pub fn key(&mut self, key: &str, with_shift: bool, is_repeat: bool) -> Verdict {
        let Some(shown) = &mut self.shown else { return Verdict::Undecided };
        let reply = shown.shell.key(key, with_shift, is_repeat);
        self.follow(reply)
    }

    /// The button of the mouse went down or up.
    pub fn press(&mut self, is_down: bool) -> Verdict {
        let Some(shown) = &mut self.shown else { return Verdict::Undecided };
        let reply = shown.shell.press(is_down);
        self.follow(reply)
    }

    /// The mouse went to a place in the window. Answers whether something there can be
    /// pressed.
    pub fn point(&mut self, [x, y]: [f64; 2]) -> bool {
        self.shown.as_mut().is_some_and(|shown| {
            let zoom = shown.zoom;
            shown.shell.point([x as f32 * zoom, y as f32 * zoom])
        })
    }

    /// The wheel turned up by that much.
    pub fn turn(&mut self, up: f64) {
        if let Some(shown) = &mut self.shown {
            shown.shell.turn(up as f32);
        }
    }

    fn follow(&mut self, reply: Reply) -> Verdict {
        let Some(shown) = &mut self.shown else { return Verdict::Undecided };
        match reply {
            Reply::Quit => return Verdict::Quit,
            Reply::Restart => return Verdict::Restart,
            Reply::Resume if shown.facts.can_resume => {
                self.dismissed.extend(self.shown.take().map(|shown| shown.summary));
                return Verdict::Resume;
            }
            Reply::Copy(text) => {
                match clipboard::write(text.unwrap_or_else(|| shown.facts.text.clone())) {
                    Ok(()) => shown.shell.say_copied(),
                    Err(why) => warn(format!("can't copy that: {why}")),
                }
            }
            Reply::Resume | Reply::Nothing => {}
        }
        Verdict::Undecided
    }

    /// Draws the report that the game stands still for, some seconds after the last time,
    /// in a window with a number of pixels.
    pub fn draw(&mut self, engine: &Engine, window: [u32; 2], seconds: f64) {
        let Some(shown) = &mut self.shown else { return };
        let canvas = &mut *engine.canvas.borrow_mut();
        let letters = self.letters.get_or_insert_with(|| Letters::new(canvas.bin()));
        let view = canvas.view.window.map(|side| side.max(1) as f32);
        let smaller = (view[0] / LEAST[0]).min(view[1] / LEAST[1]).min(1.0);
        let larger = (view[0] / MOST[0]).min(view[1] / MOST[1]).max(1.0);
        shown.zoom = 1.0 / (smaller * larger);
        let size = view.map(|side| side * shown.zoom);
        let scale = window[0] as f32 / size[0];
        canvas.begin_plain(window.map(|side| side as i32), Color::BLACK);
        shown.shell.draw(canvas, letters, &shown.facts, size, scale, seconds as f32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Nowhere;
    use crate::gamepad::Pads;
    use crate::paint::software::Software;
    use crate::picture;
    use crate::sound::Sound;
    use ghost_lang::fault::Frame;
    use pen::{Action, DARK, LIGHT, Theme};
    use shell::{Page, Tab};
    use std::rc::Rc;

    /// A report on a program, in a window that measures `view` but has `scale` pixels
    /// of the display for each of its own.
    struct Screen {
        engine: Rc<Engine>,
        reports: Reports,
        window: [u32; 2],
    }

    impl Screen {
        fn new(program: &str, view: [i32; 2], scale: u32) -> Screen {
            let [width, height] = view.map(|side| side as u32);
            let painter = Box::new(Software::new(width, height));
            let engine = Engine::new(
                ".".into(),
                painter,
                Box::new(Nowhere),
                Pads::none(),
                Sound::new(true),
                view,
            );
            let mut ghost = Interpreter::new(std::io::sink());
            let mut reports = Reports::default();
            match ghost.run("main.gs", program) {
                Err(faults) => reports.raise(&engine, &ghost, &faults, "", false),
                Ok(_) => {
                    let mut fault =
                        ghost.call("update", &[0.5.into()]).expect_err("it should fail");
                    fault.trace.push(Frame::new(Some("update()".to_owned()), None));
                    reports.raise(&engine, &ghost, &[*fault], "update()", true);
                }
            }
            Screen { engine, reports, window: [width * scale, height * scale] }
        }

        /// What it looks like, which is also left in the folder that `LUMEN_PICTURES`
        /// names.
        fn pixels(&mut self, name: &str) -> Vec<[u8; 4]> {
            // The second finds everything where the first put it, and at rest.
            self.reports.draw(&self.engine, self.window, 10.0);
            self.reports.draw(&self.engine, self.window, 10.0);
            let mut canvas = self.engine.canvas.borrow_mut();
            canvas.flush();
            let pixels = canvas.painter().pixels().unwrap();
            if let Some(folder) = std::env::var_os("LUMEN_PICTURES") {
                let [width, height] = self.window;
                let picture = picture::encode(width, height, &pixels).unwrap();
                std::fs::write(std::path::Path::new(&folder).join(name), picture).unwrap();
            }
            pixels.as_chunks().0.to_vec()
        }
    }

    const LABELS: &str = include_str!("report/examples/labels.gs");
    const ORIGIN: &str = include_str!("report/examples/origin.gs");
    const CALLS: &str = include_str!("report/examples/calls.gs");
    const SYNTAX: &str = include_str!("report/examples/syntax.gs");
    const CAUSE: &str = include_str!("report/examples/cause.gs");

    impl Screen {
        fn shell(&mut self) -> &mut Shell {
            &mut self.reports.shown.as_mut().expect("there is a report").shell
        }

        /// Clicks on something, which has to be there.
        fn click(&mut self, action: Action) -> Verdict {
            self.pixels("clicked.png");
            let [x, y, width, height] = self.shell().zone(action).expect("it can be pressed");
            let zoom = f64::from(self.reports.shown.as_ref().unwrap().zoom);
            let middle = [x + width / 2.0, y + height / 2.0].map(|at| f64::from(at) / zoom);
            assert!(self.reports.point(middle));
            assert_eq!(self.reports.press(true), Verdict::Undecided);
            self.reports.press(false)
        }
    }

    fn has(pixels: &[[u8; 4]], color: Color) -> bool {
        pixels.contains(&color.0)
    }

    #[test]
    fn every_report_fits_every_window() {
        let sizes = [([800, 600], 2), ([320, 180], 2), ([480, 640], 2), ([1440, 900], 2)];
        for (name, program) in [
            ("labels", LABELS),
            ("origin", ORIGIN),
            ("calls", CALLS),
            ("syntax", SYNTAX),
            ("cause", CAUSE),
        ] {
            for (view, scale) in sizes {
                let mut screen = Screen::new(program, view, scale);
                let [width, height] = screen.window;
                for (theme, colors) in [("dark", &DARK), ("light", &LIGHT)] {
                    let pixels = screen.pixels(&format!("{name}-{width}x{height}-{theme}.png"));
                    assert_eq!(pixels.len(), (width * height) as usize);
                    let Theme { shell, page, block, .. } = colors;
                    let is_right = [shell, page, block].iter().all(|color| has(&pixels, **color));
                    assert!(is_right, "{name} at {width}x{height}, {theme}");
                    screen.reports.key("T", false, false);
                }
            }
        }
    }

    #[test]
    fn everything_can_be_clicked() {
        let mut screen = Screen::new(CALLS, [1440, 900], 1);
        let first = screen.pixels("calls-page.png");
        assert_eq!(screen.click(Action::Show(Page::Call(1))), Verdict::Undecided);
        assert!(first != screen.pixels("calls-call.png"));
        screen.click(Action::Show(Page::Call(3)));
        screen.pixels("calls-lumen.png");
        screen.click(Action::Show(Page::Problem(0)));
        screen.click(Action::Tab(Tab::Values));
        screen.pixels("calls-values.png");
        screen.click(Action::Tab(Tab::Report));
        screen.click(Action::Sidebar);
        screen.click(Action::Panel);
        screen.pixels("calls-closed.png");
        screen.click(Action::Sidebar);
        screen.click(Action::Theme);
        assert!(has(&screen.pixels("calls-light.png"), LIGHT.shell));
        assert_eq!(screen.click(Action::Quit), Verdict::Quit);
        assert_eq!(screen.click(Action::Restart), Verdict::Restart);
        assert_eq!(screen.click(Action::Resume), Verdict::Resume);
        assert!(screen.reports.shown.is_none());
    }

    #[test]
    fn a_click_is_for_what_is_on_top() {
        let mut screen = Screen::new(LABELS, [800, 600], 1);
        screen.click(Action::Panel);
        screen.pixels("labels-over.png");
        // The button to go on is below the panel now, which this click closes.
        let [x, y, ..] = screen.shell().zone(Action::Dismiss).unwrap();
        screen.reports.point([f64::from(x) + 300.0, f64::from(y) + 300.0]);
        screen.reports.press(true);
        assert_eq!(screen.reports.press(false), Verdict::Undecided);
        screen.pixels("labels-over-closed.png");
        assert!(screen.shell().zone(Action::Dismiss).is_none());
    }

    #[test]
    fn a_narrow_window_has_a_drawer() {
        let mut screen = Screen::new(CALLS, [560, 400], 2);
        let closed = screen.pixels("drawer-0.png");
        screen.click(Action::Sidebar);
        assert!(closed != screen.pixels("drawer-1.png"));
        // It closes once something in it was chosen.
        screen.click(Action::Show(Page::Call(0)));
        screen.pixels("drawer-2.png");
        assert!(screen.shell().zone(Action::Dismiss).is_none());
    }

    #[test]
    fn a_click_that_ends_elsewhere_is_none() {
        let mut screen = Screen::new(LABELS, [800, 600], 1);
        screen.pixels("clicked.png");
        let [x, y, ..] = screen.shell().zone(Action::Resume).unwrap().map(f64::from);
        screen.reports.point([x + 5.0, y + 5.0]);
        screen.reports.press(true);
        screen.reports.point([1.0, 1.0]);
        assert_eq!(screen.reports.press(false), Verdict::Undecided);
        assert!(screen.reports.shown.is_some());
    }

    #[test]
    fn a_long_report_scrolls() {
        let mut screen = Screen::new(LABELS, [320, 180], 1);
        let top = screen.pixels("scrolled-0.png");
        screen.reports.key("Up", false, false);
        assert!(top == screen.pixels("scrolled-1.png"), "there is nothing above it");
        screen.reports.key("End", false, false);
        let bottom = screen.pixels("scrolled-2.png");
        assert!(top != bottom);
        screen.reports.turn(-1.0);
        assert!(bottom == screen.pixels("scrolled-3.png"), "there is nothing below it");
    }

    #[test]
    fn it_can_be_used_without_a_mouse() {
        let mut screen = Screen::new(LABELS, [800, 600], 1);
        let calm = screen.pixels("focus-0.png");
        for _ in 0..3 {
            screen.reports.key("Tab", false, false);
        }
        assert!(calm != screen.pixels("focus-1.png"));
        screen.reports.key("Tab", true, false);
        // A key that is held down since before should not let the report go.
        assert_eq!(screen.reports.key("Return", false, true), Verdict::Undecided);
        assert_eq!(screen.reports.key("Escape", false, false), Verdict::Quit);

        let mut screen = Screen::new(LABELS, [800, 600], 1);
        assert_eq!(screen.reports.key("Return", false, false), Verdict::Resume);
        assert!(screen.reports.shown.is_none());
    }

    #[test]
    fn a_game_that_can_not_go_on_starts_again() {
        let mut screen = Screen::new(SYNTAX, [800, 600], 1);
        screen.pixels("stopped.png");
        assert!(screen.shell().zone(Action::Resume).is_none());
        assert_eq!(screen.click(Action::Restart), Verdict::Restart);
        assert_eq!(screen.reports.key("Return", false, false), Verdict::Restart);
        assert_eq!(screen.reports.key("R", false, false), Verdict::Restart);
        assert!(screen.reports.shown.is_some() && screen.reports.has_failed);
        screen.reports.reset();
        assert!(screen.reports.shown.is_none() && !screen.reports.has_failed);
    }
}
