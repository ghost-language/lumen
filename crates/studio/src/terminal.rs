//! The terminal: a shell in the folder of the game, and what somebody types there. What a shell
//! is and what is on its screen is `studio_core::terminal`'s to know.

use std::rc::Rc;
use std::time::{Duration, Instant};

use rune::{Drag, Ime, Key, KeyEvent, Mods, Phase, PointerPress, Tx, WheelEvent};
use studio_core::Panel;
use studio_core::print::Place;
use studio_core::terminal::{
    At, Choose, Heard, Palette, Screen, Shape, Size, Terminal, Wants, command,
};

use crate::app::App;
use crate::theme::Look;

/// The key of what has the letters that are typed.
pub const TERMINAL: &str = "terminal";

const IS_MAC: bool = cfg!(target_os = "macos");
/// How long the panel has another size before the shell hears of it. While it opens or somebody
/// pulls at it, a shell would write its line again and again.
const REST: Duration = Duration::from_millis(60);
/// How long nothing is written before the files are looked at again.
const QUIET: Duration = Duration::from_millis(400);
/// How soon a letter comes back that was typed. That is no program that has done something.
const ECHO: Duration = Duration::from_millis(100);

/// The shell of the game that is open, and how it is seen.
#[derive(Default)]
pub struct Shell {
    it: Option<Terminal>,
    /// What was on its screen when it was looked at last.
    pub screen: Rc<Screen>,
    /// How much room it has, in points.
    room: Option<[f32; 2]>,
    size: Option<Size>,
    palette: Option<Palette>,
    cursor: Shape,
    /// Since when it is to have another size than it has.
    differs: Option<Instant>,
    pub has_ended: bool,
    /// Why there is none.
    pub trouble: Option<String>,
    /// Whether what is typed goes there.
    pub has_keys: bool,
    /// What an input method is putting together, which isn't typed yet.
    pub composing: String,
    pub menu: Option<PointerPress>,
    /// What the wheel was turned by, and is less than a line.
    turned: f32,
    typed: Option<Instant>,
    /// When the files are looked at again, as a program may have changed them.
    due: Option<Instant>,
    /// What is on the screen in a picture, where no shell is started.
    sample: Option<&'static str>,
}

impl Shell {
    /// Ends the shell. Another one starts as soon as the panel is seen.
    pub fn end(&mut self) {
        *self = Shell {
            room: self.room,
            has_keys: self.has_keys,
            sample: self.sample,
            ..Shell::default()
        };
    }

    pub fn is_there(&self) -> bool {
        self.it.is_some()
    }

    pub fn is_running(&self) -> bool {
        self.it.is_some() && !self.has_ended
    }

    pub fn has_chosen(&self) -> bool {
        self.it.as_ref().is_some_and(|it| it.chosen().is_some())
    }

    /// Does something with the terminal, and looks at what is on its screen then.
    fn change(&mut self, change: impl FnOnce(&Terminal)) {
        if let Some(it) = &self.it {
            change(it);
            self.screen = Rc::new(it.screen());
        }
    }

    /// Types something. What was selected or scrolled to is left for it.
    fn write(&mut self, bytes: Vec<u8>) {
        self.typed = Some(Instant::now());
        self.change(|it| {
            it.choose_nothing();
            it.scroll_to_end();
            it.write(bytes);
        });
    }

    pub fn paste(&mut self, text: &str) {
        if self.has_ended {
            return;
        }
        self.change(|it| {
            it.choose_nothing();
            it.scroll_to_end();
            it.paste(text);
        });
    }

    pub fn clear(&mut self) {
        self.change(Terminal::clear);
    }

    pub fn choose_all(&mut self) {
        self.change(Terminal::choose_all);
    }

    pub fn copy(&self, tx: &mut Tx) {
        if let Some(chosen) = self.it.as_ref().and_then(Terminal::chosen) {
            tx.copy(chosen);
        }
    }

    /// Scrolls so that this many lines are above.
    pub fn scroll_to(&mut self, above: usize) {
        self.change(|it| it.scroll_to(above));
    }

    fn wants(&self) -> Wants {
        self.it.as_ref().filter(|_| !self.has_ended).map(Terminal::wants).unwrap_or_default()
    }

    /// The place on the screen that a point is at.
    fn at(&self, [x, y]: [f32; 2], letter: [f32; 2]) -> At {
        let column = (x / letter[0]).max(0.0);
        At {
            column: column as usize,
            line: (y / letter[1]).max(0.0) as usize,
            is_right: column.fract() >= 0.5,
        }
    }
}

/// What a program is told of a press: which button, where, and whether it was let go.
fn told(button: u8, at: At, is_up: bool) -> Vec<u8> {
    let end = if is_up { 'm' } else { 'M' };
    format!("\x1b[<{button};{};{}{end}", at.column + 1, at.line + 1).into_bytes()
}

/// The letter that a terminal has for one that is typed with Control.
fn control(letter: char) -> Option<u8> {
    match letter.to_ascii_lowercase() {
        it @ 'a'..='z' => Some(it as u8 - b'a' + 1),
        ' ' | '@' => Some(0),
        '[' => Some(0x1b),
        '\\' => Some(0x1c),
        ']' => Some(0x1d),
        '^' => Some(0x1e),
        '_' | '/' => Some(0x1f),
        it if it.is_ascii_control() => Some(it as u8),
        _ => None,
    }
}

/// What a terminal writes for a key, and nothing for one that is a shortcut of the app. The keys
/// with numbers are those of a program only while it has the whole screen.
fn typed(event: &KeyEvent, wants: Wants, is_mac: bool) -> Option<Vec<u8>> {
    let Mods { shift, alt, .. } = event.mods;
    let is_command = matches!(event.key, Key::Command(_));
    let ctrl = event.mods.ctrl || !is_mac && (event.mods.cmd || is_command);
    if is_mac && (event.mods.cmd || is_command) {
        // As in the other fields of a Mac: to an end of the line, and everything before it away.
        return match event.key {
            Key::Left => Some(vec![1]),
            Key::Right => Some(vec![5]),
            Key::Backspace => Some(vec![0x15]),
            _ => None,
        };
    }
    let escaped = |bytes: &[u8]| {
        let escape = if alt { &[0x1b][..] } else { &[] };
        Some([escape, bytes].concat())
    };
    let held = 1 + u8::from(shift) + 2 * u8::from(alt) + 4 * u8::from(ctrl);
    let moves = |end: char| {
        let says = match (held, wants.arrows) {
            (1, true) => format!("\x1bO{end}"),
            (1, false) => format!("\x1b[{end}"),
            _ => format!("\x1b[1;{held}{end}"),
        };
        Some(says.into_bytes())
    };
    let numbered = |number: u8| {
        let held = if held > 1 { format!(";{held}") } else { String::new() };
        Some(format!("\x1b[{number}{held}~").into_bytes())
    };
    match &event.key {
        // Those of a Mac make other letters with Option, and AltGr is both elsewhere.
        Key::Text(text) if ctrl && !alt => {
            let mut letters = text.chars();
            letters.next().filter(|_| letters.next().is_none()).and_then(control).map(|it| vec![it])
        }
        Key::Text(text) if alt && !ctrl && !is_mac => escaped(text.as_bytes()),
        Key::Text(text) => Some(text.clone().into_bytes()),
        Key::Command(letter) if !shift && !alt => control(*letter).map(|it| vec![it]),
        Key::Enter if !ctrl => escaped(b"\r"),
        Key::Backspace => escaped(if ctrl { &[8] } else { &[0x7f] }),
        Key::Tab if shift && !ctrl => Some(b"\x1b[Z".to_vec()),
        Key::Tab if !ctrl => escaped(b"\t"),
        Key::Escape => Some(vec![0x1b]),
        // These two together are how the app goes from page to page.
        Key::Left | Key::Right if ctrl && alt => None,
        Key::Left if alt && is_mac => Some(b"\x1bb".to_vec()),
        Key::Right if alt && is_mac => Some(b"\x1bf".to_vec()),
        Key::Up => moves('A'),
        Key::Down => moves('B'),
        Key::Right => moves('C'),
        Key::Left => moves('D'),
        Key::Home => moves('H'),
        Key::End => moves('F'),
        Key::Insert => numbered(2),
        Key::Delete => numbered(3),
        Key::PageUp => numbered(5),
        Key::PageDown => numbered(6),
        Key::Function(at @ 1..=4) if wants.whole_screen => {
            let end = char::from(b'O' + at);
            let lead = if held > 1 { format!("[1;{held}") } else { "O".to_owned() };
            Some(format!("\x1b{lead}{end}").into_bytes())
        }
        Key::Function(at @ 5..=12) if wants.whole_screen => {
            numbered([15, 17, 18, 19, 20, 21, 23, 24][usize::from(at - 5)])
        }
        _ => None,
    }
}

impl App {
    /// Starts the shell once there is a panel to see it in, and takes what it has to say.
    pub fn follow_terminal(&mut self, tx: &mut Tx) -> bool {
        if self.project.is_none() {
            return false;
        }
        let is_seen = self.is_in_sight(Panel::Terminal);
        if !is_seen {
            // Whatever hid it, nobody types there.
            self.terminal.has_keys = false;
            self.terminal.composing.clear();
        }
        let now = Instant::now();
        let look = Look::of(self.theme.get().is_dark);
        let wanted = self.terminal.room.filter(|_| is_seen).map(|room| size_in(room, &look));
        let mut is_new = false;
        if let Some(wanted) = wanted.filter(|it| self.terminal.size != Some(*it)) {
            let since = *self.terminal.differs.get_or_insert(now);
            let left = REST.saturating_sub(now - since);
            if left.is_zero() || self.terminal.sample.is_some() {
                self.terminal.size = Some(wanted);
                self.terminal.differs = None;
                self.terminal.change(|it| it.resize(wanted));
                is_new = true;
            } else {
                tx.wake_after(left);
            }
        } else {
            self.terminal.differs = None;
        }
        let palette = palette_of(&look);
        if self.terminal.palette.replace(palette) != Some(palette) {
            self.terminal.change(|it| it.set_palette(palette));
        }
        let cursor = self.settings.cursor;
        if std::mem::replace(&mut self.terminal.cursor, cursor) != cursor {
            self.terminal.change(|it| it.set_cursor(cursor));
            is_new = true;
        }
        if is_seen && self.terminal.it.is_none() && self.terminal.trouble.is_none() {
            is_new |= self.start_shell(palette);
        }
        let heard = self.terminal.it.as_ref().map(Terminal::heard).unwrap_or_default();
        for it in &heard {
            match it {
                Heard::Changed => {
                    let typed = self.terminal.typed;
                    if typed.is_none_or(|it| now - it > ECHO) {
                        self.terminal.due = Some(now + QUIET);
                    }
                }
                Heard::Copied(text) => tx.copy(text.clone()),
                Heard::Ended => {
                    self.terminal.has_ended = true;
                    self.terminal.due = Some(now);
                }
            }
        }
        if !heard.is_empty() && is_seen {
            self.terminal.change(|_| {});
            is_new = true;
        }
        if let Some(due) = self.terminal.due {
            let left = due.saturating_duration_since(now);
            if left.is_zero() {
                // A program that was run there may have made files, or changed what is open.
                self.terminal.due = None;
                self.catch_up();
                is_new = true;
            } else {
                tx.wake_after(left);
            }
        }
        is_new
    }

    /// Starts it, if it is known by now how large it is.
    fn start_shell(&mut self, palette: Palette) -> bool {
        let (Some(size), Some(project)) = (self.terminal.size, &self.project) else {
            return false;
        };
        if let Some(sample) = self.terminal.sample {
            self.terminal.it = Some(Terminal::pretend(sample, size, palette));
        } else {
            let waker = self.waker();
            let wake = move || {
                if let Some(waker) = &waker {
                    waker();
                }
            };
            let parts = self.settings.shell.as_deref().map(command);
            let parts = parts.iter().flatten().map(String::as_str).collect::<Vec<_>>();
            match Terminal::start(&project.folder, &parts, size, palette, wake) {
                Ok(it) => {
                    it.set_cursor(self.settings.cursor);
                    self.terminal.it = Some(it);
                }
                Err(why) => self.terminal.trouble = Some(why),
            }
        }
        self.terminal.change(|_| {});
        true
    }

    /// Gives what is typed to the terminal, wherever it is.
    pub fn type_in_terminal(&mut self, tx: &mut Tx) {
        let home = self.home(Panel::Terminal);
        if let Some(home) = home {
            tx.focus_window(home.key());
        }
        self.in_window(home, tx, |tx| tx.focus_when_shown(TERMINAL, false));
    }

    /// Shows the terminal and types there. If somebody does so already, it is hidden.
    pub fn show_or_leave_terminal(&mut self, tx: &mut Tx) {
        let is_seen = self.is_in_sight(Panel::Terminal);
        if is_seen && self.terminal.has_keys && self.home(Panel::Terminal).is_none() {
            self.terminal.has_keys = false;
            self.leave_panel(Panel::Terminal, tx);
            self.write_here(tx);
            return;
        }
        self.reveal(Panel::Terminal);
        self.keep_settings();
        self.type_in_terminal(tx);
    }

    /// Ends the shell and starts another one.
    pub fn restart_terminal(&mut self, tx: &mut Tx) {
        self.terminal.end();
        self.type_in_terminal(tx);
    }

    pub fn paste_in_terminal(&mut self, tx: &mut Tx) {
        tx.read_clipboard(|app: &mut App, content, _: &mut Tx| app.terminal.paste(content.text()));
    }

    /// Says how much room there is for letters.
    pub fn give_terminal_room(&mut self, room: [f32; 2], tx: &mut Tx) {
        if self.terminal.room != Some(room) {
            self.terminal.room = Some(room);
            if self.terminal.sample.is_some() {
                // A picture is taken at once.
                self.follow_terminal(tx);
            } else {
                tx.wake_after(Duration::ZERO);
            }
        }
    }

    /// Hears whether somebody types there.
    pub fn turn_to_terminal(&mut self, has_keys: bool) {
        self.terminal.has_keys = has_keys;
        self.terminal.composing.clear();
        if self.terminal.wants().focus {
            let says: &[u8] = if has_keys { b"\x1b[I" } else { b"\x1b[O" };
            self.terminal.change(|it| it.write(says.to_vec()));
        }
    }

    /// Takes a key. What is a shortcut of the app is left to it.
    pub fn key_in_terminal(&mut self, key: &KeyEvent, tx: &mut Tx) -> bool {
        let Mods { shift, alt, ctrl, .. } = key.mods;
        // Elsewhere than on a Mac, Control with a letter is for the program.
        let is_own = !alt && if IS_MAC { !shift && !ctrl } else { shift };
        let own = match &key.key {
            Key::Command(it) if is_own => Some(*it),
            Key::Insert if shift => Some('v'),
            _ => None,
        };
        match own {
            Some('c') => self.terminal.copy(tx),
            Some('v') => self.paste_in_terminal(tx),
            Some('a') => self.terminal.choose_all(),
            _ => return self.type_key_in_terminal(key, tx),
        }
        true
    }

    fn type_key_in_terminal(&mut self, key: &KeyEvent, tx: &mut Tx) -> bool {
        let wants = self.terminal.wants();
        if key.mods.shift && !wants.whole_screen {
            let page = self.terminal.screen.rows.len().saturating_sub(1).max(1) as i32;
            let by = match key.key {
                Key::PageUp => page,
                Key::PageDown => -page,
                Key::Home => i32::MAX / 2,
                Key::End => i32::MIN / 2,
                _ => 0,
            };
            if by != 0 {
                self.terminal.change(|it| it.scroll(by));
                return true;
            }
        }
        // Where Control and C is copying everywhere else, it is so here if something is selected.
        let copies = cfg!(windows) && key.key == Key::Command('c') && !key.mods.shift;
        if copies && self.terminal.has_chosen() {
            self.terminal.copy(tx);
            self.terminal.change(Terminal::choose_nothing);
            return true;
        }
        let Some(bytes) = typed(key, wants, IS_MAC) else { return false };
        if self.terminal.has_ended || self.terminal.trouble.is_some() {
            if key.key == Key::Enter {
                self.restart_terminal(tx);
            }
            return true;
        }
        self.terminal.write(bytes);
        if key.key == Key::Enter {
            self.terminal.typed = None;
        }
        true
    }

    /// Hears an input method, which puts a letter together from several keys.
    pub fn compose_in_terminal(&mut self, ime: &Ime, _: &mut Tx) -> bool {
        if !self.terminal.has_keys {
            return false;
        }
        match ime {
            Ime::Preedit(text, ..) => self.terminal.composing.clone_from(text),
            Ime::Commit(text) => {
                self.terminal.composing.clear();
                if self.terminal.is_running() {
                    self.terminal.write(text.clone().into_bytes());
                }
            }
            _ => self.terminal.composing.clear(),
        }
        true
    }

    /// Selects with the pointer, unless the program wants to hear of it. With Shift it is always
    /// for selecting, and with ⌘, or Control elsewhere, it goes where a link leads.
    pub fn drag_in_terminal(&mut self, drag: &mut Drag, letter: [f32; 2], tx: &mut Tx) {
        let shell = &mut self.terminal;
        let (at, wants) = (shell.at([drag.x, drag.y], letter), shell.wants());
        let mods = tx.mods();
        /// What a press is that began for the program.
        const TOLD: f32 = 1.0;
        /// One that began for a link.
        const LINK: f32 = 2.0;
        match drag.phase {
            Phase::Down => {
                drag.data = 0.0;
                if mods.primary() {
                    drag.data = LINK;
                    let word = shell.it.as_ref().and_then(|it| it.word_at(at));
                    if let Some(word) = word {
                        self.open_word(&word, tx);
                    }
                } else if wants.presses && !mods.shift {
                    drag.data = TOLD;
                    shell.change(|it| it.write(told(0, at, false)));
                } else if mods.shift && !wants.presses && shell.has_chosen() {
                    shell.change(|it| it.choose_to(at));
                } else {
                    let what = match (drag.clicks.max(1) - 1) % 3 {
                        0 => Choose::Letters,
                        1 => Choose::Words,
                        _ => Choose::Lines,
                    };
                    shell.change(|it| it.choose(at, what));
                }
            }
            Phase::Move if drag.data == TOLD => {
                if wants.drags {
                    shell.change(|it| it.write(told(32, at, false)));
                }
            }
            Phase::Move if drag.data != LINK => shell.change(|it| {
                // Over an end of the screen there is more to select.
                if drag.y < 0.0 {
                    it.scroll(1);
                } else if drag.y > drag.h {
                    it.scroll(-1);
                }
                it.choose_to(at);
            }),
            Phase::Up if drag.data == TOLD => shell.change(|it| it.write(told(0, at, true))),
            _ => {}
        }
    }

    /// Goes through what was written before, or has the program that has the screen do so.
    pub fn turn_wheel_in_terminal(&mut self, wheel: WheelEvent, letter: [f32; 2]) -> bool {
        let shell = &mut self.terminal;
        let mut by = wheel.dy / letter[1];
        if IS_MAC && !wheel.precise && by != 0.0 {
            // A slow click of a wheel is less than a line there, and would do nothing.
            by = by.signum() * by.abs().max(1.0);
        }
        shell.turned += by;
        let lines = shell.turned.trunc() as i32;
        shell.turned -= lines as f32;
        if lines == 0 {
            return true;
        }
        let (wants, count) = (shell.wants(), lines.unsigned_abs() as usize);
        if wants.presses && !wheel.mods.shift {
            let at = shell.at([wheel.x, wheel.y], letter);
            let button = if lines > 0 { 64 } else { 65 };
            shell.change(|it| it.write(told(button, at, false).repeat(count)));
        } else if wants.wheel_as_arrows {
            let key = KeyEvent::from(if lines > 0 { Key::Up } else { Key::Down });
            let bytes = typed(&key, wants, IS_MAC).unwrap_or_default();
            shell.change(|it| it.write(bytes.repeat(count)));
        } else {
            shell.change(|it| it.scroll(lines));
        }
        true
    }

    /// Opens what a word speaks of: a page on the web, or a file of the game with its line.
    pub fn open_word(&mut self, word: &str, tx: &mut Tx) {
        let around = |it: char| "()[]{}.,;:!?".contains(it);
        if let Some(at) = ["https://", "http://"].iter().find_map(|it| word.find(it)) {
            // One in brackets has its own only if it has the one that opens too.
            let mut page = word[at..].trim_end_matches([',', '.', ';', ':', '!', '?']);
            while page.ends_with(')') && page.matches(')').count() > page.matches('(').count() {
                page = &page[..page.len() - 1];
            }
            if let Err(why) = tx.open_url(page) {
                self.problem = Some(format!("can't open `{page}`: {why}"));
            }
            return;
        }
        let Some(project) = &self.project else { return };
        let mut parts = word.trim_matches(around).split(':');
        let path = parts.next().unwrap_or_default().replace('\\', "/");
        let line = parts.next().and_then(|it| it.parse::<usize>().ok()).filter(|it| *it > 0);
        let folder = project.folder.to_string_lossy().replace('\\', "/");
        let path = path.strip_prefix(&folder).map_or(&*path, |it| it.trim_start_matches('/'));
        let path = path.strip_prefix("./").unwrap_or(path).to_owned();
        let Some(file) = project.files.iter().find(|it| it.path == path).cloned() else { return };
        match line {
            Some(line) => self.go_to(&Place { words: 0..0, path, line }, tx),
            None => self.open_file(&file),
        }
    }

    /// Shows a screen with something on it, for a picture.
    pub fn sample_terminal(&mut self, says: &'static str) {
        self.terminal.sample = Some(says);
        self.terminal.has_keys = true;
        self.reveal(Panel::Terminal);
        self.output = 430.0;
    }
}

/// How wide and how tall the room of a letter is.
pub fn letter_of(look: &Look) -> [f32; 2] {
    [look.letter_of_terminal(), look.terminal.line_height]
}

fn size_in([wide, tall]: [f32; 2], look: &Look) -> Size {
    let [width, height] = letter_of(look);
    let count = |all: f32, one: f32| ((all + 0.01) / one.max(1.0)) as usize;
    Size {
        columns: count(wide, width),
        lines: count(tall, height),
        letter: [width.round() as u16, height as u16],
    }
}

fn palette_of(look: &Look) -> Palette {
    let parts = |it: u32| [16, 8, 0].map(|by| (it >> by) as u8);
    Palette {
        text: parts(look.theme.ink),
        page: parts(look.theme.grounds[1]),
        tints: look.tints().map(parts),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: Key, mods: Mods) -> KeyEvent {
        KeyEvent { key, mods }
    }

    fn says(it: Key, mods: Mods, is_mac: bool) -> Option<String> {
        let bytes = typed(&key(it, mods), Wants::default(), is_mac)?;
        Some(String::from_utf8(bytes).unwrap().replace('\x1b', "^"))
    }

    #[test]
    fn keys_are_written_as_a_terminal_does() {
        let text = |it: &str| Key::Text(it.to_owned());
        // What Control is elsewhere, with both of its names.
        let both = Mods::CMD | Mods::CTRL;
        let rows = [
            (text("é"), Mods::NONE, "é"),
            (text("A"), Mods::SHIFT, "A"),
            (Key::Enter, Mods::NONE, "\r"),
            (Key::Backspace, Mods::NONE, "\x7f"),
            (Key::Tab, Mods::SHIFT, "^[Z"),
            (Key::Up, Mods::NONE, "^[A"),
            (Key::Right, Mods::SHIFT, "^[1;2C"),
            (Key::Home, Mods::NONE, "^[H"),
            (Key::Delete, Mods::NONE, "^[3~"),
            (text("c"), Mods::CTRL, "\x03"),
        ];
        for (it, mods, written) in rows {
            for is_mac in [true, false] {
                assert_eq!(says(it.clone(), mods, is_mac).as_deref(), Some(written), "{it:?}");
            }
        }
        assert_eq!(says(text("f"), Mods::ALT, false).as_deref(), Some("^f"));
        assert_eq!(says(text("ƒ"), Mods::ALT, true).as_deref(), Some("ƒ"));
        // AltGr, as Windows has it.
        assert_eq!(says(text("@"), both | Mods::ALT, false).as_deref(), Some("@"));
        assert_eq!(says(Key::Command('c'), both, false).as_deref(), Some("\x03"));
        assert_eq!(says(Key::Left, Mods::ALT, true).as_deref(), Some("^b"));
        assert_eq!(says(Key::Left, both, false).as_deref(), Some("^[1;5D"));
    }

    #[test]
    fn shortcuts_are_left_to_the_app() {
        let both = Mods::CMD | Mods::CTRL;
        for it in ['c', 'r', 's', ',', '1'] {
            assert_eq!(says(Key::Command(it), Mods::CMD | Mods::LOGO, true), None);
        }
        assert_eq!(says(Key::Command('p'), both | Mods::SHIFT, false), None);
        assert_eq!(says(Key::Command('`'), both, false), None);
        assert_eq!(says(Key::Text("`".to_owned()), Mods::CTRL, true), None);
        assert_eq!(says(Key::Tab, Mods::CTRL, true), None);
        assert_eq!(says(Key::Function(5), Mods::NONE, true), None);
    }

    #[test]
    fn a_program_with_the_whole_screen_has_more_keys() {
        let wants = Wants { arrows: true, whole_screen: true, ..Wants::default() };
        let says = |it| {
            let bytes = typed(&key(it, Mods::NONE), wants, true).unwrap();
            String::from_utf8(bytes).unwrap().replace('\x1b', "^")
        };
        assert_eq!(says(Key::Up), "^OA");
        assert_eq!(says(Key::Function(1)), "^OP");
        assert_eq!(says(Key::Function(5)), "^[15~");
        assert_eq!(says(Key::Function(12)), "^[24~");
    }
}
