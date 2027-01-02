//! A game that is changed while it runs, and looked at from the editor.
//!
//! A file that is saved is read again. Of a program, what was changed is run again and
//! everything else keeps what it has, which is up to [`Interpreter::reload`]. A picture or a
//! sound is changed for everything that uses it. After that the game's `reloaded(files)` is
//! called, for whatever else depends on them.
//!
//! [`Interpreter::reload`]: ghost_lang::Interpreter::reload

pub mod link;
pub mod screen;
mod watch;

use crate::game::Game;
use crate::panel::{Control, ControlKind, Filling};
use crate::terminal::{note, warn};
use crate::{assets, particles, shader, sprite, text, tilemap};
use ghost_lang::fault::{Fault, Frame};
use ghost_lang::host::{Kept, Value};
use link::{Link, Place, Row, Spot, ToEditor, ToGame};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use watch::Watch;

/// How often somebody who looks is told what there is now.
const LOOKS: Duration = Duration::from_millis(100);

/// How deep a variable can be that a panel changes, and how many things are looked into to find
/// it.
const DEEPEST: usize = 5;
const MOST_LOOKED_INTO: usize = 1_000;

/// The most characters of an answer that are sent.
const LONGEST: usize = 10_000;

/// What changes a game while it runs.
pub struct Live {
    watch: Watch,
    link: Option<Link>,
    /// What the editor looks at, with what it was told last.
    seen: Vec<(Place, Option<Vec<Row>>)>,
    sees_panels: bool,
    panels: Vec<(String, Vec<Control>)>,
    /// What to call when something in a panel is changed, in the same order.
    changes: Vec<Vec<Option<Kept>>>,
    /// The variables that something in a panel changed: its panel, its label, and those.
    led: HashMap<(String, String), Vec<Place>>,
    /// When it was told last.
    told: Option<Instant>,
}

/// What came of files that were saved.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Followed {
    /// The ones that the game goes on with.
    pub files: Vec<String>,
    /// The ones with something wrong in them, which it goes on without.
    pub refused: Vec<String>,
    /// Lines of the program that are new and have not run, because they only do when the
    /// game begins.
    pub later: Vec<(String, usize)>,
    /// Whether it had to start again, because it never got through its start before.
    pub has_restarted: bool,
}

impl Game {
    /// Makes it follow the files in its folder, and the editor if one plays it. This has to
    /// be said before it starts.
    pub fn watch(&mut self) {
        let link = Link::find();
        self.engine.panels.is_open.set(link.is_some());
        self.live = Some(Live {
            watch: Watch::new(&self.engine.folder),
            link,
            seen: Vec::new(),
            sees_panels: false,
            panels: Vec::new(),
            changes: Vec::new(),
            led: HashMap::new(),
            told: None,
        });
    }

    /// Tells the editor what the pointer is over the game now.
    pub(crate) fn tell_pointer(&self, pointer: link::Pointer) {
        if let Some(live) = &self.live {
            live.say(&ToEditor::Pointer(pointer));
        }
    }

    /// Says that the game has begun.
    pub(crate) fn tell_beginning(&mut self) {
        let files = self.ghost.files();
        let Some(live) = &mut self.live else { return };
        live.changes.clear();
        live.led.clear();
        live.panels.clear();
        live.seen.iter_mut().for_each(|(_, told)| *told = None);
        live.say(&ToEditor::Began(files));
    }

    /// Does what the editor asks for, and goes over to files that have been saved.
    pub(crate) fn follow_live(&mut self) {
        let Some(live) = &self.live else { return };
        let changed = live.watch.changed();
        let heard = live.link.as_ref().map(Link::heard).unwrap_or_default();
        if !changed.is_empty() {
            let followed = self.follow(&changed);
            self.tell_followed(followed);
        }
        for message in heard {
            self.answer(message);
        }
        self.tell_what_is_seen();
    }

    fn tell_followed(&mut self, followed: Followed) {
        let Some(live) = &mut self.live else { return };
        // The program may be another now.
        live.led.clear();
        let Followed { files, refused, later, has_restarted } = followed;
        if live.link.is_some() {
            if !refused.is_empty() {
                live.say(&ToEditor::Refused(refused));
            }
            if !files.is_empty() && !has_restarted {
                live.say(&ToEditor::Reloaded(files, later));
            }
            return;
        }
        if has_restarted {
            note("started again");
        } else if !files.is_empty() {
            note(&format!("reloaded {}", files.join(", ")));
        }
        for (file, line) in later {
            note(&format!("{file}:{line} only runs when the game starts"));
        }
    }

    /// Goes on with files as they are now, given by where they are.
    pub fn follow(&mut self, paths: &[PathBuf]) -> Followed {
        // Something may have got another name, or been moved.
        self.engine.known.borrow_mut().clear();
        let folder = self.engine.folder.clone();
        let name = |path: &Path| {
            let path = path.strip_prefix(&folder).unwrap_or(path);
            path.to_string_lossy().replace('\\', "/")
        };
        let mut followed = Followed::default();
        let is_program = |path: &&PathBuf| path.extension().is_some_and(|end| end == "gs");
        let (programs, others): (Vec<_>, Vec<_>) = paths.iter().partition(is_program);
        if !programs.is_empty() && !self.reports.can_resume() {
            // There is nothing that could go on.
            self.restart();
            followed.files = paths.iter().map(|path| name(path)).collect();
            followed.has_restarted = true;
            return followed;
        }

        // Pictures and sounds go first, for a program that uses them at once.
        for path in others {
            match self.reread(path) {
                // The game may read it itself.
                Ok(_) => followed.files.push(name(path)),
                Err(why) => {
                    warn(format!(
                        "can't use `{}`, so the game keeps the old one: {why}",
                        name(path)
                    ));
                    followed.refused.push(name(path));
                }
            }
        }

        // One can need what is new in another, so those with something wrong get another try
        // after the rest.
        let mut waiting: Vec<(String, Vec<Fault>)> =
            programs.iter().map(|path| (name(path), Vec::new())).collect();
        loop {
            let before = waiting.len();
            waiting.retain_mut(|(file, faults)| {
                let text = match std::fs::read_to_string(folder.join(&*file)) {
                    Ok(text) => text,
                    // It is gone again.
                    Err(_) => return false,
                };
                match self.ghost.reload(file, &text) {
                    Ok(Some(done)) => {
                        followed.files.push(file.clone());
                        followed.later.extend(done.later.iter().map(|line| (file.clone(), *line)));
                        false
                    }
                    Ok(None) => false,
                    Err(why) => {
                        *faults = why;
                        true
                    }
                }
            });
            if waiting.is_empty() || waiting.len() == before {
                break;
            }
        }
        self.follow_exit();
        if !followed.files.is_empty() {
            let had_report = self.reports.shown.is_some();
            self.reports.forgive();
            if had_report {
                self.show_cursor(false);
            }
        }
        for (file, faults) in waiting {
            self.reports.write(&self.ghost, &faults);
            followed.refused.push(file);
        }
        if !followed.files.is_empty() {
            let files = followed.files.iter().map(|file| file.clone().into()).collect();
            self.callback("reloaded", &[Value::List(files)]);
        }
        followed
    }

    /// Reads a file again if the game has loaded it as a picture, a sound, a map, a shader or a
    /// font, and answers whether it has.
    fn reread(&mut self, path: &Path) -> Result<bool, String> {
        if tilemap::reread(&self.engine, path)?
            || particles::reread(&self.engine, path)?
            || shader::reread(&self.engine, path)?
            || text::reread(&self.engine, path)?
        {
            return Ok(true);
        }
        if self.engine.canvas.borrow().pictures_of(path).is_empty() {
            return self.engine.sound.reread(path);
        }
        let bytes = std::fs::read(path).map_err(|why| assets::reason(&why))?;
        sprite::reread(&self.engine, path, &bytes)
    }

    // The editor

    fn answer(&mut self, message: ToGame) {
        let answer = match message {
            ToGame::Look(places) => {
                let Some(live) = &mut self.live else { return };
                let old = std::mem::take(&mut live.seen);
                live.seen = places
                    .into_iter()
                    .map(|place| {
                        let told = old.iter().find(|(known, _)| *known == place);
                        let told = told.and_then(|(_, rows)| rows.clone());
                        (place, told)
                    })
                    .collect();
                // It wants to see them now.
                live.told = None;
                return;
            }
            ToGame::LookAtPanels(is_seen) => {
                let Some(live) = &mut self.live else { return };
                live.sees_panels = is_seen;
                // It is told everything again.
                live.panels.clear();
                live.told = None;
                return;
            }
            ToGame::Set(place, value) => {
                let path: Vec<&str> = place.path.iter().map(String::as_str).collect();
                let done = self.ghost.set_variable(&place.file, &path, value);
                if let Some(live) = &mut self.live {
                    live.told = None;
                }
                match done {
                    Ok(true) => ToEditor::Found(place.clone(), self.spot(&place)),
                    Ok(false) => ToEditor::NotSet(place, "it isn't there any more".to_owned()),
                    Err(fault) => ToEditor::NotSet(place, fault.message),
                }
            }
            ToGame::Find(place) => ToEditor::Found(place.clone(), self.spot(&place)),
            ToGame::Run(text) => ToEditor::Answered(self.run_line(&text)),
            ToGame::Happened(event) => {
                self.handle(event);
                return;
            }
            ToGame::Change(panel, at, label, value) => {
                self.change(&panel, at, &label, value);
                return;
            }
        };
        if let Some(live) = &self.live {
            live.say(&answer);
        }
    }

    /// Where the program says what something is at first.
    fn spot(&mut self, place: &Place) -> Option<Spot> {
        let path: Vec<&str> = place.path.iter().map(String::as_str).collect();
        let written = self.ghost.written(&place.file, &path)?;
        let range = [written.range.start, written.range.end];
        Some(Spot { file: written.file, range, text: written.text, value: written.value })
    }

    /// Runs a line of Ghost as if it were in the game's main file.
    fn run_line(&mut self, text: &str) -> Option<String> {
        let outcome = self.ghost.evaluate("typed", text);
        self.follow_exit();
        match outcome {
            Ok(answer) => {
                let answer = answer.unwrap_or_default();
                let mut short: String = answer.chars().take(LONGEST).collect();
                if short.len() < answer.len() {
                    short.push('…');
                }
                Some(short)
            }
            Err(faults) => {
                // Typing the same again is not the same failure once more.
                self.reports.flush();
                self.reports.write(&self.ghost, &faults);
                None
            }
        }
    }

    /// Something in a panel was changed.
    fn change(&mut self, panel: &str, at: usize, label: &str, value: Value) {
        let Some(live) = &mut self.live else { return };
        live.told = None;
        let Some(index) = live.panels.iter().position(|(name, _)| name == panel) else { return };
        // The panel may have other things in there by now.
        let Some(control) = live.panels[index].1.get(at).filter(|it| it.label == label) else {
            return;
        };
        let Some(change) = live.changes[index][at].clone() else { return };
        let is_button = control.kind == ControlKind::Button;
        let given = match (&control.kind, value) {
            (ControlKind::Button, _) => Vec::new(),
            (ControlKind::Color(_), Value::String(text)) => match crate::color::from_hex(&text) {
                Some(color) => vec![color.value()],
                None => return,
            },
            (_, value) => vec![value],
        };
        // What it changed the last time is likely what it changes now, as when a slider is
        // dragged, and nothing else has to be looked at then.
        let control = (panel.to_owned(), label.to_owned());
        // A button does something. It isn't there to find a value that is to be kept.
        let known = if is_button {
            Some(Vec::new())
        } else {
            self.live.as_ref().and_then(|live| live.led.get(&control).cloned())
        };
        let before = match &known {
            Some(places) => self.values_at(places),
            None => self.values(),
        };
        let outcome = self.ghost.call_kept(&change, &given);
        self.follow_exit();
        if let Err(fault) = outcome {
            return self.raise_in_panel(panel, *fault);
        }
        // Nothing else has run in between, so this is what the panel is for.
        let places: Vec<Place> = before.iter().map(|(place, _)| place.clone()).collect();
        let mut led: Vec<(Place, (Value, Spot))> = Vec::new();
        for ((place, old), (_, new)) in before.into_iter().zip(self.values_at(&places)) {
            if old == new && known.is_none() {
                continue;
            }
            let Some(spot) = self.spot(&place) else { continue };
            // The same can be found in more than one way. The first is the shortest.
            if !led.iter().any(|(_, (_, it))| (&it.file, it.range) == (&spot.file, spot.range)) {
                led.push((place, (new, spot)));
            }
        }
        if let Some(live) = self.live.as_mut().filter(|_| !led.is_empty()) {
            live.led.insert(control, led.iter().map(|(place, _)| place.clone()).collect());
            live.say(&ToEditor::Led(panel.to_owned(), label.to_owned(), led));
        }
    }

    /// What some places have now, or `null` for what has parts or is gone.
    fn values_at(&mut self, places: &[Place]) -> Vec<(Place, Value)> {
        // Those beside each other are asked for once.
        let mut parts: HashMap<(&str, &[String]), HashMap<String, Value>> = HashMap::new();
        let mut found = Vec::new();
        for place in places {
            let Some((name, holder)) = place.path.split_last() else { continue };
            let parts = parts.entry((&place.file, holder)).or_insert_with(|| {
                let path: Vec<&str> = holder.iter().map(String::as_str).collect();
                let all = self.ghost.variables(&place.file, &path).into_iter();
                all.filter_map(|it| Some((it.name, it.value?))).collect()
            });
            found.push((place.clone(), parts.get(name).cloned().unwrap_or(Value::Null)));
        }
        found
    }

    /// What the program's variables have, and what is in there, as far as it can be written.
    /// What is less deep comes first.
    fn values(&mut self) -> Vec<(Place, Value)> {
        let mut found = Vec::new();
        let files = self.ghost.files().into_iter();
        let mut next: VecDeque<Place> =
            files.map(|file| Place { file, path: Vec::new() }).collect();
        // Things can lead back to each other, so this has to end somewhere.
        let mut left = MOST_LOOKED_INTO;
        while let Some(holder) = next.pop_front() {
            let path: Vec<&str> = holder.path.iter().map(String::as_str).collect();
            for part in self.ghost.variables(&holder.file, &path) {
                let mut place = holder.clone();
                place.path.push(part.name);
                if let Some(value) = part.value {
                    found.push((place, value));
                } else if part.has_parts && place.path.len() < DEEPEST {
                    next.push_back(place);
                }
            }
            left -= 1;
            if left == 0 {
                break;
            }
        }
        found
    }

    fn raise_in_panel(&mut self, panel: &str, mut fault: Fault) {
        let place = format!("the panel \"{panel}\"");
        fault.trace.push(Frame::new(Some(place.clone()), None));
        self.raise(&[fault], &place, true);
    }

    /// Tells the editor what has changed of what it looks at.
    fn tell_what_is_seen(&mut self) {
        let Some(live) = &mut self.live else { return };
        if live.link.is_none() || live.told.is_some_and(|told| told.elapsed() < LOOKS) {
            return;
        }
        live.told = Some(Instant::now());
        for at in 0..live.seen.len() {
            let place = &live.seen[at].0;
            let path: Vec<&str> = place.path.iter().map(String::as_str).collect();
            let rows = self.ghost.variables(&place.file, &path).into_iter().map(|it| Row {
                name: it.name,
                text: it.text,
                value: it.value,
                has_parts: it.has_parts,
                can_change: it.can_change,
            });
            let rows: Vec<Row> = rows.collect();
            if live.seen[at].1.as_ref() != Some(&rows) {
                // If it can't be sent now it is tried again the next time.
                if live.say(&ToEditor::Has(live.seen[at].0.clone(), rows.clone())) {
                    live.seen[at].1 = Some(rows);
                }
            }
        }
        if live.sees_panels && self.reports.shown.is_none() {
            self.fill_panels();
        }
    }

    /// Asks the game what is in its panels now.
    fn fill_panels(&mut self) {
        let all = self.engine.panels.all.borrow().clone();
        let (mut panels, mut changes) = (Vec::new(), Vec::new());
        for (name, fill) in all {
            let filling = Rc::new(Filling::default());
            let outcome = self.ghost.call_kept(&fill, &[Value::object(filling.clone())]);
            self.follow_exit();
            if let Err(fault) = outcome {
                self.raise_in_panel(&name, *fault);
                return;
            }
            let (controls, change): (Vec<_>, Vec<_>) = filling.0.take().into_iter().unzip();
            panels.push((name, controls));
            changes.push(change);
        }
        let Some(live) = &mut self.live else { return };
        live.changes = changes;
        if live.panels != panels && live.say(&ToEditor::Panels(panels.clone())) {
            live.panels = panels;
        }
    }
}

impl Live {
    fn say(&self, message: &ToEditor) -> bool {
        self.link.as_ref().is_some_and(|link| link.say(message))
    }
}

/// How a colour is sent in [`ToGame::Change`].
pub fn color(channels: [u8; 4]) -> Value {
    let [red, green, blue, alpha] = channels;
    Value::String(format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}"))
}
