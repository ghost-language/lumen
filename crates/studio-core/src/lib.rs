//! What the editor knows of games and their files. It has no interface, so that all of it can
//! be tested without one.

pub mod base64;
pub mod blocks;
mod changed;
pub mod code;
pub mod docs;
mod edit;
pub mod entities;
mod find;
pub mod game_docs;
pub mod library;
pub mod map;
mod moves;
mod new_game;
pub mod organize;
pub mod pack;
mod page;
mod pages;
mod panels;
mod picture;
pub mod print;
mod project;
pub mod resources;
mod run;
mod settings;
pub mod sprite;
pub mod table;
pub mod terminal;
mod tree;
pub mod update;
pub mod wave;
pub mod zip;

pub use changed::{Changed, Changes, changes};
pub use edit::{Edit, write_edits, write_file};
pub use find::rank;
pub use moves::{Left, Move, Moves, edits_of, keep, written_from};
pub use new_game::{Start, new_game, why_not};
pub use page::{Heading, Pictured, headings, pictures_in_tables};
pub use pages::{Edge, Gap, Pages};
pub use panels::{Dock, Group, Panel, Panels, Spot};
pub use picture::{Picture, palette};
pub use project::{File, Kind, Project, size_words};
pub use run::{End, Player, Run, hide_terminal, home, shown};
pub use settings::{Coding, Frame, INTERFACE_SIZES, Letters, OpenTab, Settings, Side};
pub use tree::{Row, folders_of};
