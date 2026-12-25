//! Reads and writes a `.song` and a `.sound`, which are the same: JSON that a person can read.
//! Only what is not as it was at first is in there, and a note has a line of its own, so that
//! a small change is a small change of the file.

use super::dial::{Dial, Unit};
use super::patch::{Patch, SECTIONS};
use super::song::{Clip, Effect, Instrument, Note, Pad, Pattern, SCALES, Song, TRACKS, Track};
use crate::json::{self, Value};
use std::fmt::Write;

/// The version of the format that is written.
pub const VERSION: i64 = 1;

/// Which of the keys are called what.
pub const KEYS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// Whether a file of this name has a song or a sound in it.
pub fn is_one(path: &str) -> bool {
    let end = path.rsplit('.').next().unwrap_or_default();
    end.eq_ignore_ascii_case("song") || end.eq_ignore_ascii_case("sound")
}

// Writing.

/// A number with as many digits as it needs.
fn number(value: f32) -> String {
    let short = format!("{value:.4}");
    let short = short.trim_end_matches('0').trim_end_matches('.');
    if short == "-0" { "0".to_owned() } else { short.to_owned() }
}

fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            letter if letter < ' ' => _ = write!(out, "\\u{:04x}", letter as u32),
            letter => out.push(letter),
        }
    }
    out + "\""
}

fn value_of(dial: &Dial, value: f32) -> String {
    match dial.unit {
        Unit::Switch => (value >= 0.5).to_string(),
        Unit::Choice(_) | Unit::Beats => {
            quoted(&Dial::key_of(dial.word(value).unwrap_or_default()))
        }
        _ => number(value),
    }
}

/// An object or a list over several lines, or on one if it is short.
fn block(open: char, parts: &[String], close: char, deep: usize) -> String {
    let long: usize = parts.iter().map(|part| part.len() + 2).sum();
    if parts.is_empty() {
        format!("{open}{close}")
    } else if long < 90 && !parts.iter().any(|part| part.contains('\n')) {
        let space = if open == '{' { " " } else { "" };
        format!("{open}{space}{}{space}{close}", parts.join(", "))
    } else {
        let space = "  ".repeat(deep + 1);
        let parts: Vec<_> = parts.iter().map(|part| format!("{space}{part}")).collect();
        format!("{open}\n{}\n{}{close}", parts.join(",\n"), "  ".repeat(deep))
    }
}

/// A list with a line for each.
fn lines(parts: &[String], deep: usize) -> String {
    if parts.is_empty() {
        return "[]".to_owned();
    }
    let space = "  ".repeat(deep + 1);
    format!("[\n{space}{}\n{}]", parts.join(&format!(",\n{space}")), "  ".repeat(deep))
}

/// What is on something else than at first, words before numbers.
fn write_dials(dials: &[Dial], values: &[f32]) -> Vec<String> {
    let changed = || dials.iter().zip(values).filter(|(dial, value)| dial.start != **value);
    let words = changed().filter(|(dial, _)| dial.is_word());
    words
        .chain(changed().filter(|(dial, _)| !dial.is_word()))
        .map(|(dial, value)| format!("\"{}\": {}", dial.key, value_of(dial, *value)))
        .collect()
}

fn write_patch(patch: &Patch, deep: usize) -> String {
    let mut parts = Vec::new();
    for (at, section) in SECTIONS.iter().enumerate() {
        let inside = write_dials(section.dials, patch.section(at));
        if !inside.is_empty() {
            parts.push(format!("\"{}\": {}", section.key, block('{', &inside, '}', deep + 1)));
        }
    }
    block('{', &parts, '}', deep)
}

/// Those that are on, and those that were turned before they were off again.
fn write_effects(effects: &[Effect], deep: usize) -> Option<String> {
    let mut parts = Vec::new();
    for effect in effects {
        let mut inside = write_dials(effect.kind.dials(), &effect.values);
        if effect.is_on || !inside.is_empty() {
            inside.insert(0, format!("\"on\": {}", effect.is_on));
            let inside = block('{', &inside, '}', deep + 1);
            parts.push(format!("\"{}\": {inside}", effect.kind.key()));
        }
    }
    (!parts.is_empty()).then(|| block('{', &parts, '}', deep))
}

fn write_note(note: &Note) -> String {
    let slides = if note.slides { ", \"slides\"" } else { "" };
    format!("[{}, {}, {}, {}{slides}]", note.at, note.length, note.key, number(note.touch))
}

fn write_track(track: &Track) -> String {
    let mut parts = vec![format!("\"name\": {}", quoted(&track.name))];
    parts.push(format!("\"color\": {}", track.color));
    if track.volume != 0.0 {
        parts.push(format!("\"volume\": {}", number(track.volume)));
    }
    if track.is_muted {
        parts.push("\"muted\": true".to_owned());
    }
    match &track.instrument {
        Instrument::Synth(patch) => parts.push(format!("\"synth\": {}", write_patch(patch, 3))),
        Instrument::Kit(pads) => {
            let pads: Vec<_> = pads
                .iter()
                .map(|pad| {
                    let mut parts = vec![
                        format!("\"name\": {}", quoted(&pad.name)),
                        format!("\"key\": {}", pad.key),
                        format!("\"sounds\": {}", pad.sounds),
                    ];
                    if pad.choke > 0 {
                        parts.push(format!("\"choke\": {}", pad.choke));
                    }
                    parts.push(format!("\"synth\": {}", write_patch(&pad.patch, 5)));
                    block('{', &parts, '}', 4)
                })
                .collect();
            parts.push(format!("\"kit\": {}", lines(&pads, 3)));
        }
    }
    if let Some(effects) = write_effects(&track.effects, 3) {
        parts.push(format!("\"effects\": {effects}"));
    }
    let patterns: Vec<_> = track
        .patterns
        .iter()
        .map(|pattern| {
            let notes: Vec<_> = pattern.notes.iter().map(write_note).collect();
            let parts = [
                format!("\"name\": {}", quoted(&pattern.name)),
                format!("\"length\": {}", pattern.length),
                format!("\"notes\": {}", lines(&notes, 5)),
            ];
            object(&parts, 4)
        })
        .collect();
    parts.push(format!("\"patterns\": {}", lines(&patterns, 3)));
    let clips = track.clips.iter();
    let clips: Vec<_> =
        clips.map(|clip| format!("[{}, {}, {}]", clip.pattern, clip.at, clip.length)).collect();
    parts.push(format!("\"clips\": [{}]", clips.join(", ")));
    object(&parts, 2)
}

/// An object that always has a line for each part.
fn object(parts: &[String], deep: usize) -> String {
    let space = "  ".repeat(deep + 1);
    format!("{{\n{space}{}\n{}}}", parts.join(&format!(",\n{space}")), "  ".repeat(deep))
}

/// A song as the text of its file.
pub fn write(song: &Song) -> String {
    let mut parts = vec![
        "\"format\": \"lumen-song\"".to_owned(),
        format!("\"version\": {VERSION}"),
        format!("\"tempo\": {}", number(song.tempo)),
    ];
    if song.root != 0 || song.scale != 0 {
        parts.push(format!("\"root\": \"{}\"", KEYS[usize::from(song.root % 12)]));
        let scale = SCALES.get(usize::from(song.scale)).map_or("", |(name, _)| name);
        parts.push(format!("\"scale\": {}", quoted(&Dial::key_of(scale))));
    }
    if song.volume != 0.0 {
        parts.push(format!("\"volume\": {}", number(song.volume)));
    }
    if let Some([from, to]) = song.repeats {
        parts.push(format!("\"repeats\": [{from}, {to}]"));
    }
    let tracks: Vec<_> = song.tracks.iter().map(write_track).collect();
    parts.push(format!("\"tracks\": {}", lines(&tracks, 1)));
    object(&parts, 0) + "\n"
}

// Reading.

fn float(value: &Value) -> Option<f32> {
    value.as_f64().map(|it| it as f32)
}

fn number_in(of: &Value, name: &str, or: f32) -> f32 {
    of.get(name).and_then(float).unwrap_or(or)
}

fn is_in(of: &Value, name: &str) -> bool {
    of.get(name).and_then(Value::as_bool).unwrap_or(false)
}

fn tick(value: Option<&Value>) -> Option<u32> {
    value?.as_i64().and_then(|it| u32::try_from(it).ok())
}

fn key(value: Option<&Value>) -> Option<u8> {
    value?.as_i64().and_then(|it| u8::try_from(it).ok()).filter(|key| *key < 128)
}

fn read_value(dial: &Dial, value: &Value) -> Option<f32> {
    let value = match dial.unit {
        Unit::Switch => f32::from(value.as_bool()?),
        Unit::Choice(_) | Unit::Beats => {
            let word = value.as_str()?;
            dial.place(|it| Dial::key_of(it) == word)?
        }
        _ => float(value)?,
    };
    Some(dial.keep(value))
}

/// Turns the dials that are in there. One that is wrong stays as it was.
fn read_dials(of: Option<&Value>, dials: &[Dial], mut turn: impl FnMut(usize, f32)) {
    for (at, dial) in dials.iter().enumerate() {
        let value = of.and_then(|of| of.get(dial.key)).and_then(|value| read_value(dial, value));
        if let Some(value) = value {
            turn(at, value);
        }
    }
}

fn read_patch(of: &Value) -> Patch {
    let mut patch = Patch::default();
    for (at, section) in SECTIONS.iter().enumerate() {
        read_dials(of.get(section.key), section.dials, |dial, value| patch.set(at, dial, value));
    }
    patch
}

fn read_effects(of: Option<&Value>, effects: &mut [Effect]) {
    for effect in effects {
        let of = of.and_then(|of| of.get(effect.kind.key()));
        effect.is_on = of.is_some_and(|of| is_in(of, "on"));
        read_dials(of, effect.kind.dials(), |dial, value| effect.set(dial, value));
    }
}

fn read_note(of: &Value) -> Option<Note> {
    let parts = of.as_array()?;
    let mut note = Note::new(tick(parts.first())?, tick(parts.get(1))?.max(1), key(parts.get(2))?);
    note.touch = parts.get(3).and_then(float).unwrap_or(note.touch).clamp(0.0, 1.0);
    note.slides = parts.get(4).and_then(Value::as_str) == Some("slides");
    Some(note)
}

fn read_track(of: &Value) -> Track {
    let instrument = match (of.get("synth"), of.get("kit")) {
        (_, Some(_)) => {
            let read = |of: &Value| {
                let key = self::key(of.get("key"))?;
                Some(Pad {
                    name: json::text(of, "name").unwrap_or_default().to_owned(),
                    key,
                    sounds: self::key(of.get("sounds")).unwrap_or(60),
                    choke: self::key(of.get("choke")).unwrap_or(0),
                    patch: of.get("synth").map(read_patch).unwrap_or_default(),
                })
            };
            Instrument::Kit(json::list(of, "kit").iter().filter_map(read).collect())
        }
        (synth, None) => Instrument::Synth(Box::new(synth.map(read_patch).unwrap_or_default())),
    };
    let mut track = Track::new(json::text(of, "name").unwrap_or("Track"), instrument);
    track.color = self::key(of.get("color")).unwrap_or(0);
    track.volume = number_in(of, "volume", 0.0).clamp(-60.0, 12.0);
    track.is_muted = is_in(of, "muted");
    read_effects(of.get("effects"), &mut track.effects);
    for of in json::list(of, "patterns") {
        let length = tick(of.get("length")).unwrap_or(384).max(1);
        let mut pattern = Pattern::new(json::text(of, "name").unwrap_or_default(), length);
        pattern.notes = json::list(of, "notes").iter().filter_map(read_note).collect();
        pattern.sort();
        track.patterns.push(pattern);
    }
    let clips = json::list(of, "clips").iter().filter_map(|clip| {
        let [pattern, at, length] = clip.as_array()? else { return None };
        let pattern = tick(Some(pattern))? as usize;
        Some(Clip { pattern, at: tick(Some(at))?, length: tick(Some(length))? })
    });
    track.clips = clips.filter(|clip| clip.pattern < track.patterns.len()).collect();
    track
}

/// Reads the text of a file.
pub fn read(text: &[u8]) -> Result<Song, String> {
    let of = json::read(text)?;
    if json::text(&of, "format") != Some("lumen-song") {
        return Err("it is not a song of Lumen".to_owned());
    }
    if json::whole(&of, "version").is_none_or(|version| version > VERSION) {
        return Err("it was made by a newer Lumen".to_owned());
    }
    let named = |name: &str, of: &str| Dial::key_of(name) == of;
    let scale = json::text(&of, "scale").unwrap_or("every-key");
    let root = json::text(&of, "root").unwrap_or("C");
    let repeats = match json::list(&of, "repeats") {
        [from, to] => tick(Some(from)).zip(tick(Some(to))).filter(|(from, to)| from < to),
        _ => None,
    };
    Ok(Song {
        tempo: number_in(&of, "tempo", 120.0).clamp(20.0, 400.0),
        root: KEYS.iter().position(|key| *key == root).unwrap_or(0) as u8,
        scale: SCALES.iter().position(|(name, _)| named(name, scale)).unwrap_or(0) as u8,
        repeats: repeats.map(|(from, to)| [from, to]),
        volume: number_in(&of, "volume", 0.0).clamp(-60.0, 12.0),
        tracks: json::list(&of, "tracks").iter().take(TRACKS).map(read_track).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::Kind;
    use crate::synth::patch::{FILTER_AT, LOUDNESS_AT, SECOND_AT, filter, loudness, wave};

    fn full() -> Song {
        let patch = Patch::default()
            .with(SECOND_AT, wave::ON, 1.0)
            .with(SECOND_AT, wave::KIND, 6.0)
            .with(SECOND_AT, wave::TUNE, -12.0)
            .with(FILTER_AT, filter::ON, 1.0)
            .with(FILTER_AT, filter::CUTOFF, 1234.5)
            .with(LOUDNESS_AT, loudness::RELEASE, 0.25);
        let mut lead = Track::new("Lead", Instrument::Synth(Box::new(patch.clone())));
        (lead.volume, lead.is_muted, lead.color) = (-3.5, true, 4);
        let echo = &mut lead.effects[Kind::Echo as usize];
        echo.is_on = true;
        (echo.values[0], echo.values[1]) = (1.0, 2.0);
        lead.effects[0].values[2] = 900.0;
        let mut pattern = Pattern::new("Verse", 384);
        pattern.notes =
            vec![Note::new(0, 24, 60), Note { slides: true, touch: 0.33, ..Note::new(24, 48, 67) }];
        lead.patterns = vec![pattern, Pattern::new("", 96)];
        lead.clips =
            vec![Clip { pattern: 0, at: 0, length: 768 }, Clip { pattern: 1, at: 768, length: 96 }];
        let pad = Pad { name: "Kick \"a\"".into(), key: 36, sounds: 48, choke: 2, patch };
        Song {
            tempo: 132.5,
            root: 9,
            scale: 2,
            repeats: Some([96, 384]),
            tracks: vec![lead, Track::new("Drums", Instrument::Kit(vec![pad]))],
            volume: -1.0,
        }
    }

    #[test]
    fn a_song_comes_back_as_it_was() {
        let song = full();
        let text = write(&song);
        assert_eq!(read(text.as_bytes()).as_ref(), Ok(&song), "{text}");
        assert_eq!(write(&read(text.as_bytes()).unwrap()), text);
        assert!(text.contains(r#""echo": { "on": true, "way": "ping-pong", "time": "1/8t" }"#));
        assert!(is_one("a/b.song") && is_one("jump.SOUND") && !is_one("song.wav"));
    }

    #[test]
    fn a_changed_note_is_a_changed_line() {
        let mut song = full();
        let before = write(&song);
        song.tracks[0].patterns[0].notes[0].key = 61;
        let after = write(&song);
        let changed = before.lines().zip(after.lines()).filter(|(one, other)| one != other).count();
        assert_eq!((changed, before.lines().count()), (1, after.lines().count()));
    }

    #[test]
    fn what_is_wrong_is_left_out_or_said() {
        assert!(read(b"{}").is_err() && read(b"no").is_err());
        assert_eq!(
            read(br#"{"format": "lumen-song", "version": 9}"#),
            Err("it was made by a newer Lumen".to_owned())
        );
        let song = read(
            br#"{"format": "lumen-song", "version": 1, "tempo": 9999, "tracks": [{
                "synth": {"filter": {"cutoff": "loud", "peak": 7}, "tea": 4},
                "effects": {"tea": {}, "crush": {"on": true, "bits": 3}},
                "patterns": [{"notes": [[0, 24], [0, 24, 60], [0, 24, 200]]}],
                "clips": [[5, 0, 96], [0, 0, 96]]
            }]}"#,
        )
        .unwrap();
        let track = &song.tracks[0];
        let patch = track.instrument.patch(0).unwrap();
        assert_eq!(song.tempo, 400.0);
        assert_eq!(patch.get(FILTER_AT, filter::PEAK), 1.0);
        assert_eq!(patch.get(FILTER_AT, filter::CUTOFF), 2_000.0);
        let crush = track.effects[Kind::Crush as usize];
        assert_eq!((crush.is_on, crush.values[0], track.clips.len()), (true, 3.0, 1));
        assert_eq!(track.patterns[0].notes.len(), 1);
    }
}
