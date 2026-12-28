//! The signs that lines and bars are made of. They have to touch from one line to the next, which
//! the letters of a font don't do, so they are drawn.

use rune::{Color, Shape};

/// How thick the lines are of each sign from U+2500 to U+257F that go from its middle to the left,
/// up, to the right and down: 1 is thin, 2 thick and 3 double.
const ARMS: [&str; 8] = [
    "1010 2020 0101 0202 1010 2020 0101 0202 1010 2020 0101 0202 0011 0021 0012 0022",
    "1001 2001 1002 2002 0110 0120 0210 0220 1100 2100 1200 2200 0111 0121 0211 0112",
    "0212 0221 0122 0222 1101 2101 1201 1102 1202 2201 2102 2202 1011 2011 1021 2021",
    "1012 2012 1022 2022 1110 2110 1120 2120 1210 2210 1220 2220 1111 2111 1121 2121",
    "1211 1112 1212 2211 1221 2112 1122 2221 2122 2212 1222 2222 1010 2020 0101 0202",
    "3030 0303 0031 0013 0033 3001 1003 3003 0130 0310 0330 3100 1300 3300 0131 0313",
    "0333 3101 1303 3303 3031 1013 3033 3130 1310 3330 3131 1313 3333 0011 1001 1100",
    "0110 0000 0000 0000 1000 0100 0010 0001 2000 0200 0020 0002 1020 0102 2010 0201",
];

/// Which quarters are filled from U+2596 on: the upper left, the upper right, and the lower two.
const QUARTERS: [u8; 10] =
    [0b0100, 0b1000, 0b0001, 0b1101, 0b1001, 0b0111, 0b1011, 0b0010, 0b0110, 0b1110];

fn arms(sign: char) -> Option<[u8; 4]> {
    let at = (sign as usize).checked_sub(0x2500)?;
    let digits = ARMS.get(at / 16)?.as_bytes().get(at % 16 * 5..)?;
    let arms = [0, 1, 2, 3].map(|it| digits[it] - b'0');
    (arms != [0; 4]).then_some(arms)
}

/// Whether [`draw`] knows a sign.
pub fn is_drawn(sign: char) -> bool {
    arms(sign).is_some()
        || matches!(sign, '\u{2580}'..='\u{259f}' | '\u{2800}'..='\u{28ff}' | '\u{e0b0}' | '\u{e0b2}')
}

/// Where a sign is, and how thick a thin line is there.
#[derive(Clone, Copy)]
pub struct Room {
    /// Its sides: the left one, the upper one, the right one and the lower one.
    pub sides: [f32; 4],
    pub thin: f32,
}

/// Adds a sign to a picture.
pub fn draw(shape: Shape, sign: char, room: Room, color: Color) -> Shape {
    let Room { sides: [left, up, right, down], thin } = room;
    let (wide, tall) = (right - left, down - up);
    let block = |shape: Shape, [x, y, w, h]: [f32; 4]| {
        shape.rect([left + x * wide, up + y * tall, w * wide, h * tall], color)
    };
    let code = sign as u32;
    match sign {
        '╭' | '╮' | '╯' | '╰' => corner(shape, sign, room, color),
        '▀' => block(shape, [0.0, 0.0, 1.0, 0.5]),
        '▁'..='█' => {
            let part = (code - 0x2580) as f32 / 8.0;
            block(shape, [0.0, 1.0 - part, 1.0, part])
        }
        '▉'..='▏' => block(shape, [0.0, 0.0, (0x2590 - code) as f32 / 8.0, 1.0]),
        '▐' => block(shape, [0.5, 0.0, 0.5, 1.0]),
        '░'..='▓' => {
            let part = (code - 0x2590) as f32 / 4.0;
            shape.rect([left, up, wide, tall], color.alpha(part * color.a))
        }
        '▔' => block(shape, [0.0, 0.0, 1.0, 0.125]),
        '▕' => block(shape, [0.875, 0.0, 0.125, 1.0]),
        '▖'..='▟' => {
            let filled = QUARTERS[(code - 0x2596) as usize];
            let places = [[0.0, 0.0], [0.5, 0.0], [0.0, 0.5], [0.5, 0.5]];
            let places = places.into_iter().enumerate().filter(|it| filled >> it.0 & 1 == 1);
            places.fold(shape, |shape, (_, [x, y])| block(shape, [x, y, 0.5, 0.5]))
        }
        '\u{2800}'..='\u{28ff}' => {
            // The dots go down the left side and then the right one, and the lowest two came later.
            let places = [[0, 0], [0, 1], [0, 2], [1, 0], [1, 1], [1, 2], [0, 3], [1, 3]];
            let places = places.into_iter().enumerate().filter(|it| code >> it.0 & 1 == 1);
            let size = thin * 1.5;
            places.fold(shape, |shape, (_, [x, y])| {
                let x = left + wide * (0.25 + 0.5 * x as f32);
                let y = up + tall * (0.125 + 0.25 * y as f32);
                shape.rounded_rect([x - size / 2.0, y - size / 2.0, size, size], size / 2.0, color)
            })
        }
        '\u{e0b0}' => shape.fill(vec![[left, up], [right, up + tall / 2.0], [left, down]], color),
        '\u{e0b2}' => shape.fill(vec![[right, up], [left, up + tall / 2.0], [right, down]], color),
        _ => match arms(sign) {
            Some(arms) => lines(shape, arms, room, color),
            None => shape,
        },
    }
}

/// The middle of a sign, where a thin line fills whole pixels if its sides do.
fn middle(Room { sides: [left, up, right, down], thin }: Room) -> [f32; 2] {
    let half = |from: f32, to: f32| from + ((to - from - thin) / 2.0 / thin).round() * thin;
    [half(left, right) + thin / 2.0, half(up, down) + thin / 2.0]
}

fn lines(mut shape: Shape, arms: [u8; 4], room: Room, color: Color) -> Shape {
    let (sides, thin) = (room.sides, room.thin);
    let middle = middle(room);
    for (at, kind) in arms.into_iter().enumerate().filter(|it| it.1 > 0) {
        // Along the arm is one direction, and across it the other. The first two go backwards.
        let (along, is_back) = (at % 2, at < 2);
        let away = if is_back { -1.0 } else { 1.0 };
        let (goes_on, [before, after]) = (arms[(at + 2) % 4], [arms[1 - along], arms[3 - along]]);
        let (is_split, end) = (before == 3 || after == 3, sides[at]);
        let mut line = |off: f32, thick: f32, from: f32| {
            let from = middle[along] + away * from;
            let across = middle[1 - along] + off - thick / 2.0;
            let (start, length) = (from.min(end), (end - from).abs());
            let rect = if along == 0 {
                [start, across, length, thick]
            } else {
                [across, start, thick, length]
            };
            let whole = std::mem::take(&mut shape);
            shape = whole.rect(rect, color);
        };
        if kind == 3 {
            // Each of the two goes to the line that it meets, and doesn't cross the others.
            for (off, near, far) in [(-1.5, before, after), (1.5, after, before)] {
                let from = match (near, far) {
                    (3, _) => 1.0,
                    (1.., _) => -0.5,
                    (0, 3) if goes_on == 0 => -2.0,
                    (0, 1..) if goes_on == 0 => -0.5,
                    _ => 0.0,
                };
                line(off * thin, thin, from * thin);
            }
            continue;
        }
        let thick = f32::from(kind) * thin;
        let from = match (is_split, before > 0 && after > 0) {
            _ if goes_on > 0 => 0.0,
            (true, true) => 1.0,
            (true, false) => -2.0,
            // The corner is filled by both.
            (false, _) => -f32::from(before.max(after)) / 2.0,
        };
        line(0.0, thick, from * thin);
    }
    shape
}

/// A round corner.
fn corner(shape: Shape, sign: char, room: Room, color: Color) -> Shape {
    let [left, up, right, down] = room.sides;
    let [x, y] = middle(room);
    let (to_x, to_y) = match sign {
        '╭' => (right, down),
        '╮' => (left, down),
        '╯' => (left, up),
        _ => (right, up),
    };
    let round = (right - left).min(down - up) / 2.0;
    let from = [x, y + (to_y - y).signum() * round];
    let to = [x + (to_x - x).signum() * round, y];
    let curve = (0..=8).map(|it| {
        let part = it as f32 / 8.0;
        let [one, both, other] = [(1.0 - part).powi(2), 2.0 * part * (1.0 - part), part * part];
        [from[0] * one + x * both + to[0] * other, from[1] * one + y * both + to[1] * other]
    });
    let mut points = vec![[x, to_y]];
    points.extend(curve);
    points.push([to_x, y]);
    shape.stroke(points, room.thin, color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sign_goes_where_its_name_says() {
        assert_eq!(arms('─'), Some([1, 0, 1, 0]));
        assert_eq!(arms('┃'), Some([0, 2, 0, 2]));
        assert_eq!(arms('╰'), Some([0, 1, 1, 0]));
        assert_eq!(arms('┤'), Some([1, 1, 0, 1]));
        assert_eq!(arms('╔'), Some([0, 0, 3, 3]));
        assert_eq!(arms('╽'), Some([0, 1, 0, 2]));
        // One that goes across is left to the font.
        assert!(!is_drawn('╱') && !is_drawn('a') && !is_drawn('■') && !is_drawn('⓿'));
        assert!(is_drawn('█') && is_drawn('▟') && is_drawn('⠋') && is_drawn('\u{257f}'));
    }

    #[test]
    fn quarters_are_where_their_names_say() {
        // Upper left, upper right, lower left, lower right.
        let filled = |sign: char| QUARTERS[sign as usize - 0x2596];
        assert_eq!([filled('▖'), filled('▗'), filled('▘'), filled('▝')], [4, 8, 1, 2]);
        assert_eq!([filled('▚'), filled('▞')], [9, 6]);
        assert_eq!([filled('▙'), filled('▛'), filled('▜'), filled('▟')], [13, 7, 11, 14]);
    }
}
