//! Lets a model work: asks it, does what it wants, and asks it again until it is done.
//!
//! [`run`] is meant for a thread of its own. It tells everything that happens with an [`Event`],
//! and whoever hears them keeps the conversation. When nobody does any more, it ends.

use crate::hands::{Hands, Mode, needs_leave};
use crate::net::{Kind, Net, Trouble};
use crate::provider::{Keeper, Model, Provider};
use crate::speak::{self, Asking, Piece, Told, Used, Without};
use crate::talk::{Call, Done, Message, complete};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

/// How often a model is asked for one message, before somebody has to say that it may go on.
const STEPS: usize = 100;
/// How full a conversation may be before it is shortened, in percent of what the model can read.
const FULL: u64 = 85;
/// How much of what a tool said is left when a conversation is far too long.
const LEFT: usize = 1000;

/// What asks for a summary.
const SHORTEN: &str = "\
This conversation gets too long, and goes on with a summary in its place. Write that summary. Use no \
tools. Say what the person wants, in their words where these matter; what was decided and why; what \
was done, with the names of files and functions; what was found out about the game; and what is \
still to be done, the next step first. Leave out what doesn't matter any more.";
/// What is before that summary.
const SHORTENED: &str = "The conversation until here was shortened. This is what happened:";

/// Everything that is needed to answer a message.
pub struct Work {
    /// What makes connections.
    pub net: Net,
    /// Who has the model.
    pub provider: Provider,
    /// What opens it.
    pub keeper: Arc<Keeper>,
    /// The model.
    pub model: Model,
    /// How much it is to think, if not as much as it likes.
    pub effort: Option<String>,
    /// What it always has to know, from [`instructions`]. It stays the same in a conversation.
    pub system: String,
    /// What was said. The last one is to be answered.
    pub messages: Vec<Message>,
    /// What it may do.
    pub mode: Mode,
    /// What it does it with.
    pub hands: Hands,
}

/// Something that happened.
#[derive(Debug)]
pub enum Event {
    /// The model has written something more.
    Piece(Piece),
    /// A message is whole, and belongs to the conversation now.
    Message(Message),
    /// A tool can only be used if somebody allows it, which is what this waits for.
    Leave(Call, Sender<bool>),
    /// A tool is used.
    Using(Call),
    /// It is done.
    Done(Done),
    /// This is in the place of all messages until here from now on.
    Shortened(Message),
    /// How much a model has read and written.
    Used(Used),
    /// Claude Code has written down everything until here, in the conversation with this id and as
    /// the message with that one.
    Heard {
        /// The conversation.
        thread: String,
        /// The message.
        at: String,
    },
    /// So many tokens the model can read.
    Room(u64),
    /// It is over.
    Ended(Result<End, Trouble>),
}

/// How an answer ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The model has said everything.
    Done,
    /// The answer got too long, and stopped in the middle.
    Cut,
    /// It took very many steps, and may not be done.
    Paused,
}

/// What a model always has to know.
pub fn instructions(game: &str, own: Option<&str>) -> String {
    let mut text = format!(
        "You are the assistant in the chat of Lumen Studio, the editor of the game engine Lumen. \
         You work with a person on their game `{game}`, which is open in the editor. Your tools \
         work on its folder, so paths start there, such as `main.gs`, and `game` isn't needed.\n\n\
         {}\n\n\
         The person sees each of your changes in the editor, and can keep or undo it. So make the \
         changes instead of writing the code in your answer, keep to the style of the files that \
         are there, and change nothing that wasn't asked for. Programs are indented by two spaces \
         unless the game does it differently. A game that is played with `play_game` isn't the one \
         that the person may have open.\n\n\
         Each message tells the mode that the person has chosen, and may tell what they have open. \
         That is only there to understand what they mean.\n\n\
         Answer in Markdown and in the language of the person. Be short: say what you did and what \
         they should know, not each step. Say so if something doesn't work or wasn't tried.",
        lumen_tools::ADVICE
    );
    if let Some(own) = own.map(str::trim).filter(|it| !it.is_empty()) {
        text += "\n\nThe game has instructions of its own, in its `AGENTS.md`:\n\n";
        text += own;
    }
    text
}

/// Answers a message. What comes through `more` meanwhile is said to the model at its next step.
pub fn run(work: Work, more: &Receiver<Message>, stop: &AtomicBool, tell: &Sender<Event>) {
    let mut running = Running {
        work,
        more,
        stop,
        tell,
        tools: crate::hands::told(),
        without: Without::default(),
    };
    let end = running.go();
    _ = tell.send(Event::Ended(end));
}

struct Running<'a> {
    work: Work,
    more: &'a Receiver<Message>,
    stop: &'a AtomicBool,
    tell: &'a Sender<Event>,
    tools: Vec<Told>,
    without: Without,
}

fn stopped() -> Trouble {
    Trouble::new(Kind::Stopped, "stopped")
}

impl Running<'_> {
    fn go(&mut self) -> Result<End, Trouble> {
        complete(&mut self.work.messages);
        let mut was_shortened = false;
        for _ in 0..STEPS {
            let answer = match self.ask() {
                Err(why) if why.kind == Kind::TooLong && !was_shortened => {
                    was_shortened = true;
                    self.slim();
                    self.shorten()?;
                    continue;
                }
                answer => answer?,
            };
            self.tell(Event::Used(answer.used))?;
            let calls = match &answer.message {
                Message::Model { calls, .. } => calls.clone(),
                _ => Vec::new(),
            };
            self.add(answer.message)?;
            if !calls.is_empty() {
                self.use_all(&calls)?;
            }
            let has_more = self.take_more()?;
            if answer.is_cut {
                return Ok(End::Cut);
            }
            if calls.is_empty() && !has_more && !answer.goes_on {
                return Ok(End::Done);
            }
            let read = answer.used.read + answer.used.written;
            if self.work.model.room.is_some_and(|room| read * 100 > room * FULL) {
                self.shorten()?;
            }
        }
        Ok(End::Paused)
    }

    /// Tells what happens. If nobody hears it, nobody wants it to go on.
    fn tell(&self, event: Event) -> Result<(), Trouble> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(stopped());
        }
        self.tell.send(event).map_err(|_| stopped())
    }

    fn add(&mut self, message: Message) -> Result<(), Trouble> {
        self.work.messages.push(message.clone());
        self.tell(Event::Message(message))
    }

    fn take_more(&mut self) -> Result<bool, Trouble> {
        let all: Vec<Message> = self.more.try_iter().collect();
        let has_more = !all.is_empty();
        all.into_iter().try_for_each(|it| self.add(it))?;
        Ok(has_more)
    }

    fn ask(&mut self) -> Result<speak::Answer, Trouble> {
        let work = &self.work;
        let asking = Asking {
            net: &work.net,
            provider: &work.provider,
            keeper: &work.keeper,
            model: &work.model,
            effort: work.effort.as_deref(),
            system: &work.system,
            tools: &self.tools,
            messages: &work.messages,
            stop: self.stop,
        };
        let tell = self.tell;
        speak::ask(&asking, &mut self.without, &mut |piece| {
            _ = tell.send(Event::Piece(piece));
        })
    }

    /// Does what the model wants, one after the other.
    fn use_all(&mut self, calls: &[Call]) -> Result<(), Trouble> {
        let mut all = Vec::new();
        for call in calls {
            if self.stop.load(Ordering::Relaxed) {
                break;
            }
            let done = self.use_one(call)?;
            // It was done, whoever hears of it.
            _ = self.tell.send(Event::Done(done.clone()));
            all.push(done);
        }
        // Also what was done before somebody stopped it belongs to the conversation.
        let message = Message::Done(all);
        self.work.messages.push(message.clone());
        _ = self.tell.send(Event::Message(message));
        if self.stop.load(Ordering::Relaxed) { Err(stopped()) } else { Ok(()) }
    }

    fn use_one(&mut self, call: &Call) -> Result<Done, Trouble> {
        let said = |text: String, is_error| Done {
            id: call.id.clone(),
            name: call.name.clone(),
            text,
            pictures: Vec::new(),
            is_error,
        };
        let given = match &call.given {
            Ok(given) => given,
            Err(_) => {
                let why = "what the tool was given isn't JSON, and nothing was done";
                return Ok(said(why.to_owned(), true));
            }
        };
        if needs_leave(&call.name) && self.work.mode == Mode::Agent {
            let (answer, leave) = channel();
            self.tell(Event::Leave(call.clone(), answer))?;
            // Whoever doesn't want to answer drops the question.
            if !leave.recv().map_err(|_| stopped())? {
                let why = "The person doesn't want this. Go on without it, or ask them why.";
                return Ok(said(why.to_owned(), true));
            }
        }
        self.tell(Event::Using(call.clone()))?;
        Ok(match self.work.hands.call(&call.name, given, self.work.mode) {
            Ok((text, pictures)) => Done { pictures, ..said(text, false) },
            Err(why) => said(why, true),
        })
    }

    /// Has the model write a summary, which is in the place of the conversation from then on.
    fn shorten(&mut self) -> Result<(), Trouble> {
        let summary = summary(self)?;
        self.work.messages = vec![summary.clone()];
        self.tell(Event::Shortened(summary))
    }

    /// Leaves out most of what tools have said, so that a conversation can be read at all.
    fn slim(&mut self) {
        for message in &mut self.work.messages {
            match message {
                Message::Model { raw, thoughts, .. } => {
                    *raw = None;
                    thoughts.clear();
                }
                Message::Done(all) => {
                    for done in all {
                        done.pictures.clear();
                        if let Some((at, _)) = done.text.char_indices().nth(LEFT) {
                            done.text.truncate(at);
                            done.text += "\n(The rest was left out.)";
                        }
                    }
                }
                Message::User { .. } => {}
            }
        }
    }
}

fn summary(running: &mut Running<'_>) -> Result<Message, Trouble> {
    running.work.messages.push(Message::user(SHORTEN));
    let work = &running.work;
    let asking = Asking {
        net: &work.net,
        provider: &work.provider,
        keeper: &work.keeper,
        model: &work.model,
        effort: None,
        system: &work.system,
        // The same ones, as nothing that was sent may change.
        tools: &running.tools,
        messages: &work.messages,
        stop: running.stop,
    };
    let answer = speak::ask(&asking, &mut running.without, &mut |_| {});
    running.work.messages.pop();
    match answer?.message {
        Message::Model { text, .. } if !text.trim().is_empty() => {
            let context = format!("{SHORTENED}\n\n{}", text.trim());
            let text = "Go on with what is still to be done.".to_owned();
            Ok(Message::User { text, context, pictures: Vec::new() })
        }
        _ => Err(Trouble::new(Kind::TooLong, "the conversation is too long. Start a new one")),
    }
}

/// Shortens a conversation because somebody wants it to be, without answering anything.
pub fn shorten(work: Work, stop: &AtomicBool, tell: &Sender<Event>) {
    let (_, more) = channel();
    let mut running = Running {
        work,
        more: &more,
        stop,
        tell,
        tools: crate::hands::told(),
        without: Without::default(),
    };
    complete(&mut running.work.messages);
    let end = summary(&mut running).and_then(|mut summary| {
        // Nothing is to be done until they say so.
        if let Message::User { text, .. } = &mut summary {
            text.clear();
        }
        running.tell(Event::Shortened(summary))?;
        Ok(End::Done)
    });
    _ = tell.send(Event::Ended(end));
}
