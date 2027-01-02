//! The small things that the window is made of, as Lumen's error window has them.

use rune::{
    Align, Color, El, Icon, ScrollSpec, Shadow, Shape, TextEdit, TextStyle, Transition, Tx, col,
    el, icon, row, text,
};
use rune_kit::{IconButton, IconButtonVariant, Menu, MenuItem, ScrollBar, Switch, TextInput};

use crate::app::App;
use crate::commands::Command;
use crate::icons;
use crate::theme::*;
use crate::view::keys::roams;

/// How large the button is that closes a tab, and what is free after it.
pub const CLOSE: f32 = 20.0;
pub const AFTER_CLOSE: f32 = 5.0;

/// Something that is there at once and gone at once. Whoever goes to another tab wants to see that
/// one: two pages that are seen through each other for a moment look like a mistake. It needs a key
/// that says what it is of, so that it isn't taken for the one before it.
pub fn at_once(it: El) -> El {
    it.mount_whole().transition(Transition::none())
}

impl Look {
    /// Something that stands out from the page.
    pub fn raise(&self, it: El, radius: f32) -> El {
        self.lift().into_iter().fold(it.radius(radius).fill(self.raised), El::box_shadow)
    }

    /// A page or a panel: a card on the shell.
    pub fn card(&self, it: El) -> El {
        it.radius(CARD).fill(self.page).border(1.0, self.line).clip_rounded(CARD)
    }

    /// What is over a page, a panel or the output: a darker band with tabs in it.
    pub fn head(&self) -> El {
        row()
            .w_full()
            .h(HEAD)
            .items_center()
            .fill(self.shell)
            .border_sides([0.0, 0.0, 1.0, 0.0], self.line)
    }

    /// A tab. The one that is seen is one with what is under it: the line of the band goes up its
    /// sides and over it. It has no side of its own where the band begins.
    pub fn tab(
        &self,
        image: &'static Icon,
        name: El,
        color: Color,
        is_seen: bool,
        is_first: bool,
    ) -> El {
        let it = row()
            .role("tab")
            .a11y_selected(is_seen)
            .focusable(true)
            .h(HEAD)
            .pl(12.0)
            .pr(12.0)
            .gap(6.0)
            .items_center();
        let it = if is_seen {
            let from = if is_first { 0.0 } else { ROUND };
            let middle = el().fill(self.page).pin(Some(from), Some(0.0), Some(ROUND), Some(0.0));
            let left = self.tab_side(false).pin(Some(-ROUND), Some(0.0), None, Some(0.0));
            let right = self.tab_side(true).pin(None, Some(0.0), Some(-ROUND), Some(0.0));
            // Each has a key, so that none is taken for another when the next tab is seen.
            it.child(at_once(middle.key("middle")))
                .children((!is_first).then(|| at_once(left.key("left"))))
                .child(at_once(right.key("right")))
        } else {
            it.hover(self.hover)
        };
        it.child(icon(image, 14.0).color(color).a11y_hidden().key("icon")).child(name.key("name"))
    }

    /// The button that closes a tab, at its end. It is always there on the tab that is seen, and on
    /// the others only under the pointer. Its room is kept, so that no tab moves.
    pub fn tab_close(
        &self,
        name: &str,
        is_seen: bool,
        act: impl Fn(&mut App, &mut Tx) + 'static,
    ) -> El {
        let close = row()
            .key("close")
            .role("button")
            .label(format!("Close {name}"))
            .help("Close")
            .size(CLOSE, CLOSE)
            .center()
            .radius(5.0)
            .hover(self.select)
            .child(icon(&icons::CLOSE, 13.0).color(self.muted))
            .on_press(act);
        if is_seen { close } else { close.group_opacity(0.0, 1.0) }
    }

    /// A side of the tab that is seen. It bends outwards into the line under the band, and
    /// inwards into the edge over it.
    fn tab_side(&self, is_right: bool) -> El {
        const STEPS: usize = 12;
        // From the line under the band to the edge over it, for the left side.
        let (foot, top) = (HEAD - 0.5, -0.5);
        let turn = |at: usize| (at as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
        let out = (0..=STEPS).map(turn).map(|(sin, cos)| [ROUND * sin, foot - ROUND * (1.0 - cos)]);
        let back = (0..=STEPS)
            .map(turn)
            .map(|(sin, cos)| [ROUND * (2.0 - cos), top + ROUND * (1.0 - sin)]);
        let wide = 2.0 * ROUND;
        let side = |[x, y]: [f32; 2]| [if is_right { wide - x } else { x }, y];
        let line: Vec<[f32; 2]> = out.chain(back).map(side).collect();
        let mut inside = line.clone();
        inside.extend([[wide, top], [wide, HEAD], [0.0, HEAD]].map(side));
        let shape = Shape::new().fill(inside, self.page).stroke(line, 1.0, self.line);
        el().w(wide).shape(shape).a11y_hidden()
    }

    /// The small box with an icon before a title.
    pub fn tile(&self, inside: El) -> El {
        self.raise(row().size(22.0, 22.0).center().child(inside), 6.0).a11y_hidden()
    }

    /// A tile in a colour of its own with a white icon, as large as it is told to be.
    pub fn solid(&self, image: &'static Icon, colors: Solid, size: f32) -> El {
        let [top, bottom] = colors.map(Color::srgb);
        let ring = Shadow { spread: 0.5, color: Color::BLACK.alpha(0.2), ..Shadow::default() };
        row()
            .size(size, size)
            .center()
            .radius(size * 0.27)
            .gradient(top, bottom)
            .box_shadow(ring)
            .child(icon(image, size * 0.62).color(Color::WHITE))
            .a11y_hidden()
    }

    /// What a page or a dialog begins with: what it is about.
    pub fn hero(&self, image: &'static Icon, colors: Solid, name: &str, about: &str) -> El {
        col()
            .key("hero")
            .w_full()
            .items_center()
            .child(self.solid(image, colors, 52.0))
            .child(text(name).font(HERO).color(self.ink).wrap().align(Align::Center).mt(12.0))
            .child(text(about).font(BODY).color(self.muted).wrap().align(Align::Center).mt(3.0))
    }

    /// What is in a dialog that asks for something. Where it is taller than the window, that is
    /// scrolled, and the buttons are always seen.
    pub fn asking(&self, asked: El, foot: El) -> El {
        let asked = col()
            .key("asked")
            .w_full()
            .shrink()
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(asked.px(24.0).pt(28.0).pb(8.0))
            .scroll_bar_styled(self.bar());
        let foot = el().w_full().px(24.0).pt(12.0).pb(20.0).child(foot);
        col().w_full().shrink().min_h(0.0).child(asked).child(foot)
    }

    /// One of a few things to choose from that are easier shown than said.
    pub fn choice(&self, name: &str, picture: El, is_chosen: bool) -> El {
        let ring = if is_chosen { self.blue.ink } else { Color::TRANSPARENT };
        let picture = picture.radius(CONTROL).clip_rounded(CONTROL).border(1.0, self.edge);
        let font = if is_chosen { TITLE } else { BODY };
        col()
            .key(name.to_owned())
            .role("radio")
            .label(name.to_owned())
            .checked(is_chosen)
            .focusable(true)
            .items_center()
            .gap(6.0)
            .child(el().padding(3.0).radius(CARD).border(2.0, ring).child(picture))
            .child(text(name).font(font).color(if is_chosen { self.ink } else { self.soft }))
    }

    /// Rows that belong together, with a line between each two.
    pub fn group(&self, rows: impl IntoIterator<Item = El>) -> El {
        let mut group = col().w_full().radius(BLOCK).fill(self.hover).clip_rounded(BLOCK);
        for (at, row) in rows.into_iter().enumerate() {
            if at > 0 {
                group = group.child(el().w_full().px(INSET).child(self.rule()));
            }
            group = group.child(row);
        }
        group
    }

    /// The words in a row that explain. On the fill of a row that is chosen they are stronger, or nobody could read them.
    pub fn quiet(&self, is_chosen: bool) -> Color {
        if is_chosen { self.soft } else { self.muted }
    }

    /// A button that is only an icon.
    pub fn icon_button(
        &self,
        key: &'static str,
        image: &'static Icon,
        label: &str,
        act: impl Fn(&mut App, &mut Tx) + 'static,
    ) -> El {
        IconButton::new(image)
            .variant(IconButtonVariant::GhostMuted)
            .label(label)
            .help(label)
            .on_press(act)
            .build(&self.kit)
            .key(key)
    }

    /// A button for a command that is only its icon.
    pub fn command_button(&self, key: &'static str, command: Command, app: &App) -> El {
        self.icon_button(key, command.icon(), command.name(app), move |app, tx| {
            command.run(app, tx);
        })
        .help_keys(command.keys())
        .off(!command.can(app))
    }

    /// The key that does the same as what it is on.
    pub fn keycap(&self, keys: &str) -> El {
        self.key_in(keys, self.muted)
    }

    /// A key that is told about, and not only on the side.
    pub fn key_in(&self, keys: &str, color: Color) -> El {
        row()
            .h(18.0)
            .px(5.0)
            .radius(4.0)
            .border(1.0, self.line)
            .center()
            .child(text(keys).font(KEY).color(color))
            .a11y_hidden()
    }

    /// What a page says when it has nothing to show.
    pub fn empty(&self, image: &'static Icon, title: &str, more: &str) -> El {
        let circle = row().size(42.0, 42.0).radius(BLOCK).fill(self.select).center();
        col()
            .key("empty")
            .items_center()
            .child(circle.child(icon(image, 18.0).color(self.soft)).a11y_hidden())
            .child(text(title).font(TITLE).color(self.ink).mt(18.0))
            .child(
                text(more)
                    .font(BODY)
                    .color(self.muted)
                    .wrap()
                    .align(Align::Center)
                    .max_w(300.0)
                    .mt(2.0),
            )
    }

    /// What is on or off. Its name is beside it.
    pub fn switch(&self, is_on: bool, name: &str, act: impl Fn(&mut App) + 'static) -> El {
        Switch::new(is_on)
            .label(name)
            .hide_label()
            .track_on_color(Color::srgb(GREEN[1]))
            .on_toggle(act)
            .build(&self.kit)
    }

    /// A line of a table: what something is, and its value at the other end.
    pub fn fact(&self, name: &str, value: String) -> El {
        let whole = value.clone();
        row()
            .key(name.to_owned())
            .w_full()
            .min_h(28.0)
            .gap(16.0)
            .items_center()
            .child(text(name).font(BODY).color(self.soft))
            .child(el().grow(1.0))
            .child(
                text(value)
                    .font(BODY)
                    .color(self.ink)
                    .selectable(true)
                    .truncate()
                    .help_when_truncated(whole),
            )
    }

    /// Where something stays while what is around it gets larger or smaller: one of nine places.
    pub fn anchor(&self, at: [i32; 2], set: impl Fn(&mut App, [i32; 2]) + Clone + 'static) -> El {
        let place = |x: i32, y: i32| {
            let name = match [x, y] {
                [1, 1] => "Center".to_owned(),
                [_, y] => {
                    let row = ["Top", "Center", "Bottom"][y as usize];
                    format!("{row} {}", ["left", "center", "right"][x as usize])
                }
            };
            let is_it = at == [x, y];
            let set = set.clone();
            row()
                .key(format!("spot {x} {y}"))
                .role("radio")
                .focusable(true)
                .label(name.clone())
                .help(name)
                .checked(is_it)
                .size(26.0, 20.0)
                .center()
                .radius(5.0)
                .hover(self.hover)
                .child(el().size(12.0, 12.0).radius(3.5).fill(if is_it {
                    self.blue.ink
                } else {
                    self.select
                }))
                .on_press(move |app: &mut App| set(app, [x, y]))
        };
        let rows = (0..3).map(|y| row().children((0..3).map(|x| place(x, y))));
        roams(col()).role("radiogroup").label("Anchor").children(rows)
    }

    /// The card for the number of a place to go to, over a corner of what has the places: *Line 12 of 340*. `title`
    /// is that of the command. Whoever shows it says which corner.
    pub fn place_card(&self, title: &str, name: &str, field: El, count: usize) -> El {
        let it = row()
            .transition(Transition::none())
            .role("dialog")
            .label(title)
            .h(40.0)
            .px(12.0)
            .gap(8.0)
            .items_center()
            // What is under it hears nothing of a press on it.
            .hit()
            .child(text(name.to_owned()).font(BODY).color(self.ink))
            .child(field)
            .child(text(format!("of {count}")).font(SMALL).color(self.muted));
        self.float().into_iter().fold(self.raise(it, BLOCK), El::box_shadow)
    }

    /// The field on that card.
    pub fn place_field(&self, name: &str, typed: &TextEdit) -> TextInput {
        TextInput::new(typed).label(name).text_style(BODY).height(24.0).width(None)
    }

    /// A line that keeps two things apart.
    pub fn rule(&self) -> El {
        el().w_full().h(1.0).fill(self.line).a11y_hidden()
    }
}

/// Gives a menu groups of items with a line between them. An item that can't be used now isn't there,
/// as in Apple's context menus, and neither is a group without any.
pub fn grouped<G>(menu: Menu, groups: impl IntoIterator<Item = G>) -> Menu
where
    G: IntoIterator<Item = Option<MenuItem>>,
{
    let mut is_first = true;
    groups.into_iter().fold(menu, |menu, group| {
        let mut items = group.into_iter().flatten().peekable();
        if items.peek().is_none() {
            return menu;
        }
        let menu = if std::mem::take(&mut is_first) { menu } else { menu.separator() };
        items.fold(menu, Menu::item)
    })
}

/// Text on one line, cut where the room ends. What is cut can be read in its tooltip.
pub fn line(words: &str, style: TextStyle, color: Color) -> El {
    text(words).font(style).color(color).truncate().shrink().help_when_truncated(words)
}

/// What can't be used now.
pub trait Off {
    /// Dims it, as Rune dims its own, and keeps it from the keys. `disabled` alone only tells VoiceOver.
    fn off(self, is_off: bool) -> Self;
}

impl Off for El {
    fn off(self, is_off: bool) -> El {
        if is_off { self.disabled(true).layer_opacity(OFF) } else { self }
    }
}

/// How strong something is that can't be used now.
const OFF: f32 = 0.5;

/// Why something failed, as it is shown: a sentence, however the reason was written.
pub fn told(why: &str) -> String {
    let end = if why.trim_end().ends_with(['.', '!', '?', '…']) { "" } else { "." };
    format!("{}{end}", sentence(why))
}

/// Words that begin in lower case, as a sentence.
pub fn sentence(words: &str) -> String {
    let mut letters = words.chars();
    let first: String = letters.next().map(|it| it.to_uppercase().collect()).unwrap_or_default();
    format!("{first}{}", letters.as_str())
}

/// Whether what has this sign takes something away, which is red in a menu.
pub fn is_harmful(image: &'static Icon) -> bool {
    std::ptr::eq(image, &icons::DELETE)
}
