//! Lumen, a 2D game engine for games written in Ghost.
//!
//! A game is a folder with a `main.gs` that declares functions, and Lumen calls them:
//!
//! ```text
//! events → Game → load(), update(), draw() → modules → Engine → Canvas → Painter
//! ```
//!
//! [`play`] opens the window. Only it, [`paint::gpu`] and the few other files that
//! `Cargo.toml` names know of Rune.

pub mod archive;
pub mod assets;
pub mod atlas;
mod autotile;
pub mod bind;
pub mod canvas;
pub mod cli;
pub mod clipboard;
mod collide;
pub mod color;
pub mod engine;
pub mod folders;
pub mod game;
pub mod gamepad;
pub mod glyphs;
pub mod image;
pub mod input;
pub mod json;
pub mod keys;
pub mod live;
pub mod mach;
pub mod modules;
pub mod paint;
pub mod panel;
pub mod particles;
mod path;
pub mod picture;
pub mod pixel_font;
pub mod play;
pub mod players;
mod quick;
pub mod report;
pub mod resource;
pub mod shader;
pub mod sound;
pub mod sprite;
pub mod steps;
pub mod synth;
pub mod terminal;
pub mod text;
pub mod tilemap;
pub mod transform;
pub mod view;
