//! Everything that can be done to the song that is open, or to the sound. It is a part of the
//! list of commands. The letters are keys of a piano, so nothing else is done with one of them.

use rune::{Icon, Key, KeyEvent, Tx};

use crate::act::{Keys, cmd, cmd_shift, key, named};
use crate::app::App;
use crate::icons;
use crate::song::{Lower, SongEditor};

/// Something that can be done to a song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SongAct {
    Play,
    Start,
    Repeat,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Again,
    Delete,
    ChooseAll,
    Throw,
    Other,
    LowerKeys,
    HigherKeys,
    CopyPattern,
    DeleteTrack,
    Export,
}

type Row = (SongAct, &'static str, &'static Icon, Option<Keys>);

/// Every one, in the order they are listed.
pub const ALL: &[Row] = &[
    (SongAct::Play, "Play or Stop", &icons::PLAY, named("Space")),
    (SongAct::Start, "Go to Start", &icons::FIRST, named("Home")),
    (SongAct::Repeat, "Loop", &icons::LOOP, cmd('l')),
    (SongAct::Undo, "Undo", &icons::UNDO, cmd('z')),
    (SongAct::Redo, "Redo", &icons::REDO, cmd_shift('z')),
    (SongAct::Cut, "Cut", &icons::CUT, cmd('x')),
    (SongAct::Copy, "Copy", &icons::COPY, cmd('c')),
    (SongAct::Paste, "Paste", &icons::PASTE, cmd('v')),
    (SongAct::Again, "Duplicate", &icons::AGAIN, cmd('d')),
    (SongAct::Delete, "Delete", &icons::DELETE, named("Delete")),
    (SongAct::ChooseAll, "Select All Notes", &icons::SELECT, cmd('a')),
    (SongAct::Throw, "Randomize Notes", &icons::RANDOM, None),
    (SongAct::Other, "Show Notes or Instrument", &icons::GRID, cmd_shift('j')),
    (SongAct::LowerKeys, "Octave Down", &icons::KEYBOARD, key('-')),
    (SongAct::HigherKeys, "Octave Up", &icons::KEYBOARD, key('=')),
    (SongAct::CopyPattern, "Duplicate Pattern", &icons::COPY, None),
    (SongAct::DeleteTrack, "Delete Track", &icons::DELETE, None),
    (SongAct::Export, "Export as WAV", &icons::EXPORT, None),
];

impl SongAct {
    fn row(self) -> &'static Row {
        ALL.iter().find(|it| it.0 == self).unwrap_or(&ALL[0])
    }

    /// What it is called in a list of all: whatever it would do now.
    pub fn title(self) -> &'static str {
        self.row().1
    }

    /// What it would do now.
    pub fn name(self, app: &App) -> &'static str {
        let either = |is: bool, one, other| if is { one } else { other };
        match self {
            SongAct::Play => either(app.song().is_some_and(SongEditor::is_playing), "Stop", "Play"),
            SongAct::Other => {
                either(app.song_art.lower == Lower::Notes, "Show Instrument", "Show Notes")
            }
            _ => self.title(),
        }
    }

    /// Whether it is on, if it is something that stays on.
    pub fn is_on(self, app: &App) -> Option<bool> {
        (self == SongAct::Repeat).then(|| app.song().is_some_and(SongEditor::is_repeating))
    }

    pub fn icon(self) -> &'static Icon {
        self.row().2
    }

    pub fn keys(self) -> Option<String> {
        self.row().3.map(Keys::written)
    }

    /// The one that a key does.
    fn of(event: &KeyEvent, base: Option<char>) -> Option<SongAct> {
        ALL.iter().find(|it| it.3.is_some_and(|keys| keys.are(event, base))).map(|it| it.0)
    }

    /// Whether it does anything now.
    pub fn can(self, app: &App) -> bool {
        let Some(editor) = app.song() else { return false };
        let has_notes = editor.pattern().is_some_and(|it| !it.notes.is_empty());
        match self {
            SongAct::Undo => editor.document.can_undo().is_some(),
            SongAct::Redo => editor.document.can_redo().is_some(),
            SongAct::Cut | SongAct::Copy => !editor.notes.is_empty(),
            SongAct::Paste => !app.song_art.notes.is_empty() && editor.pattern().is_some(),
            SongAct::Again | SongAct::Delete => !editor.notes.is_empty() || editor.clip.is_some(),
            SongAct::ChooseAll => has_notes,
            SongAct::Throw => editor.pattern().is_some(),
            SongAct::CopyPattern => !editor.is_sound && editor.pattern().is_some(),
            SongAct::Other => !editor.is_sound,
            SongAct::DeleteTrack => !editor.is_sound && editor.track().is_some(),
            SongAct::LowerKeys => app.song_art.octave > 1,
            SongAct::HigherKeys => app.song_art.octave < 7,
            SongAct::Play | SongAct::Start | SongAct::Repeat | SongAct::Export => true,
        }
    }

    /// Does it, if it can be done now.
    pub fn run(self, app: &mut App, _: &mut Tx) {
        if !self.can(app) {
            return;
        }
        let art = &mut app.song_art;
        match self {
            SongAct::Other => {
                let is_notes = art.lower == Lower::Notes;
                art.lower = if is_notes { Lower::Instrument } else { Lower::Notes };
            }
            SongAct::LowerKeys | SongAct::HigherKeys => {
                art.octave += if self == SongAct::HigherKeys { 1 } else { -1 };
                app.change_song(SongEditor::lift_all);
            }
            SongAct::Export => app.export_wav(),
            SongAct::Copy | SongAct::Cut => {
                if let Some(notes) = app.song().map(SongEditor::chosen_notes) {
                    app.song_art.notes = notes;
                }
                if self == SongAct::Cut {
                    app.change_song(SongEditor::delete_notes);
                }
            }
            SongAct::Paste => {
                let (notes, snap) = (art.notes.clone(), art.snap);
                app.change_song(|it| it.paste(&notes, snap));
            }
            SongAct::Again => {
                let snap = art.snap;
                app.change_song(|it| it.repeat_chosen(snap));
            }
            _ => app.change_song(|it| match self {
                SongAct::Play => it.play_or_stop(),
                SongAct::Start => it.go_to(0.0),
                SongAct::Repeat => it.turn_repeating(),
                SongAct::Undo => it.undo(true),
                SongAct::Redo => it.undo(false),
                SongAct::Delete if it.notes.is_empty() => it.delete_clip(),
                SongAct::Delete => it.delete_notes(),
                SongAct::ChooseAll => it.choose_all(),
                SongAct::Throw => it.tumble(),
                SongAct::CopyPattern => it.copy_pattern(),
                SongAct::DeleteTrack => it.delete_track(),
                _ => {}
            }),
        }
    }
}

/// The keys of the computer that are those of a piano: two rows, each from a C on.
const LOW: &str = "zsxdcvgbhnjm,l.;/";
const HIGH: &str = "q2w3er5t6y7ui9o0p";
/// Those that strike a drum, one after the other.
const DRUMS: &str = "zxcvbnm,qwertyui";

/// What a letter plays: a key from the lowest one on, or a drum.
fn played(letter: char, is_drums: bool) -> Option<usize> {
    if is_drums {
        return DRUMS.find(letter);
    }
    LOW.find(letter).or_else(|| HIGH.find(letter).map(|it| it + 12))
}

/// The keys while a song is seen. Says whether it was one.
pub fn on_key(app: &mut App, event: &KeyEvent, tx: &mut Tx) -> bool {
    let mods = event.mods;
    let is_plain = !mods.cmd && !mods.alt && !mods.ctrl;
    match &event.key {
        Key::Text(typed) if is_plain => {
            let mut letters = typed.chars().flat_map(char::to_lowercase);
            let octave = app.song_art.octave;
            if let Some(letter) = letters.next()
                && let Some(editor) = app.song_mut()
                && editor.press(letter, octave)
            {
                return true;
            }
        }
        Key::Escape => {
            let Some(editor) = app.song_mut() else { return false };
            editor.lift_all();
            let had = !editor.notes.is_empty() || editor.clip.is_some();
            editor.notes.clear();
            editor.clip = None;
            return had;
        }
        Key::Left | Key::Right | Key::Up | Key::Down if is_plain => {
            let step = if mods.shift { lumen::synth::BAR } else { app.song_art.snap.max(1) };
            let rows = if mods.shift { 12 } else { 1 };
            let by = match event.key {
                Key::Left => [-i64::from(step), 0],
                Key::Right => [i64::from(step), 0],
                Key::Up => [0, -rows],
                _ => [0, rows],
            };
            return app.song_mut().is_some_and(|it| it.move_by(by));
        }
        _ => {}
    }
    match SongAct::of(event, tx.key_base()) {
        Some(act) => {
            act.run(app, tx);
            true
        }
        None => false,
    }
}

impl SongEditor {
    /// Strikes what a key of the computer plays, until it is let go. Says whether it plays
    /// something.
    pub fn press(&mut self, letter: char, octave: i32) -> bool {
        if self.held.contains_key(&letter) {
            // It only comes again because it is still held.
            return true;
        }
        let Some(place) = played(letter, self.pads().is_some()) else { return false };
        let key = match self.pads() {
            Some(pads) => pads.get(place).map(|it| it.key),
            None => u8::try_from((octave + 1) * 12 + place as i32).ok().filter(|it| *it < 128),
        };
        if let Some(key) = key {
            if self.pads().is_some() {
                self.pad = place;
            }
            self.held.insert(letter, (self.track, key));
            self.desk.press(self.track, key, 0.8);
        }
        true
    }

    /// Lets go of what a key plays.
    pub fn lift(&mut self, letter: char) {
        if let Some((track, key)) = self.held.remove(&letter) {
            self.desk.lift(track, key);
        }
    }

    pub fn lift_all(&mut self) {
        for (track, key) in std::mem::take(&mut self.held).into_values() {
            self.desk.lift(track, key);
        }
    }

    /// Is silent, as when another file is shown.
    pub fn hold(&mut self) {
        self.lift_all();
        if !self.is_still {
            self.desk.stop();
        }
    }
}
