//! Makes sounds and songs in a window.

use lumen::synth::{BAR, BEAT};

use super::*;
use crate::song::{Lower, Part, SongEditor};
use crate::song_act::{self, SongAct};

fn editor(window: &Runtime<App>) -> &SongEditor {
    window.state.song().expect("a song is seen")
}

/// Whether the sound was played since the last time this was asked. It may still play: how long
/// it takes is up to the clock, and not to how many frames went by.
fn was_heard(window: &Runtime<App>) -> bool {
    let mut player = editor(window).desk.player();
    let was_heard = player.is_playing() || player.tick() > 0.0;
    player.stop();
    player.go_to(0.0);
    was_heard
}

fn act(window: &mut Runtime<App>, act: SongAct) {
    window.update(|app, tx| act.run(app, tx));
    settle(window);
}

fn command(window: &mut Runtime<App>, key: char, shift: bool) {
    let mods = Mods { shift, cmd: true, ..Mods::default() };
    window.key(KeyEvent { key: Key::Command(key), mods });
    settle(window);
}

/// Makes a song or a sound through the dialog.
pub(super) fn made(game: &Game, what: Command, name: &str) -> Runtime<App> {
    let settings = game.0.join(".settings/settings");
    let mut window = window_with(Settings::default(), Some(settings), Some(game));
    window.update(|app, tx| what.run(app, tx));
    settle(&mut window);
    letters(&mut window, name);
    press(&mut window, "Create");
    window
}

fn notes(window: &Runtime<App>) -> Vec<(u32, u8)> {
    let notes = &editor(window).pattern().unwrap().notes;
    notes.iter().map(|it| (it.at, it.key)).collect()
}

/// Whether what is in a file is the song that is seen.
fn is_saved(window: &Runtime<App>, game: &Game, path: &str) -> bool {
    let text = lumen::synth::file::write(editor(window).song());
    lumen::synth::file::read(text.as_bytes()).is_ok()
        && fs::read(game.0.join(path)).unwrap() == text.as_bytes()
}

/// Where a part of something is in the window.
fn within(window: &Runtime<App>, key: &str, [x, y]: [f32; 2]) -> (f32, f32) {
    let [left, top, wide, tall] = rect(window, key);
    (left + x * wide, top + y * tall)
}

fn pull(window: &mut Runtime<App>, from: (f32, f32), to: (f32, f32)) {
    window.pointer_down(from.0, from.1);
    window.frame(1.0 / 60.0);
    for step in 1..=4 {
        let part = step as f32 / 4.0;
        window.pointer_move(from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part);
        window.frame(1.0 / 60.0);
    }
    window.pointer_up(to.0, to.1);
    settle(window);
}

#[test]
fn a_sound_is_made_changed_and_saved() {
    let game = Game::new("sound-made");
    let mut window = made(&game, Command::NewSound, "coin");
    assert_eq!(opened(&window), "resources/coin.sound");
    assert!(editor(&window).is_sound && !window.state.is_changed());
    let first = editor(&window).song().clone();

    // Another one of a kind takes its place, and is heard.
    press(&mut window, "Laser");
    assert!(was_heard(&window));
    assert!(*editor(&window).song() != first);
    command(&mut window, 'z', false);
    assert!(*editor(&window).song() == first);

    assert!(was_heard(&window), "what a step back brings is heard");

    // It ends when it is over.
    window.update(|app, _| {
        app.change_song(|editor| {
            editor.play_anew();
            assert!(editor.desk.player().is_playing());
            editor.desk.player().go_to(100_000.0);
            editor.look();
            assert!(!editor.desk.player().is_playing());
        });
    });

    // Notes are painted: a pull over some steps writes each of them.
    let (from, to) = (within(&window, "steps", [0.6, 0.3]), within(&window, "steps", [0.8, 0.5]));
    let before = notes(&window).len();
    pull(&mut window, from, to);
    assert!(notes(&window).len() >= before + 4);
    assert!(was_heard(&window), "what was painted is heard");
    command(&mut window, 'z', false);
    assert_eq!(notes(&window).len(), before, "a pull is one step");

    command(&mut window, 'z', true);
    command(&mut window, 's', false);
    assert!(!window.state.is_changed());
    assert!(is_saved(&window, &game, "resources/coin.sound"));

    act(&mut window, SongAct::Export);
    let wav = fs::read(game.0.join("resources/coin.wav")).unwrap();
    assert!(wav.len() > 10_000 && wav.starts_with(b"RIFF"));

    // It is written again, but never over a recording.
    press(&mut window, "Laser");
    act(&mut window, SongAct::Export);
    assert_ne!(fs::read(game.0.join("resources/coin.wav")).unwrap(), wav);
    fs::write(game.0.join("resources/coin.wav"), b"RIFF of somebody").unwrap();
    act(&mut window, SongAct::Export);
    assert_eq!(fs::read(game.0.join("resources/coin.wav")).unwrap(), b"RIFF of somebody");
    assert!(window.state.art.note.as_ref().unwrap().contains("another sound"));
}

#[test]
fn a_knob_turns_on_what_it_belongs_to() {
    let game = Game::new("sound-knob");
    let mut window = made(&game, Command::NewSound, "zap");
    window.update(|app, _| app.song_art.part = Part::Section(3));
    settle(&mut window);
    if editor(&window).is_on(Part::Section(3)) {
        press(&mut window, "lamp-Section(3)");
    }
    assert!(!editor(&window).is_on(Part::Section(3)));
    let knob = "knob-Dial(Section(3), 1)";
    let was = editor(&window).values(Part::Section(3))[1];
    let at = window.find(knob).unwrap();
    pull(&mut window, at, (at.0, at.1 + 40.0));
    assert!(editor(&window).values(Part::Section(3))[1] < was);
    assert!(editor(&window).is_on(Part::Section(3)));
    command(&mut window, 'z', false);
    assert!(!editor(&window).is_on(Part::Section(3)), "both were one step");
    // Every part has a screen and its four knobs.
    for part in Part::all() {
        window.update(|app, _| app.song_art.part = part);
        settle(&mut window);
        let dials = part.dials().iter().enumerate().filter(|it| !it.1.is_word());
        let keys: Vec<_> = dials.map(|it| format!("knob-Dial({part:?}, {})", it.0)).collect();
        assert_eq!(keys.len(), 4, "{part:?}");
        assert!(keys.iter().all(|it| window.find(it).is_some()), "{part:?}");
    }
}

#[test]
fn a_song_is_written() {
    let game = Game::new("song-made");
    let mut window = made(&game, Command::NewSong, "tune");

    // Its tempo is typed, and then the keys are the song's again.
    window.update(|_, tx| tx.focus("song-tempo", false));
    settle(&mut window);
    command(&mut window, 'a', false);
    letters(&mut window, "96");
    type_key(&mut window, Key::Enter);
    assert_eq!(editor(&window).song().tempo, 96.0);
    letters(&mut window, " ");
    assert!(editor(&window).desk.player().is_playing());
    letters(&mut window, " ");
    editor(&window).desk.player().go_to(0.0);

    assert_eq!(opened(&window), "resources/tune.song");
    assert_eq!(editor(&window).song().tracks.len(), 4);
    press(&mut window, "track-3");
    assert_eq!((editor(&window).track, notes(&window)), (3, vec![]));

    // A press writes a note, and a second one takes it out again.
    let at = within(&window, "roll", [0.3, 0.4]);
    pull(&mut window, at, at);
    assert_eq!(notes(&window).len(), 1);
    let first = notes(&window)[0];
    type_key(&mut window, Key::Up);
    assert_eq!(notes(&window), [(first.0, first.1 + 1)]);
    let mods = Mods { shift: true, ..Mods::default() };
    window.key(KeyEvent { key: Key::Down, mods });
    settle(&mut window);
    assert_eq!(notes(&window), [(first.0, first.1 - 11)]);

    // It is copied, and put in where the pattern begins.
    command(&mut window, 'c', false);
    command(&mut window, 'v', false);
    assert_eq!(notes(&window), [(0, first.1 - 11), (first.0, first.1 - 11)]);
    command(&mut window, 'd', false);
    assert_eq!(notes(&window).len(), 3);
    command(&mut window, 'a', false);
    type_key(&mut window, Key::Backspace);
    assert_eq!(notes(&window), []);

    // Two fingers go to the lower keys, and back.
    window.pointer_move(at.0, at.1);
    let was = editor(&window).roll.at;
    let turn = |window: &mut Runtime<App>, dy: f32| {
        window.wheel_event(WheelEvent::new(0.0, dy).at(at.0, at.1).precise(true));
        settle(window);
    };
    turn(&mut window, -28.0);
    assert!(editor(&window).roll.at[1] > was[1]);
    turn(&mut window, 28.0);
    assert_eq!(editor(&window).roll.at, was);

    // The tracks: one more, up to eight, and one less.
    for _ in 0..6 {
        window.update(|app, _| {
            app.change_song(|it| it.add_track("More", crate::song::presets::kit("")));
        });
    }
    assert_eq!(editor(&window).song().tracks.len(), 8);
    act(&mut window, SongAct::DeleteTrack);
    assert_eq!(editor(&window).song().tracks.len(), 7);

    // A pattern that is heard once is still heard once when it is longer.
    window.update(|app, _| {
        app.change_song(|it| {
            it.add_clip(BAR * 4);
            it.set_length(BAR * 2);
        });
    });
    let clips = &editor(&window).track().unwrap().clips;
    assert_eq!(clips.last().map(|it| (it.at, it.length)), Some((BAR * 4, BAR * 2)));

    command(&mut window, 's', false);
    assert!(is_saved(&window, &game, "resources/tune.song"));
}

#[test]
fn the_keys_play_and_are_silent_elsewhere() {
    let game = Game::new("song-keys");
    let mut window = made(&game, Command::NewSong, "keys");
    press(&mut window, "track-1");
    let held = |window: &Runtime<App>| -> Vec<u8> {
        editor(window).held.values().map(|it| it.1).collect()
    };
    let down = |window: &mut Runtime<App>, it: &str| {
        window.key(KeyEvent { key: Key::Text(it.into()), mods: Mods::default() });
        window.frame(1.0 / 60.0);
    };
    down(&mut window, "z");
    down(&mut window, "q");
    assert_eq!(held(&window), [72, 60]);
    // One octave up is heard with the next key.
    type_key(&mut window, Key::Text("=".into()));
    assert_eq!(held(&window), []);
    down(&mut window, "c");
    assert_eq!(held(&window), [76]);
    // Drums have a letter each.
    window.update(|app, _| app.change_song(SongEditor::lift_all));
    press(&mut window, "track-0");
    down(&mut window, "x");
    assert_eq!((held(&window), editor(&window).pad), (vec![38], 1));

    type_key(&mut window, Key::Text(" ".into()));
    assert!(editor(&window).desk.player().is_playing());
    type_key(&mut window, Key::Tab);
    assert!(window.state.song_art.lower == Lower::Instrument);
    press(&mut window, "track-1");
    type_key(&mut window, Key::Tab);

    // Another file is seen, and nothing goes on behind it.
    let main = window.state.project.as_ref().unwrap().files[0].clone();
    window.update(|app, _| app.open_file(&main));
    settle(&mut window);
    assert!(window.state.song().is_none());
    let song = window.state.project.as_ref().unwrap().files.iter().find(|it| it.is_song()).cloned();
    window.update(|app, _| app.open_file(&song.unwrap()));
    settle(&mut window);
    assert!(!editor(&window).desk.player().is_playing() && held(&window).is_empty());
}

#[test]
fn clips_are_moved_and_come_again() {
    let game = Game::new("song-clips");
    let mut window = made(&game, Command::NewSong, "clips");
    let clips = |window: &Runtime<App>| -> Vec<(u32, u32)> {
        let clips = &editor(window).track().unwrap().clips;
        clips.iter().map(|it| (it.at, it.length)).collect()
    };
    let size = editor(&window).lanes.size;
    let bar = BAR as f32 * size;
    let [left, top, ..] = rect(&window, "lanes");
    // The bass goes on to begin with the third bar.
    pull(&mut window, (left + bar * 0.5, top + 70.0), (left + bar * 2.5, top + 70.0));
    assert_eq!((editor(&window).track, clips(&window)), (1, vec![(BAR * 2, BAR * 4)]));
    command(&mut window, 'd', false);
    assert_eq!(clips(&window), [(BAR * 2, BAR * 4), (BAR * 6, BAR * 4)]);
    type_key(&mut window, Key::Delete);
    assert_eq!(clips(&window), [(BAR * 2, BAR * 4)]);
    assert_eq!(BAR, BEAT * 4);
}

#[test]
fn everything_in_the_list_can_be_done_to_a_song() {
    let game = Game::new("song-list");
    let mut window = made(&game, Command::NewSong, "list");
    for (it, ..) in song_act::ALL {
        window.update(|app, _| app.change_song(SongEditor::choose_all));
        act(&mut window, *it);
        act(&mut window, SongAct::Throw);
    }
    // And to one that has nothing at all.
    window.update(|app, _| app.change_song(|it| it.edit("", |it| it.tracks.clear())));
    settle(&mut window);
    for (it, ..) in song_act::ALL.iter().filter(|it| it.0 != SongAct::Undo) {
        act(&mut window, *it);
    }
    window.update(|app, _| app.song_art.lower = Lower::Notes);
    settle(&mut window);
}
