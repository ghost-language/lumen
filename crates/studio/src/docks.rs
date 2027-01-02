//! The sides of the window, and which panels are seen there. Where each one is belongs to the
//! settings, and is the same for every game.

use rune::{Icon, PointerPress, Tx};
use rune_kit::shell::PaneState;
use studio_core::{Dock, Panel, Panels, Spot};

use crate::app::App;
use crate::files::Content;
use crate::icons;
use crate::tabs::To;
use crate::text::TextEditor;
use crate::theme::SLIDE;
use crate::view::EDGE;

/// The least room a page needs. The right side makes way for it when a window is narrow.
const LEAST_PAGE: f32 = 320.0;

/// Which sides are to be open, the groups in those that are, and since when it is others by
/// themselves.
#[derive(Default)]
pub struct Sides {
    wanted: [bool; 3],
    seen: [Option<Vec<usize>>; 3],
    since: Option<f64>,
}

/// Somebody who is moving a panel, or has its menu open.
#[derive(Default)]
pub struct Moving {
    /// The panel that is held.
    pub held: Option<Panel>,
    /// Where it would go now.
    pub spot: Option<Spot>,
    /// The panel whose menu is open, and where that is.
    pub menu: Option<(Panel, PointerPress)>,
    /// Where the tab or the file would go that is held over a page.
    pub page: Option<To>,
}

/// A group as it is seen now: without the panels that have nothing to show.
pub struct Seen {
    /// Its place among those of the side, and how much of that it has.
    pub at: usize,
    pub share: f32,
    /// The panels, with their places in the group.
    pub panels: Vec<(usize, Panel)>,
    pub shown: Panel,
}

/// What a panel is called.
pub fn name(panel: Panel) -> &'static str {
    match panel {
        Panel::Files => "Resources",
        Panel::Search => "Search",
        Panel::Outline => "Outline",
        Panel::Details => "Details",
        Panel::Colors => "Colors",
        Panel::Game => "Game",
        Panel::Preview => "Preview",
        Panel::Output => "Output",
        Panel::Problems => "Problems",
        Panel::Terminal => "Terminal",
        Panel::Chat => "Chat",
    }
}

/// How it is said that a panel is shown, or hidden.
pub fn said(panel: Panel) -> [&'static str; 2] {
    match panel {
        Panel::Files => ["Show Resources", "Hide Resources"],
        Panel::Search => ["Show Search", "Hide Search"],
        Panel::Outline => ["Show Outline", "Hide Outline"],
        Panel::Details => ["Show Details", "Hide Details"],
        Panel::Colors => ["Show Colors", "Hide Colors"],
        Panel::Game => ["Show Game Variables", "Hide Game Variables"],
        Panel::Preview => ["Show Preview", "Hide Preview"],
        Panel::Output => ["Show Output", "Hide Output"],
        Panel::Problems => ["Show Problems", "Hide Problems"],
        Panel::Terminal => ["Show Terminal", "Hide Terminal"],
        Panel::Chat => ["Show Chat", "Hide Chat"],
    }
}

/// How it is said that a panel gets a window of its own.
pub fn taken_out(panel: Panel) -> &'static str {
    match panel {
        Panel::Files => "Move Resources into New Window",
        Panel::Search => "Move Search into New Window",
        Panel::Outline => "Move Outline into New Window",
        Panel::Details => "Move Details into New Window",
        Panel::Colors => "Move Colors into New Window",
        Panel::Game => "Move Game Variables into New Window",
        Panel::Preview => "Move Preview into New Window",
        Panel::Output => "Move Output into New Window",
        Panel::Problems => "Move Problems into New Window",
        Panel::Terminal => "Move Terminal into New Window",
        Panel::Chat => "Move Chat into New Window",
    }
}

pub fn icon_of(panel: Panel) -> &'static Icon {
    match panel {
        Panel::Files => &icons::FOLDER,
        Panel::Search => &icons::SEARCH,
        Panel::Outline => &icons::LIST_TREE,
        Panel::Details => &icons::INFO,
        Panel::Colors => &icons::COLORS,
        Panel::Game => &icons::GAME,
        Panel::Preview => &icons::EYE,
        Panel::Output => &icons::OUTPUT,
        Panel::Problems => &icons::PROBLEM,
        Panel::Terminal => &icons::TERMINAL,
        Panel::Chat => &icons::CHAT,
    }
}

impl App {
    /// Whether a panel has something to show. One that hasn't makes way for the others.
    pub fn has(&self, panel: Panel) -> bool {
        let content = self.opened().map(|it| &it.content);
        match panel {
            Panel::Files => true,
            Panel::Search => self.searching.is_open || self.home(panel).is_some(),
            Panel::Outline => {
                let is_told = |it: &TextEditor| it.is_ghost() || it.has_page();
                self.reading().is_some()
                    || matches!(content, Some(Content::Text(editor)) if is_told(editor))
                    // Its other layers are beside it already.
                    || self.map().is_some_and(|it| it.map().layers.iter().any(|it| !it.objects().is_empty()))
            }
            Panel::Details => content.is_some_and(|it| {
                !matches!(
                    it,
                    Content::Doc(_)
                        | Content::New
                        | Content::Game
                        | Content::Changes
                        | Content::Pack(_)
                )
            }),
            Panel::Colors => matches!(content, Some(Content::Picture { .. })),
            Panel::Game => self.live.is_some(),
            Panel::Preview => match content {
                Some(Content::Sprite(_) | Content::Map(_) | Content::Tiles(_)) => true,
                Some(Content::Text(editor)) if editor.has_page() => {
                    self.tabs.shown().is_some_and(|it| !it.is_page())
                }
                Some(Content::Text(_)) => !self.named().is_empty(),
                _ => false,
            },
            Panel::Output | Panel::Problems | Panel::Terminal => self.project.is_some(),
            Panel::Chat => self.project.is_some() && self.chatting.is_there(),
        }
    }

    pub fn panels(&self) -> &Panels {
        &self.settings.panels
    }

    /// The groups of a side that have something to show.
    pub fn side(&self, dock: Dock) -> Vec<Seen> {
        let groups = self.panels().groups(dock).iter().enumerate();
        let seen = groups.filter_map(|(at, group)| {
            let panels = group.panels.iter().copied().enumerate();
            let panels: Vec<_> = panels.filter(|it| self.is_docked(it.1)).collect();
            let shown = panels.iter().map(|it| it.1).find(|it| *it == group.shown);
            let shown = shown.or(panels.first().map(|it| it.1))?;
            Some(Seen { at, share: group.share, panels, shown })
        });
        seen.collect()
    }

    fn is_empty(&self, dock: Dock) -> bool {
        let mut panels = self.panels().groups(dock).iter().flat_map(|it| &it.panels);
        !panels.any(|it| self.is_docked(*it))
    }

    /// Whether a panel is among those beside the page, with something to show.
    fn is_docked(&self, panel: Panel) -> bool {
        self.has(panel) && self.home(panel).is_none()
    }

    /// The left side as it is seen, which is closed if it has nothing.
    pub fn left(&self) -> PaneState {
        let mut left = self.sidebar;
        left.set_open(left.is_open() && !self.is_empty(Dock::Left));
        left
    }

    /// The right side as it is seen: closed as well if there is no room for it.
    pub fn right(&self) -> PaneState {
        let mut right = self.panel;
        let left = self.left();
        let beside = if left.is_open() { left.width() } else { 0.0 };
        let has_room = self.width.get() - beside - right.width() >= LEAST_PAGE;
        right.set_open(right.is_open() && has_room && !self.is_empty(Dock::Right));
        right
    }

    pub fn is_open(&self, dock: Dock) -> bool {
        match dock {
            Dock::Left => self.left().is_open(),
            Dock::Right => self.right().is_open(),
            Dock::Bottom => self.is_output_open && !self.is_empty(dock),
        }
    }

    /// Whether a side has something to show once it is open.
    pub fn can_open(&self, dock: Dock) -> bool {
        !self.is_empty(dock)
    }

    /// Opens a side or closes it. The left one makes way if there isn't room for both.
    pub fn set_open(&mut self, dock: Dock, is_open: bool) {
        match dock {
            Dock::Left => self.sidebar.set_open(is_open),
            Dock::Right => {
                self.panel.set_open(is_open);
                if is_open && self.can_open(dock) && !self.is_open(dock) {
                    self.sidebar.set_open(false);
                }
            }
            Dock::Bottom => self.is_output_open = is_open,
        }
    }

    pub fn toggle(&mut self, dock: Dock, tx: &mut Tx) {
        tx.motion(SLIDE);
        self.set_open(dock, !self.is_open(dock));
        // Whoever closes the output doesn't want it to open by itself.
        if dock == Dock::Bottom && self.panels().find(Panel::Output).is_some_and(|it| it.0 == dock)
        {
            self.wants_output = self.is_output_open;
        }
    }

    /// Whether the sides are others than they were when the window was drawn last, without
    /// anybody having opened or closed one: a file came to be seen that has other panels. That is
    /// no movement to follow, so it is done at once.
    pub fn sides_change_by_themselves(&self) -> bool {
        let wanted = [self.sidebar.is_open(), self.panel.is_open(), self.is_output_open];
        let seen = [Dock::Left, Dock::Right, Dock::Bottom].map(|dock| {
            let groups = self.side(dock).iter().map(|it| it.at).collect();
            self.is_open(dock).then_some(groups)
        });
        let mut sides = self.sides.borrow_mut();
        if sides.wanted != wanted {
            sides.since = None;
        } else if sides.seen != seen {
            sides.since = Some(self.time);
        }
        (sides.wanted, sides.seen) = (wanted, seen);
        // One change can be drawn more than once, until everything knows how large it is.
        sides.since.is_some_and(|it| self.time - it < 0.1)
    }

    /// How wide the page is.
    pub fn page_width(&self) -> f32 {
        let here = self.tabs.here();
        let part = self.tabs.pages().places().into_iter().find(|it| it.0 == here);
        let part = part.map_or(1.0, |(_, [_, _, wide, _])| wide);
        // Each side that is not the window's has half of what is between two.
        let between = if part < 1.0 { EDGE / 2.0 } else { 0.0 };
        self.desk_width() * part - between
    }

    /// How wide everything between the sides is.
    pub fn desk_width(&self) -> f32 {
        let side = |pane: PaneState| if pane.is_open() { pane.width() } else { EDGE };
        self.width.get() - side(self.left()) - side(self.right())
    }

    /// How wide a panel is.
    pub fn panel_width(&self, panel: Panel) -> f32 {
        match self.panels().find(panel) {
            _ if self.home(panel).is_some() => self.apart_width.get()[panel as usize],
            Some((Dock::Left, ..)) => self.sidebar.width(),
            Some((Dock::Bottom, at, _)) => {
                let side = self.side(Dock::Bottom);
                let all: f32 = side.iter().map(|it| it.share).sum();
                let own = side.iter().find(|it| it.at == at).map_or(all, |it| it.share);
                self.desk_width() * own / all.max(0.1)
            }
            _ => self.panel.width(),
        }
    }

    /// Whether somebody sees a panel now.
    pub fn is_in_sight(&self, panel: Panel) -> bool {
        if self.home(panel).is_some() {
            return true;
        }
        self.panels().find(panel).is_some_and(|(dock, at, _)| {
            self.is_open(dock) && self.side(dock).iter().any(|it| it.at == at && it.shown == panel)
        })
    }

    /// Has a panel be the one that is seen in its group, if its side is open.
    pub fn turn_panel_to(&mut self, panel: Panel) {
        self.settings.panels.turn_to(panel);
    }

    /// Shows a panel, wherever it is.
    pub fn reveal(&mut self, panel: Panel) {
        self.turn_panel_to(panel);
        if self.home(panel).is_some() {
            return;
        }
        if let Some((dock, ..)) = self.panels().find(panel) {
            self.set_open(dock, true);
        }
    }

    /// Shows a panel, or hides its side if it is seen already and alone there.
    pub fn show_or_hide(&mut self, panel: Panel) {
        let is_in_sight = self.is_in_sight(panel);
        if panel == Panel::Search {
            self.searching.is_open = !is_in_sight;
        }
        if panel == Panel::Chat && !is_in_sight {
            self.make_room_for_chat();
        }
        if is_in_sight && panel != Panel::Search {
            self.settings.panels.hide(panel);
        } else if !is_in_sight {
            self.reveal(panel);
        }
        self.keep_settings();
    }

    /// Closes a panel with the button on its tab. The last one of a side stays there and the side is
    /// closed instead, or nothing could open that side again.
    pub fn close_panel(&mut self, panel: Panel, tx: &mut Tx) {
        if panel == Panel::Search {
            return self.end_searching(tx);
        }
        let alone_on = self.panels().find(panel).map(|it| it.0).filter(|dock| {
            let mut all = self.panels().groups(*dock).iter().flat_map(|it| &it.panels);
            // The search is there only while somebody searches.
            let is_other = |it: Panel| {
                it != panel
                    && self.home(it).is_none()
                    && (it != Panel::Search || self.searching.is_open)
            };
            !all.any(|it| is_other(*it))
        });
        match alone_on {
            Some(dock) if self.is_open(dock) => self.toggle(dock, tx),
            _ => self.settings.panels.hide(panel),
        }
        self.keep_settings();
    }

    /// Has a panel out of the way without taking its tab away: its side is closed.
    pub fn leave_panel(&mut self, panel: Panel, tx: &mut Tx) {
        if let Some((dock, ..)) = self.panels().find(panel).filter(|it| self.is_open(it.0)) {
            self.toggle(dock, tx);
        }
        self.keep_settings();
    }

    /// Puts a panel somewhere else, and shows it there.
    pub fn move_panel(&mut self, panel: Panel, spot: Spot) {
        self.settings.panels.put(panel, spot);
        self.reveal(panel);
        self.keep_settings();
    }

    /// Puts every panel where it was at first.
    pub fn reset_panels(&mut self) {
        self.settings.panels = Panels::default();
        self.sidebar.set_open(true);
        self.set_open(Dock::Right, true);
        self.keep_settings();
    }

    /// Turns to the game that has begun, and remembers what was seen there before.
    pub fn turn_to_game(&mut self) {
        let Some((dock, group, _)) = self.panels().find(Panel::Game) else { return };
        let was = self.panels().groups(dock)[group].shown;
        if was != Panel::Game {
            self.before_game = Some(was);
        }
        self.turn_panel_to(Panel::Game);
    }

    /// Goes back to what was seen before the game began, unless somebody has moved on.
    pub fn turn_from_game(&mut self) {
        let Some(was) = self.before_game.take() else { return };
        let place = |it| self.panels().find(it).map(|(dock, group, _)| (dock, group));
        if place(was) == place(Panel::Game)
            && let Some((dock, group)) = place(was)
            && self.panels().groups(dock)[group].shown == Panel::Game
        {
            self.turn_panel_to(was);
        }
    }
}
