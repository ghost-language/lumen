//! Gamepads, which come from `gilrs`. The rest of Lumen only knows [`Pads`].

use crate::input::Held;
use gilrs::ev::filter::axis_dpad_to_button;
use gilrs::ff::{BaseEffect, BaseEffectType, Effect, EffectBuilder, Replay, Ticks};
use gilrs::{Axis, Button, EventType, Filter, GamepadId, Gilrs, GilrsBuilder};
use std::time::{Duration, Instant};

/// The names of buttons, which are those of an Xbox pad: `a` is the lowest of the
/// four, whatever is printed on it.
pub const BUTTONS: [&str; 15] = [
    "a",
    "b",
    "x",
    "y",
    "back",
    "guide",
    "start",
    "leftstick",
    "rightstick",
    "leftshoulder",
    "rightshoulder",
    "dpup",
    "dpdown",
    "dpleft",
    "dpright",
];

const BUTTONS_THERE: [Button; 15] = [
    Button::South,
    Button::East,
    Button::West,
    Button::North,
    Button::Select,
    Button::Mode,
    Button::Start,
    Button::LeftThumb,
    Button::RightThumb,
    Button::LeftTrigger,
    Button::RightTrigger,
    Button::DPadUp,
    Button::DPadDown,
    Button::DPadLeft,
    Button::DPadRight,
];

/// The names of what can be pushed part of the way.
pub const AXES: [&str; 6] = ["leftx", "lefty", "rightx", "righty", "triggerleft", "triggerright"];

/// How far it can be pushed. A stick goes from -1 to 1, to the right and down, and a
/// trigger from 0 to 1.
type Axes = [f64; 6];

struct Pad {
    id: GamepadId,
    name: String,
    buttons: Held<usize>,
    axes: Axes,
}

/// Whether a gamepad came or went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// One was plugged in.
    Added,
    /// One was unplugged.
    Removed,
}

/// The gamepads that are plugged in, from 0 on in the order they came.
#[derive(Default)]
pub struct Pads {
    gilrs: Option<Gilrs>,
    pads: Vec<Pad>,
    /// Effects end when they are dropped, so each is kept until then.
    effects: Vec<(Instant, Effect)>,
}

impl Pads {
    /// Starts looking for gamepads. Where there can be none, it finds none, which is
    /// no reason to stop a game.
    pub fn new() -> (Pads, Option<String>) {
        // A game has its own idea of how far a stick may be off.
        match GilrsBuilder::new().with_default_filters(false).build() {
            Ok(gilrs) => {
                let mut pads = Pads { gilrs: Some(gilrs), ..Pads::default() };
                let there: Vec<GamepadId> = pads
                    .gilrs
                    .iter()
                    .flat_map(|gilrs| gilrs.gamepads().map(|(id, _)| id))
                    .collect();
                there.into_iter().for_each(|id| pads.add(id));
                (pads, None)
            }
            Err(gilrs::Error::NotImplemented(_)) => (Pads::default(), None),
            Err(why) => (Pads::default(), Some(why.to_string())),
        }
    }

    /// No gamepads, whatever is plugged in.
    pub fn none() -> Pads {
        Pads::default()
    }

    fn add(&mut self, id: GamepadId) {
        let Some(gilrs) = &self.gilrs else { return };
        if self.pads.iter().all(|pad| pad.id != id) {
            let name = gilrs.gamepad(id).name().to_owned();
            self.pads.push(Pad { id, name, buttons: Held::default(), axes: Axes::default() });
        }
    }

    /// Reads every gamepad, and says which came and went.
    pub fn poll(&mut self) -> Vec<Change> {
        let now = Instant::now();
        self.effects.retain(|(end, _)| *end > now);
        self.pads.iter_mut().for_each(|pad| pad.buttons.age());

        let mut changes = Vec::new();
        while let Some(gilrs) = &mut self.gilrs
            && let Some(event) = gilrs.next_event().filter_ev(&axis_dpad_to_button, gilrs)
        {
            gilrs.update(&event);
            match event.event {
                EventType::Connected => {
                    self.add(event.id);
                    changes.push(Change::Added);
                }
                EventType::Disconnected => {
                    self.pads.retain(|pad| pad.id != event.id);
                    changes.push(Change::Removed);
                }
                EventType::ButtonPressed(button, _) => self.press(event.id, button, true),
                EventType::ButtonReleased(button, _) => self.press(event.id, button, false),
                _ => {}
            }
        }

        let Some(gilrs) = &self.gilrs else {
            return changes;
        };
        for pad in &mut self.pads {
            let state = gilrs.gamepad(pad.id);
            let pulled = |button: Button| {
                state.button_data(button).map_or(0.0, |data| f64::from(data.value()))
            };
            pad.axes = [
                f64::from(state.value(Axis::LeftStickX)),
                -f64::from(state.value(Axis::LeftStickY)),
                f64::from(state.value(Axis::RightStickX)),
                -f64::from(state.value(Axis::RightStickY)),
                pulled(Button::LeftTrigger2),
                pulled(Button::RightTrigger2),
            ];
        }
        changes
    }

    fn press(&mut self, id: GamepadId, button: Button, is_down: bool) {
        let button = BUTTONS_THERE.iter().position(|there| *there == button);
        let pad = self.pads.iter_mut().find(|pad| pad.id == id);
        if let (Some(pad), Some(button)) = (pad, button) {
            pad.buttons.set(button, is_down);
        }
    }

    /// How many there are.
    pub fn count(&self) -> usize {
        self.pads.len()
    }

    /// The name of one.
    pub fn name(&self, pad: usize) -> Option<&str> {
        self.pads.get(pad).map(|pad| &*pad.name)
    }

    /// The buttons of one, by where they are in [`BUTTONS`].
    pub fn buttons(&self, pad: usize) -> Option<&Held<usize>> {
        self.pads.get(pad).map(|pad| &pad.buttons)
    }

    /// How far one of the [`AXES`] is pushed.
    pub fn axis(&self, pad: usize, axis: usize) -> f64 {
        self.pads.get(pad).map_or(0.0, |pad| pad.axes[axis])
    }

    /// Shakes one, if it can. The strengths go from 0 to 1.
    pub fn vibrate(&mut self, pad: usize, strong: f64, weak: f64, time: Duration) {
        let (Some(gilrs), Some(pad)) = (&mut self.gilrs, self.pads.get(pad)) else {
            return;
        };
        if !gilrs.gamepad(pad.id).is_ff_supported() {
            return;
        }
        let magnitude = |strength: f64| (strength.clamp(0.0, 1.0) * f64::from(u16::MAX)) as u16;
        let ticks = Ticks::from_ms(time.as_millis().min(60_000) as u32);
        let effect = |kind| BaseEffect {
            kind,
            scheduling: Replay { play_for: ticks, ..Default::default() },
            envelope: Default::default(),
        };
        let effect = EffectBuilder::new()
            .add_effect(effect(BaseEffectType::Strong { magnitude: magnitude(strong) }))
            .add_effect(effect(BaseEffectType::Weak { magnitude: magnitude(weak) }))
            .gamepads(&[pad.id])
            .finish(gilrs);
        if let Ok(effect) = effect
            && effect.play().is_ok()
        {
            self.effects.push((Instant::now() + time, effect));
        }
    }
}
