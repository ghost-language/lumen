//! Plays a song, and the keys that somebody presses beside it.

use super::effect::{Kind, Limiter, Working};
use super::song::{Effect, Instrument, Note, Song, Track};
use super::voice::{Voice, glide};
use super::{BEAT, BLOCK, gain};
use std::sync::Arc;

/// How many notes a track can have at once.
const MOST: usize = 24;
/// How many samples are kept to be looked at.
pub const SEEN: usize = 4096;

/// A track at work.
struct Lane {
    voices: Vec<Voice>,
    /// Those that are on, by the place of each in [`Kind::ALL`].
    effects: [Option<Working>; Kind::ALL.len()],
    loud: f32,
    /// How loud it is at its loudest, which falls slowly.
    level: [f32; 2],
    /// The key that was struck last, for the next one to slide from.
    last: Option<f32>,
    /// For how many blocks there was nothing.
    quiet: u32,
}

impl Lane {
    /// Has the effects ready that are on, and leaves those alone that are at work already.
    fn put_to_work(&mut self, track: &Track, rate: f32) {
        for (working, effect) in self.effects.iter_mut().zip(&track.effects) {
            let Effect { kind, is_on, .. } = *effect;
            match working {
                Some(_) if !is_on => *working = None,
                None if is_on => *working = Some(Working::new(kind, rate)),
                _ => {}
            }
        }
    }

    fn new() -> Lane {
        Lane {
            voices: Vec::with_capacity(MOST + 1),
            effects: Default::default(),
            loud: 0.0,
            level: [0.0; 2],
            last: None,
            quiet: 0,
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
    /// The keys that are heard, for each track, as bits.
    pub keys: Vec<u128>,
    /// What came out last, oldest first.
    pub heard: Vec<[f32; 2]>,
    /// The same, only of the track that is looked at.
    pub alone: Vec<[f32; 2]>,
    /// How old its notes are, and when they were let go, in seconds. The newest is last.
    pub ages: Vec<(f32, Option<f32>)>,
}

/// Plays a song.
pub struct Player {
    rate: f32,
    song: Arc<Song>,
    lanes: Vec<Lane>,
    limiter: Limiter,
    /// What is left of a sound that was cut off, so that no click is heard.
    rest: [f32; 2],
    tick: f64,
    is_playing: bool,
    /// Whether it goes on at the start of what is repeated, or of the song.
    pub is_repeating: bool,
    loud: f32,
    level: [f32; 2],
    count: u32,
    block: [[f32; 2]; BLOCK],
    /// How much of the block was taken.
    taken: usize,
    /// Another tempo than that of the song, for games.
    pub tempo: Option<f32>,
    /// The track that is looked at.
    pub watched: usize,
    /// How loud each track is made besides, for games. 1 is as it is in the song.
    pub volumes: Vec<f32>,
    heard: [Vec<[f32; 2]>; 2],
    at: usize,
}

impl Player {
    /// One for so many samples a second.
    pub fn new(rate: u32, song: Arc<Song>) -> Player {
        let mut player = Player {
            rate: rate as f32,
            song: Arc::default(),
            lanes: Vec::new(),
            limiter: Limiter::default(),
            rest: [0.0; 2],
            tick: 0.0,
            is_playing: false,
            is_repeating: false,
            loud: 0.0,
            level: [0.0; 2],
            count: 0,
            block: [[0.0; 2]; BLOCK],
            taken: BLOCK,
            tempo: None,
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
            lane.put_to_work(track, self.rate);
            lane.voices.retain(|voice| track.instrument.patch(voice.pad).is_some());
            lane.quiet = 0;
        }
        self.song = song;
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
        self.rest = self.block[BLOCK - 1];
        for (lane, track) in self.lanes.iter_mut().zip(&self.song.tracks) {
            *lane = Lane::new();
            lane.put_to_work(track, self.rate);
        }
    }

    fn let_go(&mut self) {
        for lane in &mut self.lanes {
            // What somebody plays beside it stays.
            lane.voices.iter_mut().filter(|it| it.ends.is_some()).for_each(Voice::let_go);
        }
    }

    /// Strikes a key of a track, until it is let go.
    pub fn press(&mut self, track: usize, key: u8, touch: f32) {
        self.strike(track, &Note { touch, ..Note::new(0, 1, key) }, None);
    }

    /// Lets go of a key.
    pub fn lift(&mut self, track: usize, key: u8) {
        let Some(lane) = self.lanes.get_mut(track) else { return };
        lane.voices
            .iter_mut()
            .filter(|voice| voice.key == key && voice.ends.is_none())
            .for_each(Voice::let_go);
    }

    /// Lets go of every key that somebody holds.
    pub fn lift_all(&mut self) {
        for lane in &mut self.lanes {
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

    /// Strikes a key, until the tick at which it ends, if there is one.
    fn strike(&mut self, track: usize, note: &Note, ends: Option<f64>) {
        let song = Arc::clone(&self.song);
        let Some(instrument) = song.tracks.get(track).map(|it| &it.instrument) else { return };
        let Some((pad, _, sounds)) = instrument.plays(note.key) else { return };
        let lane = &mut self.lanes[track];
        if note.slides
            && let Some(voice) = lane.voices.iter_mut().rev().find(|it| it.is_held())
        {
            voice.slide(note.key, sounds);
            voice.ends = ends;
            lane.last = Some(sounds.into());
            return;
        }
        if let Instrument::Kit(pads) = instrument {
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
        let from = lane.last.filter(|_| note.slides);
        let mut voice = Voice::new(note.key, sounds, note.touch, from, self.count);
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
                if f64::from(clip.at) >= to || f64::from(clip.end()) <= from {
                    continue;
                }
                let Some(pattern) = track.patterns.get(clip.pattern) else { continue };
                if pattern.length == 0 {
                    continue;
                }
                let first = (from - f64::from(clip.at)).max(0.0) as u32 / pattern.length;
                let last = (to - f64::from(clip.at)).max(0.0) as u32 / pattern.length;
                for time in first..=last {
                    let start = clip.at + time * pattern.length;
                    // One that is outside of a pattern that was made shorter waits there.
                    for note in pattern.notes.iter().filter(|note| note.at < pattern.length) {
                        let place = start + note.at;
                        let is_now = f64::from(place) >= from && f64::from(place) < to;
                        if !is_now || place >= clip.end() {
                            continue;
                        }
                        // Of two clips at one place, only the upper one is heard.
                        let top = track.playing(place);
                        if top.is_some_and(|(top, ..)| std::ptr::eq(top, clip)) {
                            let ends = (place + note.length).min(clip.end());
                            self.strike(at, note, Some(ends.into()));
                        }
                    }
                }
            }
        }
        // What ends is let go after what begins, so that a note can slide from it.
        for lane in &mut self.lanes {
            lane.voices
                .iter_mut()
                .filter(|voice| voice.ends.is_some_and(|ends| ends <= to))
                .for_each(Voice::let_go);
        }
    }

    /// Goes on by one block.
    fn go_on(&mut self, more: f64) {
        let (from, mut to) = (self.tick, self.tick + more);
        let part = self.song.repeats.filter(|[from, to]| to > from && self.tick < f64::from(*to));
        let [again, end] = part.unwrap_or([0, self.song.length()]).map(f64::from);
        if self.is_repeating && end > again && to >= end {
            self.sequence(from, end);
            to = again + (to - end).min(end - again);
            self.sequence(again, to);
        } else {
            self.sequence(from, to);
        }
        self.tick = to;
    }

    fn make(&mut self) {
        let share = BLOCK as f32 / self.rate;
        let beat = 60.0 / self.tempo.unwrap_or(self.song.tempo).max(1.0);
        if self.is_playing {
            self.go_on(f64::from(share * BEAT as f32 / beat));
        }

        let song = Arc::clone(&self.song);
        let fall = (-share / 0.18).exp();
        let mut all = [[0.0; 2]; BLOCK];
        let mut alone = [[0.0; 2]; BLOCK];
        for (at, (track, lane)) in song.tracks.iter().zip(&mut self.lanes).enumerate() {
            lane.level = lane.level.map(|level| level * fall);
            // An echo may take five seconds to come.
            if lane.voices.is_empty() && lane.quiet as f32 * share > 5.0 {
                continue;
            }
            let mut both = [[0.0; 2]; BLOCK];
            lane.voices.retain_mut(|voice| {
                let patch = track.instrument.patch(voice.pad);
                patch.is_some_and(|patch| voice.pass(patch, &mut both, self.rate))
            });
            for (working, effect) in lane.effects.iter_mut().zip(&track.effects) {
                if let Some(working) = working {
                    working.pass(&effect.values, &mut both, beat);
                }
            }
            if both.iter().flatten().any(|it| it.abs() > 0.000_01) {
                lane.quiet = 0;
            } else {
                lane.quiet = lane.quiet.saturating_add(1);
            }

            let goal = if track.is_muted { 0.0 } else { gain(track.volume) * self.volumes[at] };
            glide(&mut lane.loud, goal, |at, loud| {
                for side in 0..2 {
                    both[at][side] *= loud;
                    all[at][side] += both[at][side];
                }
            });
            peak(&mut lane.level, &both);
            if at == self.watched {
                alone = both;
            }
        }
        glide(&mut self.loud, gain(song.volume), |at, loud| {
            all[at] = all[at].map(|it| it * loud);
        });
        self.limiter.pass(&mut all, self.rate);
        if self.rest != [0.0; 2] {
            for both in &mut all {
                self.rest = self.rest.map(|it| if it.abs() < 0.000_1 { 0.0 } else { it * 0.99 });
                *both = [both[0] + self.rest[0], both[1] + self.rest[1]];
            }
        }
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
        seen.level = self.level;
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
        seen.ages.clear();
        seen.ages.extend(voices.iter().map(|voice| (voice.age, voice.until)));
    }
}

fn peak(level: &mut [f32; 2], both: &[[f32; 2]]) {
    for frame in both {
        for side in 0..2 {
            level[side] = level[side].max(frame[side].abs());
        }
    }
}

/// Plays a song once from its start, to the end of its last echo or as many seconds.
pub fn render(song: &Arc<Song>, rate: u32, seconds: f32) -> Vec<[f32; 2]> {
    let mut all = Vec::new();
    render_into(song, rate, seconds, |some| all.extend_from_slice(some));
    all
}

/// The same, a little at a time.
pub fn render_into(song: &Arc<Song>, rate: u32, seconds: f32, mut give: impl FnMut(&[[f32; 2]])) {
    let mut player = Player::new(rate, Arc::clone(song));
    let end = f64::from(song.length());
    let most = (seconds * rate as f32) as usize;
    let mut block = [[0.0; 2]; BLOCK];
    player.play();
    let mut made = 0;
    // What is silent is only given once something follows, but for the first block of it.
    let mut quiet = 0;
    let mut held: Vec<[f32; 2]> = Vec::new();
    while made < most {
        player.fill(&mut block);
        made += BLOCK;
        let is_silent = block.iter().flatten().all(|it| it.abs() < 0.000_2);
        quiet = if is_silent { quiet + BLOCK } else { 0 };
        if quiet > BLOCK {
            held.extend_from_slice(&block);
        } else {
            give(&held);
            held.clear();
            give(&block);
        }
        // An echo is waited for no longer than half a second.
        if player.tick >= end && quiet > rate as usize / 2 {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::patch::{LOUDNESS_AT, MOTION_AT, Patch, WAVE_AT, loudness, motion, wave};
    use crate::synth::{Clip, Pad, Pattern};

    const RATE: u32 = 48_000;

    fn sine() -> Patch {
        Patch::default().with(LOUDNESS_AT, loudness::SUSTAIN, 1.0).with(
            LOUDNESS_AT,
            loudness::RELEASE,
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
        render(&Arc::new(song), RATE, 20.0)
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
        let patch = sine().with(WAVE_AT, wave::KIND, 2.0).with(WAVE_AT, wave::DETUNE, 0.5);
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
        let mut player = Player::new(RATE, Arc::new(song));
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
        let swept = sine()
            .with(MOTION_AT, motion::ON, 1.0)
            .with(MOTION_AT, motion::SLIDE, 12.0)
            .with(MOTION_AT, motion::TIME, 0.2);
        let all = play(song(swept, &[(0, 2 * BEAT, 69)]));
        assert!(tone(seconds(&all, 0.0, 0.05)) > 700.0);
        assert!((tone(seconds(&all, 0.3, 0.9)) - 440.0).abs() < 4.0);

        let mut song = song(sine(), &[(0, 96, 57), (96, 96, 69)]);
        song.tracks[0].patterns[0].notes[1].slides = true;
        let all = play(song);
        let half = tone(seconds(&all, 0.515, 0.555));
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
    fn what_is_left_out_is_not_heard() {
        let mut two = song(sine(), &[(0, 192, 57)]);
        two.tracks.push(two.tracks[0].clone());
        two.tracks[1].patterns[0].notes[0].key = 81;
        two.tracks[0].is_muted = true;
        assert!((tone(seconds(&play(two.clone()), 0.1, 0.9)) - 880.0).abs() < 5.0);
        two.tracks[1].is_muted = true;
        assert!(loud(&play(two)) < 0.001);
    }

    #[test]
    fn a_change_is_heard_while_it_plays() {
        let start = song(sine(), &[(0, 384, 69)]);
        let mut player = Player::new(RATE, Arc::new(start.clone()));
        player.play();
        let mut part = vec![[0.0; 2]; 4_800];
        player.fill(&mut part);
        let before = loud(&part);
        let mut quieter = start;
        quieter.tracks[0].volume = -20.0;
        quieter.tracks[0].effects[Kind::Echo as usize].is_on = true;
        player.change(Arc::new(quieter));
        player.fill(&mut part);
        player.fill(&mut part);
        assert!((loud(&part) / before - 0.1).abs() < 0.02);

        let mut seen = Seen::default();
        player.look(&mut seen);
        assert_eq!(seen.keys, [1 << 69]);
        assert!(seen.is_playing && seen.tick > 50.0 && seen.heard.len() == SEEN);
        assert_eq!(seen.ages.len(), 1);
    }

    #[test]
    fn what_is_cut_off_makes_no_click() {
        let mut player = Player::new(RATE, Arc::new(song(sine(), &[(0, 384, 57)])));
        player.play();
        let mut part = vec![[0.0; 2]; 4_813];
        let mut most = 0.0_f32;
        // Wherever in a wave it is cut off.
        for _ in 0..20 {
            player.fill(&mut part);
            player.silence();
            player.stop();
            let before = part[4_812];
            player.fill(&mut part);
            most = most.max((part[0][0] - before[0]).abs());
            most = part.windows(2).fold(most, |most, it| most.max((it[0][0] - it[1][0]).abs()));
            assert!(loud(&part[2_400..]) < 0.000_1, "it goes on");
            player.go_to(0.0);
            player.play();
        }
        assert!(most < 0.05, "it jumps by {most}");
    }

    #[test]
    fn a_key_sounds_while_it_is_held() {
        let empty = song(sine(), &[]);
        let mut player = Player::new(RATE, Arc::new(empty));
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
