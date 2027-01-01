//! The one look of the app: the colours, letters and measurements of Lumen's error window.
//!
//! Everything that is drawn takes its colours from here, and so do the widgets of Rune's
//! kit, which read them from `Look::kit`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use rune::text::measure;
use rune::{Color, Pixels, Shadow, Spring, TextStyle};
use rune_kit::syntax::{Syntax, SyntaxTheme};
use rune_kit::{
    ButtonMetrics, BySize, DialogMetrics, FieldMetrics, FocusRingMetrics, IconButtonMetrics, Kit,
    MenuMetrics, Palette, PopoverMetrics, PopupRowMetrics, Radius, ScrollBarStyle, StateColors,
    Type,
};

use studio_core::code::Problem;

use crate::themes::{LEAST, STRONG, STRONG_HOVER, STRONG_SELECT, Theme, enough, mix, readable};

/// The fonts, which are in the program.
pub const FONTS: &[&[u8]] = &[
    include_bytes!("../../../resources/fonts/inter.ttf"),
    include_bytes!("../../../resources/fonts/mono.ttf"),
];
/// What the fonts are called: the one for text, and the one for code.
pub const FAMILIES: (&str, &str) = ("Inter", "JetBrains Mono");

pub const BRAND: TextStyle = TextStyle::new(14.0, 500.0).lh(18.0);
pub const TITLE: TextStyle = TextStyle::new(13.0, 500.0).lh(20.0);
pub const BODY: TextStyle = TextStyle::new(13.0, 400.0).lh(20.0);
pub const BUTTON: TextStyle = TextStyle::new(12.5, 500.0).lh(18.0);
pub const SMALL: TextStyle = TextStyle::new(12.0, 400.0).lh(16.0);
pub const HEADING: TextStyle = TextStyle::new(12.0, 500.0).lh(16.0);
/// What a page of the settings is called, and a part of one.
pub const PAGE: TextStyle = TextStyle::new(15.0, 600.0).lh(20.0);
pub const PART: TextStyle = TextStyle::new(13.0, 600.0).lh(20.0);
/// The name of the app, under its picture.
pub const HERO: TextStyle = TextStyle::new(20.0, 600.0).lh(26.0);
/// What sort of failure it is.
pub const BADGE: TextStyle = TextStyle::new(10.5, 600.0).lh(16.0);
pub const KEY: TextStyle = TextStyle::new(11.0, 400.0).lh(18.0);
pub const CODE: TextStyle = TextStyle::new(12.0, 400.0).mono().lh(20.0);

/// How tall the band with the tabs is.
pub const HEAD: f32 = 35.0;
/// How round the corners of the tab are that is seen.
pub const ROUND: f32 = 6.0;

/// How a side of the window opens and closes: quickly enough that nobody waits for it, and slowly
/// enough that one sees where it goes. Nothing in the app moves for longer.
pub const SLIDE: Spring = Spring::new(0.2, 0.0);

/// How far the words in a row of a group are from its sides, and the line between two rows.
pub const INSET: f32 = 12.0;

/// How round things are, by what they are.
pub const CARD: f32 = 10.0;
pub const BLOCK: f32 = 9.0;
pub const CONTROL: f32 = 7.0;

/// A colour for what is written, and the one behind it.
#[derive(Clone, Copy)]
pub struct Tint {
    pub ink: Color,
    pub back: Color,
}

/// The two colours of a tile, from its top to its bottom. They are the same in the dark.
pub type Solid = [u32; 2];
pub const GREY: Solid = [0x9a9aa2, 0x74747c];
pub const SLATE: Solid = [0x6c6c76, 0x484850];
pub const BLACK: Solid = [0x45454d, 0x1e1e22];
pub const ORANGE: Solid = [0xffb04a, 0xf08a1c];
pub const GREEN: Solid = [0x5fd183, 0x2fa75a];
pub const BLUE: Solid = [0x5aa9ff, 0x2379ea];
pub const RED: Solid = [0xff7d73, 0xe5483d];
pub const TEAL: Solid = [0x4fcfd6, 0x1f9aa8];
pub const PURPLE: Solid = [0xb98bf7, 0x8a55dd];

/// Every colour there is, in one of the themes.
pub struct Look {
    /// Where they are from.
    pub theme: &'static Theme,
    pub is_dark: bool,
    /// Whether the system asks for more contrast.
    pub is_strong: bool,
    /// What is behind everything.
    pub shell: Color,
    /// What is on a page or a panel.
    pub page: Color,
    /// What stands out from a page, such as a button.
    pub raised: Color,
    /// What holds code or a picture.
    pub block: Color,
    pub ink: Color,
    /// What is read for longer: a little quieter than a title.
    pub prose: Color,
    pub soft: Color,
    pub muted: Color,
    /// For what is only decoration, and for signs that are off. No word has it.
    pub faint: Color,
    pub line: Color,
    /// A line that is to be seen more.
    pub edge: Color,
    pub hover: Color,
    pub select: Color,
    pub red: Tint,
    pub amber: Tint,
    pub green: Tint,
    pub blue: Tint,
    pub purple: Tint,
    pub cyan: Tint,
    /// The colours of code.
    pub syntax: SyntaxTheme,
    /// What is behind a picture, so that what is see-through is seen to be, and neither a
    /// light picture nor a dark one is lost on it. It is repeated.
    pub checks: Pixels,
    /// The letters of code, of what a game prints, and of the terminal.
    pub code: TextStyle,
    pub output: TextStyle,
    pub terminal: TextStyle,
    /// The same for the widgets of Rune's kit.
    pub kit: Kit,
}

/// Four squares in two greys.
fn checks(is_dark: bool) -> Pixels {
    let [one, other] = if is_dark { [0x3a, 0x44] } else { [0xc4, 0xcf] };
    let pixels = [one, other, other, one].into_iter().flat_map(|grey| [grey, grey, grey, 255]);
    Pixels::from_rgba(2, 2, pixels.collect())
}

thread_local! {
    static LOOKS: RefCell<[Rc<Look>; 2]> =
        RefCell::new([false, true].map(|is_dark| Rc::new(Look::new(Theme::named(None, is_dark), false))));
    /// Those that a small picture was drawn of, by their name.
    static SAMPLES: RefCell<HashMap<&'static str, Rc<Look>>> = RefCell::default();
}

/// How wide a ring is that is drawn inside of what it is around: of what has something else at its
/// edges, or an end that is cut off.
pub const RING: f32 = 1.5;

/// How strong a scroll bar is, of the color of the text, and how strong while somebody uses it.
pub const BAR_AT_REST: f32 = 0.24;
pub const BAR_IN_USE: f32 = 0.45;

impl Look {
    /// How scroll bars look: seen on every ground, whatever the theme.
    pub fn bar(&self) -> ScrollBarStyle {
        ScrollBarStyle::from_kit(&self.kit)
            .thumb(self.ink.alpha(if self.is_strong { BAR_IN_USE } else { BAR_AT_REST }))
            .thumb_hover(self.ink.alpha(if self.is_strong { 0.7 } else { BAR_IN_USE }))
    }

    /// How a problem looks: red if something is wrong, and amber if it does no harm.
    pub fn of_problem(&self, problem: &Problem) -> Tint {
        if problem.is_idle { self.amber } else { self.red }
    }

    /// The look in the dark or in the light, with the theme and the letters that it had last.
    pub fn of(is_dark: bool) -> Rc<Look> {
        LOOKS.with_borrow(|looks| Rc::clone(&looks[usize::from(is_dark)]))
    }

    /// The look in this theme, with these letters. It is made only when they have changed.
    pub fn with(theme: &'static Theme, is_strong: bool, letters: [TextStyle; 3]) -> Rc<Look> {
        let [code, output, terminal] = letters;
        LOOKS.with_borrow_mut(|looks| {
            let look = &mut looks[usize::from(theme.is_dark)];
            let had = [look.code, look.output, look.terminal];
            if (look.theme.name, look.is_strong, had) != (theme.name, is_strong, letters) {
                *look = Rc::new(Look { code, output, terminal, ..Look::new(theme, is_strong) });
            }
            Rc::clone(look)
        })
    }

    /// The look in a theme that a small picture is drawn of.
    pub fn sample(theme: &'static Theme) -> Rc<Look> {
        SAMPLES.with_borrow_mut(|samples| {
            Rc::clone(samples.entry(theme.name).or_insert_with(|| Rc::new(Look::new(theme, false))))
        })
    }

    /// How wide a letter is of what a game prints. They all are as wide.
    pub fn letter(&self) -> f32 {
        measure("0000000000", &[], self.output, None).0 / 10.0
    }

    /// The same for code.
    pub fn letter_of_code(&self) -> f32 {
        measure("0000000000", &[], self.code, None).0 / 10.0
    }

    /// The same for the terminal.
    pub fn letter_of_terminal(&self) -> f32 {
        measure("0000000000", &[], self.terminal, None).0 / 10.0
    }

    fn new(theme: &'static Theme, is_strong: bool) -> Look {
        let is_dark = theme.is_dark;
        let [shell, page, raised, block] = theme.grounds;
        let either = |dark: f32, light: f32| if is_dark { dark } else { light };
        let ink = Color::srgb(theme.ink);
        // Where the ink isn't as strong as black or white, there is more of it in what is read.
        // It is read on every one of the grounds, whatever that takes.
        let on_all = |part, least| {
            let parts = theme.grounds.map(|on| enough(theme.ink, on, part, least));
            ink.alpha(parts.into_iter().fold(part, f32::max))
        };
        // What it has to have, and what it has to have if the system asks for more.
        let read = |part, least, most| on_all(part, if is_strong { most } else { least });
        let thin = |part: f32, most| if is_strong { on_all(part, most) } else { ink.alpha(part) };
        let least = if is_strong { STRONG } else { LEAST };
        let tint = |at: usize| {
            let color = theme.tints[at];
            let back = match theme.backs {
                Some(backs) => backs[at],
                None => mix(page, color, either(0.16, 0.12)),
            };
            Tint { ink: Color::srgb(readable(color, back, least)), back: Color::srgb(back) }
        };
        let mut look = Look {
            theme,
            is_dark,
            is_strong,
            shell: Color::srgb(shell),
            page: Color::srgb(page),
            raised: Color::srgb(raised),
            block: Color::srgb(block),
            ink: read(either(0.9, 0.88), 7.0, 14.0),
            prose: read(0.76, 6.5, 10.0),
            soft: read(either(0.62, 0.61), 5.5, 8.0),
            muted: read(0.45, LEAST, STRONG),
            faint: read(either(0.28, 0.27), 1.9, LEAST),
            line: thin(either(0.08, 0.06), 2.0),
            edge: thin(either(0.18, 0.16), 3.0),
            hover: thin(either(0.045, 0.03), STRONG_HOVER),
            select: thin(either(0.08, 0.055), STRONG_SELECT),
            red: tint(0),
            amber: tint(1),
            green: tint(2),
            blue: tint(3),
            purple: tint(4),
            cyan: tint(5),
            syntax: SyntaxTheme::neutral(is_dark),
            checks: checks(is_dark),
            code: CODE,
            output: CODE,
            terminal: CODE,
            kit: Kit::neutral(is_dark),
        };
        look.kit = look.make_kit();
        look.syntax = look.make_syntax();
        look
    }

    /// The colours that a terminal has names for: black, red, green, yellow, blue, magenta, cyan and
    /// white, and the same again for what is to stand out.
    pub fn tints(&self) -> [u32; 16] {
        let theme = self.theme;
        let page = theme.grounds[1];
        let [red, amber, green, blue, purple, cyan] = theme.tints;
        let grey = |part| mix(page, theme.ink, part);
        let plain = [red, green, amber, blue, purple, cyan]
            .map(|it| readable(it, page, if self.is_strong { STRONG } else { LEAST }));
        let mut all = [0; 16];
        all[0] = if self.is_dark { grey(0.16) } else { theme.ink };
        all[8] = grey(0.5);
        // White has to be read on a light page as well.
        (all[7], all[15]) = (grey(0.78), theme.ink);
        all[1..7].copy_from_slice(&plain);
        all[9..15].copy_from_slice(&plain.map(|it| mix(it, theme.ink, 0.25)));
        all
    }

    /// The shadow and the thin line of what stands out from a page.
    pub fn lift(&self) -> Vec<Shadow> {
        let (shadow, ring) = if self.is_dark {
            (Color::BLACK.alpha(0.4), Color::WHITE.alpha(0.1))
        } else {
            (Color::BLACK.alpha(0.05), Color::BLACK.alpha(0.09))
        };
        let ring = if self.is_strong { self.edge } else { ring };
        vec![
            Shadow { y: 1.0, blur: 2.0, color: shadow, ..Shadow::default() },
            Shadow { spread: 0.5, color: ring, ..Shadow::default() },
        ]
    }

    /// The same for what lies over everything, such as a menu.
    pub fn float(&self) -> Vec<Shadow> {
        let shadow = Color::BLACK.alpha(if self.is_dark { 0.45 } else { 0.12 });
        let mut shadows = vec![Shadow { y: 8.0, blur: 24.0, color: shadow, ..Shadow::default() }];
        shadows.extend(self.lift());
        shadows
    }

    fn make_syntax(&self) -> SyntaxTheme {
        use Syntax::*;
        let code = &self.theme.code;
        [
            (Keyword, code.keyword),
            (Operator, code.operator),
            (String, code.string),
            (Regex, code.string),
            (Attribute, code.string),
            (Number, code.number),
            (Function, code.function),
            (Property, code.property),
            (Link, code.function),
            (Type, code.class),
            (Heading, code.class),
            (Comment, code.comment),
            (Punctuation, code.punctuation),
            (Variable, code.variable),
            (Parameter, code.parameter),
        ]
        .into_iter()
        .fold(self.syntax, |theme, (kind, color)| {
            // The colors of code are those that people know the theme by, unless more is asked for.
            let page = self.theme.grounds[1];
            let color = if self.is_strong { readable(color, page, STRONG) } else { color };
            theme.with(kind, Color::srgb(color))
        })
        .with(Inserted, self.green.ink)
        .with(Deleted, self.red.ink)
    }

    fn make_kit(&self) -> Kit {
        let base = Kit::neutral(self.is_dark);
        let state = |tint: Tint| StateColors {
            bg: tint.back,
            fg: tint.ink,
            border: tint.ink.alpha(0.4),
            icon: tint.ink,
        };
        // What is chosen is black on white in the dark, and the other way around in the light.
        let [_, page, ..] = self.theme.grounds;
        let (primary, on_primary) = (Color::srgb(mix(page, self.theme.ink, 0.93)), self.page);
        let c = Palette {
            page: self.page,
            bg_base: self.page,
            bg_deep: self.shell,
            layer_01: self.raised,
            layer_02: self.block,
            layer_03: self.select,
            bg_inverse: primary,
            bg_contrast: primary,
            // What a switch is on that is off.
            layer_04: self.edge,
            bg_button_neutral: self.raised,
            bg_icon_button_contrast: primary,
            bg_accent: self.blue.ink,
            text_base: self.ink,
            text_muted: self.muted,
            // Rune writes words with it: shortcuts in menus, and the names of groups.
            text_faint: self.muted,
            text_inverse: on_primary,
            text_contrast: on_primary,
            text_accent: self.blue.ink,
            icon_base: self.ink,
            icon_muted: self.muted,
            icon_faint: self.faint,
            icon_inverse: on_primary,
            icon_contrast: on_primary,
            icon_accent: self.blue.ink,
            border_muted: self.line,
            border_base: self.line,
            border_focus: self.blue.ink,
            hover: self.hover,
            pressed: self.select,
            contrast_hover: on_primary.alpha(0.12),
            contrast_pressed: on_primary.alpha(0.2),
            scrim: Color::BLACK.alpha(if self.is_dark { 0.5 } else { 0.2 }),
            success: state(self.green),
            warning: state(self.amber),
            danger: state(self.red),
            info: state(self.blue),
            surface_raised: self.raised,
            surface_raised_base: self.raised,
            surface_raised_hover: self.hover,
            text_strong: self.ink,
            text_weak: self.muted,
            text_invert_strong: on_primary,
            std_icon: self.muted,
            std_icon_strong: self.ink,
            std_text: self.ink,
            ..base.c
        };
        // Neither these nor the measurements can be made whole, as they have parts of their own.
        let mut elevation = base.elevation.clone();
        elevation.raised = self.lift();
        elevation.floating = self.float();
        elevation.overlay = self.float();
        elevation.button_neutral = self.lift();
        elevation.button_contrast = self.lift()[..1].to_vec();
        let ty = Type {
            ui: BODY,
            ui_medium: BUTTON,
            ui_compact: BODY,
            small: SMALL,
            small_medium: HEADING,
            mono: CODE,
            ..base.ty
        };
        let button =
            |height, padding_x, icon| ButtonMetrics { height, padding_x, radius: CONTROL, icon };
        let only_icon = |size, icon| IconButtonMetrics { size, radius: 7.0, icon };
        let mut metrics = base.metrics;
        metrics.button = Some(BySize {
            mini: button(20.0, 7.0, 12.0),
            small: button(24.0, 9.0, 13.0),
            regular: button(28.0, 11.0, 14.0),
            large: button(32.0, 13.0, 15.0),
            extra_large: button(36.0, 15.0, 16.0),
        });
        metrics.icon_button = Some(BySize {
            mini: only_icon(20.0, 12.0),
            small: only_icon(24.0, 14.0),
            regular: only_icon(28.0, 16.0),
            large: only_icon(32.0, 18.0),
            extra_large: only_icon(36.0, 20.0),
        });
        metrics.field = Some(FieldMetrics {
            height: 30.0,
            padding_x: 8.0,
            radius: CONTROL,
            focus_width: 1.5,
            focus_offset: 0.0,
            ..FieldMetrics::kit(&base)
        });
        // The title is as tall as the button beside it, so that both are on one line.
        metrics.dialog = Some(DialogMetrics {
            radius: CARD,
            title: Some(TextStyle { size: 14.0, ..TITLE }.lh(28.0)),
            ..DialogMetrics::kit(&base)
        });
        metrics.focus_ring = Some(FocusRingMetrics { width: 1.5, offset: 0.5 });
        metrics.menu =
            Some(MenuMetrics { padding: 4.0, fill: Some(self.raised), ..MenuMetrics::kit(&base) });
        metrics.popover = Some(PopoverMetrics {
            min_width: 0.0,
            border_color: Some(self.edge),
            ..PopoverMetrics::kit(&base)
        });
        metrics.popup_row =
            Some(PopupRowMetrics { height: 28.0, radius: 6.0, ..PopupRowMetrics::kit(&base) });
        let radius = Radius { xs: 4.0, sm: 6.0, md: CONTROL, lg: CARD, xl: CARD };
        Kit { c, elevation, ty, radius, metrics, ..base }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::themes::{ALL, LEAST, STRONG, contrast};

    /// How well a color is told from what it is on, where it lets some of that through.
    fn told(color: Color, on: u32) -> f32 {
        let strongest = |it: &Theme| Color::srgb(it.ink).alpha(1.0);
        let theme = ALL.iter().find(|it| strongest(it) == color.alpha(1.0)).unwrap();
        contrast(mix(on, theme.ink, color.a), on)
    }

    #[test]
    fn every_word_can_be_read_in_every_theme() {
        for (theme, is_strong) in ALL.iter().flat_map(|it| [(it, false), (it, true)]) {
            let look = Look::new(theme, is_strong);
            let least = if is_strong { STRONG } else { LEAST };
            for ground in theme.grounds {
                // Where even the strongest color of a theme is less, that is what is used.
                let least = least.min(contrast(theme.ink, ground)) - 0.05;
                for color in [look.ink, look.prose, look.soft, look.muted] {
                    let found = told(color, ground);
                    assert!(found >= least, "{} on {ground:x}: {found}", theme.name);
                }
            }
        }
    }

    #[test]
    fn more_contrast_is_more_of_everything() {
        for theme in &ALL {
            let (plain, strong) = (Look::new(theme, false), Look::new(theme, true));
            let [a, b] = [&plain, &strong].map(|it| {
                [it.ink, it.prose, it.soft, it.muted, it.faint, it.line, it.edge].map(|it| it.a)
            });
            assert!(a.iter().zip(&b).all(|(plain, strong)| strong >= plain), "{}", theme.name);
            assert!(b[5] > a[5] && b[6] > a[6], "{}", theme.name);
            // What is chosen stands out from what the pointer is over, and both from the ground.
            for ground in theme.grounds {
                let [hover, select] = [strong.hover, strong.select].map(|it| told(it, ground));
                assert!(hover >= STRONG_HOVER && select >= STRONG_SELECT, "{}", theme.name);
                assert!(select > hover, "{}", theme.name);
            }
        }
    }

    #[test]
    fn comments_of_lumens_own_themes_can_be_read() {
        for theme in ALL.iter().filter(|it| it.is_own()) {
            for color in [theme.code.comment, theme.code.punctuation] {
                for ground in [theme.grounds[1], theme.grounds[3]] {
                    assert!(contrast(color, ground) >= LEAST, "{} on {ground:x}", theme.name);
                }
            }
        }
    }
}
