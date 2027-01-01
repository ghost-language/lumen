//! What the player holds down, and what changed since the last frame.

use std::collections::HashSet;
use std::hash::Hash;

/// The buttons of a mouse, as a game names them.
pub const BUTTONS: [(&str, Button); 5] = [
    ("left", Button::Left),
    ("middle", Button::Middle),
    ("right", Button::Right),
    ("x1", Button::Back),
    ("x2", Button::Forward),
];

/// A button of a mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    /// The one under the index finger.
    Left,
    /// The wheel.
    Middle,
    /// The one under the middle finger.
    Right,
    /// The first one at the side.
    Back,
    /// The second one at the side.
    Forward,
}

impl Button {
    /// What a game calls it.
    pub fn name(self) -> &'static str {
        BUTTONS[self as usize].0
    }
}

/// Keys or buttons. One that goes down and up within a frame still counts as pressed
/// in it.
#[derive(Clone, Debug)]
pub struct Held<K> {
    down: HashSet<K>,
    pressed: HashSet<K>,
    released: HashSet<K>,
}

impl<K> Default for Held<K> {
    fn default() -> Self {
        Held { down: HashSet::new(), pressed: HashSet::new(), released: HashSet::new() }
    }
}

impl<K: Copy + Eq + Hash> Held<K> {
    /// Notes that one went down.
    pub fn press(&mut self, key: K) {
        if self.down.insert(key) {
            self.pressed.insert(key);
        }
    }

    /// Notes that one came up. It says whether it had been down.
    pub fn release(&mut self, key: K) -> bool {
        let was_down = self.down.remove(&key);
        if was_down {
            self.released.insert(key);
        }
        was_down
    }

    /// Notes that one is down or not.
    pub fn set(&mut self, key: K, is_down: bool) {
        if is_down {
            self.press(key);
        } else {
            self.release(key);
        }
    }

    /// Forgets what changed, because a new frame begins.
    pub fn age(&mut self) {
        self.pressed.clear();
        self.released.clear();
    }

    /// Everything that is down.
    pub fn all_down(&self) -> Vec<K> {
        self.down.iter().copied().collect()
    }

    /// Whether one is down.
    pub fn is_down(&self, key: K) -> bool {
        self.down.contains(&key)
    }

    /// Whether one went down since the last frame.
    pub fn was_pressed(&self, key: K) -> bool {
        self.pressed.contains(&key)
    }

    /// Whether one came up since the last frame.
    pub fn was_released(&self, key: K) -> bool {
        self.released.contains(&key)
    }
}

/// The keyboard and the mouse.
#[derive(Clone, Debug, Default)]
pub struct Input {
    /// The keys, by their names.
    pub keys: Held<&'static str>,
    /// The buttons of the mouse.
    pub buttons: Held<Button>,
    /// Where the mouse is in the window.
    pub mouse: [f64; 2],
    /// How far its wheel turned since the last frame, across and up.
    pub wheel: [f64; 2],
    /// Whether the game is told what is typed.
    pub is_typing: bool,
    /// Whether the cursor has been hidden.
    pub is_cursor_hidden: bool,
}

impl Input {
    /// Forgets what changed, because a new frame begins.
    pub fn age(&mut self) {
        self.keys.age();
        self.buttons.age();
        self.wheel = [0.0, 0.0];
    }
}

/// How many notches a wheel has turned, of the lines that the system says it has. A Mac says a tenth
/// of a line for a slow click and several for a quick one, so there each click is one notch.
pub fn notches(lines: f64) -> f64 {
    notches_of(lines, cfg!(target_os = "macos"))
}

fn notches_of(lines: f64, is_mac: bool) -> f64 {
    if is_mac && lines != 0.0 { lines.signum() } else { lines }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_of_a_wheel_is_one_notch_on_a_mac() {
        let all = [0.1, -0.1, 1.0, 7.3, -2.5, 0.0];
        assert_eq!(all.map(|it| notches_of(it, true)), [1.0, -1.0, 1.0, 1.0, -1.0, 0.0]);
        // Elsewhere some wheels really turn by parts of a notch.
        assert_eq!(all.map(|it| notches_of(it, false)), all);
    }

    #[test]
    fn a_tap_within_a_frame_counts() {
        let mut held = Held::default();
        held.press(1);
        assert!(held.release(1));
        assert!(!held.is_down(1) && held.was_pressed(1) && held.was_released(1));
        held.age();
        assert!(!held.was_pressed(1) && !held.was_released(1));
        assert!(!held.release(1));
        assert!(!held.was_released(1));
    }

    #[test]
    fn holding_is_not_pressing_again() {
        let mut held = Held::default();
        held.press(1);
        held.age();
        held.press(1);
        assert!(held.is_down(1) && !held.was_pressed(1));
    }

    #[test]
    fn buttons_know_their_names() {
        for (name, button) in BUTTONS {
            assert_eq!(button.name(), name);
        }
    }
}
