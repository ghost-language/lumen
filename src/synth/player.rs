//! Plays a song, and the keys that somebody presses beside it.

use super::effect::{Limiter, Working};
use super::patch::{ARP_AT, COUNT, Patch, Spot, WHOLE_AT, arp, beats, whole};
use super::song::{Clip, Effect, Note, Place, Song, Track};
use super::trick::{Trick, Tricks};
use super::voice::{Around, Voice, glide, sides};
use super::{BEAT, BLOCK, Chance, gain};
use std::collections::HashMap;
use std::sync::Arc;

/// How many notes a track can have at once.
const MOST: usize = 24;
/// How many samples are kept to be looked at.
pub const SEEN: usize = 4096;

/// A file that an instrument plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    /// Samples a second.
    pub rate: u32,
    /// The left and the right.
    pub frames: Vec<[f32; 2]>,
}

/// All of them, by the paths that instruments know them by.
pub type Samples = HashMap<String, Arc<Sample>>;

/// A key that is held for an arpeggio.
#[derive(Clone, Copy, Debug)]
struct Held {
    key: u8,
    touch: f32,
    ends: Option<f64>,
}

/// A track at work.
struct Lane {
    voices: Vec<Voice>,
    effects: Vec<Working>,
    loud: [f32; 2],
    /// How loud it is at its loudest, which falls slowly.
    level: [f32; 2],
    /// The key that was struck last, for the next one to slide from.
    last: Option<f32>,
    held: Vec<Held>,
    /// How many steps of an arpeggio went by.
    steps: i64,
    /// For how many blocks there was nothing.
    quiet: u32,
    /// The dials that curves turn in this block.
    turned: Vec<(Spot, f32)>,
}

impl Lane {
    fn new() -> Lane {
        Lane {
            voices: Vec::with_capacity(MOST + 1),
            effects: Vec::new(),
            loud: [0.0; 2],
            level: [0.0; 2],
            last: None,
            held: Vec::new(),
            steps: 0,
            quiet: 0,
            turned: Vec::new(),
        }
    }
}

/// What can be seen of a player, for a picture of it.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    /// Where it is, in ticks.
    pub tick: f64,
    /// Whether it plays.
    pub is_playing: bool,
    /// How loud each track is, left and right.
    pub levels: Vec<[f32; 2]>,
    /// How loud all of it is.
    pub level: [f32; 2],
    /// How much the last limiter holds back, from 1 to nearly nothing.
    pub held: f32,
    /// The keys that are heard, for each track, as bits.
    pub keys: Vec<u128>,
    /// What came out last, oldest first.
    pub heard: Vec<[f32; 2]>,
    /// The same, only of the track that is looked at.
    pub alone: Vec<[f32; 2]>,
    /// What every dial is on for the newest note of that track.
    pub values: Option<[f32; COUNT]>,
    /// How old its notes are, and when they were let go, in seconds. The newest is last.
    pub ages: Vec<(f32, Option<f32>)>,
    /// What each of its effects does now, as [`Working::now`].
    pub effects: Vec<f32>,
    /// The same, of those of the song.
    pub all: Vec<f32>,
    /// How fast the tape runs: 1, less while it is stopped, and less than 0 backwards.
    pub speed: f32,
}

/// Plays a song.
pub struct Player {
    rate: f32,
    song: Arc<Song>,
    samples: Arc<Samples>,
    lanes: Vec<Lane>,
    effects: Vec<Working>,
    limiter: Limiter,
    tick: f64,
    /// How many beats went by, whether it plays or not.
    beats: f64,
    is_playing: bool,
    /// Whether it goes on at the start of what is repeated, or of the song.
    pub is_repeating: bool,
    loud: [f32; 2],
    level: [f32; 2],
    held: f32,
    chance: Chance,
    count: u32,
    block: [[f32; 2]; BLOCK],
    /// How much of the block was taken.
    taken: usize,
    /// Another tempo than that of the song, for games.
    pub tempo: Option<f32>,
    /// What is done to all of it, for as long as somebody holds it.
    pub trick: Option<Trick>,
    tricks: Tricks,
    /// The track that is looked at.
    pub watched: usize,
    /// How loud each track is made besides, for games. 1 is as it is in the song.
    pub volumes: Vec<f32>,
    heard: [Vec<[f32; 2]>; 2],
    at: usize,
}

impl Player {
    /// One for so many samples a second.
    pub fn new(rate: u32, song: Arc<Song>, samples: Arc<Samples>) -> Player {
        let mut player = Player {
            rate: rate as f32,
            song: Arc::default(),
            samples,
            lanes: Vec::new(),
            effects: Vec::new(),
            limiter: Limiter::default(),
            tick: 0.0,
            beats: 0.0,
            is_playing: false,
            is_repeating: false,
            loud: [0.0; 2],
            level: [0.0; 2],
            held: 1.0,
            chance: Chance::new(7),
            count: 0,
            block: [[0.0; 2]; BLOCK],
            taken: BLOCK,
            tempo: None,
            trick: None,
            tricks: Tricks::default(),
            watched: 0,
            volumes: Vec::new(),
            heard: [vec![[0.0; 2]; SEEN], vec![[0.0; 2]; SEEN]],
            at: 0,
        };
        player.change(song);
        player
    }

    /// Plays another song, or the same one after a change. What is heard goes on.
    pub fn change(&mut self, song: Arc<Song>) {
        self.lanes.resize_with(song.tracks.len(), Lane::new);
        self.volumes.resize(song.tracks.len(), 1.0);
        for (lane, track) in self.lanes.iter_mut().zip(&song.tracks) {
            put_to_work(&mut lane.effects, &track.effects, self.rate);
            lane.voices.retain(|voice| track.instrument.patch(voice.pad).is_some());
            lane.quiet = 0;
        }
        put_to_work(&mut self.effects, &song.effects, self.rate);
        self.song = song;
    }

    /// Has other files for its instruments.
    pub fn change_samples(&mut self, samples: Arc<Samples>) {
        self.samples = samples;
    }

    /// What it plays.
    pub fn song(&self) -> &Arc<Song> {
        &self.song
    }

    /// Where it is, in ticks.
    pub fn tick(&self) -> f64 {
        self.tick
    }

    /// Whether it plays.
    pub fn is_playing(&self) -> bool {
        self.is_playing
    }

    /// Goes to a tick.
    pub fn go_to(&mut self, tick: f64) {
        self.tick = tick.max(0.0);
        self.let_go();
    }

    /// Plays from where it is.
    pub fn play(&mut self) {
        self.is_playing = true;
    }

    /// Holds it, and lets go of every key.
    pub fn stop(&mut self) {
        self.is_playing = false;
        self.let_go();
    }

    /// Ends every sound at once, with its echoes.
    pub fn silence(&mut self) {
        for (lane, track) in self.lanes.iter_mut().zip(&self.song.tracks) {
            *lane = Lane::new();
            put_to_work(&mut lane.effects, &track.effects, self.rate);
        }
        self.effects.clear();
        put_to_work(&mut self.effects, &self.song.effects, self.rate);
    }

    fn let_go(&mut self) {
        for lane in &mut self.lanes {
            // What somebody plays beside it stays.
            lane.voices.iter_mut().filter(|it| it.ends.is_some()).for_each(Voice::let_go);
            lane.held.retain(|held| held.ends.is_none());
        }
    }

    /// Strikes a key of a track, until it is let go.
    pub fn press(&mut self, track: usize, key: u8, touch: f32) {
        self.strike(track, key, touch, false, None);
    }

    /// Lets go of a key.
    pub fn lift(&mut self, track: usize, key: u8) {
        let Some(lane) = self.lanes.get_mut(track) else { return };
        lane.held.retain(|held| held.key != key || held.ends.is_some());
        lane.voices
            .iter_mut()
            .filter(|voice| voice.key == key && voice.ends.is_none())
            .for_each(Voice::let_go);
    }

    /// Lets go of every key that somebody holds.
    pub fn lift_all(&mut self) {
        for lane in &mut self.lanes {
            lane.held.retain(|held| held.ends.is_some());
            lane.voices.iter_mut().filter(|it| it.ends.is_none()).for_each(Voice::let_go);
        }
    }

    /// Whether anything can still be heard.
    pub fn is_heard(&self) -> bool {
        self.is_playing || self.is_loud()
    }

    /// Whether anything sounds right now, or is about to end.
    pub fn is_loud(&self) -> bool {
        self.level.iter().any(|level| *level > 0.000_3)
            || self.lanes.iter().any(|lane| !lane.voices.is_empty())
    }

    fn strike(&mut self, track: usize, key: u8, touch: f32, slides: bool, ends: Option<f64>) {
        let Some(patch) = self.song.tracks.get(track).and_then(|it| it.instrument.plays(key))
        else {
            return;
        };
        if patch.1.get(Spot::new(ARP_AT, arp::ORDER)) >= 1.0 {
            let lane = &mut self.lanes[track];
            if lane.held.is_empty() {
                // The first one is heard at once.
                lane.steps = -1;
            }
            lane.held.retain(|held| held.key != key);
            lane.held.push(Held { key, touch, ends });
        } else {
            self.start(track, key, touch, slides, ends);
        }
    }

    fn start(&mut self, track: usize, key: u8, touch: f32, slides: bool, ends: Option<f64>) {
        let song = Arc::clone(&self.song);
        let Some(instrument) = song.tracks.get(track).map(|it| &it.instrument) else { return };
        let Some((pad, patch, sounds)) = instrument.plays(key) else { return };
        let lane = &mut self.lanes[track];
        let keys = patch.get(Spot::new(WHOLE_AT, whole::KEYS)) as usize;
        let is_slide = slides || keys == 2;
        if is_slide && let Some(voice) = lane.voices.iter_mut().rev().find(|it| it.is_held()) {
            voice.slide(key, sounds);
            voice.ends = ends;
            lane.last = Some(sounds.into());
            return;
        }
        if keys > 0 {
            lane.voices.iter_mut().for_each(Voice::cut);
        }
        if let super::Instrument::Kit(pads) = instrument {
            let choke = pads[pad].choke;
            for voice in &mut lane.voices {
                let other = pads.get(voice.pad).map_or(0, |pad| pad.choke);
                if voice.pad == pad || (choke > 0 && other == choke) {
                    voice.cut();
                }
            }
        }
        if lane.voices.len() >= MOST {
            // The oldest one makes room, best of all one that was let go.
            let at = lane.voices.iter().position(|voice| !voice.is_held()).unwrap_or(0);
            lane.voices.remove(at);
        }
        self.count = self.count.wrapping_add(1);
        let from = lane.last.filter(|_| is_slide);
        let mut voice = Voice::new(patch, key, sounds, touch, from, self.count);
        (voice.pad, voice.ends) = (pad, ends);
        lane.last = Some(sounds.into());
        lane.voices.push(voice);
        lane.quiet = 0;
    }

    /// Strikes what begins from one tick to another.
    fn sequence(&mut self, from: f64, to: f64) {
        let song = Arc::clone(&self.song);
        for (at, track) in song.tracks.iter().enumerate() {
            for clip in &track.clips {
                // A note that swings comes a little after its place.
                if f64::from(clip.at) >= to || f64::from(clip.end() + BEAT) <= from {
                    continue;
                }
                let Some(pattern) = track.patterns.get(clip.pattern) else { continue };
                if pattern.length == 0 {
                    continue;
                }
                let first = ((from - f64::from(clip.at) - f64::from(BEAT)).max(0.0) as u32)
                    / pattern.length;
                let last = ((to - f64::from(clip.at)).max(0.0) as u32) / pattern.length;
                for time in first..=last {
                    let start = clip.at + time * pattern.length;
                    // One that is outside of a pattern that was made shorter waits there.
                    for note in pattern.notes.iter().filter(|note| note.at < pattern.length) {
                        self.play_note(at, track, note, (clip, start), [from, to]);
                    }
                }
            }
        }
    }

    /// Strikes a note if it begins between two ticks. `start` is where its pattern begins this
    /// time.
    fn play_note(
        &mut self,
        at: usize,
        track: &Track,
        note: &Note,
        (clip, start): (&Clip, u32),
        [from, to]: [f64; 2],
    ) {
        let end = clip.end();
        let times = u32::from(note.times.max(1));
        let long = f64::from(note.length) / f64::from(times);
        let late = f64::from(self.song.swing) * f64::from(BEAT / 8);
        for time in 0..times {
            let place = f64::from(start + note.at) + f64::from(time) * long;
            if place >= f64::from(end) {
                return;
            }
            // Every second sixteenth is late.
            let is_late = (place / f64::from(BEAT / 4)).floor() as i64 % 2 == 1;
            let place = if is_late { place + late } else { place };
            if place < from || place >= to {
                continue;
            }
            let top = track.playing((place as u32).min(end - 1));
            let is_top = top.is_some_and(|(top, ..)| std::ptr::eq(top, clip));
            if is_top && (note.chance >= 1.0 || self.chance.part() < note.chance) {
                let ends = (place + long).min(f64::from(end));
                self.strike(at, note.key, note.touch, note.slides && time == 0, Some(ends));
            }
        }
    }

    /// Lets go of what ends before a tick, and has arpeggios go on.
    fn turn(&mut self, to: f64, beats_from: f64, beats_to: f64) {
        let song = Arc::clone(&self.song);
        for (at, track) in song.tracks.iter().enumerate() {
            let lane = &mut self.lanes[at];
            if self.is_playing {
                lane.voices
                    .iter_mut()
                    .filter(|voice| voice.ends.is_some_and(|ends| ends <= to))
                    .for_each(Voice::let_go);
                lane.held.retain(|held| held.ends.is_none_or(|ends| ends > to));
            }
            if lane.held.is_empty() {
                continue;
            }
            let Some((_, patch, _)) = track.instrument.plays(lane.held[0].key) else { continue };
            let dials = patch.section(ARP_AT);
            let long = f64::from(beats(dials[arp::RATE]).unwrap_or(0.25));
            let is_due = (beats_from / long).floor() < (beats_to / long).floor();
            if lane.steps >= 0 && !is_due {
                continue;
            }
            lane.steps += 1;
            let keys: Vec<u8> = lane.held.iter().map(|held| held.key).collect();
            let touch = lane.held.iter().map(|held| held.touch).fold(0.0, f32::max);
            let (order, octaves) = (dials[arp::ORDER] as usize, dials[arp::OCTAVES] as usize);
            let Some(key) = super::arp::key(&keys, order, octaves, lane.steps) else { continue };
            // One that somebody plays ends by the beats as well, which are ticks for this.
            lane.voices.iter_mut().filter(|it| it.is_held()).for_each(Voice::let_go);
            let ends = to + long * f64::from(BEAT) * f64::from(dials[arp::LENGTH].max(0.05));
            self.start(at, key, touch, false, Some(ends));
        }
    }

    fn make(&mut self) {
        let share = BLOCK as f64 / f64::from(self.rate);
        let beat = 60.0 / self.tempo.unwrap_or(self.song.tempo).max(1.0);
        let more = share * f64::from(BEAT) / f64::from(beat);
        let beats_from = self.beats;
        if self.is_playing {
            let (from, mut to) = (self.tick, self.tick + more);
            let end =
                self.song.repeats.filter(|[from, to]| to > from && self.tick < f64::from(*to));
            let [again, end] = end.unwrap_or([0, self.song.length()]).map(f64::from);
            if self.is_repeating && end > again && to >= end {
                self.sequence(from, end);
                self.turn(end, beats_from, beats_from);
                to = again + (to - end).min(end - again);
                self.sequence(again, to);
            } else {
                self.sequence(from, to);
            }
            self.tick = to;
            self.beats = to / f64::from(BEAT);
            // After a jump back it would be a step for each beat that is gone.
            let before = if self.beats < beats_from {
                self.beats - more / f64::from(BEAT)
            } else {
                beats_from
            };
            self.turn(to, before, self.beats);
        } else {
            self.beats += more / f64::from(BEAT);
            // Those of an arpeggio end by time, also when nothing plays.
            for lane in &mut self.lanes {
                for voice in &mut lane.voices {
                    if let Some(ends) = &mut voice.ends {
                        *ends -= more;
                        if *ends <= self.tick {
                            voice.let_go();
                        }
                    }
                }
            }
            self.turn(self.tick, beats_from, self.beats);
        }

        let song = Arc::clone(&self.song);
        let samples = Arc::clone(&self.samples);
        let fall = (-(share as f32) / 0.18).exp();
        let mut all = [[0.0; 2]; BLOCK];
        let mut alone = [[0.0; 2]; BLOCK];
        for (at, (track, lane)) in song.tracks.iter().zip(&mut self.lanes).enumerate() {
            lane.level = lane.level.map(|level| level * fall);
            // An echo may take ten seconds to come.
            if lane.voices.is_empty() && lane.quiet as f32 * share as f32 > 10.0 {
                continue;
            }
            let mut both = [[0.0; 2]; BLOCK];
            let mut turned = std::mem::take(&mut lane.turned);
            turned.clear();
            let (mut volume, mut pan) = (track.volume, track.pan);
            let mut knobs: [Option<(u8, u8, f32)>; 8] = [None; 8];
            if self.is_playing
                && let Some((_, pattern, place)) = track.playing(self.tick as u32)
            {
                for curve in &pattern.curves {
                    let Some(part) = curve.at(place as f32 + self.tick.fract() as f32) else {
                        continue;
                    };
                    match curve.turns {
                        Place::Volume => volume = -60.0 + 66.0 * part.powf(0.4),
                        Place::Pan => pan = part * 2.0 - 1.0,
                        Place::Dial(spot) => turned.push((spot, part)),
                        Place::Effect(effect, dial) => {
                            if let Some(free) = knobs.iter_mut().find(|knob| knob.is_none()) {
                                *free = Some((effect, dial, part));
                            }
                        }
                    }
                }
            }
            let around = Around {
                rate: self.rate,
                beat,
                place: self.beats,
                samples: &samples,
                turned: &turned,
            };
            lane.voices.retain_mut(|voice| {
                let patch: Option<&Patch> = track.instrument.patch(voice.pad);
                patch.is_some_and(|patch| voice.pass(patch, &mut both, &around))
            });
            lane.turned = turned;
            pass(&mut lane.effects, &track.effects, &knobs, &mut both, beat, self.beats);
            if both.iter().flatten().any(|it| it.abs() > 0.000_01) {
                lane.quiet = 0;
            } else {
                lane.quiet = lane.quiet.saturating_add(1);
            }

            let loud = if song.is_heard(at) { gain(volume) * self.volumes[at] } else { 0.0 };
            let goal = sides(pan).map(|side| side * loud);
            glide(&mut lane.loud, goal, |at, loud| {
                for side in 0..2 {
                    both[at][side] *= loud[side];
                    all[at][side] += both[at][side];
                }
            });
            peak(&mut lane.level, &both);
            if at == self.watched {
                alone = both;
            }
        }
        pass(&mut self.effects, &song.effects, &[None; 8], &mut all, beat, self.beats);
        glide(&mut self.loud, [gain(song.volume); 2], |at, loud| {
            for side in 0..2 {
                all[at][side] *= loud[side];
            }
        });
        self.tricks.held = self.trick;
        self.tricks.pass(&mut all, beat, self.rate);
        let held = self.limiter.pass(&mut all, self.rate);
        self.held = (self.held + (1.0 - self.held) * (1.0 - fall)).min(held);
        self.level = self.level.map(|level| level * fall);
        peak(&mut self.level, &all);
        self.heard[0][self.at..self.at + BLOCK].copy_from_slice(&all);
        self.heard[1][self.at..self.at + BLOCK].copy_from_slice(&alone);
        self.at = (self.at + BLOCK) % SEEN;
        self.block = all;
    }

    /// Fills a buffer with what comes next.
    pub fn fill(&mut self, out: &mut [[f32; 2]]) {
        let mut done = 0;
        while done < out.len() {
            if self.taken == BLOCK {
                self.make();
                self.taken = 0;
            }
            let count = (BLOCK - self.taken).min(out.len() - done);
            out[done..done + count].copy_from_slice(&self.block[self.taken..self.taken + count]);
            self.taken += count;
            done += count;
        }
    }

    /// Writes down what can be seen of it. The same one can be used each time.
    pub fn look(&self, seen: &mut Seen) {
        (seen.tick, seen.is_playing) = (self.tick, self.is_playing);
        (seen.level, seen.held) = (self.level, self.held);
        seen.levels.clear();
        seen.levels.extend(self.lanes.iter().map(|lane| lane.level));
        seen.keys.clear();
        seen.keys.extend(self.lanes.iter().map(|lane| {
            let held = lane.voices.iter().filter(|voice| voice.is_held());
            held.fold(0, |keys, voice| keys | 1 << voice.key.min(127))
        }));
        for (to, from) in [(&mut seen.heard, &self.heard[0]), (&mut seen.alone, &self.heard[1])] {
            to.clear();
            to.extend_from_slice(&from[self.at..]);
            to.extend_from_slice(&from[..self.at]);
        }
        let lane = self.lanes.get(self.watched);
        let voices = lane.map(|lane| &*lane.voices).unwrap_or_default();
        seen.values = voices.last().map(|voice| voice.values);
        seen.ages.clear();
        seen.ages.extend(voices.iter().map(|voice| (voice.age, voice.until)));
        seen.effects.clear();
        seen.effects.extend(lane.iter().flat_map(|lane| &lane.effects).map(|effect| effect.now));
        seen.speed = self.tricks.speed(self.rate);
        seen.all.clear();
        seen.all.extend(self.effects.iter().map(|effect| effect.now));
    }
}

fn peak(level: &mut [f32; 2], both: &[[f32; 2]]) {
    for frame in both {
        for side in 0..2 {
            level[side] = level[side].max(frame[side].abs());
        }
    }
}

/// Has the right effects ready, and leaves those alone that are there already.
fn put_to_work(working: &mut Vec<Working>, effects: &[Effect], rate: f32) {
    let mut before: Vec<Option<Working>> = working.drain(..).map(Some).collect();
    for (at, effect) in effects.iter().enumerate() {
        let is_it = |it: &Option<Working>| it.as_ref().is_some_and(|it| it.kind == effect.kind);
        let same = if before.get(at).is_some_and(is_it) {
            Some(at)
        } else {
            before.iter().position(is_it)
        };
        let known = same.and_then(|at| before[at].take());
        working.push(known.unwrap_or_else(|| Working::new(effect.kind, rate)));
    }
}

fn pass(
    working: &mut [Working],
    effects: &[Effect],
    knobs: &[Option<(u8, u8, f32)>; 8],
    both: &mut [[f32; 2]; BLOCK],
    beat: f32,
    place: f64,
) {
    for (at, (working, effect)) in working.iter_mut().zip(effects).enumerate() {
        if !effect.is_on {
            continue;
        }
        let mut values = [0.0; 16];
        let count = effect.values.len().min(values.len());
        values[..count].copy_from_slice(&effect.values[..count]);
        for (_, dial, part) in
            knobs.iter().flatten().filter(|(effect, ..)| usize::from(*effect) == at)
        {
            if let Some(dial_of) = effect.kind.dials().get(usize::from(*dial)) {
                values[usize::from(*dial)] = dial_of.keep(dial_of.at(*part));
            }
        }
        working.pass(&values[..count], both, beat, place);
    }
}

/// Plays a song once from its start, to the end of its last echo or as many seconds.
pub fn render(song: &Arc<Song>, samples: &Arc<Samples>, rate: u32, seconds: f32) -> Vec<[f32; 2]> {
    let mut player = Player::new(rate, Arc::clone(song), Arc::clone(samples));
    let end = f64::from(song.length());
    let most = (seconds * rate as f32) as usize;
    let mut all: Vec<[f32; 2]> = Vec::new();
    let mut block = [[0.0; 2]; BLOCK];
    player.play();
    let mut quiet = 0;
    while all.len() < most {
        player.fill(&mut block);
        all.extend_from_slice(&block);
        let is_silent = block.iter().flatten().all(|it| it.abs() < 0.000_2);
        quiet = if is_silent { quiet + BLOCK } else { 0 };
        // An echo is waited for no longer than half a second.
        if player.tick >= end && quiet > rate as usize / 2 {
            break;
        }
    }
    all.truncate(all.len() - quiet.saturating_sub(BLOCK));
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::patch::{FIRST_ENV, FIRST_OSC, PITCH_AT, env, osc, pitch};
    use crate::synth::{Curve, Instrument, Kind, Link, Pad, Pattern, Start};

    const RATE: u32 = 48_000;

    fn sine() -> Patch {
        Patch::default().with(WHOLE_AT, whole::TOUCH, 0.0).with(FIRST_ENV, env::SUSTAIN, 1.0).with(
            FIRST_ENV,
            env::RELEASE,
            0.01,
        )
    }

    fn song(patch: Patch, notes: &[(u32, u32, u8)]) -> Song {
        let mut track = Track::new("One", Instrument::Synth(Box::new(patch)));
        let mut pattern = Pattern::new("A", 4 * BEAT);
        pattern.notes =
            notes.iter().map(|(at, length, key)| Note::new(*at, *length, *key)).collect();
        track.patterns.push(pattern);
        track.clips.push(Clip { pattern: 0, at: 0, length: 4 * BEAT });
        Song { tracks: vec![track], ..Song::default() }
    }

    fn play(song: Song) -> Vec<[f32; 2]> {
        render(&Arc::new(song), &Arc::default(), RATE, 20.0)
    }

    /// How often it goes up through nothing in a second.
    fn tone(part: &[[f32; 2]]) -> f32 {
        let ups = part.windows(2).filter(|two| two[0][0] <= 0.0 && two[1][0] > 0.0).count();
        ups as f32 / part.len() as f32 * RATE as f32
    }

    fn loud(part: &[[f32; 2]]) -> f32 {
        part.iter().flatten().fold(0.0, |most, it| it.abs().max(most))
    }

    fn seconds(all: &[[f32; 2]], from: f32, to: f32) -> &[[f32; 2]] {
        &all[(from * RATE as f32) as usize..(to * RATE as f32) as usize]
    }

    #[test]
    fn a_note_is_as_high_and_as_long_as_it_is_written() {
        // Two beats of 120 a minute are a second.
        let all = play(song(sine(), &[(0, 2 * BEAT, 69), (3 * BEAT, 48, 57)]));
        assert!((tone(seconds(&all, 0.2, 0.9)) - 440.0).abs() < 3.0);
        assert!(loud(seconds(&all, 1.05, 1.45)) < 0.001, "it goes on");
        assert!((tone(seconds(&all, 1.52, 1.72)) - 220.0).abs() < 6.0);
        assert!((all.len() as f32 / RATE as f32 - 1.76).abs() < 0.02, "it is {} long", all.len());
    }

    #[test]
    fn it_sounds_the_same_each_time() {
        let patch = sine().with(FIRST_OSC, osc::WAVE, 2.0).with(FIRST_OSC, osc::VOICES, 5.0);
        let song = song(patch, &[(0, 96, 40), (30, 96, 44)]);
        assert_eq!(play(song.clone()), play(song));
    }

    #[test]
    fn a_pattern_is_played_again_until_its_clip_ends() {
        let mut song = song(sine(), &[(0, 24, 69)]);
        song.tracks[0].patterns[0].length = BEAT;
        song.tracks[0].clips[0].length = 3 * BEAT;
        let all = play(song);
        for beat in 0..3 {
            let at = beat as f32 * 0.5;
            assert!(loud(seconds(&all, at + 0.02, at + 0.1)) > 0.2, "nothing at beat {beat}");
            if beat < 2 {
                assert!(loud(seconds(&all, at + 0.2, at + 0.45)) < 0.001);
            }
        }
        assert!(all.len() < RATE as usize * 13 / 10);
    }

    #[test]
    fn a_song_that_repeats_goes_on() {
        let mut song = song(sine(), &[(0, 24, 69)]);
        song.repeats = Some([0, BEAT]);
        let mut player = Player::new(RATE, Arc::new(song), Arc::default());
        player.is_repeating = true;
        player.play();
        let mut all = vec![[0.0; 2]; RATE as usize * 3];
        player.fill(&mut all);
        for beat in 0..5 {
            let at = beat as f32 * 0.5;
            assert!(loud(seconds(&all, at + 0.02, at + 0.1)) > 0.2, "nothing at {at}");
            assert!(loud(seconds(&all, at + 0.2, at + 0.45)) < 0.001, "something at {at}");
        }
    }

    #[test]
    fn a_sweep_and_a_slide_end_where_they_should() {
        let swept = sine().with(PITCH_AT, pitch::SWEEP, 12.0).with(PITCH_AT, pitch::TIME, 0.2);
        let all = play(song(swept, &[(0, 2 * BEAT, 69)]));
        assert!(tone(seconds(&all, 0.0, 0.05)) > 700.0);
        assert!((tone(seconds(&all, 0.3, 0.9)) - 440.0).abs() < 4.0);

        let mut song = song(sine().with(PITCH_AT, pitch::GLIDE, 0.2), &[(0, 96, 57), (96, 96, 69)]);
        song.tracks[0].patterns[0].notes[1].slides = true;
        let all = play(song);
        let half = tone(seconds(&all, 0.55, 0.65));
        assert!((250.0..400.0).contains(&half), "it is at {half} on its way");
        assert!((tone(seconds(&all, 0.75, 0.95)) - 440.0).abs() < 6.0);
        assert!(loud(seconds(&all, 0.48, 0.52)) > 0.2, "it stops in between");
    }

    #[test]
    fn a_kit_has_another_sound_for_each_key() {
        let pad = |name: &str, key, sounds, choke| Pad {
            name: name.into(),
            key,
            sounds,
            choke,
            patch: sine(),
        };
        let mut song = song(sine(), &[(0, 192, 36), (96, 48, 38)]);
        song.tracks[0].instrument =
            Instrument::Kit(vec![pad("Low", 36, 57, 1), pad("High", 38, 81, 1)]);
        let all = play(song);
        assert!((tone(seconds(&all, 0.1, 0.4)) - 220.0).abs() < 5.0);
        // The second one stops the first.
        assert!((tone(seconds(&all, 0.55, 0.7)) - 880.0).abs() < 10.0);
        assert!(all.len() < RATE as usize * 8 / 10);
    }

    #[test]
    fn chance_and_times_count() {
        let mut song = song(sine(), &[(0, 96, 69), (192, 96, 69)]);
        song.tracks[0].patterns[0].notes[0].times = 4;
        song.tracks[0].patterns[0].notes[1].chance = 0.0;
        song.tracks[0].instrument = Instrument::Synth(Box::new(
            sine().with(FIRST_ENV, env::SUSTAIN, 0.0).with(FIRST_ENV, env::DECAY, 0.05),
        ));
        let all = play(song);
        for time in 0..4 {
            let at = time as f32 * 0.125;
            assert!(loud(seconds(&all, at, at + 0.03)) > 0.2, "nothing at {at}");
            assert!(time == 3 || loud(seconds(&all, at + 0.07, at + 0.12)) < 0.01);
        }
        assert!(all.len() < RATE as usize, "a note without a chance is heard");
    }

    #[test]
    fn an_arpeggio_takes_chords_apart() {
        let patch = sine().with(ARP_AT, arp::ORDER, 1.0).with(ARP_AT, arp::RATE, 9.0);
        let all = play(song(patch, &[(0, 384, 57), (0, 384, 69)]));
        for (at, goal) in [(0.02, 220.0), (0.27, 440.0), (0.52, 220.0), (0.77, 440.0)] {
            let it = tone(seconds(&all, at, at + 0.17));
            assert!((it - goal).abs() < 12.0, "at {at} it is {it}, not {goal}");
        }
    }

    #[test]
    fn what_is_left_out_is_not_heard() {
        let mut two = song(sine(), &[(0, 192, 57)]);
        two.tracks.push(two.tracks[0].clone());
        two.tracks[1].patterns[0].notes[0].key = 81;
        two.tracks[1].is_alone = true;
        assert!((tone(seconds(&play(two.clone()), 0.1, 0.9)) - 880.0).abs() < 5.0);
        two.tracks[1].is_muted = true;
        assert!(loud(&play(two)) < 0.001);
    }

    #[test]
    fn dials_are_moved_by_waves_and_curves() {
        let mut patch = sine();
        let pan = Spot::new(WHOLE_AT, whole::PAN);
        patch.links.push(Link { from: Start::Touch, to: pan, amount: 1.0 });
        let all = play(song(patch, &[(0, 192, 69)]));
        let side = |side: usize, all: &[[f32; 2]]| {
            all.iter().fold(0.0_f32, |most, it| it[side].abs().max(most))
        };
        assert!(side(1, &all) > side(0, &all) * 5.0, "touch moves it to the right");

        let mut song = song(sine(), &[(0, 192, 69)]);
        let points = vec![(0, 0.0), (191, 1.0)];
        song.tracks[0].patterns[0].curves.push(Curve { turns: Place::Pan, points });
        let all = play(song);
        let (first, last) = (seconds(&all, 0.05, 0.1), seconds(&all, 0.9, 0.98));
        assert!(side(0, first) > side(1, first) * 4.0 && side(1, last) > side(0, last) * 4.0);
    }

    #[test]
    fn a_change_is_heard_while_it_plays() {
        let start = song(sine(), &[(0, 384, 69)]);
        let mut player = Player::new(RATE, Arc::new(start.clone()), Arc::default());
        player.play();
        let mut part = vec![[0.0; 2]; 4_800];
        player.fill(&mut part);
        let before = loud(&part);
        let mut quieter = start;
        quieter.tracks[0].volume = -20.0;
        quieter.tracks[0].effects.push(Effect::new(Kind::Echo));
        player.change(Arc::new(quieter));
        player.fill(&mut part);
        player.fill(&mut part);
        assert!((loud(&part) / before - 0.1).abs() < 0.02);

        let mut seen = Seen::default();
        player.look(&mut seen);
        assert_eq!(seen.keys, [1 << 69]);
        assert!(seen.is_playing && seen.tick > 50.0 && seen.heard.len() == SEEN);
        assert!(seen.values.is_some() && seen.effects.len() == 1);
    }

    #[test]
    fn a_key_sounds_while_it_is_held() {
        let empty = song(sine(), &[]);
        let mut player = Player::new(RATE, Arc::new(empty), Arc::default());
        let mut part = vec![[0.0; 2]; 9_600];
        player.press(0, 69, 1.0);
        player.fill(&mut part);
        assert!((tone(&part) - 440.0).abs() < 6.0);
        player.lift(0, 69);
        player.fill(&mut part);
        assert!(loud(&part[2_000..]) < 0.001);
        player.press(3, 69, 1.0);
        (0..12).for_each(|_| player.fill(&mut part));
        assert!(!player.is_heard(), "there is no such track");
    }
}
