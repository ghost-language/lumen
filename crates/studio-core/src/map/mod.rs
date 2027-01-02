//! Maps: layers of tiles from a sheet, objects over them, and the files they are kept in.
//!
//! None of it knows of a window. A test presses and drags, and looks at the tiles that come out.

mod auto;
mod document;
mod draw;
mod file;
mod history;
mod model;
mod object;
mod paint;
mod patch;
mod paths;
mod set;
mod shape;
mod text;
mod tiled;
mod tiles;

pub use auto::Made;
pub use document::{MapDocument, MapTool, MapTools, Press, standing};
pub use draw::{Sheet, SheetError, Sheets, draw, tile_image};
pub use file::TilesFile;
pub use history::History;
pub use model::{
    Brush, Cell, Collision, Content, MAP_ENDING, MOST_PARALLAX, MOST_TILES, Map, MapLayer, NO_TINT,
    Stamp, Turn,
};
pub use object::{MOST_POINTS, MapObject, MapValue};
pub use paint::CELLS;
pub use patch::{Sides, fit};
pub use paths::{path_beside, path_from, path_in};
pub use set::TileDocument;
pub use shape::{Blocker, MOST_CORNERS, Ready, TileShape};
pub use tiled::{from_tiled, is_tiled, name_of};
pub use tiles::{Flag, Moving, Source, TILES_ENDING, Terrain, TileSet, checksum};
