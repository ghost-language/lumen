//! Everything that can be done to the particles that are open. It is a part of the list of
//! commands.

use rune::{Icon, Key, KeyEvent, Tx};

use crate::act::{Keys, cmd, cmd_shift, key, named};
use crate::app::App;
use crate::icons;
use crate::particles::ParticleEditor;

/// Something that can be done to particles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleAct {
    Play,
    Restart,
    Burst,
    Undo,
    Redo,
    Delete,
}

type Row = (ParticleAct, &'static str, &'static Icon, Option<Keys>);

/// Every one, in the order they are listed.
pub const ALL: &[Row] = &[
    (ParticleAct::Play, "Play or Pause", &icons::PLAY, named("Space")),
    (ParticleAct::Restart, "Restart", &icons::BACK, key('r')),
    (ParticleAct::Burst, "Emit Burst", &icons::BURST, key('b')),
    (ParticleAct::Undo, "Undo", &icons::UNDO, cmd('z')),
    (ParticleAct::Redo, "Redo", &icons::REDO, cmd_shift('z')),
    (ParticleAct::Delete, "Delete Point", &icons::DELETE, named("Delete")),
];

impl ParticleAct {
    fn row(self) -> &'static Row {
        ALL.iter().find(|it| it.0 == self).unwrap_or(&ALL[0])
    }

    /// What it is called in a list of all: whatever it would do now.
    pub fn title(self) -> &'static str {
        self.row().1
    }

    /// What it would do now.
    pub fn name(self, app: &App) -> &'static str {
        match (self, app.particles()) {
            (ParticleAct::Play, Some(editor)) if editor.is_playing => "Pause",
            (ParticleAct::Play, Some(_)) => "Play",
            _ => self.title(),
        }
    }

    pub fn icon(self) -> &'static Icon {
        self.row().2
    }

    pub fn keys(self) -> Option<String> {
        self.row().3.map(Keys::written)
    }

    /// Whether it does anything now.
    pub fn can(self, app: &App) -> bool {
        app.particles().is_some_and(|editor| match self {
            ParticleAct::Undo => editor.document.can_undo().is_some(),
            ParticleAct::Redo => editor.document.can_redo().is_some(),
            ParticleAct::Delete => editor.can_delete(),
            ParticleAct::Burst => editor.settings().burst > 0,
            ParticleAct::Play | ParticleAct::Restart => true,
        })
    }

    /// Does it, if it can be done now.
    pub fn run(self, app: &mut App, _: &mut Tx) {
        if !self.can(app) {
            return;
        }
        app.change_particles(|it| match self {
            ParticleAct::Play => it.is_playing = !it.is_playing,
            ParticleAct::Restart => it.restart(),
            ParticleAct::Burst => ParticleEditor::burst(it),
            ParticleAct::Undo => it.undo(true),
            ParticleAct::Redo => it.undo(false),
            ParticleAct::Delete => it.delete_point(),
        });
    }
}

/// The keys while particles are seen. Says whether it was one.
pub fn on_key(app: &mut App, event: &KeyEvent, tx: &mut Tx) -> bool {
    // The card of a color is opened from the gradient as well, which doesn't lose the keys then.
    if event.key == Key::Escape && app.particle_art.popup.take().is_some() {
        app.change_particles(ParticleEditor::settle);
        return true;
    }
    let base = tx.key_base();
    let act = ALL.iter().find(|it| it.3.is_some_and(|keys| keys.are(event, base)));
    act.map(|it| it.0.run(app, tx)).is_some()
}
