//! Adding a provider to the chat, with a key or by signing in. Its models are asked for before it
//! is kept, so that whoever added one knows that it works.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;

use rune::{TextEdit, Tx};
use studio_chat::claude::{meet, program};
use studio_chat::provider::models;
use studio_chat::sign_in::{Known, Login, Visit};
use studio_chat::{Added, Chosen, Kind, Maker, Model, Opened, Provider, Secret, Speaks, Trouble};

use super::{Chatting, Safe};
use crate::app::{App, Over};
use crate::view::settings::Page;
use crate::windows::Beside;

/// The first field of the dialog.
pub const FIRST: &str = "typed";

/// Somebody who adds a provider, or changes one.
pub struct Adding {
    pub maker: &'static Maker,
    pub name: TextEdit,
    pub url: TextEdit,
    pub key: TextEdit,
    pub speaks: Speaks,
    /// The one that is changed.
    pub of: Option<Added>,
    /// Why it didn't work.
    pub why: Option<String>,
    pub busy: Option<Busy>,
    /// Whether that is done in the window of the settings.
    from_settings: bool,
}

/// It is being looked whether it works.
pub struct Busy {
    /// Whether the browser is waited for.
    pub is_signing_in: bool,
    stop: Arc<AtomicBool>,
    heard: Receiver<Result<(Added, Option<Known>), Trouble>>,
}

impl Adding {
    fn new(maker: &'static Maker, of: Option<Added>) -> Adding {
        let edit = |text: &str| TextEdit::new(text);
        let (name, url, speaks) = match &of {
            Some(it) => (&*it.provider.name, &*it.provider.url, it.provider.speaks),
            None => ("", maker.url, maker.speaks),
        };
        let (name, url, key) = (edit(name), edit(url), edit(""));
        Adding { maker, name, url, key, speaks, of, why: None, busy: None, from_settings: false }
    }

    /// Whether it is Claude Code, which is on this computer.
    pub fn is_claude_code(&self) -> bool {
        self.maker.id == studio_chat::claude::ID
    }

    /// Whether it has to be said where it is.
    pub fn has_url(&self) -> bool {
        matches!(self.maker.id, "ollama" | "custom")
    }

    /// Whether enough was typed.
    pub fn can(&self) -> bool {
        let is_typed = |it: &TextEdit| !it.text.trim().is_empty();
        let has_key =
            is_typed(&self.key) || self.of.as_ref().is_some_and(|it| it.opened == Opened::Key);
        let has_url = !self.has_url() || is_typed(&self.url);
        // Some servers need none.
        let needs_key = self.maker.keys.is_some_and(|it| !it.is_empty());
        self.busy.is_none() && has_url && (has_key || !needs_key)
    }

    /// The provider as it was typed.
    fn provider(&self, id: String) -> Provider {
        let name = self.name.text.trim();
        let mut it = Provider { id, speaks: self.speaks, ..Provider::of(self.maker) };
        if self.is_claude_code() {
            self.url.text.trim().clone_into(&mut it.url);
        } else if self.has_url() {
            self.url.text.trim().trim_end_matches('/').clone_into(&mut it.url);
            if !it.url.contains("://") {
                it.url = format!("http://{}", it.url);
            }
        }
        if !name.is_empty() {
            name.clone_into(&mut it.name);
        }
        it
    }
}

impl Chatting {
    /// Whether a provider is being added there, which is the window of the settings or the main one.
    pub fn is_adding(&self, in_settings: bool) -> bool {
        self.adding.as_ref().is_some_and(|it| it.from_settings == in_settings)
    }
}

impl App {
    /// Opens the dialog in which a provider is added.
    pub fn begin_adding(&mut self, maker: &'static Maker, tx: &mut Tx) {
        self.open_adding(Adding::new(maker, None), tx);
        // There is nothing to type, unless it can't be found.
        if maker.id == studio_chat::claude::ID {
            self.add_typed();
        }
    }

    /// The same for one that is there already.
    pub fn change_provider(&mut self, id: &str, tx: &mut Tx) {
        let Some(added) = self.chatting.choices.added(id).cloned() else { return };
        if let Some(maker) = studio_chat::provider::maker(&added.provider.maker) {
            self.open_adding(Adding::new(maker, Some(added)), tx);
        }
    }

    /// Has the dialog open, for a picture of the window.
    pub fn sample_adding(&mut self, id: &str) {
        self.chatting.adding = studio_chat::provider::maker(id).map(|it| Adding::new(it, None));
        self.over = Some(Over::Provider);
    }

    fn open_adding(&mut self, mut adding: Adding, tx: &mut Tx) {
        self.stop_adding();
        adding.from_settings = Beside::here(tx) == Some(Beside::Settings);
        if adding.from_settings {
            // There is one at a time, so the one in the main window goes.
            self.over = self.over.filter(|it| *it != Over::Provider);
            tx.focus_when_shown(FIRST, false);
        } else {
            self.show_over(Some(Over::Provider), tx);
        }
        self.chatting.adding = Some(adding);
    }

    /// Closes the dialog. What is still done for it ends.
    pub fn end_adding(&mut self, tx: &mut Tx) {
        let is_in_settings = self.chatting.is_adding(true);
        if self.stop_adding() && !is_in_settings {
            self.show_over(None, tx);
            self.write_to_chat(tx);
        }
    }

    /// Ends what is done for the provider that is added. Says whether there was one.
    pub fn stop_adding(&mut self) -> bool {
        let Some(adding) = self.chatting.adding.take() else { return false };
        if let Some(busy) = adding.busy {
            busy.stop.store(true, Ordering::Relaxed);
        }
        true
    }

    /// Looks whether what was typed works.
    pub fn add_typed(&mut self) {
        let Some(adding) = self.chatting.adding.as_mut().filter(|it| it.can()) else { return };
        let typed = adding.key.text.trim().to_owned();
        let old = adding.of.clone();
        let id = match &old {
            Some(old) => old.provider.id.clone(),
            None => self.chatting.choices.free_id(adding.maker.id),
        };
        let provider = adding.provider(id);
        if adding.is_claude_code() {
            return self.add_claude_code(provider);
        }
        self.add_with(false, move |safe, net, _| {
            let secret = match &old {
                // Only something else of it was changed.
                Some(old) if typed.is_empty() => safe.keeper(old)?.fresh(net)?,
                _ if typed.is_empty() => Secret::None,
                _ => Secret::Key(typed),
            };
            Ok((provider, secret, None))
        });
    }

    /// Opens the browser to sign in, and waits for it.
    pub fn sign_in(&mut self, tx: &mut Tx) {
        let Some(adding) = self.chatting.adding.as_mut() else { return };
        let Some(site) = adding.maker.site.filter(|_| adding.busy.is_none()) else { return };
        let known = self.chatting.choices.known.clone().map_or_else(Known::new, Ok);
        let visit = match known.and_then(|known| Visit::new(site, &known)) {
            Ok(visit) => visit,
            Err(why) => return adding.why = Some(why),
        };
        if let Err(why) = tx.open_url(&visit.page) {
            return adding.why = Some(format!("can't open the browser: {why}"));
        }
        let id = match &adding.of {
            Some(old) => old.provider.id.clone(),
            None => self.chatting.choices.free_id(adding.maker.id),
        };
        let provider = adding.provider(id);
        self.add_with(true, move |_, net, stop| {
            let (secret, known) = visit.wait(net, stop)?;
            Ok((provider, secret, Some(known)))
        });
    }

    /// Gets what opens a provider in a thread, and then its models.
    fn add_with(
        &mut self,
        is_signing_in: bool,
        get: impl FnOnce(
            &Safe,
            &studio_chat::Net,
            &AtomicBool,
        ) -> Result<(Provider, Secret, Option<Known>), Trouble>
        + Send
        + 'static,
    ) {
        let (tell, heard) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (safe, waker, stopped) = (self.chatting.safe.clone(), self.waker(), Arc::clone(&stop));
        let net = self.chatting.net();
        let Some(adding) = self.chatting.adding.as_mut() else { return };
        adding.why = None;
        adding.busy = Some(Busy { is_signing_in, stop, heard });
        thread::spawn(move || {
            let add = || {
                let net = net?;
                let (provider, secret, known) = get(&safe, &net, &stopped)?;
                let models = models(&net, &provider, &secret)?;
                let opened = match &secret {
                    Secret::None => Opened::Free,
                    Secret::Key(_) => Opened::Key,
                    Secret::Login(login) => Opened::Account(login.account.clone()),
                };
                if stopped.load(Ordering::Relaxed) {
                    return Err(Trouble::new(Kind::Stopped, "stopped"));
                }
                let put = safe.put(&provider.id, secret);
                put.map_err(|why| Trouble::new(Kind::Request, why))?;
                Ok((Added { provider, opened, models }, known))
            };
            _ = tell.send(add());
            if let Some(waker) = waker {
                waker();
            }
        });
    }

    /// Looks whether Claude Code is there and somebody is signed in, and which models it has.
    fn add_claude_code(&mut self, provider: Provider) {
        let (tell, heard) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (waker, stopped) = (self.waker(), Arc::clone(&stop));
        let Some(adding) = self.chatting.adding.as_mut() else { return };
        adding.why = None;
        adding.busy = Some(Busy { is_signing_in: false, stop, heard });
        thread::spawn(move || {
            let met = program(&provider.url).and_then(|it| meet(&it, &stopped));
            _ = tell.send(met.map(|it| {
                let opened = Opened::Account(it.account);
                (Added { provider, opened, models: it.models }, None)
            }));
            if let Some(waker) = waker {
                waker();
            }
        });
    }

    /// Takes what came of it.
    pub fn follow_adding(&mut self, tx: &mut Tx) -> bool {
        let Some(adding) = self.chatting.adding.as_mut() else { return false };
        let Some(busy) = &adding.busy else { return false };
        let done = match busy.heard.try_recv() {
            Ok(done) => done,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                Err(Trouble::new(Kind::Request, "can't look whether it works"))
            }
        };
        adding.busy = None;
        match done {
            Ok((added, known)) => {
                let is_new = adding.of.is_none();
                let chat = &mut self.chatting;
                let id = added.provider.id.clone();
                let has_plan = matches!(added.opened, Opened::Account(_));
                chat.has_plan = is_new && has_plan && !added.provider.is_claude_code();
                let first = added.models.first().map(|it| it.id.clone());
                chat.choices.add(added);
                chat.choices.known = known.or(chat.choices.known.take());
                // Whoever adds one wants to talk to it.
                if let Some(model) = first.filter(|_| is_new) {
                    chat.choices.chosen = Some(Chosen { provider: id, model, effort: None });
                }
                chat.is_open = true;
                self.keep_choices();
                self.end_adding(tx);
                self.show_chat(tx);
            }
            Err(why) if why.kind == Kind::Stopped && why.text == "stopped" => {}
            Err(why) => adding.why = Some(why.text),
        }
        true
    }

    /// Forgets a provider and what opens it.
    pub fn remove_provider(&mut self, id: &str) {
        let Some(added) = self.chatting.choices.added(id).cloned() else { return };
        self.chatting.choices.remove(id);
        self.keep_choices();
        // Its login is its own, and stays.
        if added.provider.is_claude_code() {
            return;
        }
        let (safe, net) = (self.chatting.safe.clone(), self.chatting.net());
        thread::spawn(move || {
            let keeper = safe.remove(&added);
            // A login is ended where it is from too.
            let login = keeper.filter(|_| matches!(added.opened, Opened::Account(_)));
            if let Some((keeper, net)) = login.zip(net.ok())
                && let Ok(Secret::Login(login)) = keeper.fresh(&net)
            {
                _ = Login::end(&login, &net);
            }
        });
    }

    /// Asks the providers once which models they have now.
    pub fn renew_models(&mut self) {
        if self.chatting.renewing.is_some()
            || std::mem::replace(&mut self.chatting.is_renewed, true)
        {
            return;
        }
        let (safe, net, waker) = (self.chatting.safe.clone(), self.chatting.net(), self.waker());
        let all = self.chatting.choices.added.clone();
        let (tell, heard): (Sender<(String, Vec<Model>)>, _) = channel();
        self.chatting.renewing = Some(heard);
        thread::spawn(move || {
            for added in all {
                let ask = || {
                    if added.provider.is_claude_code() {
                        let program = program(&added.provider.url)?;
                        return Ok(meet(&program, &AtomicBool::new(false))?.models);
                    }
                    let net = net.clone()?;
                    let secret = safe.keeper(&added)?.fresh(&net)?;
                    models(&net, &added.provider, &secret)
                };
                let Ok(models) = ask() else { continue };
                if tell.send((added.provider.id, models)).is_err() {
                    return;
                }
                if let Some(waker) = &waker {
                    waker();
                }
            }
        });
    }

    /// Takes the models that a provider has now.
    pub fn follow_models(&mut self) -> bool {
        let Some(heard) = &self.chatting.renewing else { return false };
        let mut is_new = false;
        loop {
            match heard.try_recv() {
                Ok((id, mut models)) => {
                    let mut all = self.chatting.choices.added.iter_mut();
                    let Some(added) = all.find(|it| it.provider.id == id) else { continue };
                    for model in models.iter_mut().filter(|it| it.room.is_none()) {
                        // Some only say it once they have answered.
                        let old = added.models.iter().find(|it| it.id == model.id);
                        model.room = old.and_then(|it| it.room);
                    }
                    if added.models != models {
                        added.models = models;
                        is_new = true;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.chatting.renewing = None;
                    break;
                }
            }
        }
        if is_new {
            self.keep_choices();
        }
        is_new
    }

    /// Opens the settings where the providers are.
    pub fn manage_models(&mut self, tx: &mut Tx) {
        self.open_settings(Some(Page::Chat), tx);
    }
}
