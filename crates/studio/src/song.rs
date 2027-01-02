//! A song or a sound that is open: what is chosen in it, what is seen of it, and what plays it.

pub mod demo;
pub mod desk;
pub mod make;
pub mod presets;
pub mod tumbler;

use crate::view::song::{Held, HeldClip};

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::time::Instant;

use rune::{PointerPress, Tx};

use lumen::synth::patch::SECTIONS;
use lumen::synth::song::TRACKS;
use lumen::synth::{
    BAR, BEAT, Clip, Dial, Effect, Instrument, Kind, Note, Pad, Patch, Pattern, Song, Track, Unit,
};

use crate::app::App;
use crate::document::Document;
use crate::files::Content;
use crate::saving::{Upkeep, Work};
use crate::timeline::Timeline;
use desk::Desk;

/// The lowest and the highest key that can be written.
pub const KEYS: [u8; 2] = [12, 119];
/// The longest pattern, in ticks.
const MOST: u32 = BAR * 64;

/// What is seen in the lower part of a song.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lower {
    #[default]
    Notes,
    Instrument,
}

/// One of the ten things that an instrument is made of: a section of it, or an effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Section(usize),
    Effect(Kind),
}

impl Part {
    /// All of them, in the order that the sound goes through them.
    pub fn all() -> impl Iterator<Item = Part> {
        (0..SECTIONS.len()).map(Part::Section).chain(Kind::ALL.map(Part::Effect))
    }

    pub fn name(self) -> &'static str {
        match self {
            Part::Section(at) => SECTIONS[at].name,
            Part::Effect(kind) => kind.name(),
        }
    }

    pub fn does(self) -> &'static str {
        match self {
            Part::Section(at) => SECTIONS[at].does,
            Part::Effect(kind) => kind.does(),
        }
    }

    pub fn dials(self) -> &'static [Dial] {
        match self {
            Part::Section(at) => SECTIONS[at].dials,
            Part::Effect(kind) => kind.dials(),
        }
    }

    /// Whether it can be turned off.
    pub fn has_switch(self) -> bool {
        match self {
            Part::Section(at) => Patch::switch(at).is_some(),
            Part::Effect(_) => true,
        }
    }
}

/// How the tools are set. It belongs to the app, and is the same for every song.
pub struct SongArt {
    pub lower: Lower,
    /// Which part of an instrument is on the screen.
    pub part: Part,
    /// How far apart the places are that notes go to, in ticks. 0 is anywhere.
    pub snap: u32,
    /// How tall the lower part is, or nothing before anybody has pulled it.
    pub tall: Option<f32>,
    /// The octave that the lower keys of the computer play.
    pub octave: i32,
    /// What is open, by its key, and where.
    pub popup: Option<String>,
    /// Where the menu of a track is open.
    pub menu: Option<PointerPress>,
    /// The notes that were copied last, from their first one on.
    pub notes: Vec<Note>,
    /// How long the last note was made, which the next one will be.
    pub length: u32,
    /// What a new sound begins with.
    pub first: make::Sort,
    /// Counts the sounds that were made by chance.
    pub seed: u32,
}

impl Default for SongArt {
    fn default() -> SongArt {
        SongArt {
            lower: Lower::Notes,
            part: Part::Section(0),
            snap: BEAT / 4,
            tall: None,
            octave: 4,
            popup: None,
            menu: None,
            notes: Vec::new(),
            length: BEAT / 4,
            first: make::Sort::Coin,
            seed: 1,
        }
    }
}

/// Something that a knob turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turned {
    /// A dial of the instrument that is chosen, or of one of its effects.
    Dial(Part, usize),
    /// How loud a track is.
    Volume(usize),
    /// How loud all of it is.
    Whole,
}

const VOLUME: Dial = volume("The volume of the song.");
const OF_TRACK: Dial = volume("The volume of the track.");

const fn volume(does: &'static str) -> Dial {
    Dial::new("volume", "Volume", [-60.0, 0.0, 6.0], Unit::Decibels, does).bent(0.4)
}

/// A song or a sound that is open.
pub struct SongEditor {
    pub document: Document<Song>,
    pub desk: Desk,
    /// Whether it is a sound, which has one instrument and one pattern.
    pub is_sound: bool,
    pub track: usize,
    pub pattern: usize,
    pub pad: usize,
    /// The notes that are chosen, by where they are and their keys.
    pub notes: BTreeSet<(u32, u8)>,
    /// The clip that is chosen.
    pub clip: Option<usize>,
    pub roll: Timeline,
    pub lanes: Timeline,
    /// How far down the tracks are scrolled, in points.
    pub scrolled: Rc<Cell<f32>>,
    /// How far up what a knob turns is, while it is pulled, and where the pointer was.
    pub pulled: [f32; 2],
    /// The keys of the computer that are held, and what each of them plays.
    pub held: BTreeMap<char, (usize, u8)>,
    /// What the pointer holds of the notes, and of the clips.
    pub held_notes: Held,
    pub held_clip: HeldClip,
    /// Which notes were chosen when they were taken.
    held_from: Option<BTreeSet<(u32, u8)>>,
    /// How often notes were thrown in.
    throws: u32,
    /// Where a sound's own shape is known from: its revision, and the shape.
    pub shape: (u64, Vec<[f32; 2]>, f32),
    /// How long something was heard, in seconds.
    pub time: f32,
    last: Option<Instant>,
    /// A key that was only tapped, and is let go by itself.
    tapped: Option<(usize, u8, Instant)>,
    /// Whether what is seen stands still, for a picture.
    pub is_still: bool,
    pub upkeep: Upkeep,
}

impl SongEditor {
    pub fn new(song: Song, is_sound: bool) -> SongEditor {
        let document = Document::new(song);
        let desk = Desk::new(document.shared());
        let mut editor = SongEditor {
            document,
            desk,
            is_sound,
            track: 0,
            pattern: 0,
            pad: 0,
            notes: BTreeSet::new(),
            clip: None,
            roll: Timeline::new(0.5, [0.05, 4.0]),
            lanes: Timeline::new(0.11, [0.008, 1.5]),
            scrolled: Rc::default(),
            pulled: [0.0; 2],
            held: BTreeMap::new(),
            held_notes: Held::Nothing,
            held_clip: HeldClip::Nothing,
            held_from: None,
            throws: 0,
            shape: (u64::MAX, Vec::new(), 0.0),
            time: 0.0,
            last: None,
            tapped: None,
            is_still: false,
            upkeep: Upkeep::default(),
        };
        editor.desk.player().is_repeating = !is_sound;
        editor.show_notes();
        editor.draw_shape();
        editor
    }

    pub fn song(&self) -> &Song {
        self.document.now()
    }

    pub fn track(&self) -> Option<&Track> {
        self.song().tracks.get(self.track)
    }

    pub fn pattern(&self) -> Option<&Pattern> {
        self.track()?.patterns.get(self.pattern)
    }

    /// The instrument whose dials are seen: that of the track, or of the drum that is chosen.
    pub fn patch(&self) -> Option<&Patch> {
        self.track()?.instrument.patch(self.pad)
    }

    /// The drums of the track, if it has some.
    pub fn pads(&self) -> Option<&[Pad]> {
        match &self.track()?.instrument {
            Instrument::Kit(pads) => Some(pads),
            Instrument::Synth(_) => None,
        }
    }

    /// What the dials of a part are on.
    pub fn values(&self, part: Part) -> &[f32] {
        match part {
            Part::Section(at) => self.patch().map_or(&[], |it| it.section(at)),
            Part::Effect(kind) => self.effect(kind).map_or(&[], |it| &it.values),
        }
    }

    fn effect(&self, kind: Kind) -> Option<&Effect> {
        Some(&self.track()?.effects[kind as usize])
    }

    /// Whether a part does anything now.
    pub fn is_on(&self, part: Part) -> bool {
        match part {
            Part::Section(at) => self.patch().is_some_and(|it| it.is_on(at)),
            Part::Effect(kind) => self.effect(kind).is_some_and(|it| it.is_on),
        }
    }

    // Changing it.

    /// Does something to the song, as one step.
    pub fn edit(&mut self, name: &str, change: impl FnOnce(&mut Song)) {
        if self.document.edit(name, change) {
            self.follow();
        }
    }

    /// The same for what is pulled: it is one step until it is let go.
    pub fn pull(&mut self, name: &str, change: impl FnOnce(&mut Song)) {
        if self.document.pull(name, change) {
            self.follow();
        }
    }

    /// What was pulled was let go.
    pub fn settle(&mut self) {
        self.held_from = None;
        self.document.settle();
        self.hear_change();
    }

    pub fn undo(&mut self, is_back: bool) {
        self.document.go(is_back);
        self.follow();
    }

    /// A sound that was changed is heard at once, unless it is going round already.
    fn hear_change(&mut self) {
        let is_new = self.is_sound && self.shape.0 != self.document.revision();
        self.draw_shape();
        if is_new && !(self.desk.player().is_playing() && self.is_repeating()) {
            self.play_anew();
        }
    }

    /// Has the player play what is there now, and lets go of what isn't there any more.
    fn follow(&mut self) {
        self.desk.change(self.document.shared());
        let tracks = self.song().tracks.len();
        self.track = self.track.min(tracks.saturating_sub(1));
        let patterns = self.track().map_or(0, |it| it.patterns.len());
        self.pattern = self.pattern.min(patterns.saturating_sub(1));
        let pads = self.pads().map_or(0, <[Pad]>::len);
        self.pad = self.pad.min(pads.saturating_sub(1));
        let clips = self.track().map_or(0, |it| it.clips.len());
        self.clip = self.clip.filter(|clip| *clip < clips);
        let there: BTreeSet<_> =
            self.pattern().iter().flat_map(|it| &it.notes).map(|it| (it.at, it.key)).collect();
        self.notes.retain(|note| there.contains(note));
        if !self.document.is_busy() {
            self.hear_change();
        }
    }

    /// Puts another song in its place, as one step.
    pub fn take(&mut self, name: &str, song: Song) {
        self.edit(name, |it| *it = song);
        self.show_notes();
    }

    /// Goes on with what was put aside.
    pub fn go_on_with(&mut self, song: Song) {
        self.document.take(song);
        self.draw_shape();
        self.follow();
    }

    /// Does something to the notes that are seen, which are in order after it.
    pub fn change_notes(&mut self, name: &str, is_pull: bool, change: impl FnOnce(&mut Pattern)) {
        let (track, pattern) = (self.track, self.pattern);
        let act = |song: &mut Song| {
            let track = song.tracks.get_mut(track);
            if let Some(pattern) = track.and_then(|it| it.patterns.get_mut(pattern)) {
                change(pattern);
                pattern.sort();
            }
        };
        if is_pull { self.pull(name, act) } else { self.edit(name, act) }
    }

    // What is turned.

    /// What a knob can do.
    pub fn dial(&self, turned: Turned) -> Dial {
        match turned {
            Turned::Dial(part, dial) => part.dials()[dial],
            Turned::Volume(_) => OF_TRACK,
            Turned::Whole => VOLUME,
        }
    }

    pub fn value(&self, turned: Turned) -> f32 {
        match turned {
            Turned::Dial(part, dial) => self.values(part).get(dial).copied().unwrap_or(0.0),
            Turned::Volume(at) => self.song().tracks.get(at).map_or(0.0, |it| it.volume),
            Turned::Whole => self.song().volume,
        }
    }

    /// Turns something. All that is done until it is let go is one step. A part that is off
    /// goes on, or nothing would be heard of it.
    pub fn turn(&mut self, turned: Turned, value: f32) {
        let dial = self.dial(turned);
        let value = dial.keep(value);
        let (track, pad) = (self.track, self.pad);
        let name = match turned {
            Turned::Dial(part, _) => format!("{} {}", part.name(), dial.name),
            Turned::Volume(at) => format!("Track {} Volume", at + 1),
            Turned::Whole => "Volume".to_owned(),
        };
        self.pull(&name, |song| match turned {
            Turned::Whole => song.volume = value,
            Turned::Volume(at) => {
                if let Some(track) = song.tracks.get_mut(at) {
                    track.volume = value;
                }
            }
            Turned::Dial(part, dial) => {
                turn_on(song, [track, pad], part, true);
                let Some(track) = song.tracks.get_mut(track) else { return };
                match part {
                    Part::Effect(kind) => track.effects[kind as usize].set(dial, value),
                    Part::Section(at) => {
                        if let Some(patch) = track.instrument.patch_mut(pad) {
                            patch.set(at, dial, value);
                        }
                    }
                }
            }
        });
    }

    /// Turns a part on or off.
    pub fn switch(&mut self, part: Part) {
        let (is_on, at) = (!self.is_on(part), [self.track, self.pad]);
        let name = format!("Turn {} {}", if is_on { "On" } else { "Off" }, part.name());
        self.edit(&name, |song| turn_on(song, at, part, is_on));
    }

    /// Does something to the instrument that is seen.
    pub fn change_patch(&mut self, name: &str, change: impl FnOnce(&mut Patch)) {
        let (track, pad) = (self.track, self.pad);
        self.edit(name, |song| {
            if let Some(patch) = song.tracks[track].instrument.patch_mut(pad) {
                change(patch);
            }
        });
    }

    // Choosing.

    pub fn choose_track(&mut self, track: usize) {
        let is_other = self.track != track;
        self.track = track.min(self.song().tracks.len().saturating_sub(1));
        if is_other {
            (self.pad, self.clip) = (0, None);
            self.notes.clear();
            self.pattern = self.track().and_then(|it| it.clips.first()).map_or(0, |it| it.pattern);
            self.show_notes();
        }
        self.desk.player().watched = track;
    }

    pub fn choose_pattern(&mut self, pattern: usize) {
        if self.pattern != pattern {
            self.pattern = pattern;
            self.notes.clear();
            self.show_notes();
        }
    }

    /// Turns to where the notes are.
    pub fn show_notes(&mut self) {
        let keys = self.pattern().map(|it| it.notes.iter().map(|it| it.key));
        let top = keys.and_then(Iterator::max).unwrap_or(72);
        self.fit_notes();
        self.roll.at = [0.0, f32::from(KEYS[1].saturating_sub(top.saturating_add(4)))];
        if self.pads().is_some() {
            self.roll.at[1] = 0.0;
        }
    }

    // Hearing it.

    pub fn is_playing(&self) -> bool {
        self.desk.player().is_playing()
    }

    pub fn play_or_stop(&mut self) {
        if self.desk.player().is_playing() {
            self.desk.stop();
            return;
        }
        if self.is_sound {
            self.desk.player().go_to(0.0);
        }
        self.desk.play();
    }

    /// Plays it from its start, as after something was made of it.
    pub fn play_anew(&mut self) {
        {
            let mut player = self.desk.player();
            player.silence();
            player.go_to(0.0);
        }
        self.desk.play();
    }

    /// Strikes a key of the track that is chosen, and lets it go soon.
    pub fn strike(&mut self, key: u8) {
        self.let_go();
        self.desk.press(self.track, key, 0.8);
        self.tapped = Some((self.track, key, Instant::now()));
    }

    fn let_go(&mut self) {
        if let Some((track, key, _)) = self.tapped.take() {
            self.desk.lift(track, key);
        }
    }

    /// Whether something moves that is to be seen.
    pub fn is_moving(&self) -> bool {
        !self.is_still && self.desk.is_heard()
    }

    /// Looks at what is heard.
    pub fn look(&mut self) {
        let now = Instant::now();
        let gone = self.last.replace(now).map_or(0.0, |it| (now - it).as_secs_f32()).min(0.1);
        if self.is_still {
            return;
        }
        if self.tapped.is_some_and(|it| it.2.elapsed().as_millis() > 240) {
            self.let_go();
        }
        self.time += gone;
        self.desk.look(gone);
        if self.is_over() {
            self.desk.stop();
            self.desk.look(0.0);
        }
    }

    /// Whether it plays on although all of it was heard.
    fn is_over(&self) -> bool {
        let player = self.desk.player();
        if !player.is_playing() || player.is_repeating {
            return false;
        }
        let song = self.song();
        let ticks = if self.is_sound {
            f64::from(self.shape.2 * song.tempo / 60.0) * f64::from(BEAT)
        } else {
            f64::from(song.length())
        };
        player.tick() >= ticks
    }

    /// Has it stand where it is after some seconds, for a picture.
    pub fn stand_at(&mut self, seconds: f32) {
        self.desk.player().watched = self.track;
        self.desk.player().play();
        self.desk.run(seconds);
        (self.time, self.is_still) = (seconds, true);
    }

    /// Works out what a whole sound looks like.
    fn draw_shape(&mut self) {
        if !self.is_sound || self.shape.0 == self.document.revision() {
            return;
        }
        const RATE: u32 = 16_000;
        let all = lumen::synth::render(&self.document.shared(), RATE, 8.0);
        let heard = all.iter().rposition(|it| it[0].abs().max(it[1].abs()) > 0.002);
        let all = &all[..heard.map_or(0, |it| it + 1)];
        let long = all.len() as f32 / RATE as f32;
        let count = 320.min(all.len().max(1));
        let part = |at: usize| {
            let part = &all[at * all.len() / count..(at + 1) * all.len() / count];
            part.iter().fold([0.0_f32; 2], |[low, high], it| {
                let it = (it[0] + it[1]) / 2.0;
                [low.min(it), high.max(it)]
            })
        };
        let mut shape: Vec<_> =
            if all.is_empty() { Vec::new() } else { (0..count).map(part).collect() };
        // It is about how it goes, so a quiet one is drawn as large as a loud one.
        let most = shape.iter().flatten().fold(0.0_f32, |most, it| most.max(it.abs()));
        for it in shape.iter_mut().flatten() {
            *it /= most.max(0.01);
        }
        self.shape = (self.document.revision(), shape, long);
    }

    /// The whole sound as a WAV.
    pub fn wav(&self) -> Vec<u8> {
        let rate = desk::RATE;
        let long = (self.song().length() as f64 / f64::from(BEAT) * 60.0
            / f64::from(self.song().tempo)) as f32;
        let all = lumen::synth::render(&self.document.shared(), rate, long + 12.0);
        let all: Vec<f32> = all.into_iter().flatten().collect();
        studio_core::wave::write(&all, 2, rate)
    }

    /// Plays from another place on.
    pub fn go_to(&mut self, tick: f64) {
        self.desk.player().go_to(tick);
        self.desk.look(0.0);
    }

    /// The same, for a place in the pattern that is seen.
    pub fn go_to_in_pattern(&mut self, tick: f32) {
        let clips = self.track().map_or(&[][..], |it| &it.clips);
        let chosen = self.clip.and_then(|at| clips.get(at));
        let clip = chosen.or_else(|| clips.iter().find(|it| it.pattern == self.pattern));
        if let Some(from) = clip.map(|it| it.at) {
            self.go_to(f64::from(from) + f64::from(tick.max(0.0)));
        }
    }

    pub fn is_repeating(&self) -> bool {
        self.desk.player().is_repeating
    }

    pub fn turn_repeating(&mut self) {
        let mut player = self.desk.player();
        player.is_repeating = !player.is_repeating;
    }

    // Tracks and clips.

    /// Another track, with one empty pattern in it.
    pub fn add_track(&mut self, name: &str, instrument: Instrument) {
        let at = self.song().tracks.len();
        if at >= TRACKS {
            return;
        }
        self.edit("Add Track", |song| {
            let mut track = Track::new(name, instrument);
            track.color = (at % 8) as u8;
            track.volume = -6.0;
            track.patterns.push(Pattern::new("", BAR));
            track.clips.push(Clip { pattern: 0, at: 0, length: BAR });
            song.tracks.push(track);
        });
        self.choose_track(at);
    }

    pub fn delete_track(&mut self) {
        let at = self.track;
        self.edit("Delete Track", |song| {
            if at < song.tracks.len() {
                song.tracks.remove(at);
            }
        });
        self.notes.clear();
    }

    /// Makes a pattern of its own at a place, a bar long.
    pub fn add_clip(&mut self, at: u32) {
        let track = self.track;
        self.edit("New Pattern", |song| {
            let track = &mut song.tracks[track];
            track.patterns.push(Pattern::new("", BAR));
            let pattern = track.patterns.len() - 1;
            track.clips.push(Clip { pattern, at, length: BAR });
        });
        self.clip = self.track().map(|it| it.clips.len() - 1);
        self.choose_pattern(self.track().map_or(0, |it| it.patterns.len() - 1));
    }

    /// The clip that is chosen once more, which is chosen then.
    pub fn copy_clip(&mut self) {
        let (track, Some(clip)) = (self.track, self.clip) else { return };
        self.edit("Duplicate Clip", |song| {
            let clips = &mut song.tracks[track].clips;
            clips.push(clips[clip]);
        });
        self.clip = self.track().map(|it| it.clips.len() - 1);
    }

    pub fn delete_clip(&mut self) {
        let (track, Some(clip)) = (self.track, self.clip.take()) else { return };
        self.edit("Delete Clip", |song| _ = song.tracks[track].clips.remove(clip));
    }

    /// Pulls the clip that is chosen.
    pub fn pull_clip(&mut self, change: impl FnOnce(&mut Clip)) {
        let (track, Some(clip)) = (self.track, self.clip) else { return };
        self.pull("Move Clip", |song| change(&mut song.tracks[track].clips[clip]));
    }

    /// Makes another pattern like the one that is seen, and has the clip that is chosen play it.
    pub fn copy_pattern(&mut self) {
        let (track, pattern, clip) = (self.track, self.pattern, self.clip);
        self.edit("Duplicate Pattern", |song| {
            let track = &mut song.tracks[track];
            let Some(new) = track.patterns.get(pattern).cloned() else { return };
            track.patterns.push(new);
            if let Some(clip) = clip.and_then(|it| track.clips.get_mut(it)) {
                clip.pattern = track.patterns.len() - 1;
            }
        });
        self.pattern = self.track().map_or(0, |it| it.patterns.len().saturating_sub(1));
    }

    // Keys and notes.

    /// What the other tracks play while the pattern that is seen is played.
    pub fn others(&self) -> Vec<Note> {
        let Some((track, pattern)) = self.track().zip(self.pattern()) else { return Vec::new() };
        let chosen = self.clip.and_then(|at| track.clips.get(at));
        let clip = chosen.or_else(|| track.clips.iter().find(|it| it.pattern == self.pattern));
        let Some(from) = clip.map(|it| it.at) else { return Vec::new() };
        let mut all = Vec::new();
        for (at, other) in self.song().tracks.iter().enumerate() {
            if at == self.track || matches!(other.instrument, Instrument::Kit(_)) {
                continue;
            }
            for clip in
                other.clips.iter().filter(|it| it.at < from + pattern.length && it.end() > from)
            {
                let Some(its) = other.patterns.get(clip.pattern) else { continue };
                let mut again = clip.at;
                while again < clip.end() {
                    for note in &its.notes {
                        let when = again + note.at;
                        if when >= from && when < (from + pattern.length).min(clip.end()) {
                            all.push(Note { at: when - from, ..*note });
                        }
                    }
                    again += its.length.max(1);
                }
            }
        }
        all
    }

    /// Moves the notes that are chosen from where they were, by ticks and by rows.
    pub fn move_from(&mut self, all: &[Note], by: i64, down: i64, rows: &[u8]) {
        let chosen = match &self.held_from {
            Some(chosen) => chosen.clone(),
            None => {
                self.held_from = Some(self.notes.clone());
                self.notes.clone()
            }
        };
        let mut now = BTreeSet::new();
        let moved = |note: &Note| {
            if !chosen.contains(&(note.at, note.key)) {
                return *note;
            }
            let row = rows.iter().position(|it| *it == note.key).unwrap_or(0) as i64;
            let row = (row + down).clamp(0, rows.len() as i64 - 1) as usize;
            let at = (i64::from(note.at) + by).max(0) as u32;
            Note { at, key: rows.get(row).copied().unwrap_or(note.key), ..*note }
        };
        let notes: Vec<Note> = all.iter().map(moved).collect();
        for (before, note) in all.iter().zip(&notes) {
            if chosen.contains(&(before.at, before.key)) {
                now.insert((note.at, note.key));
            }
        }
        self.notes.extend(&now);
        self.change_notes("Move Notes", true, |it| it.notes = notes);
        self.notes = now;
    }

    /// Makes the notes that are chosen longer than they were. Answers how long the last is.
    pub fn stretch_from(&mut self, all: &[Note], by: i64, snap: u32) -> Option<u32> {
        let least = i64::from(if snap == 0 { 3 } else { snap });
        let chosen = self.notes.clone();
        let mut last = None;
        let mut notes = all.to_vec();
        for note in notes.iter_mut().filter(|it| chosen.contains(&(it.at, it.key))) {
            note.length = (i64::from(note.length) + by).max(least.min(note.length.into())) as u32;
            last = Some(note.length);
        }
        let name = if self.document.is_busy() { "Draw Note" } else { "Note Length" };
        self.change_notes(name, true, |it| it.notes = notes);
        last
    }

    /// The notes that are chosen, from the first one on.
    pub fn chosen_notes(&self) -> Vec<Note> {
        let notes = self.pattern().into_iter().flat_map(|it| &it.notes);
        let chosen: Vec<Note> =
            notes.filter(|it| self.notes.contains(&(it.at, it.key))).copied().collect();
        let first = chosen.iter().map(|it| it.at).min().unwrap_or(0);
        chosen.into_iter().map(|it| Note { at: it.at - first, ..it }).collect()
    }

    pub fn choose_all(&mut self) {
        self.notes =
            self.pattern().into_iter().flat_map(|it| &it.notes).map(|it| (it.at, it.key)).collect();
    }

    /// Puts notes in from a place on, which are chosen then. Those that don't fit are left out.
    fn put(&mut self, name: &str, notes: &[Note], from: u32) {
        let length = self.pattern().map_or(0, |it| it.length);
        let moved = notes.iter().map(|it| Note { at: it.at + from, ..*it });
        let new: Vec<Note> = moved.filter(|it| it.at < length).collect();
        if new.is_empty() {
            return;
        }
        let there: BTreeSet<_> = new.iter().map(|it| (it.at, it.key)).collect();
        self.change_notes(name, false, |it| {
            it.notes.retain(|it| !there.contains(&(it.at, it.key)));
            it.notes.extend(new);
        });
        self.notes = there;
    }

    /// Puts notes in where the pattern is played now, or at its start.
    pub fn paste(&mut self, notes: &[Note], snap: u32) {
        let tick = self.desk.seen.tick as u32;
        let here = self.track().and_then(|it| it.playing(tick));
        let here = here.filter(|it| it.0.pattern == self.pattern).map_or(0, |it| it.2);
        self.put("Paste", notes, here / snap.max(1) * snap.max(1));
    }

    /// What is chosen once more, right after it: notes, or a clip.
    pub fn repeat_chosen(&mut self, snap: u32) {
        let (track, clip) = (self.track, self.clip);
        if !self.notes.is_empty() {
            let first = self.notes.first().map_or(0, |it| it.0);
            let notes = self.chosen_notes();
            let long = notes.iter().map(Note::end).max().unwrap_or(0);
            self.put("Duplicate Notes", &notes, first + long.next_multiple_of(snap.max(1)));
        } else if let Some(clip) = clip {
            self.edit("Duplicate Clip", |song| {
                let clips = &mut song.tracks[track].clips;
                let it = clips[clip];
                clips.push(Clip { at: it.end(), ..it });
            });
            self.clip = self.track().map(|it| it.clips.len() - 1);
        }
    }

    /// Moves the notes that are chosen by ticks and by rows. Says whether there are some.
    pub fn move_by(&mut self, [by, down]: [i64; 2]) -> bool {
        let Some(pattern) = self.pattern().filter(|_| !self.notes.is_empty()) else { return false };
        let all = pattern.notes.clone();
        let first = self.notes.first().map_or(0, |it| i64::from(it.0));
        let rows: Vec<u8> = self.rows().into_iter().map(|it| it.0).collect();
        self.move_from(&all, by.max(-first), down, &rows);
        self.settle();
        if let Some((_, key)) = self.notes.first().copied().filter(|_| down != 0) {
            self.strike(key);
        }
        true
    }

    pub fn delete_notes(&mut self) {
        let chosen = std::mem::take(&mut self.notes);
        self.change_notes("Delete Notes", false, |it| {
            it.notes.retain(|it| !chosen.contains(&(it.at, it.key)));
        });
    }

    /// Throws notes into the pattern, as balls that jump in a drum that turns.
    pub fn tumble(&mut self) {
        self.throws += 1;
        let seed = self.throws;
        let song = self.song();
        let Some(pattern) = self.pattern() else { return };
        let keys: Vec<u8> = match self.pads() {
            Some(pads) => pads.iter().map(|it| it.key).collect(),
            None => (57..=81).filter(|it| song.is_in_scale(*it)).collect(),
        };
        let notes = tumbler::throw(seed, pattern.length, &keys);
        self.edit_notes_to("Randomize Notes", notes);
    }

    fn edit_notes_to(&mut self, name: &str, notes: Vec<Note>) {
        self.notes = notes.iter().map(|it| (it.at, it.key)).collect();
        let chosen = self.notes.clone();
        self.change_notes(name, false, |it| it.notes = notes);
        self.notes = chosen;
        self.show_notes();
    }

    /// The rows of the notes, from the top: their keys, and what they are called.
    pub fn rows(&self) -> Vec<(u8, String)> {
        if let Some(pads) = self.pads() {
            return pads.iter().map(|it| (it.key, it.name.clone())).collect();
        }
        (KEYS[0]..=KEYS[1]).rev().map(|key| (key, name_of(key))).collect()
    }

    /// Makes the pattern that is seen longer or shorter.
    pub fn set_length(&mut self, length: u32) {
        let length = length.clamp(BEAT, MOST);
        let (is_sound, track, number) = (self.is_sound, self.track, self.pattern);
        let Some(before) = self.pattern().map(|it| it.length) else { return };
        self.edit("Length", |song| {
            let Some(track) = song.tracks.get_mut(track) else { return };
            if let Some(pattern) = track.patterns.get_mut(number) {
                pattern.length = length;
            }
            // Where it was heard once, it is still heard once, as far as there is room.
            let starts: Vec<u32> = track.clips.iter().map(|it| it.at).collect();
            for clip in &mut track.clips {
                if is_sound || (clip.pattern == number && clip.length == before) {
                    let next = starts.iter().filter(|it| **it > clip.at).min();
                    let room = next.map_or(length, |it| it - clip.at);
                    clip.length = if is_sound { length } else { length.min(room) };
                }
            }
        });
        self.fit_notes();
    }

    /// Makes the pattern as wide as there is room for in most windows.
    fn fit_notes(&mut self) {
        let long = self.pattern().map_or(BAR, |it| it.length).max(1);
        self.roll.begin((540.0 / long as f32).clamp(0.5, 1.4));
    }
}

/// Turns a part of an instrument on or off, by its track and its pad.
fn turn_on(song: &mut Song, [track, pad]: [usize; 2], part: Part, is_on: bool) {
    let Some(track) = song.tracks.get_mut(track) else { return };
    match part {
        Part::Effect(kind) => track.effects[kind as usize].is_on = is_on,
        Part::Section(at) => {
            if let Some((patch, switch)) = track.instrument.patch_mut(pad).zip(Patch::switch(at)) {
                patch.set(at, switch, if is_on { 1.0 } else { 0.0 });
            }
        }
    }
}

/// What a key is called: `C4` is the one in the middle.
pub fn name_of(key: u8) -> String {
    let name = lumen::synth::file::KEYS[usize::from(key % 12)];
    format!("{name}{}", i32::from(key / 12) - 1)
}

/// Whether a key of a piano is a black one.
pub fn is_black(key: u8) -> bool {
    [1, 3, 6, 8, 10].contains(&(key % 12))
}

impl Work for SongEditor {
    fn is_changed(&self) -> bool {
        self.document.is_changed()
    }

    fn revision(&self) -> u64 {
        self.document.revision()
    }

    fn is_busy(&self) -> bool {
        self.document.is_busy()
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        Ok(lumen::synth::file::write(self.song()).into_bytes())
    }

    fn upkeep(&self) -> &Upkeep {
        &self.upkeep
    }

    fn upkeep_mut(&mut self) -> &mut Upkeep {
        &mut self.upkeep
    }
}

impl App {
    /// The song that is seen, or the sound.
    pub fn song(&self) -> Option<&SongEditor> {
        match &self.opened()?.content {
            Content::Song(it) => Some(it),
            _ => None,
        }
    }

    pub fn song_mut(&mut self) -> Option<&mut SongEditor> {
        match &mut self.tabs.shown_mut()?.opened.content {
            Content::Song(it) => Some(it),
            _ => None,
        }
    }

    /// Has another sound in the place of the one that is seen, and plays it.
    pub fn make_sound(&mut self, make: impl FnOnce(&Song, u32) -> Song, name: &str) {
        self.song_art.seed = self.song_art.seed.wrapping_add(1);
        let seed = self.song_art.seed;
        self.change_song(|editor| {
            let song = make(editor.song(), seed);
            editor.take(name, song);
        });
    }

    /// The folder that a new sound or song goes to: where the others are, or the pictures.
    pub fn songs_folder(&self, is_sound: bool) -> String {
        if let Some(folder) = &self.explorer.new_in {
            return folder.clone();
        }
        if let Some(home) = self.home_for(if is_sound { "sounds" } else { "music" }) {
            return home;
        }
        let mut files = self.project.iter().flat_map(|it| &it.files);
        let other = files.clone().find(|it| it.is_song());
        match other.or_else(|| files.find(|it| it.kind == studio_core::Kind::Sound)) {
            Some(it) => it.folder().to_owned(),
            None => self.resources_folder(),
        }
    }

    fn song_path(&self, is_sound: bool) -> String {
        let (folder, name) = (self.songs_folder(is_sound), self.typed.text.trim());
        let name = format!("{name}.{}", if is_sound { "sound" } else { "song" });
        if folder.is_empty() { name } else { format!("{folder}/{name}") }
    }

    /// Why a new one can't have the name that is typed.
    pub fn why_no_song(&self, is_sound: bool) -> Option<String> {
        let name = self.typed.text.trim();
        let place = self.project.as_ref()?.folder.join(self.song_path(is_sound));
        let is_there = || place.exists().then(|| format!("`{name}` already exists."));
        crate::saving::why_no_name(name).or_else(is_there)
    }

    /// Makes the one that was asked for, and shows it.
    pub fn make_song(&mut self, is_sound: bool, tx: &mut Tx) {
        self.no_game = self.why_no_song(is_sound);
        let Some(folder) = self.project.as_ref().map(|it| it.folder.clone()) else { return };
        if self.no_game.is_some() {
            return;
        }
        let song = if is_sound { make::make(self.song_art.first, 1) } else { make::band() };
        let path = self.song_path(is_sound);
        let text = lumen::synth::file::write(&song);
        if let Err(why) = studio_core::write_file(&folder.join(&path), text.as_bytes()) {
            return self.no_game = Some(format!("can't write `{path}`: {why}"));
        }
        self.show_over(None, tx);
        self.catch_up();
        self.open_file(&crate::saving::file_at(&folder, &path));
        self.tabs.keep(&path);
        self.note_made(&[path], if is_sound { "New Sound" } else { "New Song" });
    }

    /// Writes the sound that is seen as a WAV beside it.
    pub fn export_wav(&mut self) {
        let path = self.shown_path().to_owned();
        let Some((folder, wav)) =
            self.project.as_ref().map(|it| it.folder.clone()).zip(self.song().map(SongEditor::wav))
        else {
            return;
        };
        let name = format!("{}.wav", path.rsplit_once('.').map_or(&*path, |it| it.0));
        // A recording that somebody else made is never written over.
        if std::fs::read(folder.join(&name)).is_ok_and(|it| !studio_core::wave::is_ours(&it)) {
            self.art.note = Some(format!(
                "can't write `{name}`: another sound already uses that \
                name"
            ));
            return;
        }
        match studio_core::write_file(&folder.join(&name), &wav) {
            Ok(()) => {
                (self.art.note, self.art.said) = (None, Some(format!("Exported `{name}`.")));
                self.catch_up();
            }
            Err(why) => self.art.note = Some(format!("can't write `{name}`: {why}")),
        }
    }

    /// Does something with the song that is seen.
    pub fn change_song(&mut self, act: impl FnOnce(&mut SongEditor)) {
        if let Some(editor) = self.song_mut() {
            act(editor);
        }
    }
}
