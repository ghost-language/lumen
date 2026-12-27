//! The Lumens that games for other systems are made of.
//!
//! A game that is made is a copy of Lumen with the game in it, so one for Windows needs the Lumen
//! for Windows. Lumen Studio has them all in it, in a folder named `players`.

use std::path::{Path, PathBuf};

/// A system that games are made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    /// Every Mac, whichever processor it has.
    Mac,
    /// Windows of 64 bits.
    Windows,
    /// Linux of 64 bits, on processors as Intel and AMD make them.
    Linux,
}

impl System {
    /// Each of them.
    pub const ALL: [System; 3] = [System::Mac, System::Windows, System::Linux];

    /// The one that this program runs on.
    pub const HERE: System = if cfg!(target_os = "macos") {
        System::Mac
    } else if cfg!(windows) {
        System::Windows
    } else {
        System::Linux
    };

    /// What it is called.
    pub fn name(self) -> &'static str {
        match self {
            System::Mac => "macOS",
            System::Windows => "Windows",
            System::Linux => "Linux",
        }
    }

    /// What it is called in a command.
    pub fn word(self) -> &'static str {
        match self {
            System::Mac => "mac",
            System::Windows => "windows",
            System::Linux => "linux",
        }
    }

    /// How the name of a game for it ends.
    pub fn ending(self) -> &'static str {
        match self {
            System::Mac => ".app",
            System::Windows => ".exe",
            System::Linux => ".x86_64",
        }
    }

    /// The system that a program is for, if it is one of these.
    pub fn of(program: &[u8]) -> Option<System> {
        if program.starts_with(b"MZ") {
            Some(System::Windows)
        } else if program.starts_with(b"\x7fELF") {
            Some(System::Linux)
        } else if crate::mach::is(program) || crate::mach::is_universal(program) {
            Some(System::Mac)
        } else {
            None
        }
    }

    /// What its Lumen is called in the folder of them.
    fn file(self) -> &'static str {
        match self {
            System::Mac => "lumen-mac",
            System::Windows => "lumen-windows.exe",
            System::Linux => "lumen-linux",
        }
    }
}

/// The Lumen for a system, where `own` is the one for this computer. The others are beside it, or
/// where an app for the Mac has what isn't run.
pub fn find(system: System, own: &Path) -> Option<PathBuf> {
    if system == System::HERE {
        return own.is_file().then(|| own.to_owned());
    }
    let own = own.canonicalize().ok()?;
    let folder = own.parent()?;
    ["players", "../players", "../Resources/players"]
        .into_iter()
        .map(|players| folder.join(players).join(system.file()))
        .find(|player| player.is_file())
}

/// Whether a Lumen for the Mac runs on both kinds of them, and not only on the one it is on.
pub fn is_for_every_mac(player: &Path) -> bool {
    let mut start = [0; 8];
    std::fs::File::open(player)
        .and_then(|mut file| std::io::Read::read_exact(&mut file, &mut start))
        .is_ok_and(|()| crate::mach::is_universal(&start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_other_systems_are_beside_it_or_in_its_app() {
        let folder = std::env::temp_dir().join(format!("lumen-players-{}", std::process::id()));
        let other = if System::HERE == System::Windows { System::Linux } else { System::Windows };
        let own = folder.join("Contents/MacOS/lumen");
        std::fs::create_dir_all(own.parent().unwrap()).unwrap();
        assert_eq!(find(System::HERE, &own), None);
        std::fs::write(&own, "").unwrap();
        assert_eq!(find(System::HERE, &own), Some(own.clone()));
        assert_eq!(find(other, &own), None);
        for place in ["Contents/Resources/players", "Contents/players", "Contents/MacOS/players"] {
            let place = folder.join(place);
            std::fs::create_dir_all(&place).unwrap();
            std::fs::write(place.join(other.file()), "").unwrap();
            let found = find(other, &own).unwrap().canonicalize().unwrap();
            assert_eq!(found, place.join(other.file()).canonicalize().unwrap());
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_program_is_for_the_system_that_its_start_says() {
        for (start, system) in [
            (&b"MZ and more"[..], Some(System::Windows)),
            (b"\x7fELF", Some(System::Linux)),
            (&[0xcf, 0xfa, 0xed, 0xfe], Some(System::Mac)),
            (&[0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 2], Some(System::Mac)),
            // A class of Java.
            (&[0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 65], None),
            (b"#!/bin/sh", None),
        ] {
            assert_eq!(System::of(start), system);
        }
    }
}
