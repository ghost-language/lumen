//! Everything that can be done to the font of pixels that is open. It is a part of the list of
//! commands.

use rune::{Icon, Key, KeyEvent, Tx};

use crate::act::{Keys, cmd, cmd_shift, named};
use crate::app::App;
use crate::icons;
use crate::pixel_fonts::{FontEditor, FontTool};

/// Something that can be done to a font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontAct {
    Undo,
    Redo,
    Copy,
    Paste,
    Clear,
    Pencil,
    Line,
    Rectangle,
    Move,
    FlipAcross,
    FlipDown,
    Fit,
    Remove,
    DeleteKerning,
    Export,
}

type Row = (FontAct, &'static str, &'static Icon, Option<Keys>);

/// Every one, in the order they are listed.
pub const ALL: &[Row] = &[
    (FontAct::Undo, "Undo", &icons::UNDO, cmd('z')),
    (FontAct::Redo, "Redo", &icons::REDO, cmd_shift('z')),
    (FontAct::Copy, "Copy", &icons::COPY, cmd('c')),
    (FontAct::Paste, "Paste", &icons::PASTE, cmd('v')),
    (FontAct::Clear, "Clear Pixels", &icons::ERASER, named("Delete")),
    (FontAct::Pencil, "Pencil", &icons::PENCIL, None),
    (FontAct::Line, "Line", &icons::LINE, None),
    (FontAct::Rectangle, "Rectangle", &icons::RECTANGLE, None),
    (FontAct::Move, "Move", &icons::MOVE, None),
    (FontAct::FlipAcross, "Flip Horizontal", &icons::FLIP_ACROSS, None),
    (FontAct::FlipDown, "Flip Vertical", &icons::FLIP_DOWN, None),
    (FontAct::Fit, "Fit Width to Pixels", &icons::FIT_WIDTH, None),
    (FontAct::Remove, "Delete Character", &icons::DELETE, None),
    (FontAct::DeleteKerning, "Delete All Kerning", &icons::DELETE, None),
    (FontAct::Export, "Export as TrueType", &icons::EXPORT, None),
];

impl FontAct {
    fn row(self) -> &'static Row {
        ALL.iter().find(|it| it.0 == self).unwrap_or(&ALL[0])
    }

    pub fn title(self) -> &'static str {
        self.row().1
    }

    pub fn icon(self) -> &'static Icon {
        self.row().2
    }

    pub fn keys(self) -> Option<String> {
        self.row().3.map(Keys::written)
    }

    /// The tool that it takes up.
    pub fn tool(self) -> Option<FontTool> {
        match self {
            FontAct::Pencil => Some(FontTool::Pencil),
            FontAct::Line => Some(FontTool::Line),
            FontAct::Rectangle => Some(FontTool::Rectangle),
            FontAct::Move => Some(FontTool::Move),
            _ => None,
        }
    }

    /// Whether it does anything now.
    pub fn can(self, app: &App) -> bool {
        app.pixel_font().is_some_and(|editor| match self {
            FontAct::Undo => editor.document.can_undo().is_some(),
            FontAct::Redo => editor.document.can_redo().is_some(),
            FontAct::Paste => app.font_art.clip.is_some(),
            FontAct::Clear | FontAct::FlipAcross | FontAct::FlipDown => {
                editor.glyph().is_some_and(|it| !it.is_blank())
            }
            FontAct::Copy | FontAct::Remove => editor.glyph().is_some(),
            FontAct::Fit => editor.can_fit(),
            FontAct::DeleteKerning => !editor.font().kerning.is_empty(),
            _ => true,
        })
    }

    /// Does it, if it can be done now.
    pub fn run(self, app: &mut App, _: &mut Tx) {
        if !self.can(app) {
            return;
        }
        (app.art.note, app.art.said) = (None, None);
        app.change_font(FontEditor::let_go);
        let title = self.title();
        match self {
            FontAct::Copy => {
                app.font_art.clip = app.pixel_font().and_then(|it| it.glyph().cloned());
                return;
            }
            FontAct::Paste => {
                let Some(clip) = app.font_art.clip.clone() else { return };
                return app.change_font(|it| {
                    it.draw(title, |glyph| {
                        // Another font can have more rows, and its own stay.
                        let tall = glyph.rows.len();
                        *glyph = clip;
                        glyph.rows.resize(tall, 0);
                    });
                });
            }
            FontAct::DeleteKerning => return app.delete_kerning(),
            FontAct::Export => return app.export_font(),
            _ => {}
        }
        app.change_font(|it| match self {
            FontAct::Undo => it.document.go(true),
            FontAct::Redo => it.document.go(false),
            FontAct::Clear => it.draw(title, |it| it.rows.fill(0)),
            FontAct::FlipAcross => it.draw(title, |it| *it = it.flipped(false)),
            FontAct::FlipDown => it.draw(title, |it| *it = it.flipped(true)),
            FontAct::Fit => it.fit(),
            FontAct::Remove => {
                let chosen = it.chosen;
                it.edit(title, |font| {
                    font.glyphs.remove(&chosen);
                    font.kerning.retain(|(a, b), _| *a != chosen && *b != chosen);
                });
            }
            _ => it.tool = self.tool().unwrap_or(it.tool),
        });
    }
}

/// The keys while a font is seen. The arrows go through the characters, and move the pixels with
/// Shift. A character that is typed is chosen. Says whether it was one.
pub fn on_key(app: &mut App, event: &KeyEvent, tx: &mut Tx) -> bool {
    let base = tx.key_base();
    if let Some(act) = ALL.iter().find(|it| it.3.is_some_and(|keys| keys.are(event, base))) {
        act.0.run(app, tx);
        return true;
    }
    let Some(editor) = app.pixel_font() else { return false };
    let across = editor.columns.get() as isize;
    let (by, go) = match &event.key {
        Key::Left => ([-1, 0], -1),
        Key::Right => ([1, 0], 1),
        Key::Up => ([0, -1], -across),
        Key::Down => ([0, 1], across),
        Key::Text(typed) => {
            let mut typed = typed.chars();
            let (Some(it), None) = (typed.next(), typed.next()) else { return false };
            if it.is_control() {
                return false;
            }
            app.change_font(|editor| editor.choose(it));
            app.show_chosen(tx);
            return true;
        }
        _ => return false,
    };
    if event.mods.cmd || event.mods.alt {
        return false;
    }
    let is_moving = event.mods.shift && editor.glyph().is_some();
    app.change_font(|it| match is_moving {
        true => it.draw("Move", |glyph| *glyph = glyph.moved(by)),
        false if event.mods.shift => {}
        false => it.go(go),
    });
    app.show_chosen(tx);
    true
}
