//! The window that shows a report: a sidebar with everything there is to look at, a page
//! with one of those things, and a panel beside it with the values and the whole report.

use super::letters::Letters;
use super::pen::{
    Action, BADGE, BODY, BRAND, CODE, DARK, FIGURE, HEADING, Icon, KEY, LARGE, LIGHT, Pen, Row,
    SMALL, TITLE, Theme, Touch, Zone, contains, inside, over,
};
use crate::canvas::Canvas;
use crate::color::Color;
use ghost_lang::color::Role;
use ghost_lang::render::{Advice, Call, Cause, Excerpt, Mark, Parts, width_of};
use std::time::{Duration, Instant};

/// How long a button says that it copied something.
const COPIED: Duration = Duration::from_millis(1600);

/// From this width on everything has a place of its own. Below, the panel lies over the
/// page, and later the sidebar does too.
const WIDE: f32 = 1120.0;
const NARROW: f32 = 680.0;

/// Between the edge of the window and what is in it.
const EDGE: f32 = 8.0;
/// Between the edge of a page and what is on it.
const PAD: f32 = 21.0;
const PANEL: f32 = 348.0;

/// What the page is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    /// One of the things that are wrong.
    Problem(usize),
    /// What led to it.
    Cause(usize),
    /// A call that it passed through.
    Call(usize),
}

/// What the panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    Values,
    Report,
}

/// What there is to show.
pub struct Facts {
    /// Everything that is wrong, the first of which is what it stopped for.
    pub problems: Vec<Parts>,
    /// The whole report as text.
    pub text: String,
    /// The function that failed, as in `update()`.
    pub place: String,
    pub can_resume: bool,
    /// The title of the game.
    pub title: String,
    /// How many seconds it ran.
    pub time: f64,
}

/// What a click or a key asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    /// Nothing that matters to anybody else.
    Nothing,
    /// The game goes on.
    Resume,
    /// It starts from the beginning.
    Restart,
    /// The window closes.
    Quit,
    /// Something is copied, or the whole report.
    Copy(Option<String>),
}

/// Something that can be longer than its place.
#[derive(Default)]
struct Scroll {
    /// How far down it is, and where it is going.
    at: f32,
    to: f32,
    /// How far it can go.
    most: f32,
    /// Where it is on the screen.
    area: [f32; 4],
}

impl Scroll {
    fn by(&mut self, down: f32) {
        self.to = (self.to + down).clamp(0.0, self.most);
    }
}

const SIDEBAR: usize = 0;
const BODY_OF_PAGE: usize = 1;
const PANEL_BODY: usize = 2;

/// How the window is.
pub struct Shell {
    /// Whether the button for what most people want is the one to go on, or else the one
    /// to start again.
    can_resume: bool,
    page: Page,
    tab: Tab,
    /// Whether they are open, if the player decided that.
    sidebar: Option<bool>,
    panel: Option<bool>,
    /// How far open they are.
    openness: Option<[f32; 2]>,
    is_light: bool,
    scrolls: [Scroll; 3],
    touch: Touch,
    /// The button that something was last copied with, and when.
    copying: Action,
    copied: Option<Instant>,
    zones: Vec<Zone>,
    /// Where the mouse is.
    mouse: [f32; 2],
    /// Which scrollbar is held, and how far below its top.
    held: Option<(usize, f32)>,
    size: [f32; 2],
}

impl Shell {
    pub fn new(is_light: bool, facts: &Facts) -> Shell {
        let has_values = facts.problems.first().is_some_and(|first| !values(first).is_empty());
        Shell {
            can_resume: facts.can_resume,
            page: Page::Problem(0),
            tab: if has_values { Tab::Values } else { Tab::Report },
            sidebar: None,
            panel: None,
            openness: None,
            is_light,
            scrolls: Default::default(),
            touch: Touch::default(),
            copying: Action::Copy(0),
            copied: None,
            zones: Vec::new(),
            mouse: [-1.0; 2],
            held: None,
            size: [0.0; 2],
        }
    }

    // What the player does

    /// The mouse went somewhere. Answers whether something there can be pressed.
    pub fn point(&mut self, at: [f32; 2]) -> bool {
        self.mouse = at;
        if let Some((index, below)) = self.held {
            let scroll = &mut self.scrolls[index];
            let [_, top, _, height] = scroll.area;
            let whole = height + scroll.most;
            scroll.to = ((at[1] - top - below) / height * whole).clamp(0.0, scroll.most);
            scroll.at = scroll.to;
        }
        self.under().is_some_and(|zone| !matches!(zone.action, Action::Dismiss | Action::Bar(_)))
    }

    /// What is under the mouse, of which the last to be drawn is on top.
    fn under(&self) -> Option<&Zone> {
        self.zones.iter().rev().find(|zone| contains(zone.area, self.mouse))
    }

    /// The button of the mouse went down or up. A click counts where it went down, if it is
    /// still there when it goes up.
    pub fn press(&mut self, is_down: bool) -> Reply {
        let zone = self.under().cloned();
        if is_down {
            self.touch.focus = None;
            self.touch.pressed = zone.as_ref().map(|zone| zone.action);
            if let Some(Action::Bar(index)) = self.touch.pressed {
                self.held = zone.map(|zone| (index, self.mouse[1] - zone.area[1]));
            }
            return Reply::Nothing;
        }
        self.held = None;
        match (self.touch.pressed.take(), zone) {
            (Some(pressed), Some(zone)) if pressed == zone.action => self.act(&zone),
            _ => Reply::Nothing,
        }
    }

    /// The wheel turned up by that much.
    pub fn turn(&mut self, up: f32) {
        let over = self.scrolls.iter().rposition(|scroll| contains(scroll.area, self.mouse));
        self.scrolls[over.unwrap_or(BODY_OF_PAGE)].by(-up * 48.0);
    }

    /// A key went down.
    pub fn key(&mut self, key: &str, with_shift: bool, is_repeat: bool) -> Reply {
        let page = self.scrolls[BODY_OF_PAGE].area[3] * 0.9;
        match key {
            "Up" => self.scrolls[BODY_OF_PAGE].by(-48.0),
            "Down" => self.scrolls[BODY_OF_PAGE].by(48.0),
            "PageUp" => self.scrolls[BODY_OF_PAGE].by(-page),
            "PageDown" => self.scrolls[BODY_OF_PAGE].by(page),
            "Home" => self.scrolls[BODY_OF_PAGE].by(f32::MIN),
            "End" => self.scrolls[BODY_OF_PAGE].by(f32::MAX),
            "Tab" => self.move_focus(with_shift),
            _ if is_repeat => {}
            "Escape" | "Q" => return Reply::Quit,
            "Return" | "Keypad Enter" | "Space" => {
                let focus = self.touch.focus;
                let zone = self.zones.iter().find(|zone| Some(zone.action) == focus).cloned();
                let main = if self.can_resume { Reply::Resume } else { Reply::Restart };
                return zone.map_or(main, |zone| self.act(&zone));
            }
            "R" => return Reply::Restart,
            "C" => return self.act_on(Action::Copy(0)),
            "B" => _ = self.act_on(Action::Sidebar),
            "I" => _ = self.act_on(Action::Panel),
            "T" => _ = self.act_on(Action::Theme),
            _ => {}
        }
        Reply::Nothing
    }

    fn move_focus(&mut self, is_back: bool) {
        let mut stops: Vec<Action> = self.zones.iter().map(|zone| zone.action).collect();
        // What lies over the rest keeps the keyboard to itself.
        if let Some(over) = stops.iter().position(|action| *action == Action::Dismiss) {
            stops.drain(..=over);
        }
        stops.retain(|action| !matches!(action, Action::Bar(_)));
        if stops.is_empty() {
            return;
        }
        let now = stops.iter().position(|action| Some(*action) == self.touch.focus);
        let next = match (now, is_back) {
            (None, false) => 0,
            (None, true) => stops.len() - 1,
            (Some(at), false) => (at + 1) % stops.len(),
            (Some(at), true) => (at + stops.len() - 1) % stops.len(),
        };
        self.touch.focus = Some(stops[next]);
    }

    fn act_on(&mut self, action: Action) -> Reply {
        let zone = self.zones.iter().find(|zone| zone.action == action).cloned();
        let zone = zone.unwrap_or(Zone { area: [0.0; 4], action, text: None });
        self.act(&zone)
    }

    fn act(&mut self, zone: &Zone) -> Reply {
        let [width, _] = self.size;
        match zone.action {
            Action::Quit => return Reply::Quit,
            Action::Resume => return Reply::Resume,
            Action::Restart => return Reply::Restart,
            Action::Copy(_) => {
                self.copying = zone.action;
                return Reply::Copy(zone.text.clone());
            }
            Action::Sidebar => {
                self.sidebar = Some(!self.sidebar.unwrap_or(width >= NARROW));
            }
            Action::Panel => self.panel = Some(!self.panel.unwrap_or(width >= WIDE)),
            Action::Theme => self.is_light = !self.is_light,
            Action::Show(page) => {
                self.page = page;
                self.scrolls[BODY_OF_PAGE] = Scroll::default();
                if width < NARROW {
                    self.sidebar = Some(false);
                }
            }
            Action::Tab(tab) => {
                self.tab = tab;
                self.scrolls[PANEL_BODY] = Scroll::default();
            }
            Action::Dismiss => {
                if width < NARROW && self.sidebar == Some(true) {
                    self.sidebar = Some(false);
                } else {
                    self.panel = Some(false);
                }
            }
            Action::Bar(_) => {}
        }
        Reply::Nothing
    }

    /// Says that something was copied, by the button for it.
    pub fn say_copied(&mut self) {
        self.touch.copied = Some(self.copying);
        self.copied = Some(Instant::now());
    }

    // What it looks like

    /// Lets some seconds pass for everything that moves.
    fn pass(&mut self, seconds: f32) {
        let [width, _] = self.size;
        let toward = |from: f32, to: f32, speed: f32| {
            let next = from + (to - from) * (1.0 - (-seconds * speed).exp());
            if (next - to).abs() < 0.004 { to } else { next }
        };
        if self.copied.is_some_and(|when| when.elapsed() > COPIED) {
            (self.copied, self.touch.copied) = (None, None);
        }
        let under = self.under().map(|zone| zone.action);
        for action in self.zones.iter().map(|zone| zone.action) {
            let to = if Some(action) == under { 1.0 } else { 0.0 };
            let heat = self.touch.heat.entry(action).or_default();
            *heat = toward(*heat, to, 28.0);
        }
        for scroll in &mut self.scrolls {
            scroll.to = scroll.to.clamp(0.0, scroll.most);
            scroll.at = toward(scroll.at, scroll.to, 22.0);
        }
        let open = [self.sidebar.unwrap_or(width >= NARROW), self.panel.unwrap_or(width >= WIDE)]
            .map(|is_open| if is_open { 1.0 } else { 0.0 });
        let [side, panel] = *self.openness.get_or_insert(open);
        self.openness = Some([toward(side, open[0], 18.0), toward(panel, open[1], 18.0)]);
    }

    /// Draws a frame, some seconds after the last one, in a window of a size with `scale`
    /// pixels of the display for each of its own.
    pub fn draw(
        &mut self,
        canvas: &mut Canvas,
        letters: &mut Letters,
        facts: &Facts,
        size: [f32; 2],
        scale: f32,
        seconds: f32,
    ) {
        if size != self.size {
            // Another shape of window has other places for things.
            let shape = |width: f32| (width >= NARROW, width >= WIDE);
            if shape(size[0]) != shape(self.size[0]) {
                (self.sidebar, self.panel, self.openness) = (None, None, None);
            }
            self.size = size;
        }
        self.pass(seconds);
        let theme = if self.is_light { &LIGHT } else { &DARK };
        let touch = std::mem::take(&mut self.touch);
        let mut frame =
            Frame { pen: Pen::new(letters, theme, &touch), theme, shell: self, facts, copies: 0 };
        frame.draw();
        let zones = frame.pen.finish(canvas, scale);
        self.touch = touch;
        self.zones = zones;
    }

    /// Whether a page is there to be shown.
    #[cfg(test)]
    pub fn zone(&self, action: Action) -> Option<[f32; 4]> {
        self.zones.iter().find(|zone| zone.action == action).map(|zone| zone.area)
    }
}

/// The badge of a report in the letters of a sentence: `Type error`.
fn kind(badge: &str) -> String {
    if badge.chars().any(char::is_lowercase) {
        // The name of a class.
        return badge.to_owned();
    }
    let (first, rest) = badge.split_at(badge.len().min(1));
    first.to_owned() + &rest.to_lowercase()
}

/// A sentence without the backticks around its code.
fn bare(message: &str) -> String {
    message.replace(['`', '\n'], "")
}

fn place_of(code: &Excerpt) -> String {
    format!("{}:{}", code.file, code.line)
}

/// A cause without the words before it, which its heading has.
fn cause_of(cause: &Cause) -> (&str, &str) {
    let whole = cause.heading.strip_prefix("Caused by ").unwrap_or(&cause.heading);
    whole.split_once(": ").unwrap_or(("", whole))
}

/// A frame that is being drawn.
struct Frame<'a> {
    pen: Pen<'a>,
    theme: &'a Theme,
    shell: &'a mut Shell,
    facts: &'a Facts,
    /// How many buttons there are so far that copy something on the page. The first of
    /// all, which has a key, is the one for the whole report.
    copies: usize,
}

impl Frame<'_> {
    fn draw(&mut self) {
        let [width, height] = self.shell.size;
        let theme = self.theme;
        let [side, panel] = self.shell.openness.unwrap_or_default();
        let is_wide = width >= WIDE;
        let has_sidebar = width >= NARROW;
        let across = if width >= 1000.0 { 264.0 } else { 212.0 };

        self.pen.round([0.0, 0.0, width, height], 0.0, theme.shell);
        let left = EDGE + if has_sidebar { across * side } else { 0.0 };
        let beside = if is_wide { (PANEL + 4.0) * panel } else { 0.0 };
        if has_sidebar && side > 0.0 {
            self.sidebar(left - across - EDGE, across, height);
        }
        let page = [left, EDGE, width - EDGE - beside - left, height - EDGE * 2.0];
        self.page(page);
        if panel > 0.0 {
            if is_wide {
                self.panel([page[0] + page[2] + 4.0, EDGE, PANEL, page[3]]);
            } else {
                self.scrim(panel);
                let across = PANEL.min(width - EDGE * 2.0);
                let x = width - (across + EDGE) * panel;
                self.lifted([x, EDGE, across, page[3]]);
                self.panel([x, EDGE, across, page[3]]);
            }
        }
        if !has_sidebar && side > 0.0 {
            self.scrim(side);
            let across = 254.0_f32.min(width - 40.0);
            let x = (across + EDGE) * side - across;
            let area = [x, EDGE, across, page[3]];
            self.lifted(area);
            self.pen.outlined(area, 12.0, 1.0, theme.line, theme.shell);
            self.sidebar(x, across - 10.0, height);
        }
    }

    /// Darkens everything behind what lies over it.
    fn scrim(&mut self, part: f32) {
        let [width, height] = self.shell.size;
        let area = [0.0, 0.0, width, height];
        let color = Color::BLACK.faded(if self.shell.is_light { 0.2 } else { 0.5 } * part);
        self.pen.round(area, 0.0, color);
        self.pen.zone(area, Action::Dismiss);
    }

    fn lifted(&mut self, area: [f32; 4]) {
        let color = Color::BLACK.faded(if self.shell.is_light { 0.12 } else { 0.5 });
        self.pen.shade(inside(area, -6.0), 24.0, 40.0, color);
        // What is on it does not let a click through.
        self.pen.zone(area, Action::Bar(PANEL_BODY));
    }

    /// Shows a scrollbar, if there is more than fits, and remembers how much that is.
    fn scrolled(&mut self, index: usize, area: [f32; 4], tall: f32) {
        let scroll = &mut self.shell.scrolls[index];
        scroll.area = area;
        scroll.most = (tall - area[3]).max(0.0);
        if scroll.most == 0.0 {
            return;
        }
        let [x, y, width, height] = area;
        let part = height / tall;
        let bar = [x + width - 9.0, y + scroll.at * part, 7.0, (height * part).max(24.0)];
        let action = Action::Bar(index);
        let heat = self.pen.heat(action).min(1.0);
        let thin = 3.0 + heat * 2.0;
        let seen = [bar[0] + (7.0 - thin), bar[1] + 2.0, thin, bar[3] - 4.0];
        self.pen.round(seen, thin / 2.0, self.theme.faint.faded(0.6 + heat * 0.4));
        self.pen.zone(bar, action);
    }

    // The sidebar

    fn sidebar(&mut self, x: f32, width: f32, height: f32) {
        let (theme, facts) = (self.theme, self.facts);
        let (left, right) = (x + 10.0, x + width);
        let wide = right - left;

        self.mark([x + 16.0, 15.0]);
        let title = self.pen.fitted(&facts.title, right - x - 41.0 - 34.0, BRAND);
        self.pen.text(&title, [x + 41.0, 15.0], BRAND, theme.ink);
        self.pen.icon_button(Icon::SideLeft, [right - 28.0, 10.0], Action::Sidebar);

        // A button as tall as the rows, for what is needed most.
        let area = [left, 50.0, wide, 30.0];
        let action = Action::Copy(0);
        let is_copied = self.pen.touch.copied == Some(action);
        self.pen.raised(area, 8.0);
        let heat = self.pen.heat(action);
        self.pen.round(area, 8.0, theme.hover.faded(heat));
        let (icon, label, color) = if is_copied {
            (Icon::Check, "Copied", theme.green.ink)
        } else {
            (Icon::Copy, "Copy report", theme.muted)
        };
        self.pen.icon(icon, [left + 15.5, 65.0], 15.0, color);
        self.pen.text(label, [left + 31.0, 55.0], BODY, color);
        let cap = [right - 6.0 - 18.0, 56.0, 18.0, 18.0];
        self.pen.outlined(cap, 4.0, 0.5, theme.ring, theme.raised);
        let letter = self.pen.width("C", KEY);
        self.pen.text("C", [cap[0] + 9.0 - letter / 2.0, 56.0], KEY, theme.faint);
        self.pen.copies_whole(area);

        let foot = 48.0;
        let view = [x, 86.0, width + 4.0, (height - foot - 86.0).max(0.0)];
        self.pen.clip(Some(view));
        let top = 92.0 - self.shell.scrolls[SIDEBAR].at;
        let mut y = top;
        for (index, problem) in facts.problems.iter().enumerate() {
            let line = problem.code.as_ref().map(|code| code.line.to_string());
            self.row(
                Icon::Alert,
                Some(theme.red.ink),
                bare(&problem.message),
                line,
                Page::Problem(index),
                [left, y, wide],
            );
            y += 30.0;
        }
        let Some(first) = facts.problems.first() else { return };
        if !first.causes.is_empty() {
            y = self.section("Caused by", left, y);
        }
        for (index, cause) in first.causes.iter().enumerate() {
            let line = cause.code.as_ref().map(|code| code.line.to_string());
            let label = bare(cause_of(cause).1);
            self.row(Icon::Cause, None, label, line, Page::Cause(index), [left, y, wide]);
            y += 30.0;
        }
        if !first.calls.is_empty() {
            y = self.section("Called from", left, y);
        }
        for (index, call) in first.calls.iter().enumerate() {
            match call {
                Call::Made { name, code, .. } => {
                    let line = code.as_ref().map(|code| code.line.to_string());
                    let page = Page::Call(index);
                    self.row(Icon::Call, None, name.clone(), line, page, [left, y, wide]);
                }
                Call::Repeated(text) | Call::Hidden(text) => {
                    let text = self.pen.fitted(text, wide - 36.0, BODY);
                    self.pen.text(&text, [left + 30.0, y + 5.0], BODY, theme.faint);
                }
            }
            y += 30.0;
        }
        self.scrolled(SIDEBAR, view, y - top + 12.0);
        self.pen.clip(None);

        // Where the game is.
        let middle = height - 25.0;
        let color = if facts.can_resume { theme.amber } else { theme.red };
        self.pen.round([x + 16.0, middle - 10.5, 21.0, 21.0], 10.5, color.back);
        self.pen.round([x + 23.0, middle - 3.5, 7.0, 7.0], 3.5, color.ink);
        let state = if facts.can_resume { "Paused" } else { "Stopped" };
        let state = match &*facts.place {
            "" => state.to_owned(),
            place => format!("{state} in {place}"),
        };
        let state = self.pen.fitted(&state, right - x - 44.0 - 34.0, TITLE);
        self.pen.text(&state, [x + 44.0, middle - 10.0], TITLE, theme.ink);
        let icon = if self.shell.is_light { Icon::Moon } else { Icon::Sun };
        self.pen.icon_button(icon, [right - 28.0, middle - 14.0], Action::Theme);
    }

    /// Lumen's mark: a light in the dark.
    fn mark(&mut self, [x, y]: [f32; 2]) {
        let tile = [x, y, 18.0, 18.0];
        self.pen.round(inside(tile, -0.5), 5.5, self.theme.ring);
        self.pen.round(tile, 5.0, Color::rgb(10, 11, 14));
        let light = Color::rgb(255, 214, 128);
        self.pen.shade([x + 3.0, y + 3.0, 12.0, 12.0], 6.0, 9.0, light.faded(0.55));
        self.pen.round([x + 6.0, y + 6.0, 6.0, 6.0], 3.0, Color::rgb(255, 243, 214));
    }

    fn section(&mut self, title: &str, x: f32, y: f32) -> f32 {
        self.pen.text(title, [x + 6.0, y + 16.0], SMALL, self.theme.faint);
        y + 36.0
    }

    fn row(
        &mut self,
        icon: Icon,
        color: Option<Color>,
        label: String,
        line: Option<String>,
        page: Page,
        [x, y, width]: [f32; 3],
    ) {
        let row = Row {
            icon,
            color,
            label,
            count: line.unwrap_or_default(),
            is_chosen: self.shell.page == page,
            action: Action::Show(page),
        };
        self.pen.row(&row, [x, y], width);
    }

    // The page

    fn page(&mut self, area: [f32; 4]) {
        let theme = self.theme;
        let [x, y, width, height] = area;
        self.pen.outlined(area, 12.0, 1.0, theme.line, theme.page);
        self.header(area);

        let view = [x + 1.0, y + 67.0, width - 2.0, height - 68.0];
        let scroll = self.shell.scrolls[BODY_OF_PAGE].at;
        self.pen.clip(Some(view));
        let top = y + 79.0 - scroll;
        let place = [x + PAD, top, width - PAD * 2.0];
        let end = match self.shell.page {
            Page::Problem(index) => self.problem(index, place),
            Page::Cause(index) => self.cause(index, place),
            Page::Call(index) => self.call(index, place, view),
        };
        self.scrolled(BODY_OF_PAGE, view, end - top + 12.0 + PAD);
        self.pen.clip(None);
        if scroll > 0.0 {
            let line = theme.line.faded((scroll / 12.0).min(1.0));
            self.pen.round([x + 1.0, y + 66.0, width - 2.0, 1.0], 0.0, line);
        }
    }

    fn header(&mut self, [x, y, width, _]: [f32; 4]) {
        let (theme, facts) = (self.theme, self.facts);
        let [side, panel] = self.shell.openness.unwrap_or_default();
        let (mut left, mut right) = (x + PAD, x + width - PAD);
        if side < 0.5 {
            self.pen.icon_button(Icon::SideLeft, [left - 7.0, y + 23.0], Action::Sidebar);
            left += 32.0;
        }
        if panel < 0.5 {
            self.pen.icon_button(Icon::SideRight, [right - 21.0, y + 23.0], Action::Panel);
            right -= 31.0;
        }
        let button = [right, y + 23.0];
        if facts.can_resume {
            let wide = self.pen.button(Icon::Play, "Continue", button, true, true, Action::Resume);
            right -= wide + 8.0;
        }
        // The title needs some room too.
        let is_narrow = right - left < 330.0;
        let button = [right, y + 23.0];
        let is_main = !facts.can_resume;
        right -= 8.0
            + if is_narrow && !is_main {
                self.pen.small_button(Icon::Restart, right, y + 23.0, Action::Restart)
            } else {
                self.pen.button(Icon::Restart, "Restart", button, true, is_main, Action::Restart)
            };
        let button = [right, y + 23.0];
        right -= 10.0
            + if is_narrow {
                self.pen.small_button(Icon::Quit, right, y + 23.0, Action::Quit)
            } else {
                self.pen.button(Icon::Quit, "Quit", button, true, false, Action::Quit)
            };
        if right - left > 260.0 {
            let (label, tint) =
                if facts.can_resume { ("Paused", theme.amber) } else { ("Stopped", theme.red) };
            right -= self.pen.badge(label, right, y + 27.0, tint) + 14.0;
        }

        let first = facts.problems.first();
        let (icon, color, title, below) = match self.shell.page {
            Page::Problem(index) => {
                let problem = facts.problems.get(index);
                let place = problem.and_then(|problem| problem.code.as_ref()).map(place_of);
                let title = problem.map_or(String::new(), |problem| kind(&problem.badge));
                (Icon::Alert, theme.red.ink, title, place.unwrap_or_default())
            }
            Page::Cause(index) => {
                let cause = first.and_then(|first| first.causes.get(index));
                let place = cause.and_then(|cause| cause.code.as_ref()).map(place_of);
                (Icon::Cause, theme.amber.ink, "Cause".to_owned(), place.unwrap_or_default())
            }
            Page::Call(index) => match first.and_then(|first| first.calls.get(index)) {
                Some(Call::Made { name, place, .. }) if place.is_empty() => {
                    (Icon::Call, theme.blue.ink, name.clone(), "Called by Lumen".to_owned())
                }
                Some(Call::Made { name, place, .. }) => {
                    (Icon::Call, theme.blue.ink, name.clone(), format!("Called at {place}"))
                }
                _ => (Icon::Call, theme.blue.ink, String::new(), String::new()),
            },
        };
        self.pen.tile(icon, [left, y + 26.0], color);
        let room = right - left - 32.0;
        let title = self.pen.fitted(&title, room, TITLE);
        let below = self.pen.fitted(&below, room, SMALL);
        self.pen.text(&title, [left + 32.0, y + 19.0], TITLE, theme.ink);
        self.pen.text(&below, [left + 32.0, y + 39.0], SMALL, theme.muted);
    }

    /// Everything about one thing that is wrong. Like the others, it answers where it ends.
    fn problem(&mut self, index: usize, [x, top, width]: [f32; 3]) -> f32 {
        let (theme, facts) = (self.theme, self.facts);
        let Some(problem) = facts.problems.get(index) else { return top };
        let colors = [theme.ink, theme.red.ink];
        let mut y = top + self.pen.paragraph(&problem.message, [x, top], width, LARGE, colors);

        let mut tiles = Vec::new();
        if let Some(code) = &problem.code {
            tiles.extend([("File", code.file.clone()), ("Line", code.line.to_string())]);
        }
        if !facts.place.is_empty() {
            tiles.push(("Function", facts.place.clone()));
        }
        if index == 0 && facts.can_resume {
            tiles.push(("Running for", spoken(facts.time)));
        }
        y = self.tiles(&tiles, [x, y + 16.0, width]);
        if let Some(code) = &problem.code {
            y = self.code(&place_of(code), code, true, [x, y + 24.0, width]);
        }
        if let Some(origin) = &problem.origin {
            let place = format!("{} · {}", bare(&origin.heading), place_of(&origin.code));
            y = self.code(&place, &origin.code, false, [x, y + 24.0, width]);
        }
        if let Some(advice) = &problem.advice {
            y = self.advice(advice, [x, y + 24.0, width]);
        }
        let is_sidebar_closed = self.shell.openness.is_some_and(|[side, _]| side < 0.5);
        if index == 0 && is_sidebar_closed { self.others([x, y + 24.0, width]) } else { y }
    }

    /// What the sidebar would show, for a window that has no room for it.
    fn others(&mut self, [x, y, width]: [f32; 3]) -> f32 {
        let (theme, facts) = (self.theme, self.facts);
        let mut groups = [("Caused by", Vec::new()), ("Also wrong", Vec::new())];
        let line = |code: &Option<Excerpt>| code.as_ref().map(|code| code.line.to_string());
        let causes = facts.problems.iter().take(1).flat_map(|problem| &problem.causes);
        for (index, cause) in causes.enumerate() {
            groups[0].1.push((bare(cause_of(cause).1), line(&cause.code), Page::Cause(index)));
        }
        for (index, problem) in facts.problems.iter().enumerate().skip(1) {
            let label = bare(&problem.message);
            groups[1].1.push((label, line(&problem.code), Page::Problem(index)));
        }
        let mut y = y;
        for (title, rows) in groups.into_iter().filter(|(_, rows)| !rows.is_empty()) {
            self.heading(title, None, [x, y, width]);
            y += 24.0;
            for (label, line, page) in rows {
                let (icon, color) = match page {
                    Page::Problem(_) => (Icon::Alert, theme.red.ink),
                    Page::Cause(_) | Page::Call(_) => (Icon::Cause, theme.amber.ink),
                };
                self.row(icon, Some(color), label, line, page, [x - 6.0, y, width + 12.0]);
                y += 30.0;
            }
            y += 18.0;
        }
        y - 18.0
    }

    fn cause(&mut self, index: usize, [x, top, width]: [f32; 3]) -> f32 {
        let theme = self.theme;
        let first = self.facts.problems.first();
        let Some(cause) = first.and_then(|first| first.causes.get(index)) else { return top };
        let mut message = cause_of(cause).1.to_owned();
        if let Some(letter) = message.get(..1).map(str::to_uppercase) {
            message.replace_range(..1, &letter);
        }
        let colors = [theme.ink, theme.amber.ink];
        let y = top + self.pen.paragraph(&message, [x, top], width, LARGE, colors);
        match &cause.code {
            Some(code) => self.code(&place_of(code), code, false, [x, y + 20.0, width]),
            None => y,
        }
    }

    fn call(&mut self, index: usize, [x, y, width]: [f32; 3], view: [f32; 4]) -> f32 {
        let first = self.facts.problems.first();
        match first.and_then(|first| first.calls.get(index)) {
            Some(Call::Made { code: Some(code), .. }) => {
                self.code(&place_of(code), code, false, [x, y, width])
            }
            Some(Call::Made { name, .. }) => {
                let more = format!("Lumen calls {name} itself, so there is no code to show.");
                self.pen.empty(Icon::Call, "Called by Lumen", &more, view);
                y
            }
            _ => y,
        }
    }

    /// Boxes with a word and what it stands for.
    fn tiles(&mut self, tiles: &[(&str, String)], [x, y, width]: [f32; 3]) -> f32 {
        let theme = self.theme;
        if tiles.is_empty() {
            return y - 16.0;
        }
        let columns = if width < 440.0 { tiles.len().min(2) } else { tiles.len() };
        let wide = (width - 10.0 * (columns - 1) as f32) / columns as f32;
        for (index, (name, value)) in tiles.iter().enumerate() {
            let (column, row) = ((index % columns) as f32, (index / columns) as f32);
            let area = [x + column * (wide + 10.0), y + row * 74.0, wide, 64.0];
            self.pen.outlined(area, 12.0, 0.5, theme.edge, theme.raised);
            let left = area[0] + 14.0;
            self.pen.text(name, [left, area[1] + 12.0], SMALL, theme.muted);
            let value = self.pen.fitted(value, wide - 28.0, FIGURE);
            self.pen.text(&value, [left, area[1] + 30.0], FIGURE, theme.ink);
        }
        y + tiles.len().div_ceil(columns) as f32 * 74.0 - 10.0
    }

    /// A heading with a button that copies what is below it.
    fn heading(&mut self, title: &str, copied: Option<String>, [x, y, width]: [f32; 3]) {
        let room = width - if copied.is_some() { 80.0 } else { 0.0 };
        let title = self.pen.fitted(title, room, HEADING);
        self.pen.text(&title, [x, y], HEADING, self.theme.muted);
        if let Some(text) = copied {
            self.copies += 1;
            self.pen.copy(x + width, y, Action::Copy(self.copies), text);
        }
    }

    /// Lines of code, with what every value was tied to it.
    fn code(
        &mut self,
        title: &str,
        code: &Excerpt,
        is_culprit: bool,
        [x, y, width]: [f32; 3],
    ) -> f32 {
        let theme = self.theme;
        let lines: Vec<String> =
            code.lines.iter().map(|line| line.between(0, line.width())).collect();
        self.heading(title, Some(lines.join("\n")), [x, y, width]);
        let top = y + 26.0;

        let cell = self.pen.width("0", CODE);
        let digits = code.lines.last().map_or(1, |line| line.number.to_string().len());
        let start = x + 14.0 + (digits as f32 + 2.0) * cell;
        let code = code.fitted(((x + width - 14.0 - start) / cell).max(8.0) as usize);
        let on = |number: usize| -> Vec<&Mark> {
            code.marks.iter().filter(|mark| mark.line == number).collect()
        };
        let labels = |number: usize| on(number).iter().filter(|mark| mark.label.is_some()).count();
        let rows = |line: &ghost_lang::render::Line| {
            let below = labels(line.number);
            let gap = if below > 0 { 3.0 } else { 0.0 };
            CODE.line * if line.is_apart { 2.0 } else { 1.0 } + below as f32 * 25.0 + gap
        };
        let tall = code.lines.iter().map(rows).sum::<f32>() + 24.0;
        self.pen.round([x, top, width, tall], 10.0, theme.block);

        let mut y = top + 12.0;
        for line in &code.lines {
            if line.is_apart {
                self.pen.text("⋮", [x + 14.0, y], CODE, theme.faint);
                y += CODE.line;
            }
            let here = on(line.number);
            let is_marked = is_culprit && !here.is_empty();
            if is_marked {
                self.pen.round([x + 6.0, y, width - 12.0, CODE.line], 5.0, theme.hover);
            }
            for mark in &here {
                let tint = theme.tint(mark.role);
                let left = start + mark.from as f32 * cell;
                let wide = (mark.to - mark.from) as f32 * cell;
                let area = [left - 2.0, y + 1.0, wide + 4.0, CODE.line - 2.0];
                self.pen.outlined(area, 4.0, 1.0, tint.ink.faded(0.45), tint.back);
            }
            let number = format!("{:>digits$}", line.number);
            let color = if is_marked { theme.red.ink } else { theme.faint };
            self.pen.text(&number, [x + 14.0, y], CODE, color);
            for (column, text, role) in line.pieces() {
                let color = if role == Role::Normal { theme.ink } else { theme.tint(role).ink };
                self.pen.text(&text, [start + column as f32 * cell, y], CODE, color);
            }
            y += CODE.line;
            y = self.labels(&here, [start, y, x + 14.0, x + width - 14.0], cell);
        }
        top + tall
    }

    /// Ties what every value was to where it is in the line above.
    fn labels(&mut self, marks: &[&Mark], [start, y, left, right]: [f32; 4], cell: f32) -> f32 {
        let theme = self.theme;
        let mut labelled: Vec<(f32, Role, &str, String)> = Vec::new();
        for mark in marks {
            if let Some(label) = &mark.label {
                let hook = start + (mark.from + mark.to) as f32 / 2.0 * cell;
                labelled.push((hook, mark.role, &label.what, bare(&label.value)));
            }
        }
        if labelled.is_empty() {
            return y;
        }
        let top = y - 1.0;
        let mut y = y + 6.0;
        // The last is the nearest, so that no line crosses another.
        for (index, (hook, role, what, value)) in labelled.iter().enumerate().rev() {
            let tint = theme.tint(*role);
            let middle = y + 10.0;
            let name = self.pen.width(what, BADGE) + 14.0;
            let gap = if value.is_empty() { 0.0 } else { 7.0 };
            let needed = name + gap + self.pen.width(value, CODE);
            // At the end of a narrow window there is more room on the other side.
            let taken = labelled[..index].last().map_or(left, |other| other.0 + cell);
            let (after, before) = (right - hook - 14.0, hook - 14.0 - taken);
            let is_before = needed > after && before > after;
            let room = if is_before { before } else { after };
            let value = self.pen.fitted(value, (room - name - gap).max(cell), CODE);
            let wide = name + gap + self.pen.width(&value, CODE);
            let (side, from) =
                if is_before { (-1.0, hook - 14.0 - wide) } else { (1.0, hook + 14.0) };

            let mut points = vec![[*hook, top]];
            points.extend((0..=8).map(|step| {
                let (sin, cos) = (step as f32 / 8.0 * std::f32::consts::FRAC_PI_2).sin_cos();
                [hook + side * 6.0 * (1.0 - cos), middle - 6.0 * (1.0 - sin)]
            }));
            points.push([hook + side * 14.0, middle]);
            self.pen.curve(points, 1.0, tint.ink.faded(0.7));
            let area = [from, y, wide, 20.0];
            self.pen.outlined(area, 6.0, 1.0, tint.ink.faded(0.3), tint.back);
            self.pen.text(what, [from + 7.0, y + 1.0], BADGE, tint.ink);
            self.pen.text(&value, [from + name - 7.0 + gap, y], CODE, theme.ink);
            y += 25.0;
        }
        y - 3.0
    }

    fn advice(&mut self, advice: &Advice, [x, y, width]: [f32; 3]) -> f32 {
        let theme = self.theme;
        self.heading("Suggestion", advice.fix.clone(), [x, y, width]);
        let mut text = advice.text.clone();
        if let Some(letter) = text.get(..1).map(str::to_uppercase) {
            text.replace_range(..1, &letter);
        }
        let mut y = y + 24.0;
        self.pen.icon(Icon::Spark, [x + 8.0, y + 10.0], 15.0, theme.green.ink);
        let colors = [theme.ink, theme.ink];
        y += self.pen.paragraph(&text, [x + 24.0, y], width - 24.0, BODY, colors);
        if let Some(made) = &advice.made {
            self.pen.text(made, [x + 24.0, y], SMALL, theme.muted);
            y += SMALL.line;
        }
        if let Some(fix) = &advice.fix {
            y = self.block(fix, theme.green.ink, theme.green.back, [x, y + 10.0, width]);
        }
        y
    }

    /// Code to the last letter, over as many lines as it needs.
    fn block(&mut self, code: &str, ink: Color, back: Color, [x, y, width]: [f32; 3]) -> f32 {
        let cell = self.pen.width("0", CODE);
        let room = ((width - 28.0) / cell).max(1.0) as usize;
        let mut rows = Vec::new();
        for line in code.lines() {
            let mut row = String::new();
            for character in line.chars() {
                row.push(character);
                if width_of(&row) > room {
                    // After a space, if there is one that is not far back.
                    let last = row.len() - character.len_utf8();
                    let space = row[..last].rfind(' ').map_or(0, |space| space + 1);
                    let end = if space > row.len() / 2 { space } else { last };
                    let rest = row.split_off(end);
                    rows.push(std::mem::replace(&mut row, rest));
                }
            }
            rows.push(row);
        }
        let tall = rows.len() as f32 * CODE.line + 20.0;
        self.pen.round([x, y, width, tall], 10.0, back);
        for (index, row) in rows.iter().enumerate() {
            let y = y + 10.0 + index as f32 * CODE.line;
            self.pen.text(row, [x + 14.0, y], CODE, ink);
        }
        y + tall
    }

    // The panel

    fn panel(&mut self, area: [f32; 4]) {
        let (theme, facts) = (self.theme, self.facts);
        let [x, y, width, height] = area;
        self.pen.outlined(area, 12.0, 1.0, theme.line, theme.page);
        let mut left = x + 7.0;
        let tabs = [(Tab::Values, Icon::Values, "Values"), (Tab::Report, Icon::File, "Report")];
        for (tab, icon, label) in tabs {
            let is_chosen = self.shell.tab == tab;
            left += self.pen.tab(icon, label, [left, y + 11.0], is_chosen, Action::Tab(tab)) + 4.0;
        }
        let button = [x + width - 35.0, y + 11.0];
        self.pen.icon_button(Icon::SideRight, button, Action::Panel);

        // A sheet of its own, as it has its own scrollbar.
        let sheet = [x + 1.0, y + 49.0, width - 2.0, height - 50.0];
        let line = [sheet[0], sheet[1] - 0.5, sheet[2], sheet[3] + 0.5];
        self.pen.round(line, 10.5, over(theme.line, theme.page));
        self.pen.round(sheet, 10.0, theme.raised);
        self.pen.clip(Some(sheet));
        let top = sheet[1] + 24.0 - self.shell.scrolls[PANEL_BODY].at;
        let place = [x + 23.0, top, width - 46.0];
        let end = match self.shell.tab {
            Tab::Values => self.values(place, sheet),
            Tab::Report => {
                self.heading("As it is in the terminal", Some(facts.text.clone()), place);
                let place = [place[0], top + 26.0, place[2]];
                self.block(&facts.text, theme.soft, theme.block, place)
            }
        };
        self.scrolled(PANEL_BODY, sheet, end - top + 48.0);
        self.pen.clip(None);
    }

    /// What every value was that the page points at.
    fn values(&mut self, [x, y, width]: [f32; 3], sheet: [f32; 4]) -> f32 {
        let (theme, facts) = (self.theme, self.facts);
        let problem = match self.shell.page {
            Page::Problem(index) => facts.problems.get(index),
            Page::Cause(_) | Page::Call(_) => facts.problems.first(),
        };
        let Some(problem) = problem else { return y };
        let found = values(problem);
        if found.is_empty() {
            let more = "This failure doesn't depend on what a value was.";
            self.pen.empty(Icon::Values, "No values to show", more, sheet);
            return y;
        }
        self.pen.tile(Icon::Values, [x, y + 7.0], theme.purple.ink);
        let title = if found.len() == 1 { "The value" } else { "The values" };
        self.pen.text(title, [x + 32.0, y], TITLE, theme.ink);
        self.pen.text("When it failed", [x + 32.0, y + 20.0], SMALL, theme.muted);
        let mut y = y + 64.0;
        for (name, what, value) in found {
            self.pen.badge(what, x + width, y, theme.tint(role_of(what)));
            let name = self.pen.fitted(&name, width - 90.0, CODE);
            self.pen.text(&name, [x, y], CODE, theme.muted);
            y += 26.0;
            let shown = if value.is_empty() { what } else { value };
            y = self.block(shown, theme.ink, theme.block, [x, y, width]) + 18.0;
        }
        y
    }
}

/// What is called what in the code of a report: its name, its type and what it was.
fn values(problem: &Parts) -> Vec<(String, &str, &str)> {
    let codes = [problem.code.as_ref(), problem.origin.as_ref().map(|origin| &origin.code)];
    let mut found = Vec::new();
    for code in codes.into_iter().flatten() {
        for mark in &code.marks {
            let line = code.lines.iter().find(|line| line.number == mark.line);
            if let (Some(line), Some(label)) = (line, &mark.label) {
                found.push((line.between(mark.from, mark.to), &*label.what, &*label.value));
            }
        }
    }
    found
}

/// The colour that a type of value has in code.
fn role_of(what: &str) -> Role {
    match what {
        "string" => Role::Text,
        "number" | "boolean" => Role::Constant,
        "null" => Role::Culprit,
        _ => Role::Keyword,
    }
}

/// A number of seconds as somebody would say it.
fn spoken(seconds: f64) -> String {
    let whole = seconds as u64;
    match whole {
        0..10 => format!("{seconds:.1}s"),
        10..60 => format!("{whole}s"),
        60..3600 => format!("{}m {}s", whole / 60, whole % 60),
        _ => format!("{}h {}m", whole / 3600, whole / 60 % 60),
    }
}
