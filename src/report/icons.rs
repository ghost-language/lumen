//! Icons from Lucide, whose files and licence are in `resources/icons/` as they came.
//!
//! An icon is lines on a grid of 24 by 24. They are drawn once for every size, like
//! letters, by how far each pixel is from the nearest line. That rounds their ends and
//! corners by itself, which is how Lucide's are meant to look.

use crate::glyphs::Glyph;
use std::f32::consts::TAU;

/// The side of the grid.
const GRID: f32 = 24.0;

/// How thick the lines are on the grid. Lucide's own are 2, which is heavy next to Inter.
const THICKNESS: f32 = 1.75;

/// How many corners stand for a whole turn.
const TURN: f32 = 64.0;

/// How many corners stand for a curve that is not a part of a circle.
const BEND: u8 = 12;

type Point = [f32; 2];

/// A picture on a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Alert,
    Call,
    Cause,
    Check,
    Copy,
    File,
    /// Lumen's own.
    Logo,
    Play,
    Quit,
    Restart,
    SideLeft,
    SideRight,
    Spark,
    Theme,
    Values,
}

impl Icon {
    fn file(self) -> &'static str {
        macro_rules! file {
            ($name:literal) => {
                include_str!(concat!("../../resources/icons/", $name, ".svg"))
            };
        }
        match self {
            Icon::Alert => file!("circle-alert"),
            Icon::Call => file!("corner-down-right"),
            Icon::Cause => file!("git-branch"),
            Icon::Check => file!("check"),
            Icon::Copy => file!("copy"),
            Icon::File => file!("file-text"),
            Icon::Logo => file!("sun"),
            Icon::Play => file!("play"),
            Icon::Quit => file!("square"),
            Icon::Restart => file!("rotate-cw"),
            Icon::SideLeft => file!("panel-left"),
            Icon::SideRight => file!("panel-right"),
            Icon::Spark => file!("lightbulb"),
            Icon::Theme => file!("contrast"),
            Icon::Values => file!("variable"),
        }
    }

    /// Whether it is solid, and not only its lines.
    fn is_solid(self) -> bool {
        self == Icon::Quit
    }

    /// Its pixels, with a number of them a side. They begin one pixel outside of it.
    pub fn glyph(self, size: u32) -> Glyph {
        let part = size as f32 / GRID;
        let mut lines = lines(self.file()).expect("the icons inside Lumen can be read");
        for at in lines.iter_mut().flatten() {
            *at = at.map(|side| side * part + 1.0);
        }
        let side = size as i32 + 2;
        let reach = (THICKNESS * part).max(1.0) / 2.0 + 0.5;
        let coverage = (0..side * side)
            .map(|pixel| {
                let middle = [(pixel % side) as f32 + 0.5, (pixel / side) as f32 + 0.5];
                let nearest = lines
                    .iter()
                    .flat_map(|line| line.windows(2))
                    .map(|ends| distance(middle, ends[0], ends[1]))
                    .fold(f32::MAX, f32::min);
                if self.is_solid() && lines.iter().any(|line| is_inside(middle, line)) {
                    return 255;
                }
                ((reach - nearest).clamp(0.0, 1.0) * 255.0).round() as u8
            })
            .collect();
        Glyph { advance: side, left: -1, top: 1, width: side, height: side, coverage }
    }
}

/// How far a point is from a line between two others.
fn distance([x, y]: Point, [from_x, from_y]: Point, [to_x, to_y]: Point) -> f32 {
    let (across, down) = (to_x - from_x, to_y - from_y);
    let length = across * across + down * down;
    let along = if length > 0.0 {
        (((x - from_x) * across + (y - from_y) * down) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (x - from_x - across * along).hypot(y - from_y - down * along)
}

/// Whether a point is inside a line that ends where it begins.
fn is_inside([x, y]: Point, line: &[Point]) -> bool {
    let crossed = line.windows(2).filter(|ends| {
        let [[from_x, from_y], [to_x, to_y]] = [ends[0], ends[1]];
        (from_y > y) != (to_y > y) && x < from_x + (y - from_y) / (to_y - from_y) * (to_x - from_x)
    });
    crossed.count() % 2 == 1
}

/// The lines of an SVG file, as far as Lucide's use the format.
fn lines(file: &str) -> Option<Vec<Vec<Point>>> {
    let mut lines = Vec::new();
    for tag in file.split('<').skip(1) {
        let (name, rest) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
        // A name can end with another one: `x` and `rx`.
        let rest = format!(" {rest}");
        let text = |name: &str| {
            let (_, value) = rest.split_once(&format!(" {name}=\""))?;
            value.split_once('"').map(|(value, _)| value)
        };
        let number = |name: &str| text(name)?.parse::<f32>().ok();
        match name {
            "path" => lines.extend(path(text("d")?)?),
            "line" => {
                lines.push(vec![[number("x1")?, number("y1")?], [number("x2")?, number("y2")?]])
            }
            "circle" => {
                let (middle, radius) = ([number("cx")?, number("cy")?], number("r")?);
                lines.push(arc(middle, radius, 0.0, TAU).collect());
            }
            "rect" => {
                let [x, y] = ["x", "y"].map(|side| number(side).unwrap_or(0.0));
                let (right, bottom) = (x + number("width")?, y + number("height")?);
                let radius = number("rx").unwrap_or(0.0);
                let corners = [
                    [right - radius, bottom - radius],
                    [x + radius, bottom - radius],
                    [x + radius, y + radius],
                    [right - radius, y + radius],
                ];
                let quarter = TAU / 4.0;
                let mut line: Vec<Point> = (0_u8..)
                    .zip(corners)
                    .flat_map(|(turn, middle)| {
                        arc(middle, radius, f32::from(turn) * quarter, quarter)
                    })
                    .collect();
                line.push(line[0]);
                lines.push(line);
            }
            _ if name.starts_with(['!', '/']) || name == "svg" => {}
            _ => return None,
        }
    }
    Some(lines)
}

/// Points on a circle, from an angle and so far on.
fn arc([x, y]: Point, radius: f32, from: f32, turn: f32) -> impl Iterator<Item = Point> {
    let steps = (turn.abs() / TAU * TURN).ceil().max(1.0) as u16;
    (0..=steps).map(move |step| {
        let (sin, cos) = (from + turn * f32::from(step) / f32::from(steps)).sin_cos();
        [x + cos * radius, y + sin * radius]
    })
}

/// What a path says, of which one part is read after the other.
struct Words<'a>(&'a str);

impl Words<'_> {
    fn skip(&mut self) {
        self.0 = self.0.trim_start_matches([' ', ',', '\n', '\t']);
    }

    /// The letter of a command, if there is one next.
    fn command(&mut self) -> Option<char> {
        self.skip();
        let command = self.0.chars().next().filter(char::is_ascii_alphabetic)?;
        self.0 = &self.0[1..];
        Some(command)
    }

    /// A number. It ends where it can't go on: `1.5.5-2` are three.
    fn number(&mut self) -> Option<f32> {
        self.skip();
        let mut has_point = false;
        let end = self.0.char_indices().find(|(at, character)| match character {
            '-' | '+' => *at > 0,
            '.' => std::mem::replace(&mut has_point, true),
            _ => !character.is_ascii_digit(),
        });
        let (number, rest) = self.0.split_at(end.map_or(self.0.len(), |(at, _)| at));
        self.0 = rest;
        number.parse().ok()
    }

    /// A yes or no, which needs nothing between it and what follows.
    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let flag = self.0.chars().next().filter(|flag| matches!(flag, '0' | '1'))?;
        self.0 = &self.0[1..];
        Some(flag == '1')
    }

    fn point(&mut self, [x, y]: Point) -> Option<Point> {
        Some([x + self.number()?, y + self.number()?])
    }
}

fn path(text: &str) -> Option<Vec<Vec<Point>>> {
    let mut words = Words(text);
    let mut lines: Vec<Vec<Point>> = Vec::new();
    let mut at = [0.0, 0.0];
    // What the last curve was drawn to, which a smooth one goes on from.
    let mut pull = None;
    let mut command = words.command()?;
    loop {
        let is_relative = command.is_ascii_lowercase();
        let from = if is_relative { at } else { [0.0, 0.0] };
        let last = pull.take();
        match command.to_ascii_uppercase() {
            'M' => {
                at = words.point(from)?;
                lines.push(vec![at]);
                // More points are lines.
                command = if is_relative { 'l' } else { 'L' };
            }
            'Z' => {
                let line = lines.last_mut()?;
                at = *line.first()?;
                line.push(at);
                lines.push(vec![at]);
            }
            kind => {
                let line = lines.last_mut()?;
                match kind {
                    'L' => line.push(words.point(from)?),
                    'H' => line.push([from[0] + words.number()?, at[1]]),
                    'V' => line.push([at[0], from[1] + words.number()?]),
                    'C' | 'S' => {
                        let first = if kind == 'C' {
                            words.point(from)?
                        } else {
                            let [x, y] = last.unwrap_or(at);
                            [at[0] * 2.0 - x, at[1] * 2.0 - y]
                        };
                        let second = words.point(from)?;
                        let to = words.point(from)?;
                        line.extend((1..=BEND).map(|step| {
                            let on = f32::from(step) / f32::from(BEND);
                            let off = 1.0 - on;
                            [0, 1].map(|side| {
                                at[side] * off * off * off
                                    + first[side] * 3.0 * off * off * on
                                    + second[side] * 3.0 * off * on * on
                                    + to[side] * on * on * on
                            })
                        }));
                        pull = Some(second);
                    }
                    'A' => {
                        // Lucide has parts of circles, never of an ellipse.
                        let radius = words.number()?;
                        let (other, _) = (words.number()?, words.number()?);
                        let (is_long, is_right) = (words.flag()?, words.flag()?);
                        let to = words.point(from)?;
                        if radius != other {
                            return None;
                        }
                        line.extend(round(at, to, radius, is_long, is_right));
                        line.push(to);
                    }
                    _ => return None,
                }
                at = *line.last()?;
            }
        }
        words.skip();
        if words.0.is_empty() {
            break;
        }
        if let Some(next) = words.command() {
            command = next;
        } else if command.eq_ignore_ascii_case(&'Z') {
            return None;
        }
    }
    lines.retain(|line| line.len() > 1);
    Some(lines)
}

/// The part of a circle that goes from one point to another.
fn round(from: Point, to: Point, radius: f32, is_long: bool, is_right: bool) -> Vec<Point> {
    let [across, down] = [to[0] - from[0], to[1] - from[1]];
    let width = across.hypot(down);
    if width == 0.0 {
        return Vec::new();
    }
    // One that is too small to reach is as large as it has to be.
    let radius = radius.max(width / 2.0);
    let away = (radius * radius - width * width / 4.0).max(0.0).sqrt() / width;
    let away = if is_long == is_right { -away } else { away };
    let middle = [(from[0] + to[0]) / 2.0 - down * away, (from[1] + to[1]) / 2.0 + across * away];
    let angle = |point: Point| (point[1] - middle[1]).atan2(point[0] - middle[0]);
    let turn = angle(to) - angle(from);
    let turn = if is_right { turn.rem_euclid(TAU) } else { turn.rem_euclid(TAU) - TAU };
    arc(middle, radius, angle(from), turn).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Icon; 15] = [
        Icon::Alert,
        Icon::Call,
        Icon::Cause,
        Icon::Check,
        Icon::Copy,
        Icon::File,
        Icon::Logo,
        Icon::Play,
        Icon::Quit,
        Icon::Restart,
        Icon::SideLeft,
        Icon::SideRight,
        Icon::Spark,
        Icon::Theme,
        Icon::Values,
    ];

    #[test]
    fn every_icon_can_be_read() {
        for icon in ALL {
            let lines = lines(icon.file()).unwrap_or_else(|| panic!("{icon:?}"));
            assert!(!lines.is_empty(), "{icon:?}");
            for [x, y] in lines.into_iter().flatten() {
                assert!((1.0..=23.0).contains(&x) && (1.0..=23.0).contains(&y), "{icon:?} {x} {y}");
            }
            let glyph = icon.glyph(28);
            assert_eq!(glyph.coverage.len(), 30 * 30);
            assert!(glyph.coverage.contains(&255), "{icon:?}");
            assert!(!icon.is_solid() || glyph.coverage[15 * 30 + 15] == 255, "{icon:?}");
            // `LUMEN_PICTURES` puts them next to the rest, to be looked at.
            if let Some(folder) = std::env::var_os("LUMEN_PICTURES") {
                let glyph = icon.glyph(96);
                let pixels: Vec<u8> =
                    glyph.coverage.iter().flat_map(|part| [0, 0, 0, *part]).collect();
                let picture = crate::picture::encode(98, 98, &pixels).unwrap();
                let name = format!("icon-{icon:?}.png").to_lowercase();
                std::fs::write(std::path::Path::new(&folder).join(name), picture).unwrap();
            }
        }
    }

    #[test]
    fn a_path_is_read_in_every_way_it_can_be_written() {
        let near = |text: &str, ends: &[Point]| {
            let lines = path(text).unwrap();
            let found: Vec<Point> = lines.iter().map(|line| *line.last().unwrap()).collect();
            assert_eq!(found.len(), ends.len(), "{text}");
            for (found, end) in found.iter().zip(ends) {
                assert!(distance(*found, *end, *end) < 0.001, "{text} {found:?}");
            }
        };
        near("M1 2 3 4", &[[3.0, 4.0]]);
        near("m1 2 3 4h1v-1H0V0", &[[0.0, 0.0]]);
        near("M1.5.5-2-3", &[[-2.0, -3.0]]);
        near("M1 1h2v2zm5 5h1", &[[1.0, 1.0], [7.0, 6.0]]);
        near("M0 0c1 0 2 1 2 2s1 2 2 2", &[[4.0, 4.0]]);
        // The flags of an arc may touch each other.
        near("M2 0a2 2 0 012 2", &[[4.0, 2.0]]);
        for wrong in ["", "1 2", "M1", "M1 1X2", "M1 1a1 2 0 0 0 3 3", "L1 1", "M1 1z4"] {
            assert!(path(wrong).is_none(), "{wrong}");
        }
        // A quarter of a circle around 2, 2 goes over its upper right.
        let quarter = &path("M2 0a2 2 0 0 1 2 2").unwrap()[0];
        assert!(quarter.iter().all(|[x, y]| ((x - 2.0).hypot(y - 2.0) - 2.0).abs() < 0.001));
        assert!(quarter.iter().all(|[x, y]| *x > 1.999 && *y < 2.001));
    }
}
