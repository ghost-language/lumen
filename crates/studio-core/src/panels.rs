//! Where the panels are: which side of the window each is on, which are under each other there,
//! and which share a place as tabs.

/// Something that is shown beside the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Panel {
    /// The files of the game.
    Files,
    /// What was found in all of them.
    Search,
    /// What is in the file that is open: its functions, or its headings.
    Outline,
    /// What is known of it.
    Details,
    /// The colours of a picture.
    Colors,
    /// The game that runs, and its values.
    Game,
    /// What is worked on, as it is going to be seen.
    Preview,
    /// What the game prints.
    Output,
    /// What is wrong in the programs.
    Problems,
    /// A shell in the folder of the game.
    Terminal,
    /// The chat with a language model.
    Chat,
}

impl Panel {
    /// Every one, in the order they are listed.
    pub const ALL: [Panel; 11] = [
        Panel::Files,
        Panel::Search,
        Panel::Outline,
        Panel::Details,
        Panel::Colors,
        Panel::Game,
        Panel::Preview,
        Panel::Output,
        Panel::Problems,
        Panel::Terminal,
        Panel::Chat,
    ];

    /// What it is called in the settings.
    pub fn word(self) -> &'static str {
        match self {
            Panel::Files => "files",
            Panel::Search => "search",
            Panel::Outline => "outline",
            Panel::Details => "details",
            Panel::Colors => "colors",
            Panel::Game => "game",
            Panel::Preview => "preview",
            Panel::Output => "output",
            Panel::Problems => "problems",
            Panel::Terminal => "terminal",
            Panel::Chat => "chat",
        }
    }

    /// The one with that word.
    pub fn of(word: &str) -> Option<Panel> {
        Panel::ALL.into_iter().find(|it| it.word() == word)
    }
}

/// A side of the window that has panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dock {
    /// Its groups are under each other, as on the right.
    Left,
    /// The other side of the page.
    Right,
    /// Under the page. Its groups are beside each other.
    Bottom,
}

impl Dock {
    /// Every one.
    pub const ALL: [Dock; 3] = [Dock::Left, Dock::Right, Dock::Bottom];
}

/// Panels that share a place. One of them is seen, and the others are tabs beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// The panels, in the order of their tabs.
    pub panels: Vec<Panel>,
    /// The one that is seen, if it has something to show.
    pub shown: Panel,
    /// How much of the side it has, compared to the others there.
    pub share: f32,
}

/// Where a panel can go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// Into a group, before the tab with that number.
    Tab {
        /// The side.
        dock: Dock,
        /// The group, by its place on that side.
        group: usize,
        /// The number of the tab that comes after it.
        at: usize,
    },
    /// Into a group of its own, before the one with that number.
    Own {
        /// The side.
        dock: Dock,
        /// The number of the group that comes after it.
        at: usize,
    },
}

/// How much of a side a group can have, next to others.
const SHARES: [f32; 2] = [0.1, 10.0];

/// Where all the panels are.
#[derive(Clone, Debug, PartialEq)]
pub struct Panels {
    docks: [Vec<Group>; 3],
    /// The ones that are in windows of their own. They keep their places here, for later.
    apart: Vec<Panel>,
}

impl Default for Panels {
    fn default() -> Panels {
        let group =
            |panels: &[Panel], share| Group { panels: panels.to_vec(), shown: panels[0], share };
        let right = [Panel::Outline, Panel::Details, Panel::Colors, Panel::Game, Panel::Chat];
        Panels {
            docks: [
                vec![group(&[Panel::Files, Panel::Search], 1.0)],
                vec![group(&right, 1.4), group(&[Panel::Preview], 1.0)],
                vec![group(&[Panel::Output, Panel::Problems, Panel::Terminal], 1.0)],
            ],
            apart: Vec::new(),
        }
    }
}

impl Panels {
    /// The groups on a side.
    pub fn groups(&self, dock: Dock) -> &[Group] {
        &self.docks[dock as usize]
    }

    /// The side a panel is on, its group there and its number in that. A hidden one has none.
    pub fn find(&self, panel: Panel) -> Option<(Dock, usize, usize)> {
        Dock::ALL.into_iter().find_map(|dock| {
            let groups = self.groups(dock).iter().enumerate();
            let mut found = groups.filter_map(|(at, group)| {
                Some((dock, at, group.panels.iter().position(|it| *it == panel)?))
            });
            found.next()
        })
    }

    /// Has a panel be the one that is seen of its group. One that is hidden comes back.
    pub fn turn_to(&mut self, panel: Panel) {
        self.show(panel);
        if let Some((dock, group, _)) = self.find(panel) {
            self.docks[dock as usize][group].shown = panel;
        }
    }

    /// The panels that have windows of their own.
    pub fn apart(&self) -> &[Panel] {
        &self.apart
    }

    /// Whether a panel has a window of its own.
    pub fn is_apart(&self, panel: Panel) -> bool {
        self.apart.contains(&panel)
    }

    /// Gives a panel a window of its own.
    pub fn part(&mut self, panel: Panel) {
        self.show(panel);
        if !self.is_apart(panel) {
            self.apart.push(panel);
        }
    }

    /// Puts a panel back to where it was before it had a window.
    pub fn join(&mut self, panel: Panel) {
        self.apart.retain(|it| *it != panel);
    }

    /// Puts a panel somewhere else, where it is seen at once. What is left empty goes away.
    pub fn put(&mut self, panel: Panel, spot: Spot) {
        self.join(panel);
        let mut was = self.find(panel);
        match spot {
            Spot::Tab { dock, group, at } => {
                let Some(it) = self.docks[dock as usize].get_mut(group) else { return };
                let at = at.min(it.panels.len());
                it.panels.insert(at, panel);
                it.shown = panel;
                if let Some((.., own)) = was.as_mut().filter(|it| (it.0, it.1) == (dock, group)) {
                    *own += usize::from(at <= *own);
                }
            }
            Spot::Own { dock, at } => {
                let groups = &mut self.docks[dock as usize];
                let at = at.min(groups.len());
                let count = groups.len().max(1) as f32;
                let share = groups.iter().map(|it| it.share).sum::<f32>() / count;
                let share = if groups.is_empty() { 1.0 } else { share };
                groups.insert(at, Group { panels: vec![panel], shown: panel, share });
                if let Some((_, own, _)) = was.as_mut().filter(|it| it.0 == dock) {
                    *own += usize::from(at <= *own);
                }
            }
        }
        if let Some(was) = was {
            self.take(was);
        }
    }

    /// Whether a panel would be somewhere else than it is.
    pub fn moves(&self, panel: Panel, spot: Spot) -> bool {
        if self.is_apart(panel) {
            return true;
        }
        let mut after = self.clone();
        after.put(panel, spot);
        let same = |(one, other): (&Vec<Group>, &Vec<Group>)| {
            one.iter().map(|it| &it.panels).eq(other.iter().map(|it| &it.panels))
        };
        !self.docks.iter().zip(&after.docks).all(same)
    }

    /// Takes a panel away from where it is.
    fn take(&mut self, (dock, group, at): (Dock, usize, usize)) {
        let groups = &mut self.docks[dock as usize];
        let it = &mut groups[group];
        let gone = it.panels.remove(at);
        if it.panels.is_empty() {
            groups.remove(group);
        } else if it.shown == gone && !it.panels.contains(&gone) {
            it.shown = it.panels[at.min(it.panels.len() - 1)];
        }
    }

    /// Hides a panel, wherever it is.
    pub fn hide(&mut self, panel: Panel) {
        self.join(panel);
        if let Some(place) = self.find(panel) {
            self.take(place);
        }
    }

    /// Brings back a panel that is hidden, to those it is with at first if they are together.
    pub fn show(&mut self, panel: Panel) {
        if self.find(panel).is_some() {
            return;
        }
        let first = Panels::default();
        let Some((dock, group, at)) = first.find(panel) else { return };
        // After the nearest that is before it at first, or else before the nearest after it.
        let (before, after) = first.groups(dock)[group].panels.split_at(at);
        let before = before.iter().rev().filter_map(|it| self.find(*it)).map(|it| (it, 1));
        let after = after.iter().filter_map(|it| self.find(*it)).map(|it| (it, 0));
        let spot = match before.chain(after).next() {
            Some(((dock, group, at), by)) => Spot::Tab { dock, group, at: at + by },
            None => Spot::Own { dock, at: if dock == Dock::Left { 0 } else { usize::MAX } },
        };
        let was = match spot {
            Spot::Tab { dock, group, .. } => Some(self.groups(dock)[group].shown),
            Spot::Own { .. } => None,
        };
        self.put(panel, spot);
        // It is there again, and in nobody's way.
        if let Some(was) = was {
            self.turn_to(was);
        }
    }

    /// Says how much of a side two groups have, by their numbers there.
    pub fn share(&mut self, dock: Dock, shares: [(usize, f32); 2]) {
        for (group, share) in shares {
            if let Some(it) = self.docks[dock as usize].get_mut(group) {
                it.share = share.clamp(SHARES[0], SHARES[1]);
            }
        }
    }

    /// What is written for a side: its groups, each with its panels and how much it has. The one
    /// that is seen is told by a star.
    pub(crate) fn text(&self, dock: Dock) -> String {
        let group = |it: &Group| {
            let star = |panel: &Panel| if *panel == it.shown { "*" } else { "" };
            let panels = it.panels.iter().map(|panel| format!("{}{}", panel.word(), star(panel)));
            format!("{} {}", panels.collect::<Vec<_>>().join(" "), it.share)
        };
        self.groups(dock).iter().map(group).collect::<Vec<_>>().join(", ")
    }

    /// Reads what was written for the sides. A panel that isn't there was hidden, or is one that
    /// the editor hadn't got yet, which comes to its own place.
    pub(crate) fn parse(texts: [&str; 3], hidden: &str) -> Panels {
        let mut panels = Panels { docks: Default::default(), apart: Vec::new() };
        for (dock, text) in Dock::ALL.into_iter().zip(texts) {
            for text in text.split(',') {
                let mut group = Group { panels: Vec::new(), shown: Panel::Files, share: 1.0 };
                let mut shown = None;
                for word in text.split_whitespace() {
                    if let Ok(share) = word.parse::<f32>() {
                        let is_good = share.is_finite();
                        group.share = if is_good { share.clamp(SHARES[0], SHARES[1]) } else { 1.0 };
                        continue;
                    }
                    let name = word.trim_end_matches('*');
                    let Some(panel) = Panel::of(name) else { continue };
                    if panels.find(panel).is_some() || group.panels.contains(&panel) {
                        continue;
                    }
                    group.panels.push(panel);
                    if name != word {
                        shown = Some(panel);
                    }
                }
                if let Some(first) = group.panels.first() {
                    group.shown = shown.unwrap_or(*first);
                    panels.docks[dock as usize].push(group);
                }
            }
        }
        let hidden: Vec<Panel> = hidden.split_whitespace().filter_map(Panel::of).collect();
        for panel in Panel::ALL.into_iter().filter(|it| !hidden.contains(it)) {
            panels.show(panel);
        }
        panels
    }

    /// The panels that have windows, as they are written.
    pub(crate) fn windows(&self) -> String {
        self.apart.iter().map(|it| it.word()).collect::<Vec<_>>().join(" ")
    }

    /// The panels that are hidden, as they are written.
    pub(crate) fn hidden(&self) -> String {
        let hidden = Panel::ALL.into_iter().filter(|it| self.find(*it).is_none());
        hidden.map(Panel::word).collect::<Vec<_>>().join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sides as they are written, without how much each group has.
    fn sides(panels: &Panels) -> String {
        let text = Dock::ALL.map(|it| panels.text(it)).join(" | ");
        let words = text.split(' ').filter(|it| it.trim_end_matches(',').parse::<f32>().is_err());
        words.collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_panel_goes_into_another_group_or_gets_one_of_its_own() {
        let mut panels = Panels::default();
        let first = "files* search | outline* details colors game chat preview* | output* problems terminal";
        assert_eq!(sides(&panels), first);
        panels.put(Panel::Files, Spot::Tab { dock: Dock::Right, group: 0, at: 1 });
        assert_eq!(
            sides(&panels),
            "search* | outline files* details colors game chat preview* | output* problems terminal"
        );
        panels.put(Panel::Files, Spot::Own { dock: Dock::Left, at: 0 });
        panels.put(Panel::Preview, Spot::Own { dock: Dock::Left, at: 9 });
        assert_eq!(
            sides(&panels),
            "files* search* preview* | outline details* colors game chat | output* problems terminal"
        );
        // Beside the output, which is then seen with it.
        panels.put(Panel::Problems, Spot::Own { dock: Dock::Bottom, at: 0 });
        assert!(sides(&panels).ends_with("| problems* output* terminal"));
    }

    #[test]
    fn a_panel_can_move_within_its_group_and_its_side() {
        let mut panels = Panels::default();
        let tab = |at| Spot::Tab { dock: Dock::Right, group: 0, at };
        panels.put(Panel::Outline, tab(2));
        assert!(sides(&panels).contains("| details outline* colors game"));
        panels.put(Panel::Game, tab(0));
        assert!(sides(&panels).contains("| game* details outline colors"));
        // Where it is already.
        for at in [0, 1] {
            let before = panels.clone();
            panels.put(Panel::Game, tab(at));
            assert_eq!(panels, before);
            assert!(!panels.moves(Panel::Game, tab(at)));
        }
        assert!(panels.moves(Panel::Game, tab(2)));
        for (at, moves) in [(0, true), (1, false), (2, false)] {
            assert_eq!(panels.moves(Panel::Preview, Spot::Own { dock: Dock::Right, at }), moves);
        }
        panels.put(Panel::Preview, Spot::Own { dock: Dock::Right, at: 0 });
        assert!(sides(&panels).contains("| preview* game* details outline colors"));
        panels.put(Panel::Preview, Spot::Own { dock: Dock::Right, at: 2 });
        assert!(sides(&panels).contains("| game* details outline colors chat preview*"));
    }

    #[test]
    fn a_hidden_panel_comes_back_to_the_ones_it_was_with() {
        let mut panels = Panels::default();
        panels.hide(Panel::Colors);
        panels.hide(Panel::Preview);
        assert_eq!(
            sides(&panels),
            "files* search | outline* details game chat | output* problems terminal"
        );
        assert_eq!(panels.hidden(), "colors preview");
        panels.show(Panel::Colors);
        assert!(sides(&panels).contains("| outline* details colors game chat |"));
        panels.turn_to(Panel::Preview);
        assert!(sides(&panels).contains("chat preview* |"));
        assert_eq!(panels.hidden(), "");
    }

    #[test]
    fn a_panel_with_a_window_keeps_its_place() {
        let mut panels = Panels::default();
        let first = panels.clone();
        panels.part(Panel::Output);
        panels.part(Panel::Output);
        assert_eq!(panels.windows(), "output");
        assert_eq!(panels.groups(Dock::Bottom), first.groups(Dock::Bottom));
        // Its own place is another one while it has a window.
        assert!(panels.moves(Panel::Output, Spot::Tab { dock: Dock::Bottom, group: 0, at: 0 }));
        panels.join(Panel::Output);
        assert_eq!(panels, first);
        // One that is hidden, or moved, has no window any more.
        for end in [
            |it: &mut Panels| it.hide(Panel::Chat),
            |it: &mut Panels| {
                it.put(Panel::Chat, Spot::Own { dock: Dock::Left, at: 0 });
            },
        ] {
            panels.part(Panel::Chat);
            assert!(panels.is_apart(Panel::Chat) && panels.find(Panel::Chat).is_some());
            end(&mut panels);
            assert!(!panels.is_apart(Panel::Chat));
        }
    }

    #[test]
    fn are_read_as_they_were_written_and_nothing_is_lost() {
        let mut panels = Panels::default();
        panels.put(Panel::Files, Spot::Tab { dock: Dock::Right, group: 1, at: 0 });
        panels.share(Dock::Right, [(0, 0.7), (1, 99.0)]);
        panels.hide(Panel::Problems);
        let read = |it: &Panels| {
            let texts = Dock::ALL.map(|dock| it.text(dock));
            Panels::parse(texts.each_ref().map(|it| &**it), &it.hidden())
        };
        assert_eq!(read(&panels), panels);
        assert_eq!(panels.groups(Dock::Right)[1].share, SHARES[1]);
        // One that is there twice, one that nobody knows, and all the others.
        let read = Panels::parse(["game moon* game NaN", "preview*,, game", ""], "colors");
        assert_eq!(
            sides(&read),
            "files* search outline details game* chat | preview* | output* problems terminal"
        );
    }
}
