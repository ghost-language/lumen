//! The names of keys. A key is named for where it is on a keyboard rather than for
//! what it types, so that a game's keys are in the same place on every one.

use rune_window::keyboard::KeyCode;

macro_rules! keys {
    ($($code:ident $name:literal)*) => {
        /// Every name.
        pub const NAMES: &[&str] = &[$($name),*];

        /// The name of a key, if a game can know it.
        pub fn name(code: KeyCode) -> Option<&'static str> {
            match code {
                $(KeyCode::$code => Some($name),)*
                _ => None,
            }
        }
    };
}

keys! {
    KeyA "A" KeyB "B" KeyC "C" KeyD "D" KeyE "E" KeyF "F" KeyG "G" KeyH "H" KeyI "I"
    KeyJ "J" KeyK "K" KeyL "L" KeyM "M" KeyN "N" KeyO "O" KeyP "P" KeyQ "Q" KeyR "R"
    KeyS "S" KeyT "T" KeyU "U" KeyV "V" KeyW "W" KeyX "X" KeyY "Y" KeyZ "Z"
    Digit1 "1" Digit2 "2" Digit3 "3" Digit4 "4" Digit5 "5"
    Digit6 "6" Digit7 "7" Digit8 "8" Digit9 "9" Digit0 "0"
    Enter "Return" Escape "Escape" Backspace "Backspace" Tab "Tab" Space "Space"
    Minus "-" Equal "=" BracketLeft "[" BracketRight "]" Backslash "\\" IntlBackslash "#"
    Semicolon ";" Quote "'" Backquote "`" Comma "," Period "." Slash "/"
    CapsLock "CapsLock" PrintScreen "PrintScreen" ScrollLock "ScrollLock" Pause "Pause"
    F1 "F1" F2 "F2" F3 "F3" F4 "F4" F5 "F5" F6 "F6" F7 "F7" F8 "F8" F9 "F9" F10 "F10"
    F11 "F11" F12 "F12" F13 "F13" F14 "F14" F15 "F15" F16 "F16" F17 "F17" F18 "F18"
    F19 "F19" F20 "F20" F21 "F21" F22 "F22" F23 "F23" F24 "F24"
    Insert "Insert" Home "Home" PageUp "PageUp" Delete "Delete" End "End" PageDown "PageDown"
    ArrowRight "Right" ArrowLeft "Left" ArrowDown "Down" ArrowUp "Up"
    NumLock "Numlock" NumpadDivide "Keypad /" NumpadMultiply "Keypad *" NumpadSubtract "Keypad -"
    NumpadAdd "Keypad +" NumpadEnter "Keypad Enter" NumpadEqual "Keypad =" NumpadDecimal "Keypad ."
    NumpadComma "Keypad ," NumpadParenLeft "Keypad (" NumpadParenRight "Keypad )"
    NumpadBackspace "Keypad Backspace" NumpadClear "Keypad Clear"
    Numpad1 "Keypad 1" Numpad2 "Keypad 2" Numpad3 "Keypad 3" Numpad4 "Keypad 4" Numpad5 "Keypad 5"
    Numpad6 "Keypad 6" Numpad7 "Keypad 7" Numpad8 "Keypad 8" Numpad9 "Keypad 9" Numpad0 "Keypad 0"
    ContextMenu "Application" Power "Power" Help "Help" Select "Select" Again "Again" Undo "Undo"
    Cut "Cut" Copy "Copy" Paste "Paste" Find "Find"
    AudioVolumeMute "Mute" AudioVolumeUp "VolumeUp" AudioVolumeDown "VolumeDown"
    ControlLeft "Left Ctrl" ShiftLeft "Left Shift" AltLeft "Left Alt" SuperLeft "Left GUI"
    ControlRight "Right Ctrl" ShiftRight "Right Shift" AltRight "Right Alt" SuperRight "Right GUI"
    MediaTrackNext "AudioNext" MediaTrackPrevious "AudioPrev" MediaStop "AudioStop" MediaPlayPause "AudioPlay"
    BrowserSearch "AC Search" BrowserHome "AC Home" BrowserBack "AC Back" BrowserForward "AC Forward"
    BrowserStop "AC Stop" BrowserRefresh "AC Refresh" BrowserFavorites "AC Bookmarks"
    Eject "Eject" Sleep "Sleep"
}

/// The key that a game means, however it writes its capitals.
pub fn find(name: &str) -> Option<&'static str> {
    NAMES.iter().copied().find(|known| known.eq_ignore_ascii_case(name))
}
