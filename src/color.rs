//! Colours. Red, green and blue go from 0 to 255 and opacity from 0 to 1, which is
//! how each is usually written. One range for all could not tell a 1 that means
//! "hardly there" from one that means "opaque".

use ghost_lang::fault::Kind;
use ghost_lang::host::{Answer, Call, Class, Value};
use std::rc::Rc;

/// Red, green, blue and alpha, each from 0 to 255.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub [u8; 4]);

impl Color {
    /// White.
    pub const WHITE: Color = Color([255; 4]);
    /// Black.
    pub const BLACK: Color = Color([0, 0, 0, 255]);

    /// An opaque colour.
    pub const fn rgb(red: u8, green: u8, blue: u8) -> Color {
        Color([red, green, blue, 255])
    }

    /// The same colour, so clear that nothing can be seen of it.
    pub const fn clear(self) -> Color {
        let [red, green, blue, _] = self.0;
        Color([red, green, blue, 0])
    }

    /// The same colour with a part of its opacity, from 0 to 1.
    pub fn faded(self, by: f32) -> Color {
        let [red, green, blue, alpha] = self.0;
        Color([red, green, blue, (f32::from(alpha) * by.clamp(0.0, 1.0)) as u8])
    }

    /// It as a value for a game.
    pub fn value(self) -> Value {
        Value::object(Rc::new(self))
    }
}

/// A number from a game as red, green or blue.
fn channel(number: f64) -> u8 {
    number.round().clamp(0.0, 255.0) as u8
}

/// A number from a game as an opacity.
fn opacity(number: f64) -> u8 {
    (number.clamp(0.0, 1.0) * 255.0) as u8
}

/// The colour that a call was given: one, or its red, green and blue, and maybe
/// its opacity.
pub fn given(call: &Call) -> Answer<Color> {
    if call.count() == 1 {
        return Ok(*call.object::<Color>(0)?);
    }
    if call.count() < 3 {
        let name = call.name();
        let fault = call
            .fault(Kind::Argument, format!("`{name}()` expects a color, or 3 to 4 numbers, got 2"));
        return Err(Box::new(
            fault.with_help(format!("call it as `{name}(color.white)` or `{name}(255, 255, 255)`")),
        ));
    }
    components(call)
}

/// Red, green and blue, and maybe an opacity.
pub fn components(call: &Call) -> Answer<Color> {
    let alpha = if call.count() == 4 { opacity(call.number(3)?) } else { 255 };
    Ok(Color([channel(call.number(0)?), channel(call.number(1)?), channel(call.number(2)?), alpha]))
}

/// Reads `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`, with or without its hash.
pub fn from_hex(text: &str) -> Option<Color> {
    let digits = text.trim();
    let digits = digits.strip_prefix('#').unwrap_or(digits);
    let digits: Vec<u8> = digits
        .chars()
        .map(|digit| digit.to_digit(16).map(|digit| digit as u8))
        .collect::<Option<_>>()?;
    let mut color = Color::WHITE;
    match digits.len() {
        3 | 4 => color.0.iter_mut().zip(&digits).for_each(|(channel, digit)| *channel = digit * 17),
        6 | 8 => color
            .0
            .iter_mut()
            .zip(digits.chunks(2))
            .for_each(|(channel, pair)| *channel = pair[0] * 16 + pair[1]),
        _ => return None,
    }
    Some(color)
}

/// Makes a colour from a hue in degrees, and how strong and how light it is.
pub fn from_hsl(hue: f64, saturation: f64, lightness: f64, alpha: f64) -> Color {
    let high = if lightness < 0.5 {
        lightness * (1.0 + saturation)
    } else {
        lightness + saturation - lightness * saturation
    };
    let low = 2.0 * lightness - high;
    let part = |turn: f64| {
        let turn = (hue / 360.0 + turn).rem_euclid(1.0);
        let share = if turn < 1.0 / 6.0 {
            low + (high - low) * 6.0 * turn
        } else if turn < 0.5 {
            high
        } else if turn < 2.0 / 3.0 {
            low + (high - low) * (2.0 / 3.0 - turn) * 6.0
        } else {
            low
        };
        (share * 255.0) as u8
    };
    Color([part(1.0 / 3.0), part(0.0), part(-1.0 / 3.0), opacity(alpha)])
}

/// The class of colours. A game makes them with the functions of `lumen:color`.
pub fn class() -> Class<Color> {
    let read = |index: usize| {
        move |color: &Rc<Color>, _: &mut Call| Ok(Value::from(i64::from(color.0[index])))
    };
    let hex = |color: &Color| {
        let [red, green, blue, alpha] = color.0;
        format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}")
    };
    Class::<Color>::new("Color", "a color")
        .method("getRed", 0, read(0))
        .method("getGreen", 0, read(1))
        .method("getBlue", 0, read(2))
        .method("getAlpha", 0, read(3))
        .method("toHex", 0, move |color, _| Ok(hex(color).into()))
        .method("withAlpha", 1, |color, call| {
            let [red, green, blue, _] = color.0;
            Ok(Color([red, green, blue, opacity(call.number(0)?)]).value())
        })
        .method("lerp", 2, |color, call| {
            let to = call.object::<Color>(0)?;
            let share = call.number(1)?.clamp(0.0, 1.0);
            let mix = |index: usize| {
                let (from, to) = (f64::from(color.0[index]), f64::from(to.0[index]));
                (from + (to - from) * share).round() as u8
            };
            Ok(Color([mix(0), mix(1), mix(2), mix(3)]).value())
        })
        .text(|color| {
            let [red, green, blue, alpha] = color.0;
            format!("Color: rgba({red}, {green}, {blue}, {alpha})")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_has_four_lengths() {
        assert_eq!(from_hex("#f0a"), Some(Color([255, 0, 170, 255])));
        assert_eq!(from_hex("f0ac"), Some(Color([255, 0, 170, 204])));
        assert_eq!(from_hex(" #ff00aa "), Some(Color([255, 0, 170, 255])));
        assert_eq!(from_hex("#ff00aacc"), Some(Color([255, 0, 170, 204])));
        for wrong in ["", "#ff", "#ff00a", "#ggg", "#ÿff"] {
            assert_eq!(from_hex(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn hues_go_round() {
        assert_eq!(from_hsl(0.0, 1.0, 0.5, 1.0), Color::rgb(255, 0, 0));
        assert_eq!(from_hsl(480.0, 1.0, 0.5, 1.0), Color::rgb(0, 255, 0));
        assert_eq!(from_hsl(-120.0, 1.0, 0.5, 1.0), Color::rgb(0, 0, 255));
        assert_eq!(from_hsl(10.0, 0.0, 1.0, 0.5), Color([255, 255, 255, 127]));
    }
}
