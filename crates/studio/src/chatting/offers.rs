//! What is offered for a word in a message: files after `#`, and commands after `/`.

use rune::{Key, KeyEvent, TextEdit, Tx};
use studio_core::code::fit;

use super::context::Attached;
use crate::app::App;

/// How many files are offered.
const MOST: usize = 7;

/// Something for the word that is typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Offer {
    File(String),
    Selection,
    Problems,
    Clear,
    Compact,
}

impl Offer {
    /// How it is written.
    pub fn name(&self) -> &str {
        match self {
            Offer::File(path) => path.rsplit('/').next().unwrap_or(path),
            Offer::Selection => "#selection",
            Offer::Problems => "#problems",
            Offer::Clear => "/clear",
            Offer::Compact => "/compact",
        }
    }

    /// What it does.
    pub fn about(&self) -> &str {
        match self {
            Offer::File(path) => path.rsplit_once('/').map_or("", |it| it.0),
            Offer::Selection => "The selected code",
            Offer::Problems => "All problems in the game",
            Offer::Clear => "Start a new chat",
            Offer::Compact => "Summarize the conversation to free up space",
        }
    }
}

/// The word before the caret that begins with one of the signs, and where it begins.
fn word(edit: &TextEdit) -> Option<(usize, &str)> {
    let (from, to) = edit.range();
    let before = edit.text.get(..to).filter(|_| from == to)?;
    let start = before
        .rfind(char::is_whitespace)
        .map_or(0, |it| it + before[it..].chars().next().map_or(1, char::len_utf8));
    let word = &before[start..];
    let is_one = word.starts_with('#') || (word.starts_with('/') && start == 0);
    is_one.then_some((start, word))
}

impl App {
    /// What is offered now, the best first.
    pub fn offers(&self) -> Vec<Offer> {
        let Some((start, word)) = word(&self.chatting.typed) else { return Vec::new() };
        if self.chatting.refused == Some(start) {
            return Vec::new();
        }
        if word.starts_with('/') {
            let all = [Offer::Clear, Offer::Compact];
            return all.into_iter().filter(|it| it.name().starts_with(word)).collect();
        }
        let sought = &word[1..];
        let mut own = Vec::new();
        if "selection".starts_with(sought) && self.selected_lines().is_some() {
            own.push(Offer::Selection);
        }
        if "problems".starts_with(sought) && !self.problems.is_empty() {
            own.push(Offer::Problems);
        }
        let files = self.project.iter().flat_map(|it| &it.files);
        let mut files: Vec<_> = files
            .filter_map(|it| {
                let how = if sought.is_empty() { 0 } else { fit(sought, it.name())?.0 };
                Some((how, std::cmp::Reverse(it.changed), &it.path))
            })
            .collect();
        files.sort_by(|one, other| (one.0, &one.1).cmp(&(other.0, &other.1)));
        own.extend(files.into_iter().take(MOST).map(|it| Offer::File(it.2.clone())));
        own
    }

    /// Takes something that was offered.
    pub fn take_offer(&mut self, offer: &Offer, tx: &mut Tx) {
        let Some((start, typed)) = word(&self.chatting.typed) else { return };
        let end = start + typed.len();
        self.chatting.offered = 0;
        match offer {
            Offer::Clear | Offer::Compact => {
                self.chatting.typed = TextEdit::new(offer.name());
                return self.send_chat(tx);
            }
            Offer::File(path) => {
                let folder = self.project.as_ref().map(|it| it.folder.clone()).unwrap_or_default();
                self.attach_files(&[folder.join(path)]);
            }
            Offer::Selection => {
                let lines = self.selected_lines().zip(self.open_for_chat());
                if let Some(((from, to, text), open)) = lines {
                    self.attach(Attached::Lines { path: open.path, from, to, text });
                }
            }
            Offer::Problems => self.attach(Attached::Problems),
        }
        // The word stays, so that the sentence can still be read.
        let name = offer.name();
        let name = if name.starts_with('#') { name.to_owned() } else { format!("#{name}") };
        let edit = &mut self.chatting.typed;
        let text = format!("{}{name} {}", &edit.text[..start], edit.text[end..].trim_start());
        let caret = start + name.len() + 1;
        *edit = TextEdit::new(text);
        edit.set_selection(caret, caret);
        self.write_to_chat(tx);
    }

    /// The keys of the field where a message is typed, which go to what is offered first.
    pub fn on_chat_key(&mut self, key: &KeyEvent, tx: &mut Tx) -> bool {
        let offers = self.offers();
        let last = offers.len().saturating_sub(1);
        let at = self.chatting.offered.min(last);
        match key.key {
            Key::Up if !offers.is_empty() => {
                self.chatting.offered = at.checked_sub(1).unwrap_or(last);
            }
            Key::Down if !offers.is_empty() => {
                self.chatting.offered = if at == last { 0 } else { at + 1 };
            }
            Key::Enter | Key::Tab if !offers.is_empty() && !key.mods.shift => {
                self.take_offer(&offers[at], tx);
            }
            Key::Escape if !offers.is_empty() => {
                self.chatting.refused = word(&self.chatting.typed).map(|it| it.0);
            }
            Key::Escape if self.chatting.editing.is_some() => self.end_editing_message(),
            Key::Escape if self.chatting.is_busy() => self.stop_chat(),
            Key::Enter if !key.mods.shift && !key.mods.alt => self.send_chat(tx),
            _ => return false,
        }
        true
    }

    /// Something else is typed.
    pub fn chat_typed(&mut self) {
        self.chatting.offered = 0;
        let start = word(&self.chatting.typed).map(|it| it.0);
        if start != self.chatting.refused {
            self.chatting.refused = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::word;
    use rune::TextEdit;

    #[test]
    fn a_word_is_looked_up_where_it_is_typed() {
        let at = |text: &str| {
            let mut edit = TextEdit::new(text);
            edit.set_selection(text.len(), text.len());
            word(&edit).map(|it| (it.0, it.1.to_owned()))
        };
        assert_eq!(at("Look at #pla"), Some((8, "#pla".to_owned())));
        assert_eq!(at("/com"), Some((0, "/com".to_owned())));
        assert_eq!(at("either /or"), None);
        assert_eq!(at("#main.gs "), None);
        assert_eq!(at("\n#"), Some((1, "#".to_owned())));
    }
}
