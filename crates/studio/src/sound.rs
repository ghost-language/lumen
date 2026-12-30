//! A sound that is open: its shape, and playing it.

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::Duration;

use rune_media_av::{AudioClip, AudioClipPlayer};
use studio_core::wave;

/// How finely its shape is known. No window is so wide that this is seen.
const PEAKS: usize = 4_096;

/// What was read of it.
pub struct Heard {
    clip: AudioClip,
    peaks: Vec<[f32; 2]>,
}

/// A sound that is open. It is read by another thread, as music takes a moment.
pub struct Sound {
    heard: Arc<OnceLock<Result<Heard, String>>>,
    /// The speakers, which nobody needs before it is played for the first time.
    player: Option<AudioClipPlayer>,
    is_looping: bool,
    /// Why it can't be heard, though it plays.
    pub trouble: Option<String>,
}

impl Sound {
    /// Starts to read it.
    pub fn read(path: PathBuf) -> Sound {
        let heard = Arc::new(OnceLock::new());
        let answer = Arc::clone(&heard);
        thread::spawn(move || {
            let read = || {
                let bytes = fs::read(path).map_err(|why| format!("can't read this file: {why}"))?;
                let clip = AudioClip::decode(bytes)
                    .map_err(|why| format!("can't read this file: {why}"))?;
                let peaks = wave::peaks(clip.samples(), clip.channels().into(), PEAKS);
                Ok(Heard { clip, peaks })
            };
            // Nobody else answers.
            let _ = answer.set(read());
        });
        Sound { heard, player: None, is_looping: false, trouble: None }
    }

    /// What was read, or why nothing could be, or nothing yet.
    pub fn heard(&self) -> Option<Result<&Heard, &str>> {
        self.heard.get().map(|heard| heard.as_ref().map_err(|why| &**why))
    }

    fn clip(&self) -> Option<&AudioClip> {
        Some(&self.heard()?.ok()?.clip)
    }

    /// How many seconds it has.
    pub fn length(&self) -> f64 {
        self.clip().map_or(0.0, |clip| clip.duration().as_secs_f64())
    }

    /// Where it is being played, in seconds.
    pub fn place(&self) -> f64 {
        let Some(player) = &self.player else { return 0.0 };
        (player.frame_position() as f64 / f64::from(player.sample_rate())).min(self.length())
    }

    pub fn is_playing(&self) -> bool {
        self.player.as_ref().is_some_and(AudioClipPlayer::is_playing)
    }

    pub fn is_looping(&self) -> bool {
        self.is_looping
    }

    /// Plays it, or holds it. At its end it starts again.
    pub fn play_or_pause(&mut self) {
        let is_playing = self.is_playing();
        let Some(player) = self.player() else { return };
        if is_playing { player.pause() } else { player.play() }
    }

    /// Holds it, if it plays.
    pub fn hold(&mut self) {
        if self.is_playing() {
            self.play_or_pause();
        }
    }

    /// Goes to a part of it, from 0 to 1.
    pub fn go_to(&mut self, part: f64) {
        let seconds = self.length() * part.clamp(0.0, 1.0);
        if let Some(player) = self.player() {
            player.seek(Duration::from_secs_f64(seconds));
        }
    }

    /// Whether it starts again when it ends, as music does in a game.
    pub fn toggle_loop(&mut self) {
        self.is_looping = !self.is_looping;
        if let Some(player) = &self.player {
            player.set_looping(self.is_looping);
        }
    }

    fn player(&mut self) -> Option<&AudioClipPlayer> {
        if self.player.is_none() {
            let clip = self.clip()?.clone();
            let player = AudioClipPlayer::open(clip.clone()).or_else(|why| {
                self.trouble = Some(format!("no sound: {why}"));
                AudioClipPlayer::open_silent(clip)
            });
            self.player = player.ok();
            if let Some(player) = &self.player {
                player.set_looping(self.is_looping);
            }
        }
        self.player.as_ref()
    }
}

impl Heard {
    pub fn channels(&self) -> u16 {
        self.clip.channels()
    }

    pub fn rate(&self) -> u32 {
        self.clip.sample_rate()
    }

    /// The lowest and the highest sample of each of so many parts.
    pub fn bars(&self, count: usize) -> Vec<[f32; 2]> {
        // The peaks are pairs, which are as good as two channels.
        wave::peaks(self.peaks.as_flattened(), 2, count)
    }
}
