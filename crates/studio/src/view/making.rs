//! What asks for the name of a new file, and with what it begins.

use rune::{El, Icon, Key, KeyEvent, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, TextInput};

use crate::app::App;
use crate::parts::{line, told};
use crate::theme::*;
use crate::view::keys::roams;

/// A dialog that makes a file.
pub struct Making<'a> {
    pub key: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    pub image: &'static Icon,
    pub colors: Solid,
    /// A name that it could have, and how the file ends.
    pub example: &'static str,
    pub ending: &'static str,
    pub folder: &'a str,
    /// What it can begin with, in rows.
    pub choices: Vec<Vec<El>>,
    pub why: fn(&App) -> Option<String>,
    pub make: fn(&mut App, &mut Tx),
}

/// One of the things that a file can begin with.
pub fn choice(
    look: &Look,
    name: &'static str,
    is_it: bool,
    act: impl Fn(&mut App) + 'static,
) -> El {
    let chip = row()
        .key(name)
        .role("radio")
        .focusable(true)
        .label(name)
        .checked(is_it)
        .h(26.0)
        .px(11.0)
        .items_center()
        .radius(13.0)
        .border(1.0, if is_it { look.blue.ink } else { look.line })
        .child(text(name).font(SMALL).color(if is_it { look.ink } else { look.soft }))
        .on_press(act);
    if is_it { chip.fill(look.blue.back) } else { chip.hover(look.hover) }
}

impl Making<'_> {
    pub fn build(self, app: &App, look: &Look, layer: &mut Vec<El>) {
        let Making { example, ending, why, make, .. } = self;
        let input = TextInput::new(&app.typed)
            .label("Name")
            .placeholder(example)
            .invalid(app.no_game.is_some())
            .width(None)
            .on_edit(|app: &mut App| &mut app.typed)
            .on_change(move |app: &mut App, _| {
                let is_typed = !app.typed.text.trim().is_empty();
                app.no_game = why(app).filter(|_| is_typed);
            })
            .on_key_preview(move |app: &mut App, key: &KeyEvent, tx: &mut Tx| {
                let is_enter = key.key == Key::Enter;
                if is_enter {
                    make(app, tx);
                }
                is_enter
            })
            .build(&look.kit)
            .key("typed");
        let entry = |name: &str| {
            row()
                .w_full()
                .min_h(48.0)
                .px(14.0)
                .gap(12.0)
                .items_center()
                .child(row().w(72.0).child(text(name).font(BODY).color(look.ink)))
        };
        let folder = if self.folder.is_empty() { "Game folder" } else { self.folder };
        let rows = self.choices.into_iter().map(|those| row().gap(6.0).children(those));
        let fields = [
            entry("Name").child(el().grow(1.0).w(0.0).child(input)),
            entry("Location").child(row().grow(1.0).w(0.0).child(line(folder, BODY, look.muted))),
            entry("Template").py(11.0).items_start().child(
                roams(col().key("choices"))
                    .role("radiogroup")
                    .label("Template")
                    .grow(1.0)
                    .w(0.0)
                    .gap(6.0)
                    .children(rows),
            ),
        ];
        let (words, color) = match &app.no_game {
            Some(why) => (told(why), look.red.ink),
            None => {
                let name = app.typed.text.trim();
                let name = if name.is_empty() { example } else { name };
                (format!("{name}.{ending}"), look.muted)
            }
        };
        let mut said = line(&words, SMALL, color).key("no-game");
        if app.no_game.is_some() {
            said = said.role("alert");
        }
        let foot = row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(row().grow(1.0).w(0.0).child(said))
            .child(
                Button::new("Cancel")
                    .variant(ButtonVariant::Neutral)
                    .on_press(|app: &mut App, tx: &mut Tx| app.show_over(None, tx))
                    .build(&look.kit)
                    .key("Cancel"),
            )
            .child(
                Button::new("Create")
                    .variant(ButtonVariant::Contrast)
                    .on_press(make)
                    .build(&look.kit)
                    .key("Create")
                    .default_button(),
            );
        Dialog::new(self.key, self.title)
            .open(true)
            .header(false)
            .fit()
            .width(480.0)
            .on_close_tx(|app: &mut App, tx| app.show_over(None, tx))
            .child(
                look.asking(
                    col()
                        .w_full()
                        .gap(20.0)
                        .child(look.hero(self.image, self.colors, self.title, self.about))
                        .child(look.group(fields)),
                    foot,
                ),
            )
            .build(&look.kit, layer);
    }
}
