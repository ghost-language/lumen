//! Reads and writes a `.song` and a `.sound`, which are the same: JSON that a person can read.
//! Only what is not as it was at first is in there, and a note has a line of its own, so that
//! a small change is a small change of the file.

use super::dial::{Dial, Unit};
use super::effect::Kind;
use super::patch::{DRAWN, FIRST_OSC, OSCILLATORS, POINTS, Patch, SECTIONS, Spot, Start, osc};
use super::song::{
    Clip, Curve, Effect, Instrument, Note, Pad, Pattern, Place, SCALES, Song, Track,
};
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
        Unit::Choice(_) => quoted(&Dial::key_of(dial.word(value).unwrap_or_default())),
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

fn write_patch(patch: &Patch, deep: usize) -> String {
    let plain = Patch::default();
    let mut parts = Vec::new();
    for (section, about) in SECTIONS.iter().enumerate() {
        let mut inside: Vec<String> = Vec::new();
        for (at, dial) in about.dials.iter().enumerate() {
            let spot = Spot::new(section, at);
            if patch.get(spot) != plain.get(spot) {
                inside.push(format!("\"{}\": {}", dial.key, value_of(dial, patch.get(spot))));
            }
        }
        if section < OSCILLATORS {
            if patch.drawn[section] != plain.drawn[section]
                && patch.get(Spot::new(section, osc::WAVE)) as usize == DRAWN
            {
                let points: Vec<_> = patch.drawn[section].iter().map(|it| number(*it)).collect();
                inside.push(format!("\"drawn\": [{}]", points.join(", ")));
            }
            if !patch.samples[section].is_empty() {
                inside.push(format!("\"sample\": {}", quoted(&patch.samples[section])));
            }
        }
        if !inside.is_empty() {
            parts.push(format!("\"{}\": {}", about.key, block('{', &inside, '}', deep + 1)));
        }
    }
    if !patch.links.is_empty() {
        let links: Vec<_> = patch
            .links
            .iter()
            .map(|it| {
                format!("[\"{}\", \"{}\", {}]", it.from.key(), it.to.key(), number(it.amount))
            })
            .collect();
        parts.push(format!("\"links\": {}", lines(&links, deep + 1)));
    }
    block('{', &parts, '}', deep)
}

fn write_effects(effects: &[Effect], deep: usize) -> String {
    let effects: Vec<_> = effects
        .iter()
        .map(|effect| {
            let mut parts = vec![format!("\"kind\": \"{}\"", effect.kind.key())];
            if !effect.is_on {
                parts.push("\"on\": false".to_owned());
            }
            for (dial, value) in effect.kind.dials().iter().zip(&effect.values) {
                // `kind` is also what a filter lets through.
                let key = if dial.key == "kind" { "way" } else { dial.key };
                if *value != dial.start {
                    parts.push(format!("\"{key}\": {}", value_of(dial, *value)));
                }
            }
            block('{', &parts, '}', deep + 1)
        })
        .collect();
    lines(&effects, deep)
}

fn write_place(place: Place) -> String {
    match place {
        Place::Volume => "\"volume\"".to_owned(),
        Place::Pan => "\"pan\"".to_owned(),
        Place::Dial(spot) => quoted(&spot.key()),
        Place::Effect(effect, dial) => format!("[{effect}, {dial}]"),
    }
}

fn write_note(note: &Note) -> String {
    let mut text = format!("[{}, {}, {}", note.at, note.length, note.key);
    let mut more = Vec::new();
    if note.slides {
        more.push("\"slides\": true".to_owned());
    }
    if note.chance < 1.0 {
        more.push(format!("\"chance\": {}", number(note.chance)));
    }
    if note.times > 1 {
        more.push(format!("\"times\": {}", note.times));
    }
    let _ = write!(text, ", {}", number(note.touch));
    if !more.is_empty() {
        let _ = write!(text, ", {{ {} }}", more.join(", "));
    }
    text + "]"
}

fn write_track(track: &Track) -> String {
    let mut parts = vec![format!("\"name\": {}", quoted(&track.name))];
    parts.push(format!("\"color\": {}", track.color));
    if track.volume != 0.0 {
        parts.push(format!("\"volume\": {}", number(track.volume)));
    }
    if track.pan != 0.0 {
        parts.push(format!("\"pan\": {}", number(track.pan)));
    }
    for (key, is_on) in [("muted", track.is_muted), ("alone", track.is_alone)] {
        if is_on {
            parts.push(format!("\"{key}\": true"));
        }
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
    if !track.effects.is_empty() {
        parts.push(format!("\"effects\": {}", write_effects(&track.effects, 3)));
    }
    let patterns: Vec<_> = track
        .patterns
        .iter()
        .map(|pattern| {
            let notes: Vec<_> = pattern.notes.iter().map(write_note).collect();
            let mut parts = vec![
                format!("\"name\": {}", quoted(&pattern.name)),
                format!("\"length\": {}", pattern.length),
                format!("\"notes\": {}", lines(&notes, 5)),
            ];
            if !pattern.curves.is_empty() {
                let curves: Vec<_> = pattern
                    .curves
                    .iter()
                    .map(|curve| {
                        let points = curve.points.iter();
                        let points: Vec<_> =
                            points.map(|(at, part)| format!("[{at}, {}]", number(*part))).collect();
                        let turns = write_place(curve.turns);
                        format!("{{ \"turns\": {turns}, \"points\": [{}] }}", points.join(", "))
                    })
                    .collect();
                parts.push(format!("\"curves\": {}", lines(&curves, 5)));
            }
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
        format!("\"bar\": {}", song.bar),
    ];
    if song.swing > 0.0 {
        parts.push(format!("\"swing\": {}", number(song.swing)));
    }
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
    if !song.marks.is_empty() {
        let marks = song.marks.iter();
        let marks: Vec<_> = marks.map(|(at, name)| format!("[{at}, {}]", quoted(name))).collect();
        parts.push(format!("\"marks\": [{}]", marks.join(", ")));
    }
    if !song.effects.is_empty() {
        parts.push(format!("\"effects\": {}", write_effects(&song.effects, 1)));
    }
    let tracks: Vec<_> = song.tracks.iter().map(write_track).collect();
    parts.push(format!("\"tracks\": {}", lines(&tracks, 1)));
    object(&parts, 0) + "\n"
}

/// An instrument as a text, to be kept or copied.
pub fn write_instrument(patch: &Patch) -> String {
    write_patch(patch, 0) + "\n"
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
        Unit::Choice(words) => {
            let word = value.as_str()?;
            words.iter().position(|it| Dial::key_of(it) == word)? as f32
        }
        _ => float(value)?,
    };
    Some(dial.keep(value))
}

fn read_patch(of: &Value) -> Patch {
    let mut patch = Patch::default();
    for (section, about) in SECTIONS.iter().enumerate() {
        let Some(inside) = of.get(about.key) else { continue };
        for (at, dial) in about.dials.iter().enumerate() {
            if let Some(value) = inside.get(dial.key).and_then(|value| read_value(dial, value)) {
                patch.set(Spot::new(section, at), value);
            }
        }
        if section < FIRST_OSC + OSCILLATORS {
            let points: Vec<f32> = json::list(inside, "drawn").iter().filter_map(float).collect();
            if let Ok(points) = <[f32; POINTS]>::try_from(points) {
                patch.drawn[section] = points.map(|it| it.clamp(-1.0, 1.0));
            }
            json::text(inside, "sample")
                .unwrap_or_default()
                .clone_into(&mut patch.samples[section]);
        }
    }
    for link in json::list(of, "links") {
        let Some([from, to, amount]) = link.as_array() else { continue };
        let from = Start::ALL.into_iter().find(|start| from.as_str() == Some(start.key()));
        let to = to.as_str().and_then(Spot::with_key).filter(|spot| spot.is_movable());
        if let (Some(from), Some(to), Some(amount)) = (from, to, float(amount)) {
            patch.link(from, to, amount);
        }
    }
    patch
}

fn read_effects(of: &Value) -> Vec<Effect> {
    let effects = json::list(of, "effects").iter();
    let read = |of: &Value| {
        let kind = json::text(of, "kind")?;
        // One that is not known here is left out, and the rest is still heard.
        let kind = Kind::ALL.into_iter().find(|it| it.key() == kind)?;
        let mut effect = Effect::new(kind);
        effect.is_on = of.get("on").and_then(Value::as_bool).unwrap_or(true);
        for (at, dial) in kind.dials().iter().enumerate() {
            let key = if dial.key == "kind" { "way" } else { dial.key };
            if let Some(value) = of.get(key).and_then(|value| read_value(dial, value)) {
                effect.values[at] = value;
            }
        }
        Some(effect)
    };
    effects.filter_map(read).collect()
}

fn read_note(of: &Value) -> Option<Note> {
    let parts = of.as_array()?;
    let mut note = Note::new(tick(parts.first())?, tick(parts.get(1))?.max(1), key(parts.get(2))?);
    note.touch = parts.get(3).and_then(float).unwrap_or(note.touch).clamp(0.0, 1.0);
    if let Some(more) = parts.get(4) {
        note.slides = is_in(more, "slides");
        note.chance = number_in(more, "chance", 1.0).clamp(0.0, 1.0);
        note.times = json::whole(more, "times").unwrap_or(1).clamp(1, 16) as u8;
    }
    Some(note)
}

fn read_curve(of: &Value) -> Option<Curve> {
    let turns = of.get("turns")?;
    let turns = match (turns.as_str(), turns.as_array()) {
        (Some("volume"), _) => Place::Volume,
        (Some("pan"), _) => Place::Pan,
        (Some(spot), _) => Place::Dial(Spot::with_key(spot)?),
        (_, Some([effect, dial])) => Place::Effect(key(Some(effect))?, key(Some(dial))?),
        _ => return None,
    };
    let points = json::list(of, "points").iter();
    let mut points: Vec<_> = points
        .filter_map(|point| {
            let [at, part] = point.as_array()? else { return None };
            Some((tick(Some(at))?, float(part)?.clamp(0.0, 1.0)))
        })
        .collect();
    points.sort_by_key(|(at, _)| *at);
    Some(Curve { turns, points })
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
    track.pan = number_in(of, "pan", 0.0).clamp(-1.0, 1.0);
    (track.is_muted, track.is_alone) = (is_in(of, "muted"), is_in(of, "alone"));
    track.effects = read_effects(of);
    for of in json::list(of, "patterns") {
        let length = tick(of.get("length")).unwrap_or(384).max(1);
        let mut pattern = Pattern::new(json::text(of, "name").unwrap_or_default(), length);
        pattern.notes = json::list(of, "notes").iter().filter_map(read_note).collect();
        pattern.sort();
        pattern.curves = json::list(of, "curves").iter().filter_map(read_curve).collect();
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
    let marks = json::list(&of, "marks").iter().filter_map(|mark| {
        let [at, name] = mark.as_array()? else { return None };
        Some((tick(Some(at))?, name.as_str()?.to_owned()))
    });
    Ok(Song {
        tempo: number_in(&of, "tempo", 120.0).clamp(20.0, 400.0),
        bar: json::whole(&of, "bar").unwrap_or(4).clamp(1, 16) as u32,
        swing: number_in(&of, "swing", 0.0).clamp(0.0, 1.0),
        root: KEYS.iter().position(|key| *key == root).unwrap_or(0) as u8,
        scale: SCALES.iter().position(|(name, _)| named(name, scale)).unwrap_or(0) as u8,
        repeats: repeats.map(|(from, to)| [from, to]),
        marks: marks.collect(),
        volume: number_in(&of, "volume", 0.0).clamp(-60.0, 12.0),
        effects: read_effects(&of),
        tracks: json::list(&of, "tracks").iter().map(read_track).collect(),
    })
}

/// Reads an instrument that was written on its own.
pub fn read_instrument(text: &str) -> Result<Patch, String> {
    json::read(text.as_bytes()).map(|of| read_patch(&of))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::patch::{FILTER_AT, FIRST_ENV, FIRST_LFO, SAMPLE, env, filter, lfo};

    fn full() -> Song {
        let mut patch = Patch::default()
            .with(FIRST_OSC, osc::WAVE, DRAWN as f32)
            .with(FIRST_OSC + 1, osc::ON, 1.0)
            .with(FIRST_OSC + 1, osc::WAVE, SAMPLE as f32)
            .with(FILTER_AT, filter::ON, 1.0)
            .with(FILTER_AT, filter::CUTOFF, 1234.5)
            .with(FIRST_ENV, env::RELEASE, 0.25)
            .with(FIRST_LFO, lfo::SYNC, 7.0)
            .moved(Start::Lfo(0), FILTER_AT, filter::CUTOFF, -0.25);
        patch.drawn[0] = std::array::from_fn(|at| (at as f32 / 31.0 * 100.0).round() / 100.0);
        patch.samples[1] = "resources/a \"b\".wav".to_owned();
        let mut lead = Track::new("Lead", Instrument::Synth(Box::new(patch.clone())));
        (lead.volume, lead.pan, lead.is_muted, lead.color) = (-3.5, 0.25, true, 4);
        lead.effects = vec![
            Effect::new(Kind::Filter).with("kind", 2.0).with("cutoff", 900.0),
            Effect { is_on: false, ..Effect::new(Kind::Echo).with("sync", 11.0) },
        ];
        let mut pattern = Pattern::new("Verse", 384);
        pattern.notes = vec![
            Note::new(0, 24, 60),
            Note { slides: true, chance: 0.5, times: 3, touch: 0.33, ..Note::new(24, 48, 67) },
        ];
        pattern.curves = vec![
            Curve { turns: Place::Volume, points: vec![(0, 0.0), (96, 1.0)] },
            Curve {
                turns: Place::Dial(Spot::new(FILTER_AT, filter::PEAK)),
                points: vec![(0, 0.5)],
            },
            Curve { turns: Place::Effect(1, 2), points: vec![] },
        ];
        lead.patterns = vec![pattern, Pattern::new("", 96)];
        lead.clips =
            vec![Clip { pattern: 0, at: 0, length: 768 }, Clip { pattern: 1, at: 768, length: 96 }];
        let pad = Pad { name: "Kick".into(), key: 36, sounds: 48, choke: 2, patch };
        Song {
            tempo: 132.5,
            bar: 3,
            swing: 0.2,
            root: 9,
            scale: 2,
            repeats: Some([96, 384]),
            marks: vec![(0, "Start".into()), (384, "Battle".into())],
            tracks: vec![lead, Track::new("Drums", Instrument::Kit(vec![pad]))],
            volume: -1.0,
            effects: vec![Effect::new(Kind::Compressor)],
        }
    }

    #[test]
    fn a_song_comes_back_as_it_was() {
        let song = full();
        let text = write(&song);
        assert_eq!(read(text.as_bytes()).as_ref(), Ok(&song), "{text}");
        assert_eq!(write(&read(text.as_bytes()).unwrap()), text);
        assert_eq!(song.files(), ["resources/a \"b\".wav"]);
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
                "synth": {"filter": {"cutoff": "loud", "peak": 7}, "links": [["lfo1", "osc1.on", 1]]},
                "effects": [{"kind": "tea"}, {"kind": "crush", "bits": 3}],
                "patterns": [{"notes": [[0, 24], [0, 24, 60], [0, 24, 200]]}],
                "clips": [[5, 0, 96], [0, 0, 96]]
            }]}"#,
        )
        .unwrap();
        let track = &song.tracks[0];
        let patch = track.instrument.patch(0).unwrap();
        assert_eq!(song.tempo, 400.0);
        assert_eq!(patch.get(Spot::new(FILTER_AT, filter::PEAK)), 1.0);
        assert!(patch.links.is_empty());
        assert_eq!((track.effects.len(), track.clips.len()), (1, 1));
        assert_eq!(track.patterns[0].notes.len(), 1);
    }

    #[test]
    fn an_instrument_can_be_kept() {
        let song = full();
        let patch = song.tracks[0].instrument.patch(0).unwrap();
        assert_eq!(read_instrument(&write_instrument(patch)).as_ref(), Ok(patch));
        assert!(is_one("a/b.song") && is_one("jump.SOUND") && !is_one("song.wav"));
    }
}
