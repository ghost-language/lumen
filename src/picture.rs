//! Reads and writes picture files.

use crate::{archive, sprite};
use rune_codecs::{DecodeLimits, gif, png};

/// Red, green, blue and alpha of each pixel, with how many there are across and
/// down.
pub type Pixels = (u32, u32, Vec<u8>);

/// Reads a PNG, a JPEG, a GIF, of which it is the first frame, or a sprite, of which it is
/// the sheet with every frame.
pub fn decode(bytes: &[u8]) -> Result<Pixels, String> {
    if bytes.starts_with(b"\x89PNG") {
        let picture =
            png::decode_rgba8(bytes, DecodeLimits::default()).map_err(|why| why.to_string())?;
        return Ok((picture.info.width, picture.info.height, picture.pixels));
    }
    if bytes.starts_with(b"\xff\xd8") {
        let picture =
            rune_jpeg::decode_rgba8(bytes, Default::default()).map_err(|why| why.to_string())?;
        return Ok((picture.info.width, picture.info.height, picture.pixels));
    }
    if bytes.starts_with(b"GIF8") {
        let done = gif::decode_first_frame_rgba8(bytes, DecodeLimits::default());
        let (_, picture) = done.map_err(|why| why.to_string())?;
        return Ok((picture.info.width.into(), picture.info.height.into(), picture.pixels));
    }
    if archive::is_zip(bytes) {
        return sprite::sheet(bytes);
    }
    Err("it is not a PNG, JPEG or GIF picture, nor a sprite".to_owned())
}

/// Writes a PNG.
pub fn encode(width: u32, height: u32, pixels: &[u8]) -> Result<Vec<u8>, String> {
    png::encode_rgba8(width, height, pixels).map_err(|why| why.to_string())
}
