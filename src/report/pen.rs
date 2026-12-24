//! What Lumen's own window is made of: colours, icons, and the parts that every page of it
//! uses. Everything is measured in pixels of the design, of which the display may have more.

use super::letters::{Family, Letters, Style};
use crate::canvas::Canvas;
use crate::color::Color;
use crate::paint::Area;
use ghost_lang::color::Role;
use std::collections::HashMap;

const fn style(family: Family, size: f32, line: f32) -> Style {
    Style { family, size, line }
}

pub const LARGE: Style = style(Family::Medium, 19.0, 27.0);
pub const FIGURE: Style = style(Family::Medium, 15.0, 22.0);
pub const BRAND: Style = style(Family::Medium, 14.0, 18.0);
pub const TITLE: Style = style(Family::Medium, 13.0, 20.0);
pub const BODY: Style = style(Family::Text, 13.0, 20.0);
pub const BUTTON: Style = style(Family::Medium, 12.5, 18.0);
pub const SMALL: Style = style(Family::Text, 12.0, 16.0);
pub const HEADING: Style = style(Family::Medium, 12.0, 16.0);
pub const BADGE: Style = style(Family::Medium, 11.5, 18.0);
pub const KEY: Style = style(Family::Text, 11.0, 18.0);
pub const CODE: Style = style(Family::Mono, 12.0, 20.0);

/// A colour and what is behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    pub ink: Color,
    pub back: Color,
}

/// The colours of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// Behind everything.
    pub shell: Color,
    /// What the pages are on.
    pub page: Color,
    /// Buttons, and boxes on a page.
    pub raised: Color,
    /// Behind code.
    pub block: Color,
    /// Text, from what matters most to what hardly does.
    pub ink: Color,
    pub soft: Color,
    pub muted: Color,
    pub faint: Color,
    /// Around a page, a button and a box.
    pub line: Color,
    pub ring: Color,
    pub edge: Color,
    pub shadow: Color,
    /// What is under the mouse, and what is chosen.
    pub hover: Color,
    pub select: Color,
    /// The button for what most people want.
    pub primary: Tint,
    pub red: Tint,
    pub amber: Tint,
    pub green: Tint,
    pub blue: Tint,
    pub purple: Tint,
    pub cyan: Tint,
}

const fn white(part: f32) -> Color {
    Color([255, 255, 255, (part * 255.0) as u8])
}

const fn black(part: f32) -> Color {
    Color([0, 0, 0, (part * 255.0) as u8])
}

const fn tint(ink: [u8; 3], back: [u8; 3]) -> Tint {
    Tint { ink: Color::rgb(ink[0], ink[1], ink[2]), back: Color::rgb(back[0], back[1], back[2]) }
}

pub const DARK: Theme = Theme {
    shell: Color::rgb(14, 14, 16),
    page: Color::rgb(20, 20, 22),
    raised: Color::rgb(27, 27, 30),
    block: Color::rgb(34, 34, 37),
    ink: white(0.9),
    soft: white(0.62),
    muted: white(0.45),
    faint: white(0.28),
    line: white(0.08),
    ring: white(0.1),
    edge: white(0.09),
    shadow: black(0.4),
    hover: white(0.045),
    select: white(0.08),
    primary: tint([18, 18, 20], [240, 240, 242]),
    red: tint([255, 138, 122], [66, 31, 31]),
    amber: tint([244, 191, 117], [58, 47, 34]),
    green: tint([125, 207, 159], [37, 51, 45]),
    blue: tint([124, 195, 254], [33, 45, 57]),
    purple: tint([197, 156, 246], [47, 39, 59]),
    cyan: tint([118, 209, 236], [32, 49, 56]),
};

pub const LIGHT: Theme = Theme {
    shell: Color::rgb(248, 248, 248),
    page: Color::rgb(255, 255, 255),
    raised: Color::rgb(255, 255, 255),
    block: Color::rgb(247, 247, 247),
    ink: black(0.88),
    soft: black(0.61),
    muted: black(0.45),
    faint: black(0.27),
    line: black(0.06),
    ring: black(0.06),
    edge: black(0.09),
    shadow: black(0.05),
    hover: black(0.03),
    select: black(0.055),
    primary: tint([255, 255, 255], [20, 20, 22]),
    red: tint([207, 48, 18], [253, 233, 229]),
    amber: tint([154, 91, 0], [253, 241, 220]),
    green: tint([30, 122, 71], [228, 241, 234]),
    blue: tint([10, 111, 194], [224, 242, 255]),
    purple: tint([127, 66, 196], [244, 235, 252]),
    cyan: tint([14, 116, 144], [225, 244, 250]),
};

impl Theme {
    /// The same roles as in a terminal.
    pub fn tint(&self, role: Role) -> Tint {
        match role {
            Role::Error | Role::Culprit | Role::Badge => self.red,
            Role::Warning | Role::Second | Role::Text => self.amber,
            Role::Success | Role::Advice => self.green,
            Role::Debug | Role::First => self.blue,
            Role::Code | Role::Constant => self.cyan,
            Role::Keyword | Role::Third => self.purple,
            Role::Dim => Tint { ink: self.muted, back: self.block },
            Role::Normal | Role::Strong => Tint { ink: self.ink, back: self.block },
        }
    }
}

/// A colour that covers a part of another, as one that nothing shows through.
pub fn over(color: Color, under: Color) -> Color {
    let part = f32::from(color.0[3]) / 255.0;
    let channel = |at: usize| {
        let [over, under] = [color.0[at], under.0[at]].map(f32::from);
        (under + (over - under) * part).round() as u8
    };
    Color::rgb(channel(0), channel(1), channel(2))
}

/// A picture on a button, on a grid of 24 by 24.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Alert,
    Call,
    Cause,
    Check,
    Copy,
    File,
    Moon,
    Play,
    Quit,
    Restart,
    SideLeft,
    SideRight,
    Spark,
    Sun,
    Values,
}

/// A stroke of an icon.
enum Stroke {
    Path(&'static [[f32; 2]]),
    /// A middle, a radius, and where it starts and ends as parts of a turn.
    Arc([f32; 2], f32, f32, f32),
    /// A corner, a size and how round it is.
    Box([f32; 4], f32),
    Dot([f32; 2], f32),
}

impl Icon {
    fn strokes(self) -> &'static [Stroke] {
        use Stroke::{Arc, Box, Dot, Path};
        match self {
            Icon::Alert => &[
                Arc([12.0, 12.0], 9.25, 0.0, 1.0),
                Path(&[[12.0, 7.5], [12.0, 12.75]]),
                Dot([12.0, 16.0], 1.1),
            ],
            Icon::Call => &[
                Path(&[[5.0, 4.0], [5.0, 12.0]]),
                Arc([8.0, 12.0], 3.0, 0.25, 0.5),
                Path(&[[8.0, 15.0], [19.0, 15.0]]),
                Path(&[[15.0, 11.0], [19.0, 15.0], [15.0, 19.0]]),
            ],
            Icon::Cause => &[
                Arc([6.0, 6.0], 2.75, 0.0, 1.0),
                Arc([18.0, 18.0], 2.75, 0.0, 1.0),
                Path(&[[6.0, 8.75], [6.0, 14.0]]),
                Arc([10.0, 14.0], 4.0, 0.25, 0.5),
                Path(&[[10.0, 18.0], [15.25, 18.0]]),
            ],
            Icon::Check => &[Path(&[[5.0, 13.0], [9.5, 17.5], [19.0, 7.0]])],
            Icon::Copy => &[
                Box([8.75, 8.75, 12.0, 12.0], 3.0),
                Path(&[[5.75, 15.25], [3.25, 14.0], [3.25, 6.0]]),
                Arc([6.0, 6.0], 2.75, 0.5, 0.75),
                Path(&[[6.0, 3.25], [14.0, 3.25], [15.25, 5.75]]),
            ],
            Icon::File => &[
                Path(&[[13.0, 3.0], [7.0, 3.0]]),
                Arc([7.0, 5.5], 2.5, 0.5, 0.75),
                Path(&[[4.5, 5.5], [4.5, 18.5]]),
                Arc([7.0, 18.5], 2.5, 0.25, 0.5),
                Path(&[[7.0, 21.0], [17.0, 21.0]]),
                Arc([17.0, 18.5], 2.5, 0.0, 0.25),
                Path(&[[19.5, 18.5], [19.5, 9.5], [13.0, 3.0], [13.0, 9.5], [19.5, 9.5]]),
            ],
            Icon::Moon => &[Arc([12.0, 12.0], 9.0, 0.03, 0.72), Arc([17.0, 7.0], 6.8, 0.16, 0.59)],
            Icon::Play => &[Path(&[[7.0, 5.0], [18.5, 12.0], [7.0, 19.0], [7.0, 5.0]])],
            Icon::Quit => &[Box([4.5, 4.5, 15.0, 15.0], 4.0)],
            Icon::Restart => &[
                Arc([12.0, 12.0], 8.5, 0.0, 0.875),
                Path(&[[18.0, 6.0], [19.75, 7.75]]),
                Path(&[[19.75, 3.0], [19.75, 7.75], [15.0, 7.75]]),
            ],
            Icon::SideLeft => {
                &[Box([2.75, 3.75, 18.5, 16.5], 4.0), Path(&[[9.0, 3.75], [9.0, 20.25]])]
            }
            Icon::SideRight => {
                &[Box([2.75, 3.75, 18.5, 16.5], 4.0), Path(&[[15.0, 3.75], [15.0, 20.25]])]
            }
            Icon::Spark => &[Path(&[
                [12.0, 3.0],
                [14.2, 9.8],
                [21.0, 12.0],
                [14.2, 14.2],
                [12.0, 21.0],
                [9.8, 14.2],
                [3.0, 12.0],
                [9.8, 9.8],
                [12.0, 3.0],
            ])],
            Icon::Sun => &[
                Arc([12.0, 12.0], 4.25, 0.0, 1.0),
                Path(&[[12.0, 2.5], [12.0, 4.0]]),
                Path(&[[12.0, 20.0], [12.0, 21.5]]),
                Path(&[[2.5, 12.0], [4.0, 12.0]]),
                Path(&[[20.0, 12.0], [21.5, 12.0]]),
                Path(&[[5.3, 5.3], [6.3, 6.3]]),
                Path(&[[17.7, 17.7], [18.7, 18.7]]),
                Path(&[[5.3, 18.7], [6.3, 17.7]]),
                Path(&[[17.7, 6.3], [18.7, 5.3]]),
            ],
            Icon::Values => &[
                Path(&[[4.0, 6.5], [6.5, 6.5]]),
                Path(&[[10.5, 6.5], [20.0, 6.5]]),
                Path(&[[4.0, 12.0], [6.5, 12.0]]),
                Path(&[[10.5, 12.0], [20.0, 12.0]]),
                Path(&[[4.0, 17.5], [6.5, 17.5]]),
                Path(&[[10.5, 17.5], [20.0, 17.5]]),
            ],
        }
    }
}

/// The points of a part of a circle.
fn arc([x, y]: [f32; 2], radius: f32, from: f32, to: f32) -> impl Iterator<Item = [f32; 2]> {
    let steps = ((to - from) * 32.0).ceil() as u32;
    (0..=steps).map(move |step| {
        let turned = from + (to - from) * step as f32 / steps as f32;
        let (sin, cos) = (turned * std::f32::consts::TAU).sin_cos();
        [x + cos * radius, y + sin * radius]
    })
}

/// Something that can be pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Quit,
    Restart,
    Resume,
    /// Copies something, each with a number of its own. 0 is the whole report.
    Copy(usize),
    Sidebar,
    Panel,
    Theme,
    /// Shows a page.
    Show(super::shell::Page),
    /// Shows a tab of the panel.
    Tab(super::shell::Tab),
    /// Moves what a scrollbar belongs to.
    Bar(usize),
    /// Closes what lies over the page.
    Dismiss,
}

/// Where something can be pressed.
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub area: [f32; 4],
    pub action: Action,
    /// What it copies.
    pub text: Option<String>,
}

/// What the player is doing to the parts.
#[derive(Default)]
pub struct Touch {
    /// How much each shows that the mouse is on it, from 0 to 1.
    pub heat: HashMap<Action, f32>,
    pub pressed: Option<Action>,
    /// What the keyboard is on.
    pub focus: Option<Action>,
    /// What was just copied.
    pub copied: Option<Action>,
}

enum Shape {
    Text { text: String, at: [f32; 2], style: Style, color: Color },
    Round { area: [f32; 4], radius: f32, fade: f32, color: Color },
    Curve { points: Vec<[f32; 2]>, thickness: f32, color: Color },
    Clip(Option<[f32; 4]>),
}

/// Draws a frame of the window.
pub struct Pen<'a> {
    letters: &'a mut Letters,
    pub theme: &'a Theme,
    pub touch: &'a Touch,
    shapes: Vec<Shape>,
    pub zones: Vec<Zone>,
    clip: Option<[f32; 4]>,
}

/// An area without its edge, or with more around it.
pub fn inside([x, y, width, height]: [f32; 4], edge: f32) -> [f32; 4] {
    [x + edge, y + edge, width - edge * 2.0, height - edge * 2.0]
}

pub fn contains([x, y, width, height]: [f32; 4], [at_x, at_y]: [f32; 2]) -> bool {
    (x..x + width).contains(&at_x) && (y..y + height).contains(&at_y)
}

impl<'a> Pen<'a> {
    pub fn new(letters: &'a mut Letters, theme: &'a Theme, touch: &'a Touch) -> Pen<'a> {
        Pen { letters, theme, touch, shapes: Vec::new(), zones: Vec::new(), clip: None }
    }

    /// Puts everything on the canvas, and answers what can be pressed.
    pub fn finish(self, canvas: &mut Canvas, scale: f32) -> Vec<Zone> {
        for shape in &self.shapes {
            match shape {
                Shape::Text { text, at, style, color } => {
                    self.letters.draw(canvas, text, *at, *style, *color, scale);
                }
                Shape::Round { area, radius, fade, color } => {
                    let fade = (fade * scale).max(1.0);
                    canvas.fill_round(area.map(|side| side * scale), radius * scale, fade, *color);
                }
                Shape::Curve { points, thickness, color } => {
                    let points: Vec<[f32; 2]> =
                        points.iter().map(|point| point.map(|at| at * scale)).collect();
                    canvas.draw_curve(&points, (thickness * scale).max(1.0), *color);
                }
                Shape::Clip(area) => {
                    canvas.scissor = area.map(|[x, y, width, height]| Area {
                        x: (x * scale).round() as i32,
                        y: (y * scale).round() as i32,
                        width: (width * scale).round() as i32,
                        height: (height * scale).round() as i32,
                    });
                }
            }
        }
        canvas.scissor = None;
        self.zones
    }

    /// Draws only inside an area, or everywhere again.
    pub fn clip(&mut self, area: Option<[f32; 4]>) {
        self.clip = area;
        self.shapes.push(Shape::Clip(area));
    }

    /// Lets an area be pressed, as far as it can be seen.
    pub fn zone(&mut self, area: [f32; 4], action: Action) {
        self.zone_for(area, action, None);
    }

    fn zone_for(&mut self, [x, y, width, height]: [f32; 4], action: Action, text: Option<String>) {
        let [left, top, across, down] = self.clip.unwrap_or([x, y, width, height]);
        let (from, to) = (x.max(left), (x + width).min(left + across));
        let (over, under) = (y.max(top), (y + height).min(top + down));
        if from < to && over < under {
            self.zones.push(Zone { area: [from, over, to - from, under - over], action, text });
        }
    }

    /// Lets an area copy the whole report.
    pub fn copies_whole(&mut self, area: [f32; 4]) {
        self.focus(area, 8.0, Action::Copy(0));
        self.zone(area, Action::Copy(0));
    }

    /// How much something shows that the mouse is on it.
    pub fn heat(&self, action: Action) -> f32 {
        let pressed = if self.touch.pressed == Some(action) { 0.6 } else { 0.0 };
        self.touch.heat.get(&action).copied().unwrap_or(0.0) + pressed
    }

    // Shapes

    pub fn round(&mut self, area: [f32; 4], radius: f32, color: Color) {
        self.shapes.push(Shape::Round { area, radius, fade: 0.0, color });
    }

    pub fn shade(&mut self, area: [f32; 4], radius: f32, fade: f32, color: Color) {
        self.shapes.push(Shape::Round { area, radius, fade, color });
    }

    pub fn curve(&mut self, points: Vec<[f32; 2]>, thickness: f32, color: Color) {
        self.shapes.push(Shape::Curve { points, thickness, color });
    }

    /// A box with a line around it, inside its area.
    pub fn outlined(&mut self, area: [f32; 4], radius: f32, edge: f32, line: Color, fill: Color) {
        self.round(area, radius, over(line, fill));
        self.round(inside(area, edge), radius - edge, fill);
    }

    /// Something that lies on a page like a button.
    pub fn raised(&mut self, area: [f32; 4], radius: f32) {
        let theme = self.theme;
        let [x, y, width, height] = area;
        self.shade([x, y + 1.0, width, height], radius, 2.0, theme.shadow);
        self.round(inside(area, -0.5), radius + 0.5, theme.ring);
        self.round(area, radius, theme.raised);
    }

    /// What the keyboard is on has a line around it.
    fn focus(&mut self, area: [f32; 4], radius: f32, action: Action) {
        if self.touch.focus != Some(action) {
            return;
        }
        let ring = inside(area, -2.0);
        let corners = [
            ([ring[0] + ring[2], ring[1] + ring[3]], 0.0),
            ([ring[0], ring[1] + ring[3]], 0.25),
            ([ring[0], ring[1]], 0.5),
            ([ring[0] + ring[2], ring[1]], 0.75),
        ];
        self.outline(corners, radius + 2.0, 1.5, self.theme.blue.ink);
    }

    /// A line around a box, given as its corners and which way each is turned.
    fn outline(
        &mut self,
        corners: [([f32; 2], f32); 4],
        radius: f32,
        thickness: f32,
        color: Color,
    ) {
        let mut points: Vec<[f32; 2]> = Vec::new();
        for ([x, y], turn) in corners {
            let [right, down] = [turn == 0.0 || turn == 0.75, turn < 0.5];
            let middle = [
                if right { x - radius } else { x + radius },
                if down { y - radius } else { y + radius },
            ];
            points.extend(arc(middle, radius, turn, turn + 0.25));
        }
        points.push(points[0]);
        self.curve(points, thickness, color);
    }

    /// An icon around a point.
    pub fn icon(&mut self, icon: Icon, [x, y]: [f32; 2], size: f32, color: Color) {
        let part = size / 24.0;
        let place = |[at_x, at_y]: [f32; 2]| [x + (at_x - 12.0) * part, y + (at_y - 12.0) * part];
        let thickness = 1.6 * part;
        for stroke in icon.strokes() {
            match stroke {
                Stroke::Path(points) => {
                    self.curve(points.iter().map(|at| place(*at)).collect(), thickness, color);
                }
                Stroke::Arc(middle, radius, from, to) => {
                    let points = arc(place(*middle), radius * part, *from, *to).collect();
                    self.curve(points, thickness, color);
                }
                Stroke::Box([left, top, width, height], radius) => {
                    let (right, bottom) = (left + width, top + height);
                    let corners = [
                        (place([right, bottom]), 0.0),
                        (place([*left, bottom]), 0.25),
                        (place([*left, *top]), 0.5),
                        (place([right, *top]), 0.75),
                    ];
                    self.outline(corners, radius * part, thickness, color);
                }
                Stroke::Dot(middle, radius) => {
                    let [x, y] = place(*middle);
                    let radius = radius * part;
                    let area = [x - radius, y - radius, radius * 2.0, radius * 2.0];
                    self.round(area, radius, color);
                }
            }
        }
    }

    // Text

    pub fn width(&mut self, text: &str, style: Style) -> f32 {
        self.letters.width(text, style)
    }

    /// Writes a line of text from its top left corner.
    pub fn text(&mut self, text: &str, at: [f32; 2], style: Style, color: Color) {
        if !text.trim().is_empty() {
            self.shapes.push(Shape::Text { text: text.to_owned(), at, style, color });
        }
    }

    /// As much of a text as there is room for.
    pub fn fitted(&mut self, text: &str, room: f32, style: Style) -> String {
        if self.width(text, style) <= room {
            return text.to_owned();
        }
        let mut end = text.len();
        while let Some((before, _)) = text[..end].char_indices().next_back() {
            end = before;
            let shown = format!("{}…", text[..end].trim_end());
            if self.width(&shown, style) <= room {
                return shown;
            }
        }
        String::new()
    }

    /// Breaks a text between its words, or in one that is longer than a line. Code, which
    /// is between backticks, is told apart from the rest.
    fn lines(&mut self, text: &str, room: f32, style: Style, code: Style) -> Vec<Vec<Run>> {
        let mut lines = vec![Vec::new()];
        // Code in small text is on a colour, which needs room beside it.
        let beside = if style.size < LARGE.size { 4.0 } else { 0.0 };
        let (mut x, mut is_code) = (0.0, false);
        for (index, word) in text.split([' ', '\n']).enumerate() {
            let mut pieces = Vec::new();
            let mut wide = 0.0;
            let was_code = is_code;
            for (part, piece) in word.split('`').enumerate() {
                if part > 0 {
                    is_code = !is_code;
                    wide += beside;
                }
                if !piece.is_empty() {
                    let width = self.width(piece, if is_code { code } else { style });
                    pieces.push(Run { text: piece.to_owned(), is_code, x: wide, width });
                    wide += width;
                }
            }
            let gap = self.width(" ", if was_code { code } else { style });
            if index > 0 && x > 0.0 && x + gap + wide > room {
                lines.push(Vec::new());
                x = 0.0;
            } else if index > 0 && x > 0.0 {
                x += gap;
            }
            let line = lines.last_mut().expect("there is always one");
            for piece in pieces {
                match line.last_mut() {
                    // Words of the same kind are one run, spaces and all.
                    Some(Run { text, is_code, x: from, width })
                        if *is_code == piece.is_code && *is_code == was_code =>
                    {
                        text.push(' ');
                        text.push_str(&piece.text);
                        *width = x + piece.x + piece.width - *from;
                    }
                    _ => line.push(Run { x: x + piece.x, ..piece }),
                }
            }
            x += wide;
        }
        lines
    }

    /// Writes a text over as many lines as it needs, and answers how tall that is.
    pub fn paragraph(
        &mut self,
        text: &str,
        [x, y]: [f32; 2],
        room: f32,
        style: Style,
        colors: [Color; 2],
    ) -> f32 {
        let code = Style { family: Family::Mono, size: style.size * 0.93, ..style };
        let lines = self.lines(text, room, style, code);
        for (index, line) in lines.iter().enumerate() {
            let y = y + index as f32 * style.line;
            for run in line {
                let is_chip = run.is_code && style.size < LARGE.size;
                if is_chip {
                    let area = [x + run.x - 4.0, y + 1.0, run.width + 8.0, style.line - 2.0];
                    self.round(area, 4.0, self.theme.select);
                }
                let (style, color) =
                    if run.is_code { (code, colors[1]) } else { (style, colors[0]) };
                self.text(&run.text, [x + run.x, y], style, color);
            }
        }
        lines.len() as f32 * style.line
    }

    // Parts

    /// A button with an icon, that ends or starts at a place. Answers how wide it is.
    pub fn button(
        &mut self,
        icon: Icon,
        label: &str,
        [x, y]: [f32; 2],
        ends: bool,
        is_primary: bool,
        action: Action,
    ) -> f32 {
        let theme = self.theme;
        let width = self.width(label, BUTTON) + 41.0;
        let x = if ends { x - width } else { x };
        let area = [x, y, width, 28.0];
        let heat = self.heat(action);
        let ink = if is_primary {
            let [left, top, across, down] = area;
            self.shade([left, top + 1.0, across, down], 8.0, 2.0, theme.shadow);
            self.round(area, 8.0, theme.primary.back);
            self.round(area, 8.0, theme.primary.ink.faded(heat * 0.12));
            theme.primary.ink
        } else {
            self.raised(area, 8.0);
            self.round(area, 8.0, theme.hover.faded(heat));
            theme.ink
        };
        self.icon(icon, [x + 18.0, y + 14.0], 14.0, ink);
        self.text(label, [x + 30.0, y + 5.0], BUTTON, ink);
        self.focus(area, 8.0, action);
        self.zone(area, action);
        width
    }

    /// The same without a label, for where there is no room for one.
    pub fn small_button(&mut self, icon: Icon, right: f32, y: f32, action: Action) -> f32 {
        let area = [right - 28.0, y, 28.0, 28.0];
        self.raised(area, 8.0);
        let heat = self.heat(action);
        self.round(area, 8.0, self.theme.hover.faded(heat));
        self.icon(icon, [right - 14.0, y + 14.0], 14.0, self.theme.ink);
        self.focus(area, 8.0, action);
        self.zone(area, action);
        28.0
    }

    /// A button that is only an icon, 28 pixels a side.
    pub fn icon_button(&mut self, icon: Icon, [x, y]: [f32; 2], action: Action) {
        let area = [x, y, 28.0, 28.0];
        let heat = self.heat(action);
        self.round(area, 7.0, self.theme.select.faded(heat));
        let color = if heat > 0.5 { self.theme.ink } else { self.theme.muted };
        self.icon(icon, [x + 14.0, y + 14.0], 16.0, color);
        self.focus(area, 7.0, action);
        self.zone(area, action);
    }

    /// The small button at the end of a heading that copies what is below. It says when it
    /// has.
    pub fn copy(&mut self, right: f32, y: f32, action: Action, text: String) {
        let theme = self.theme;
        let is_copied = self.touch.copied == Some(action);
        let (icon, label) = if is_copied { (Icon::Check, "Copied") } else { (Icon::Copy, "Copy") };
        let width = self.width(label, SMALL) + 29.0;
        let area = [right - width + 6.0, y - 3.0, width, 22.0];
        let heat = self.heat(action);
        self.round(area, 6.0, theme.select.faded(heat));
        let color = match (is_copied, heat > 0.5) {
            (true, _) => theme.green.ink,
            (false, true) => theme.ink,
            (false, false) => theme.muted,
        };
        self.icon(icon, [area[0] + 12.5, y + 8.0], 13.0, color);
        self.text(label, [area[0] + 23.0, y], SMALL, color);
        self.focus(area, 6.0, action);
        self.zone_for(area, action, Some(text));
    }

    /// A word on a colour. It ends at a place, and answers how wide it is.
    pub fn badge(&mut self, label: &str, right: f32, y: f32, tint: Tint) -> f32 {
        let width = self.width(label, BADGE) + 14.0;
        self.round([right - width, y, width, 20.0], 6.0, tint.back);
        self.text(label, [right - width + 7.0, y + 1.0], BADGE, tint.ink);
        width
    }

    /// The small box with an icon before a title.
    pub fn tile(&mut self, icon: Icon, [x, y]: [f32; 2], color: Color) {
        self.raised([x, y, 22.0, 22.0], 6.0);
        self.icon(icon, [x + 11.0, y + 11.0], 13.0, color);
    }

    /// A row of the sidebar.
    pub fn row(&mut self, row: &Row, [x, y]: [f32; 2], width: f32) {
        let theme = self.theme;
        let area = [x, y, width, 30.0];
        let heat = self.heat(row.action);
        if row.is_chosen {
            self.round(area, 8.0, theme.select);
        } else {
            self.round(area, 8.0, theme.hover.faded(heat));
        }
        let color = if row.is_chosen { theme.ink } else { theme.soft };
        self.icon(row.icon, [x + 14.0, y + 15.0], 16.0, row.color.unwrap_or(color));
        let end = x + width - 6.0;
        let count = self.width(&row.count, SMALL);
        self.text(&row.count, [end - count, y + 7.0], SMALL, theme.faint);
        let style = if row.is_chosen { TITLE } else { BODY };
        let room = end - count - x - 30.0 - if count > 0.0 { 8.0 } else { 0.0 };
        let label = self.fitted(&row.label, room, style);
        self.text(&label, [x + 30.0, y + 5.0], style, color);
        self.focus(inside(area, 2.0), 6.0, row.action);
        self.zone(area, row.action);
    }

    /// A tab, which answers how wide it is.
    pub fn tab(
        &mut self,
        icon: Icon,
        label: &str,
        [x, y]: [f32; 2],
        is_chosen: bool,
        action: Action,
    ) -> f32 {
        let theme = self.theme;
        let area = [x, y, self.width(label, BODY) + 42.0, 28.0];
        let heat = self.heat(action);
        if is_chosen {
            self.raised(area, 7.0);
        } else {
            self.round(area, 7.0, theme.select.faded(heat));
        }
        let color = if is_chosen { theme.ink } else { theme.muted };
        self.icon(icon, [x + 16.5, y + 14.0], 14.0, color);
        self.text(label, [x + 30.0, y + 4.0], BODY, color);
        self.focus(area, 7.0, action);
        self.zone(area, action);
        area[2]
    }

    /// What a page says when it has nothing.
    pub fn empty(&mut self, icon: Icon, title: &str, more: &str, area: [f32; 4]) {
        let theme = self.theme;
        let [x, y, width, height] = area;
        let (middle, top) = (x + width / 2.0, y + (height / 2.0 - 70.0).max(24.0));
        self.round([middle - 21.0, top, 42.0, 42.0], 10.0, theme.select);
        self.icon(icon, [middle, top + 21.0], 18.0, theme.soft);
        let wide = self.width(title, TITLE);
        self.text(title, [middle - wide / 2.0, top + 60.0], TITLE, theme.ink);
        let room = (width - 40.0).min(260.0);
        for (index, line) in self.lines(more, room, BODY, BODY).iter().enumerate() {
            let line: String = line.iter().map(|run| &*run.text).collect();
            let wide = self.width(&line, BODY);
            let y = top + 82.0 + index as f32 * BODY.line;
            self.text(&line, [middle - wide / 2.0, y], BODY, theme.muted);
        }
    }
}

/// A piece of a line that is either code or not.
struct Run {
    text: String,
    is_code: bool,
    x: f32,
    width: f32,
}

/// What a row of the sidebar says.
pub struct Row {
    pub icon: Icon,
    /// The icon's colour, if it is not the label's.
    pub color: Option<Color>,
    pub label: String,
    pub count: String,
    pub is_chosen: bool,
    pub action: Action,
}
