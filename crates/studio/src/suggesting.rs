//! What is suggested while somebody writes, what a name means that the pointer is over, what a
//! call takes, and going to where something is made. Ghost answers all of it, in a thread of
//! its own, so that typing never waits.

use std::ops::Range;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

use ghost_lang::Checker;
use rune::{Key, KeyEvent, Mods, Tx, Waker};
use studio_core::Kind;
use studio_core::code::{self, Answer, Ask, Meaning, Question, Sort, accept, fit};

use crate::app::App;
use crate::docs;
use crate::files::Content;
use crate::text::TextEditor;

/// How long the pointer rests on something before it is said what that is, unasked.
const REST: Duration = Duration::from_millis(550);
/// How long it is while the key is held that asks, and once that has just been pressed. It is
/// longer then, as many another key begins with it, such as the one that copies.
const HELD: Duration = Duration::from_millis(70);
const PRESSED: Duration = Duration::from_millis(280);
/// How long that stays once the pointer has left it, so that it can go to what is said.
const LEAVE: Duration = Duration::from_millis(250);
/// More than this isn't kept of where somebody has been.
const MOST_PLACES: usize = 100;
/// How many rows a page of the list is.
const PAGE: usize = 8;
/// What typing adds at once: a letter, and the bracket that is closed with it.
const TYPED: usize = 8;

/// Why something is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// To say it.
    Say,
    /// To go to where it is made.
    Go,
    /// To read what the documentation says of it.
    Read,
}

/// What was asked, and about which text.
struct Asked {
    number: u64,
    why: Why,
    /// The text when it was asked, as an answer about another one is of no use.
    revision: u64,
    question: Question,
}

/// What came of an answer.
enum Took {
    Nothing,
    Seen,
    /// It says where to go.
    Go(String, Range<usize>),
    /// It says what to read about.
    Read(Option<Box<Meaning>>),
}

/// The list of what could be written.
#[derive(Debug, Default)]
pub struct Names {
    path: String,
    /// Where the word begins that is typed, and what is.
    pub from: usize,
    typed: String,
    all: Vec<Meaning>,
    /// Those that fit, the best first, with the letters that are the same.
    pub found: Vec<(usize, Vec<usize>)>,
    pub at: usize,
}

impl Names {
    fn fit(&mut self, typed: &str) {
        let mut found: Vec<(u32, usize, Vec<usize>)> = Vec::new();
        for (index, meaning) in self.all.iter().enumerate() {
            let Some((rank, letters)) = fit(typed, &meaning.name) else { continue };
            // What is there already comes before what has to be imported first.
            let is_module = matches!(meaning.sort, Sort::Module | Sort::File);
            let is_other = is_module && typed.starts_with(char::is_uppercase);
            let more = 30 * u32::from(meaning.import.is_some()) + 350 * u32::from(is_other);
            found.push((rank + more + 200 * u32::from(meaning.is_guess), index, letters));
        }
        // What fits as well stays in the order that Ghost gave it, the nearest first.
        found.sort_by_key(|it| (it.0, it.1));
        self.found = found.into_iter().map(|it| (it.1, it.2)).collect();
        // Nobody needs to be told of a word that is there already, if nothing else fits.
        if let [(only, _)] = self.found[..]
            && adds_nothing(typed, &self.all[only])
        {
            self.found.clear();
        }
        typed.clone_into(&mut self.typed);
        self.at = 0;
    }

    pub fn meaning(&self, row: usize) -> Option<&Meaning> {
        self.all.get(self.found.get(row)?.0)
    }

    pub fn row_key(row: usize) -> String {
        format!("name {row}")
    }
}

/// What a name means, while the pointer is on it.
#[derive(Debug)]
pub struct Card {
    path: String,
    revision: u64,
    /// The byte that was asked about.
    pub at: usize,
    pub meaning: Option<Box<Meaning>>,
    /// What is wrong there, by its place among the problems.
    pub problem: Option<usize>,
}

/// The function that a call is of, and which of its arguments is typed.
#[derive(Debug)]
pub struct Call {
    path: String,
    /// Where the caret was.
    pub at: usize,
    pub meaning: Meaning,
    pub argument: usize,
}

/// Where questions go to, and where their answers come from.
type Thread = (Sender<Asked>, Receiver<(Asked, Answer)>);

#[derive(Default)]
pub struct Suggesting {
    thread: Option<Thread>,
    /// The last question of each sort, as only that one still matters.
    number: u64,
    last: [u64; 5],
    names: Option<Names>,
    card: Option<Card>,
    call: Option<Call>,
    /// How long the text was before the last key.
    was: usize,
    /// The page that the pointer is over, or was.
    page: Option<u32>,
    /// What the pointer is over, and whether the key is held that asks what it is.
    over: Option<usize>,
    is_held: bool,
    /// Where the pointer rests, and when that is long enough.
    rests: Option<(usize, Instant)>,
    /// When the card is to go, and whether the pointer is on it.
    leaves: Option<Instant>,
    is_on_card: bool,
    /// Where somebody was before going somewhere, and where they came back from.
    been: Vec<(String, usize)>,
    ahead: Vec<(String, usize)>,
}

fn slot(ask: &Ask) -> usize {
    match ask {
        Ask::Names => 0,
        Ask::Name | Ask::Whole => 1,
        Ask::Call => 2,
        Ask::Import => 3,
        Ask::Fixes(_) => 4,
    }
}

/// Answers questions as long as somebody asks. Of those that wait, only the last of each sort
/// is still answered.
fn answers(asked: &Receiver<Asked>, tell: &Sender<(Asked, Answer)>, waker: Option<&Waker>) {
    let mut checker = Checker::for_editing();
    lumen::modules::describe(&mut checker);
    while let Ok(first) = asked.recv() {
        let mut waiting = vec![first];
        while let Ok(more) = asked.try_recv() {
            waiting.retain(|it| slot(&it.question.ask) != slot(&more.question.ask));
            waiting.push(more);
        }
        for asked in waiting {
            let answer = code::answer(&mut checker, &asked.question);
            if tell.send((asked, answer)).is_err() {
                return;
            }
            if let Some(waker) = waker {
                waker();
            }
        }
    }
}

impl App {
    // What there is to see. It is only there as long as it is about what is at the caret.

    pub fn names(&self) -> Option<&Names> {
        let (editor, names) = (self.text()?, self.suggesting.names.as_ref()?);
        let at = editor.caret()[1];
        let is_it = names.path == editor.path
            && editor.edit.anchor == at
            && names.from <= at
            && editor.text().get(names.from..at) == Some(&names.typed);
        (is_it && !names.found.is_empty()).then_some(names)
    }

    pub fn card(&self) -> Option<&Card> {
        let (editor, card) = (self.text()?, self.suggesting.card.as_ref()?);
        let is_it = card.path == editor.path && card.revision == editor.edit.content_revision();
        is_it.then_some(card)
    }

    pub fn call(&self) -> Option<&Call> {
        let (editor, call) = (self.text()?, self.suggesting.call.as_ref()?);
        (call.path == editor.path && editor.carets().len() == 1).then_some(call)
    }

    // Asking.

    pub fn ask(&mut self, ask: Ask, why: Why, at: usize) {
        let Some((path, revision)) = self
            .text()
            .filter(|it| it.is_ghost())
            .map(|it| (it.path.clone(), it.edit.content_revision()))
        else {
            return;
        };
        let Some(project) = &self.project else { return };
        let code = project.files.iter().filter(|it| it.kind == Kind::Code);
        let question = Question {
            folder: project.folder.clone(),
            files: code.map(|it| it.path.clone()).collect(),
            texts: self.programs(),
            path,
            at,
            ask,
        };
        let waker = self.waker();
        let it = &mut self.suggesting;
        it.number += 1;
        it.last[slot(&question.ask)] = it.number;
        let asked = Asked { number: it.number, why, revision, question };
        let (sender, _) = it.thread.get_or_insert_with(|| {
            let ((ask, asked), (tell, answered)) = (channel(), channel());
            thread::spawn(move || answers(&asked, &tell, waker.as_ref()));
            (ask, answered)
        });
        if sender.send(asked).is_err() {
            // It ended, and the next question begins another one.
            it.thread = None;
        }
    }

    /// Takes the answers there are, and does what was to be done after a while. Answers
    /// whether anything is to be seen of it.
    pub fn follow_suggesting(&mut self, tx: &mut Tx) -> bool {
        let mut is_new = false;
        while let Some((_, answers)) = &self.suggesting.thread {
            match answers.try_recv() {
                Ok((asked, answer)) => match self.take_answer_there(&asked, answer) {
                    Took::Nothing => {}
                    Took::Seen => {
                        is_new = true;
                        if asked.question.ask == Ask::Names {
                            tx.scroll_to_instant("names", 0.0, 0.0);
                        }
                    }
                    Took::Go(path, range) => {
                        is_new = true;
                        self.go_and_remember(&path, range, tx);
                    }
                    Took::Read(meaning) => {
                        is_new = true;
                        self.read_meaning(meaning.as_deref(), tx);
                    }
                },
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.suggesting.thread = None,
            }
        }
        self.look_for_fixes();
        let now = Instant::now();
        if let Some((at, due)) = self.suggesting.rests {
            if due <= now {
                self.suggesting.rests = None;
                is_new |= self.on_pointed(|app| {
                    let is_asked = app.is_asked();
                    if is_asked {
                        app.ask(Ask::Name, Why::Say, at);
                    }
                    !is_asked && app.say_problem(at)
                });
            } else {
                tx.wake_after(due - now);
            }
        }
        if let Some(due) = self.suggesting.leaves {
            if due <= now {
                self.suggesting.leaves = None;
                is_new |= self.suggesting.card.take().is_some();
            } else {
                tx.wake_after(due - now);
            }
        }
        is_new
    }

    /// Suggests something, and waits for the answer. This is for pictures of the window.
    pub fn suggest_now(&mut self, ask: Ask) {
        self.suggest(ask);
        self.wait_for_answer();
    }

    /// Waits for the answer to what was asked last.
    pub fn wait_for_answer(&mut self) {
        let Some((_, answers)) = &self.suggesting.thread else { return };
        if let Ok((asked, answer)) = answers.recv_timeout(Duration::from_secs(20)) {
            self.take_answer(&asked, answer);
        }
    }

    /// Takes an answer on the page that was asked about.
    fn take_answer_there(&mut self, asked: &Asked, answer: Answer) -> Took {
        let page = self.tabs.page_of(&asked.question.path).unwrap_or(self.tabs.here());
        self.within(page, |app| app.take_answer(asked, answer))
    }

    fn take_answer(&mut self, asked: &Asked, answer: Answer) -> Took {
        let Question { ask, at, path, .. } = &asked.question;
        if self.suggesting.last[slot(ask)] != asked.number {
            return Took::Nothing;
        }
        let Some(editor) = self.text().filter(|it| it.path == *path) else { return Took::Nothing };
        let is_same = editor.edit.content_revision() == asked.revision;
        match answer {
            Answer::Names(mut all) => {
                if !self.settings.code.adds_imports {
                    all.retain(|it| it.import.is_none());
                }
                let (text, now) = (editor.text(), editor.caret()[1]);
                // More letters may have been typed since, of the same word.
                let from = begin_of(text, now);
                if from > *at || now < *at || begin_of(text, *at) != from {
                    return Took::Nothing;
                }
                let typed = text[from..now].to_owned();
                let mut names = Names { path: path.clone(), from, all, ..Names::default() };
                names.fit(&typed);
                self.suggesting.names = Some(names);
                self.suggesting.card = None;
            }
            Answer::Name(meaning) if asked.why == Why::Read => return Took::Read(meaning),
            // What comes with Lumen is made nowhere, but there is a page about it.
            Answer::Name(Some(it))
                if asked.why == Why::Go && it.at.is_none() && self.docs.about(&it).is_some() =>
            {
                return Took::Read(Some(it));
            }
            Answer::Name(meaning) if asked.why == Why::Go => {
                let place = meaning.and_then(|it| it.at);
                let place = place.filter(|_| is_same);
                return place.map_or(Took::Nothing, |(path, range)| Took::Go(path, range));
            }
            Answer::Name(meaning) => {
                let problem = editor.known().problems.iter().position(|it| it.range.contains(at));
                if !is_same || meaning.is_none() && problem.is_none() {
                    let was_open = self.suggesting.card.take().is_some();
                    return if was_open { Took::Seen } else { Took::Nothing };
                }
                let (path, revision) = (path.clone(), asked.revision);
                self.suggesting.leaves = None;
                self.suggesting.card = Some(Card { path, revision, at: *at, meaning, problem });
            }
            Answer::Call(found) => {
                // It stays where it was first shown as long as it is about the same call.
                let was = self.suggesting.call.take();
                self.suggesting.call = found.map(|it| {
                    let (meaning, argument) = *it;
                    let was = was.filter(|it| it.meaning == meaning && it.at <= *at);
                    let at = was.map_or(*at, |it| it.at);
                    Call { path: path.clone(), at, meaning, argument }
                });
            }
            Answer::Fixes(all) if is_same => self.take_fixes(all),
            Answer::Import(Some(import)) => {
                // More may have been written since, but not before it.
                let old = asked.question.texts.get(path).and_then(|it| it.get(..*at));
                if old.is_none() || editor.text().get(..*at) != old {
                    return Took::Nothing;
                }
                self.add_import(&import);
            }
            Answer::Whole(_) | Answer::Import(None) | Answer::Fixes(_) => return Took::Nothing,
        }
        Took::Seen
    }

    // While somebody writes.

    /// What follows from something that was typed, or changed in another way.
    pub fn suggest_after_typing(&mut self) {
        let was = std::mem::replace(&mut self.suggesting.was, usize::MAX);
        self.suggesting.card = None;
        self.suggesting.rests = None;
        let settings = self.settings.code;
        let Some(editor) = self.text().filter(|it| it.is_ghost()) else { return };
        let (text, at) = (editor.text(), editor.caret()[1]);
        let from = begin_of(text, at);
        let typed = text[from..at].to_owned();
        // Pasting, and taking away, open nothing.
        let is_typed = text.len() > was && text.len() <= was.saturating_add(TYPED);
        let last = text[..at].chars().next_back();
        let is_alone = editor.carets().len() == 1;
        let is_path = code::path_before(text, at).is_some();
        let is_begun = match last {
            _ if is_path => true,
            Some('.') => !text[..at].ends_with("..") && !is_number_before(text, at - 1),
            _ => typed.starts_with(|it: char| it.is_alphabetic() || it == '_'),
        };
        let can = is_alone && (is_path || code::is_code(text, &editor.known().parts, at));
        let begins_call = is_typed && matches!(last, Some('(' | ','));

        let is_open = self.suggesting.names.as_ref().is_some_and(|it| {
            it.from == from && self.text().is_some_and(|editor| editor.path == it.path)
        });
        if is_open && can {
            if let Some(names) = &mut self.suggesting.names {
                names.fit(&typed);
            }
        } else {
            self.suggesting.names = None;
            if settings.suggests && is_typed && can && is_begun {
                self.ask(Ask::Names, Why::Say, at);
            }
        }
        if self.suggesting.call.is_some() || settings.shows_calls && begins_call && can {
            self.ask(Ask::Call, Why::Say, at);
        }
        if settings.adds_imports && is_typed && can && matches!(last, Some('.' | '(')) {
            self.ask(Ask::Import, Why::Say, at);
        }
    }

    /// Writes the import that a name needs which was just typed, and suggests what follows now
    /// that it is known what that is.
    fn add_import(&mut self, import: &str) {
        let Some(editor) = self.text_mut() else { return };
        editor.apply(&[code::to_import(editor.text(), import)]);
        let at = editor.caret()[1];
        self.suggest_nothing();
        self.has_typed();
        if self.settings.code.suggests {
            self.ask(Ask::Names, Why::Say, at);
        }
        if self.settings.code.shows_calls {
            self.ask(Ask::Call, Why::Say, at);
        }
    }

    /// What is changed next wasn't typed, so nothing opens because of it.
    pub fn suggest_nothing(&mut self) {
        self.suggesting.was = usize::MAX;
    }

    /// What follows from the caret being somewhere else.
    pub fn suggest_after_moving(&mut self) {
        if self.suggesting.call.is_some()
            && let Some(at) = self.text().map(|it| it.caret()[1])
        {
            self.ask(Ask::Call, Why::Say, at);
        }
    }

    /// Suggests something, or says what a call takes, though nothing was typed.
    pub fn suggest(&mut self, ask: Ask) {
        if let Some(at) = self.text().map(|it| it.caret()[1]) {
            self.ask(ask, Why::Say, at);
        }
    }

    /// The keys that go through the list. Each other one is typed, and closes what is not
    /// about it any more.
    pub fn suggest_on_key(&mut self, key: &KeyEvent, tx: &mut Tx) -> bool {
        self.suggesting.was = self.text().map_or(usize::MAX, |it| it.text().len());
        if key.mods.cmd || key.mods.alt || key.mods.ctrl {
            // Whatever that does, it isn't typing, and it asks nothing of what the pointer is on.
            self.suggesting.was = usize::MAX;
            if !matches!(key.key, Key::Modifier { .. }) {
                self.suggesting.is_held = false;
                self.suggesting.rests = None;
            }
            return false;
        }
        let Some(names) = self.names() else {
            let is_escape = key.key == Key::Escape;
            let card = is_escape && self.suggesting.card.take().is_some();
            return card || is_escape && self.suggesting.call.take().is_some();
        };
        let (at, last) = (names.at, names.found.len() - 1);
        // One that is there already is not chosen by going to the next line.
        let is_whole = names.meaning(at).is_some_and(|it| it.name == names.typed);
        let to = match key.key {
            Key::Up => at.checked_sub(1).unwrap_or(last),
            Key::Down if at == last => 0,
            Key::Down => at + 1,
            Key::PageUp => at.saturating_sub(PAGE),
            Key::PageDown => (at + PAGE).min(last),
            Key::Escape => {
                self.suggesting.names = None;
                return true;
            }
            Key::Enter if is_whole || key.mods.shift => {
                self.suggesting.names = None;
                return false;
            }
            Key::Tab if key.mods.shift => return false,
            Key::Enter | Key::Tab => {
                self.accept_name(at, tx);
                return true;
            }
            _ => return false,
        };
        if key.mods.shift {
            return false;
        }
        if let Some(names) = &mut self.suggesting.names {
            names.at = to;
        }
        tx.scroll_into_view_in("names", Names::row_key(to));
        true
    }

    /// Writes one of what is suggested.
    pub fn accept_name(&mut self, row: usize, tx: &mut Tx) {
        let Some(names) = self.names() else { return };
        let (Some(meaning), from) = (names.meaning(row).cloned(), names.from) else { return };
        self.suggesting.names = None;
        let Some(editor) = self.text_mut() else { return };
        let (changes, at) = accept(editor.text(), from..editor.caret()[1], &meaning);
        editor.write(&changes, at);
        let begins_call = editor.text()[..at].ends_with('(');
        self.suggesting.was = usize::MAX;
        self.has_typed();
        if begins_call && self.settings.code.shows_calls {
            self.ask(Ask::Call, Why::Say, at);
        }
        self.write_here(tx);
    }

    // What the pointer is over.

    /// Whether it is to be said what the name under the pointer is. Nobody wants to have that said
    /// of each one that they go past, so a key is held for it.
    fn is_asked(&self) -> bool {
        self.suggesting.is_held || self.settings.code.explains
    }

    /// The word that leads somewhere when it is pressed, as the key for that is held.
    pub fn leading(&self) -> Option<Range<usize>> {
        let card = self.card().filter(|_| self.suggesting.is_held)?;
        let meaning = card.meaning.as_ref()?;
        let can = meaning.at.is_some() || self.docs.about(meaning).is_some();
        let [from, to] = word_at(self.text()?.text(), card.at);
        can.then_some(from..to)
    }

    /// As if the key were held, for a picture of the window.
    pub fn sample_held(&mut self) {
        self.suggesting.is_held = true;
    }

    /// The keys that are held have changed.
    pub fn hold(&mut self, mods: Mods, tx: &mut Tx) {
        let is_held = mods.primary() && !mods.shift && !mods.alt;
        if std::mem::replace(&mut self.suggesting.is_held, is_held) == is_held {
            return;
        }
        if !is_held {
            // What is open stays as long as the pointer is there, so that it can be read.
            self.suggesting.rests = None;
        } else if let Some(at) = self.suggesting.over {
            self.on_pointed(|app| {
                if app.card().is_none() {
                    app.point(at, PRESSED, tx);
                }
            });
        }
    }

    /// Does something on the page that the pointer is over, which needn't have the keys.
    fn on_pointed<T>(&mut self, act: impl FnOnce(&mut App) -> T) -> T {
        let page = self.suggesting.page.unwrap_or(self.tabs.here());
        self.within(page, act)
    }

    pub fn point_at(&mut self, at: Option<usize>, tx: &mut Tx) {
        self.suggesting.page = Some(self.tabs.here());
        let is_wrong = |at: usize| {
            self.text()
                .is_some_and(|it| it.known().problems.iter().any(|it| it.range.contains(&at)))
        };
        let at_problem = at.filter(|at| is_wrong(*at));
        self.suggesting.over = at;
        match at.filter(|_| self.names().is_none() && (self.is_asked() || at_problem.is_some())) {
            Some(at) => self.point(at, if self.suggesting.is_held { HELD } else { REST }, tx),
            None => {
                self.suggesting.rests = None;
                // It stays while the pointer is on what it is about.
                let is_there = at.zip(self.card()).is_some_and(|(at, it)| self.is_same(at, it.at));
                if is_there {
                    self.suggesting.leaves = None;
                } else if self.card().is_some() && !self.suggesting.is_on_card {
                    self.suggesting.leaves = Some(Instant::now() + LEAVE);
                    tx.wake_after(LEAVE);
                }
            }
        }
    }

    /// Whether two places are in the same word.
    fn is_same(&self, one: usize, other: usize) -> bool {
        let text = self.text().map_or("", TextEditor::text);
        word_at(text, one) == word_at(text, other)
    }

    /// Says what is at a place once the pointer has been there for some time.
    fn point(&mut self, at: usize, rest: Duration, tx: &mut Tx) {
        let is_card = self.card().is_some_and(|card| self.is_same(at, card.at));
        let is_open = self.card().is_some();
        if is_card {
            self.suggesting.leaves = None;
            self.suggesting.rests = None;
            return;
        }
        let now = Instant::now();
        self.suggesting.rests = Some((at, now + rest));
        self.suggesting.leaves = is_open.then_some(now + LEAVE);
        tx.wake_after(if is_open { LEAVE.min(rest) } else { rest });
    }

    /// Says what is wrong at a place, and nothing else.
    fn say_problem(&mut self, at: usize) -> bool {
        let Some(editor) = self.text() else { return false };
        let problem = editor.known().problems.iter().position(|it| it.range.contains(&at));
        let (path, revision) = (editor.path.clone(), editor.edit.content_revision());
        if problem.is_some() {
            self.suggesting.leaves = None;
            self.suggesting.card = Some(Card { path, revision, at, meaning: None, problem });
        }
        problem.is_some()
    }

    /// Closes what is suggested or explained.
    pub fn end_suggesting(&mut self) {
        (self.suggesting.names, self.suggesting.card) = (None, None);
    }

    /// The pointer comes onto the card, or leaves it.
    pub fn point_at_card(&mut self, is_on: bool, tx: &mut Tx) {
        self.suggesting.is_on_card = is_on;
        self.suggesting.rests = None;
        self.suggesting.leaves = (!is_on).then(|| Instant::now() + LEAVE);
        if !is_on {
            tx.wake_after(LEAVE);
        }
    }

    // Going somewhere.

    /// Goes to where what is at a place is made.
    pub fn go_to_made(&mut self, at: usize) {
        self.ask(Ask::Name, Why::Go, at);
    }

    /// Shows what the documentation says of what is at the caret, or of the name that is chosen in
    /// the list.
    pub fn read_about_caret(&mut self, tx: &mut Tx) {
        let chosen = self.names().and_then(|it| it.meaning(it.at)).cloned();
        if chosen.is_some() {
            return self.read_meaning(chosen.as_ref(), tx);
        }
        let Some(at) = self.text().map(|it| it.caret()[1]) else { return };
        self.ask(Ask::Name, Why::Read, at);
    }

    /// Goes to a place, and remembers this one to come back to.
    pub fn go_and_remember(&mut self, path: &str, range: Range<usize>, tx: &mut Tx) {
        let here = self.place_now();
        if self.go_to_range(path, range, tx) {
            let it = &mut self.suggesting;
            it.been.extend(here);
            it.ahead.clear();
            let more = it.been.len().saturating_sub(MOST_PLACES);
            it.been.drain(..more);
        }
    }

    fn place_now(&self) -> Option<(String, usize)> {
        if let Some(shown) = self.tabs.shown().filter(|it| it.is_doc()) {
            return Some((shown.path().to_owned(), shown.scrolled()[1] as usize));
        }
        self.text().map(|it| (it.path.clone(), it.caret()[1]))
    }

    pub fn can_go(&self, is_back: bool) -> bool {
        let it = &self.suggesting;
        !(if is_back { &it.been } else { &it.ahead }).is_empty()
    }

    /// Goes back to where somebody was before, or forth again.
    pub fn go_back(&mut self, is_back: bool, tx: &mut Tx) {
        let here = self.place_now();
        let it = &mut self.suggesting;
        let Some((path, at)) = (if is_back { it.been.pop() } else { it.ahead.pop() }) else {
            return;
        };
        if is_back { &mut it.ahead } else { &mut it.been }.extend(here);
        self.go_to_range(&path, at..at, tx);
    }

    fn go_to_range(&mut self, path: &str, range: Range<usize>, tx: &mut Tx) -> bool {
        self.suggesting.names = None;
        self.suggesting.call = None;
        self.suggesting.card = None;
        if docs::is_doc(path) {
            return self.go_to_doc(path, range, tx);
        }
        if self.text().is_none_or(|it| it.path != path) {
            let files = self.project.iter().flat_map(|project| &project.files);
            let Some(file) = files.into_iter().find(|it| it.path == path).cloned() else {
                return false;
            };
            self.open_file(&file);
            self.show_source(true);
            if let Some(shown) = self.tabs.shown_mut() {
                shown.forget_scroll();
            }
        }
        let Some(editor) = self.text_mut() else { return false };
        let whole = editor.text().len();
        let place = |at: usize| editor.text().floor_char_boundary(at.min(whole));
        editor.go_to(place(range.start)..place(range.end));
        self.follow_spot(tx);
        self.write_when_shown(tx);
        true
    }

    /// The programs that are open, as they are now.
    pub fn programs(&self) -> std::collections::BTreeMap<String, String> {
        let texts = self.tabs.every().filter_map(|shown| match &shown.opened.content {
            Content::Text(editor) if editor.is_ghost() => {
                Some((shown.path().to_owned(), editor.text().to_owned()))
            }
            _ => None,
        });
        texts.collect()
    }
}

/// Whether choosing something would write only what is typed already.
fn adds_nothing(typed: &str, meaning: &Meaning) -> bool {
    let is_called = matches!(meaning.sort, Sort::Function | Sort::Method);
    meaning.name == typed && meaning.import.is_none() && !is_called
}

/// Where what is typed begins: a name, or the path of an import.
fn begin_of(text: &str, at: usize) -> usize {
    code::path_before(text, at).map_or_else(|| code::word_before(text, at), |it| it.start)
}

/// Whether what is before a point is a number, as in `1.5`.
fn is_number_before(text: &str, at: usize) -> bool {
    text[code::word_before(text, at)..at].starts_with(|it: char| it.is_ascii_digit())
}

/// The word that a place is in.
pub fn word_at(text: &str, at: usize) -> [usize; 2] {
    let is_word = |it: char| it.is_alphanumeric() || it == '_';
    let from = code::word_before(text, at);
    [from, at + text[at..].find(|it| !is_word(it)).unwrap_or(text.len() - at)]
}
