//! The text that other programs can copy and paste, through Rune.

use rune_transfer::clipboard::native::send_request;
use rune_transfer::clipboard::{ClipboardContent, ClipboardWrite, Request};
use std::sync::mpsc;
use std::time::Duration;

/// How long another program may take to hand over its text.
const PATIENCE: Duration = Duration::from_millis(500);

/// The text that was copied last, or nothing if it is not text.
pub fn read() -> String {
    let (reply, answer) = mpsc::channel();
    if !send_request(Request::ReadFormatDirect { mime: "text/plain".to_owned(), reply }) {
        return String::new();
    }
    let bytes = answer.recv_timeout(PATIENCE).ok().flatten().unwrap_or_default();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Copies a text.
pub fn write(text: String) -> Result<(), String> {
    let copy = ClipboardWrite::new(ClipboardContent::new(text));
    if send_request(Request::Write(copy, None)) {
        Ok(())
    } else {
        Err("there is no clipboard".to_owned())
    }
}
