//! What the chat of Lumen Studio does without its panel.
//!
//! A [`Provider`] is who runs the models, and [`speak`] has the three ways they are spoken to.
//! [`agent::run`] sends a conversation to one, lets it use the tools of [`Hands`], and tells what
//! happens while it does. [`sign_in`] gets a key or a login by way of the browser.
//!
//! [`claude`] is for those who have Claude Code: it is a program of its own, which does all of that
//! itself, and tells the same events.
//!
//! What a model has thought is only good for the conversation it was thought in. So nothing that
//! was sent is ever changed: the instructions and the tools stay the same in a conversation, and
//! what differs from one message to the next is in the message.

pub mod agent;
pub mod claude;
pub mod hands;
pub mod kept;
pub mod net;
pub mod provider;
pub mod sign_in;
pub mod speak;
pub mod talk;

pub use hands::{Hands, Mode};
pub use kept::{Added, Choices, Chosen, Listed, Opened, Session, Shelf};
pub use net::{Kind, Net, Trouble};
pub use provider::{MAKERS, Maker, Model, Provider, Secret, Speaks};
pub use talk::{Call, Conversation, Done, Message, Picture};
