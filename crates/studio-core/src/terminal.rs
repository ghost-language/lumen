//! A terminal: a shell in the folder of the game, and the screen that it writes on. The shell and
//! what its programs say are Alacritty's to understand, and nothing outside of here knows that.

mod command;
mod screen;

use std::borrow::Cow;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Boundary, Column, Direction, Point};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Config, Term, TermMode, viewport_to_point};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::{
    CursorShape, CursorStyle, NamedColor, Processor, Rgb, StdSyncHandler,
};

pub use command::{command, own_shell};
pub use screen::{Cursor, Ink, Part, Row, Screen, Shape, Sign, Stroke, Style};

/// How many lines are kept above the screen.
const HISTORY: usize = 10_000;

/// How large the screen is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    /// How many letters fit into a line.
    pub columns: usize,
    /// How many lines there are.
    pub lines: usize,
    /// How wide and tall a letter is, for programs that draw pictures.
    pub letter: [u16; 2],
}

impl Size {
    fn window(self) -> WindowSize {
        let short = |it: usize| u16::try_from(it).unwrap_or(u16::MAX);
        WindowSize {
            num_lines: short(self.lines),
            num_cols: short(self.columns),
            cell_width: self.letter[0],
            cell_height: self.letter[1],
        }
    }

    /// The same, with room for something at least.
    fn sane(self) -> Size {
        Size { columns: self.columns.max(2), lines: self.lines.max(1), ..self }
    }
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }

    fn screen_lines(&self) -> usize {
        self.lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

/// The colours of the theme, for programs that ask whether they are on something dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// That of a text.
    pub text: [u8; 3],
    /// That of the page behind it.
    pub page: [u8; 3],
    /// The sixteen that have a name, in the order of [`Ink::Tint`].
    pub tints: [[u8; 3]; 16],
}

impl Palette {
    fn color(&self, at: usize) -> [u8; 3] {
        let ink = match u8::try_from(at) {
            Ok(at) => screen::indexed(at),
            Err(_) if at == NamedColor::Background as usize => Ink::Page,
            Err(_) => Ink::Text,
        };
        match ink {
            Ink::Text => self.text,
            Ink::Page => self.page,
            Ink::Tint(at) => self.tints[usize::from(at)],
            Ink::Own(it) => it,
        }
    }
}

/// Something that the terminal says of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// There is something else on the screen.
    Changed,
    /// A program put this on the clipboard.
    Copied(String),
    /// The shell has ended.
    Ended,
}

/// What the program that runs wants to be told, and how.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Wants {
    /// The arrows are written the way that programs have them, and not the shell.
    pub arrows: bool,
    /// It has the whole screen to itself, as an editor has. Nothing is kept above it.
    pub whole_screen: bool,
    /// The wheel is to be told as arrows, if nothing else is done with it.
    pub wheel_as_arrows: bool,
    /// It hears of presses.
    pub presses: bool,
    /// It hears of the pointer while something is pressed.
    pub drags: bool,
    /// It hears whether somebody types here.
    pub focus: bool,
}

/// What a press selects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choose {
    /// Letter by letter.
    Letters,
    /// Whole words.
    Words,
    /// Whole lines.
    Lines,
}

/// A place on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct At {
    /// The column.
    pub column: usize,
    /// The line of the screen.
    pub line: usize,
    /// Whether it is the right half of what is there.
    pub is_right: bool,
}

/// Hears what the terminal has to say, on the thread that reads from the shell.
struct Ear {
    shared: Arc<Shared>,
    to: Sender<Heard>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

/// What both threads know.
struct Shared {
    shell: OnceLock<EventLoopSender>,
    size: Mutex<Size>,
    palette: Mutex<Palette>,
}

/// Nothing is done with one of these that could fail half way.
fn open<T>(it: &Mutex<T>) -> MutexGuard<'_, T> {
    it.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    fn write(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        let bytes = bytes.into();
        // Whoever writes nothing to a shell ends it. One that has ended hears nothing any more.
        if let Some(shell) = self.shell.get().filter(|_| !bytes.is_empty()) {
            _ = shell.send(Msg::Input(bytes));
        }
    }
}

impl EventListener for Ear {
    fn send_event(&self, event: Event) {
        let heard = match event {
            Event::Wakeup => Heard::Changed,
            Event::ClipboardStore(_, text) => Heard::Copied(text),
            Event::Exit => Heard::Ended,
            // These are questions of a program, which waits for the answer.
            Event::PtyWrite(text) => return self.shared.write(text.into_bytes()),
            Event::ColorRequest(at, say) => {
                let [r, g, b] = open(&self.shared.palette).color(at);
                return self.shared.write(say(Rgb { r, g, b }).into_bytes());
            }
            Event::TextAreaSizeRequest(say) => {
                let size = open(&self.shared.size).window();
                return self.shared.write(say(size).into_bytes());
            }
            // What is on the clipboard is nothing that a program may read by itself.
            Event::ClipboardLoad(..)
            | Event::ChildExit(_)
            | Event::Title(_)
            | Event::ResetTitle
            | Event::Bell
            | Event::MouseCursorDirty
            | Event::CursorBlinkingChange => return,
        };
        if self.to.send(heard).is_ok() {
            (self.wake)();
        }
    }
}

/// How a screen is, with a cursor for programs that don't ask for one.
fn config(cursor: Shape) -> Config {
    let shape = match cursor {
        Shape::Block => CursorShape::Block,
        Shape::Under => CursorShape::Underline,
        Shape::Beam => CursorShape::Beam,
    };
    let default_cursor_style = CursorStyle { shape, blinking: false };
    Config { scrolling_history: HISTORY, default_cursor_style, ..Config::default() }
}

/// A shell that runs, and its screen. It ends when this is dropped.
pub struct Terminal {
    term: Arc<FairMutex<Term<Ear>>>,
    shared: Arc<Shared>,
    heard: Receiver<Heard>,
}

impl Terminal {
    /// Starts a shell in a folder: the program that is given with its arguments, or the one that
    /// somebody has if none is. `wake` is called from another thread when there is something to hear.
    pub fn start(
        folder: &Path,
        shell: &[&str],
        size: Size,
        palette: Palette,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Terminal, String> {
        let size = size.sane();
        let (it, ear) = Terminal::empty(size, palette, Arc::new(wake));
        let own = [
            ("TERM", "xterm-256color"),
            ("COLORTERM", "truecolor"),
            ("TERM_PROGRAM", "Lumen-Studio"),
            ("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION")),
        ];
        let options = tty::Options {
            shell: shell.split_first().map(|(program, arguments)| {
                let arguments = arguments.iter().map(|it| (*it).to_owned()).collect();
                tty::Shell::new((*program).to_owned(), arguments)
            }),
            working_directory: Some(folder.to_owned()),
            env: own.map(|(name, value)| (name.to_owned(), value.to_owned())).into(),
            ..tty::Options::default()
        };
        let why = |why: std::io::Error| format!("can't start a shell: {why}");
        let pty = tty::new(&options, size.window(), 0).map_err(why)?;
        // What it wrote last is read before it is said to have ended.
        let reads = EventLoop::new(Arc::clone(&it.term), ear, pty, true, false).map_err(why)?;
        _ = it.shared.shell.set(reads.channel());
        reads.spawn();
        Ok(it)
    }

    /// A screen with this on it, and nothing behind it that answers.
    pub fn pretend(says: &str, size: Size, palette: Palette) -> Terminal {
        let (it, _) = Terminal::empty(size.sane(), palette, Arc::new(|| {}));
        let mut reads = Processor::<StdSyncHandler>::new();
        reads.advance(&mut *it.term.lock(), says.replace('\n', "\r\n").as_bytes());
        it
    }

    /// A screen without anything, and what hears for it.
    fn empty(size: Size, palette: Palette, wake: Arc<dyn Fn() + Send + Sync>) -> (Terminal, Ear) {
        let (to, heard) = channel();
        let shared = Arc::new(Shared {
            shell: OnceLock::new(),
            size: Mutex::new(size),
            palette: Mutex::new(palette),
        });
        let ear = || Ear { shared: Arc::clone(&shared), to: to.clone(), wake: Arc::clone(&wake) };
        let term = Term::new(config(Shape::default()), &size, ear());
        let term = Arc::new(FairMutex::new(term));
        let ear = ear();
        (Terminal { term, shared, heard }, ear)
    }

    /// What was heard since the last time.
    pub fn heard(&self) -> Vec<Heard> {
        self.heard.try_iter().collect()
    }

    /// What is seen now.
    pub fn screen(&self) -> Screen {
        Screen::of(&self.term.lock())
    }

    /// Types something.
    pub fn write(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        self.shared.write(bytes);
    }

    /// Types something that was copied. A program that asks for it is told that nobody typed that,
    /// so that a shell doesn't run each line of it.
    pub fn paste(&self, text: &str) {
        let is_told = self.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        if is_told {
            // Nothing that is pasted can say that the pasting is over.
            let text = text.replace(['\u{1b}', '\u{9b}'], "");
            self.write(format!("\u{1b}[200~{text}\u{1b}[201~").into_bytes());
        } else {
            self.write(text.replace("\r\n", "\r").replace('\n', "\r").into_bytes());
        }
    }

    /// Gives the screen another size.
    pub fn resize(&self, size: Size) {
        let size = size.sane();
        *open(&self.shared.size) = size;
        self.term.lock().resize(size);
        if let Some(shell) = self.shared.shell.get() {
            _ = shell.send(Msg::Resize(size.window()));
        }
    }

    /// Says which colours there are now.
    pub fn set_palette(&self, palette: Palette) {
        *open(&self.shared.palette) = palette;
    }

    /// Says what the cursor looks like while no program has asked for another.
    pub fn set_cursor(&self, cursor: Shape) {
        self.term.lock().set_options(config(cursor));
    }

    /// What the program that runs wants to be told.
    pub fn wants(&self) -> Wants {
        let mode = *self.term.lock().mode();
        let hears = mode.contains(TermMode::SGR_MOUSE);
        Wants {
            arrows: mode.contains(TermMode::APP_CURSOR),
            whole_screen: mode.contains(TermMode::ALT_SCREEN),
            wheel_as_arrows: mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL),
            presses: hears && mode.intersects(TermMode::MOUSE_MODE),
            drags: hears && mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION),
            focus: mode.contains(TermMode::FOCUS_IN_OUT),
        }
    }

    /// Scrolls up by so many lines, or down if there are less than none.
    pub fn scroll(&self, lines: i32) {
        self.term.lock().scroll_display(Scroll::Delta(lines));
    }

    /// Scrolls so that this many lines are left above the screen.
    pub fn scroll_to(&self, above: usize) {
        let mut term = self.term.lock();
        let back = term.grid().history_size().saturating_sub(above) as i32;
        let now = term.grid().display_offset() as i32;
        term.scroll_display(Scroll::Delta(back - now));
    }

    /// Scrolls down to where the shell writes.
    pub fn scroll_to_end(&self) {
        self.term.lock().scroll_display(Scroll::Bottom);
    }

    /// Begins to select something.
    pub fn choose(&self, at: At, what: Choose) {
        let mut term = self.term.lock();
        let (point, side) = place(&term, at);
        let kind = match what {
            Choose::Letters => SelectionType::Simple,
            Choose::Words => SelectionType::Semantic,
            Choose::Lines => SelectionType::Lines,
        };
        term.selection = Some(Selection::new(kind, point, side));
    }

    /// Goes on selecting, up to there.
    pub fn choose_to(&self, at: At) {
        let mut term = self.term.lock();
        let (point, side) = place(&term, at);
        if let Some(chosen) = &mut term.selection {
            chosen.update(point, side);
        }
    }

    /// Selects everything, also what is above the screen.
    pub fn choose_all(&self) {
        let mut term = self.term.lock();
        let from = Point::new(term.topmost_line(), Column(0));
        let mut chosen = Selection::new(SelectionType::Lines, from, Direction::Left);
        chosen.update(Point::new(term.bottommost_line(), term.last_column()), Direction::Right);
        term.selection = Some(chosen);
    }

    /// Selects nothing any more.
    pub fn choose_nothing(&self) {
        self.term.lock().selection = None;
    }

    /// The text that is selected.
    pub fn chosen(&self) -> Option<String> {
        self.term.lock().selection_to_string().filter(|it| !it.is_empty())
    }

    /// Throws away what is above the line that is typed on, which goes to the top.
    pub fn clear(&self) {
        let mut term = self.term.lock();
        if term.mode().contains(TermMode::ALT_SCREEN) {
            return;
        }
        term.selection = None;
        term.scroll_display(Scroll::Bottom);
        let line = term.grid().cursor.point.line.0;
        let mut says = String::new();
        if line > 0 {
            says = format!("\u{1b}[{line}S\u{1b}[{line}A");
        }
        says.push_str("\u{1b}[3J");
        Processor::<StdSyncHandler>::new().advance(&mut *term, says.as_bytes());
    }

    /// The address that a program has put behind what is there, or else everything around it that
    /// has no space in it, also where that goes on in the next line.
    pub fn word_at(&self, at: At) -> Option<String> {
        let term = self.term.lock();
        let (point, _) = place(&term, at);
        let grid = term.grid();
        if let Some(link) = grid[point].hyperlink() {
            return Some(link.uri().to_owned());
        }
        let is_in = |it: Point| {
            let cell = &grid[it];
            let is_spacer =
                cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER);
            is_spacer || !(cell.c.is_whitespace() || "\"'`<>│".contains(cell.c))
        };
        if !is_in(point) {
            return None;
        }
        // A line that was too long goes on in the next one.
        let goes_on =
            |it: Point| it.column < term.last_column() || grid[it].flags.contains(Flags::WRAPLINE);
        let (mut from, mut to) = (point, point);
        loop {
            let before = from.sub(&*term, Boundary::Grid, 1);
            if before == from || !goes_on(before) || !is_in(before) {
                break;
            }
            from = before;
        }
        while goes_on(to) {
            let next = to.add(&*term, Boundary::Grid, 1);
            if next == to || !is_in(next) {
                break;
            }
            to = next;
        }
        Some(term.bounds_to_string(from, to))
    }
}

/// A place on the screen as one among everything there is, and on which side of that letter.
fn place(term: &Term<Ear>, at: At) -> (Point, Direction) {
    let column = Column(at.column.min(term.columns() - 1));
    let seen = Point::new(at.line.min(term.screen_lines() - 1), column);
    let side = if at.is_right { Direction::Right } else { Direction::Left };
    (viewport_to_point(term.grid().display_offset(), seen), side)
}

impl Drop for Terminal {
    fn drop(&mut self) {
        if let Some(shell) = self.shared.shell.get() {
            _ = shell.send(Msg::Shutdown);
        }
    }
}

#[cfg(all(test, unix))]
mod tests;
