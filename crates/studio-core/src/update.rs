//! Puts a new version of Lumen Studio in the place of the one that runs. Finding and downloading it
//! is for whoever has a connection: this knows which version is newer, whether a download is whole,
//! and how an app is exchanged so that there is always one.
//!
//! Only an app on a Mac can do that so far, as only for Macs there is a download.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// Where `lumen` is in an app, and what games for other systems are made of.
const COMMAND: &str = "Contents/MacOS/lumen";
const PLAYERS: &str = "Contents/Resources/players";
/// What the app is called in an archive.
const APP: &str = "Lumen Studio.app";
/// How a folder begins that isn't done yet.
const PART: &str = "part-";
/// After this long nobody works on such a folder any more.
const OLD: Duration = Duration::from_secs(24 * 60 * 60);

/// A version: three numbers, and which beta of them it is. Betas are only offered to who wants them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    numbers: [u32; 3],
    stage: Stage,
}

/// How far a version is, in the order that they come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Alpha(u32),
    Beta(u32),
    Candidate(u32),
    Released,
}

impl Stage {
    fn of(text: &str) -> Option<Stage> {
        let (name, number) = text.split_once('.')?;
        let number = number_of(number)?;
        match name {
            "alpha" => Some(Stage::Alpha(number)),
            "beta" => Some(Stage::Beta(number)),
            "rc" => Some(Stage::Candidate(number)),
            _ => None,
        }
    }
}

fn number_of(text: &str) -> Option<u32> {
    text.bytes().all(|it| it.is_ascii_digit()).then(|| text.parse().ok())?
}

impl Version {
    /// The one that is written like that, with or without a `v` before it.
    pub fn of(text: &str) -> Option<Version> {
        let text = text.strip_prefix('v').unwrap_or(text);
        let (text, stage) = match text.split_once('-') {
            Some((text, stage)) => (text, Stage::of(stage)?),
            None => (text, Stage::Released),
        };
        let mut parts = text.split('.');
        let mut next = || parts.next().and_then(number_of);
        let numbers = [next()?, next()?, next()?];
        parts.next().is_none().then_some(Version { numbers, stage })
    }

    /// Whether it comes before a release.
    pub fn is_beta(self) -> bool {
        self.stage != Stage::Released
    }

    /// The one in the address of a release, which is where `releases/latest` leads to.
    pub fn in_address(url: &str) -> Option<Version> {
        Version::of(url.rsplit_once("/releases/tag/")?.1)
    }

    /// All that are in the feed of the releases, from the newest on. GitHub lists them as they were
    /// made, and a small release can come after the beta of a large one.
    pub fn in_feed(feed: &str) -> Vec<Version> {
        let links = feed.split("/releases/tag/").skip(1);
        let mut all: Vec<Version> =
            links.filter_map(|it| Version::of(it.split(['"', '&', '<']).next()?)).collect();
        all.sort_unstable_by(|one, other| other.cmp(one));
        all.dedup();
        all
    }

    /// Whether this is newer than another version. Of one that is written in a way of its own only
    /// the numbers count, as if it came before its release.
    pub fn is_after(self, other: &str) -> bool {
        let number = other.split_once('-').map_or(other, |it| it.0);
        match (Version::of(other), Version::of(number)) {
            (Some(other), _) => self > other,
            (None, Some(number)) => self >= number,
            _ => false,
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.numbers;
        write!(to, "{major}.{minor}.{patch}")?;
        match self.stage {
            Stage::Alpha(number) => write!(to, "-alpha.{number}"),
            Stage::Beta(number) => write!(to, "-beta.{number}"),
            Stage::Candidate(number) => write!(to, "-rc.{number}"),
            Stage::Released => Ok(()),
        }
    }
}

/// What the download of a version is called for this kind of Mac.
pub fn archive_of(version: Version) -> String {
    let kind = if cfg!(target_arch = "aarch64") { "arm64" } else { "amd64" };
    format!("lumen-studio_{version}_darwin_{kind}.tar.gz")
}

/// The checksum of a file in the list of a release, which `sha256sum` has written.
pub fn sum_of<'a>(list: &'a str, name: &str) -> Option<&'a str> {
    list.lines().find_map(|line| {
        let (sum, file) = line.split_once(char::is_whitespace)?;
        (file.trim_start().trim_start_matches('*') == name).then_some(sum)
    })
}

/// The app that can be exchanged, and where new ones are kept until then.
#[derive(Clone, Debug)]
pub struct Updater {
    /// The app that runs: `/Applications/Lumen Studio.app`.
    pub app: PathBuf,
    /// Its own version.
    pub version: String,
    /// The folder for what was downloaded.
    pub folder: PathBuf,
    /// The folder that `install.sh` has put the `lumen` command in, which is exchanged as well.
    pub home: Option<PathBuf>,
}

impl Updater {
    /// The one for an app. An app that was opened in its disk image can't be exchanged, and neither
    /// can one that macOS runs from a hidden copy, or one in a folder of somebody else.
    pub fn of(
        app: &Path,
        version: &str,
        folder: PathBuf,
        home: Option<PathBuf>,
    ) -> Option<Updater> {
        let is_copy = app.components().any(|it| it.as_os_str() == "AppTranslocation");
        if is_copy || !is_writable(app.parent()?) {
            return None;
        }
        Some(Updater { app: app.to_owned(), version: version.to_owned(), folder, home })
    }

    /// Where a new one is, once it is whole.
    pub fn place_of(&self, version: Version) -> PathBuf {
        self.folder.join(version.to_string()).join(APP)
    }

    /// The newest one that was downloaded before and never took the place of this one. What is
    /// of no use any more is deleted.
    pub fn tidy(&self) -> Option<Version> {
        let mut found: Option<Version> = None;
        for entry in fs::read_dir(&self.folder).ok()?.flatten() {
            let name = entry.file_name();
            let version = name.to_str().and_then(Version::of);
            let is_new = version.is_some_and(|it| it.is_after(&self.version));
            // Another Lumen Studio may be at work on it.
            let is_coming = name.to_string_lossy().starts_with(PART) && !is_old(&entry);
            if is_new {
                let (older, newer) = (found.min(version), found.max(version));
                if let Some(older) = older {
                    _ = fs::remove_dir_all(self.folder.join(older.to_string()));
                }
                found = newer;
            } else if !is_coming {
                _ = fs::remove_dir_all(entry.path());
            }
        }
        found
    }

    /// A folder to download to, which nobody else has.
    pub fn begin(&self) -> io::Result<PathBuf> {
        let part = self.folder.join(format!("{PART}{}", std::process::id()));
        _ = fs::remove_dir_all(&part);
        fs::create_dir_all(&part)?;
        Ok(part)
    }

    /// Unpacks an archive in such a folder, and keeps the app if it is the version that it should be
    /// and runs on this computer.
    pub fn unpack(&self, part: &Path, archive: &Path, version: Version) -> Result<(), String> {
        let broken = |why: &dyn fmt::Display| format!("can't unpack the download: {why}");
        let mut tar = Command::new("tar");
        tar.arg("-xzf").arg(archive).arg("-C").arg(part);
        let done = tar.output().map_err(|why| broken(&why))?;
        if !done.status.success() {
            return Err(broken(&String::from_utf8_lossy(&done.stderr).trim()));
        }
        if version_of(&part.join(APP).join(COMMAND)) != Some(version.to_string()) {
            return Err(format!("version {version} doesn't run on this computer"));
        }
        _ = fs::remove_file(archive);
        let to = self.folder.join(version.to_string());
        _ = fs::remove_dir_all(&to);
        fs::rename(part, &to).map_err(|why| broken(&why))
    }

    /// Puts a new one in the place of the app, which goes on running: nothing that it needs is read
    /// from its folder later. Answers whether it did, as somebody else may have been faster.
    pub fn put_in_place(&self, version: Version) -> Result<bool, String> {
        let from = self.place_of(version);
        // `install.sh` or another Lumen Studio can have exchanged the app since this one started.
        if !from.is_dir() || version_of(&self.app.join(COMMAND)).as_ref() != Some(&self.version) {
            return Ok(false);
        }
        let beside = |what: &str| {
            self.app.with_file_name(format!(".lumen-studio-{what}-{}", std::process::id()))
        };
        let (new, old) = (beside("new"), beside("old"));
        let exchange = || {
            move_to(&from, &new)?;
            fs::rename(&self.app, &old)?;
            fs::rename(&new, &self.app).inspect_err(|_| _ = fs::rename(&old, &self.app))
        };
        let done: io::Result<()> = exchange();
        _ = fs::remove_dir_all(&new);
        if let Err(why) = done {
            return Err(format!("can't replace `{}`: {why}", self.app.display()));
        }
        _ = fs::remove_dir_all(&old);
        _ = fs::remove_dir_all(self.folder.join(version.to_string()));
        self.exchange_command();
        Ok(true)
    }

    /// The `lumen` of the terminal is as new as the app, if it came with it. One that is another
    /// version was chosen by somebody.
    fn exchange_command(&self) {
        let Some(home) = &self.home else { return };
        let command = home.join("bin/lumen");
        if version_of(&command).as_ref() != Some(&self.version) {
            return;
        }
        let new = home.join(format!("bin/.lumen-{}", std::process::id()));
        let done = fs::copy(self.app.join(COMMAND), &new).and_then(|_| fs::rename(&new, &command));
        if done.is_err() {
            _ = fs::remove_file(&new);
            return;
        }
        let (from, to) = (self.app.join(PLAYERS), home.join("players"));
        _ = fs::remove_dir_all(&to);
        if from.is_dir() {
            _ = copy(&from, &to);
        }
    }
}

/// What a `lumen` says it is.
fn version_of(command: &Path) -> Option<String> {
    let said = Command::new(command).arg("-v").output().ok()?;
    let said = String::from_utf8(said.stdout).ok()?;
    Some(said.trim().strip_prefix("lumen ")?.to_owned())
}

/// Whether something can be made in a folder. Asking for its rights wouldn't tell all that a Mac
/// may have against it.
fn is_writable(folder: &Path) -> bool {
    let probe = folder.join(format!(".lumen-studio-{}", std::process::id()));
    fs::create_dir(&probe).and_then(|()| fs::remove_dir(&probe)).is_ok()
}

fn is_old(entry: &fs::DirEntry) -> bool {
    let changed = entry.metadata().and_then(|it| it.modified());
    changed.is_ok_and(|it| it.elapsed().is_ok_and(|it| it > OLD))
}

/// Moves a folder, also to another disk.
fn move_to(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to).or_else(|_| copy(from, to))
}

/// Copies a folder with its links and rights, which an app can't do without.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let done = Command::new("cp").arg("-Rp").arg(from).arg(to).output()?;
    if done.status.success() {
        return Ok(());
    }
    Err(io::Error::other(String::from_utf8_lossy(&done.stderr).trim().to_owned()))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// An app whose `lumen` says that it is some version.
    fn make_app(app: &Path, version: &str) {
        for folder in [COMMAND, PLAYERS].map(|it| app.join(it)) {
            fs::create_dir_all(folder.parent().unwrap()).unwrap();
        }
        fs::create_dir_all(app.join(PLAYERS)).unwrap();
        fs::write(app.join(PLAYERS).join("lumen-linux"), version).unwrap();
        make_command(&app.join(COMMAND), version);
    }

    fn make_command(at: &Path, version: &str) {
        fs::write(at, format!("#!/bin/sh\necho lumen {version}\n")).unwrap();
        fs::set_permissions(at, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Version 1.2.0 in a folder of its own, and an archive with the next one.
    fn installed(name: &str) -> (PathBuf, Updater) {
        let at = std::env::temp_dir().join(format!("lumen-update-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&at);
        make_app(&at.join("Applications").join(APP), "1.2.0");
        fs::create_dir_all(at.join("home/bin")).unwrap();
        make_command(&at.join("home/bin/lumen"), "1.2.0");
        let app = at.join("Applications").join(APP);
        let updater = Updater::of(&app, "1.2.0", at.join("updates"), Some(at.join("home")));
        (at, updater.unwrap())
    }

    fn archive(updater: &Updater, version: &str) -> (PathBuf, PathBuf) {
        let part = updater.begin().unwrap();
        let made = part.join("made");
        make_app(&made.join(APP), version);
        let archive = part.join("new.tar.gz");
        let mut tar = Command::new("tar");
        tar.arg("-czf").arg(&archive).arg("-C").arg(&made).arg(APP);
        assert!(tar.status().unwrap().success());
        fs::remove_dir_all(&made).unwrap();
        (part, archive)
    }

    fn version(text: &str) -> Version {
        Version::of(text).unwrap()
    }

    #[test]
    fn a_newer_version_is_found_and_nothing_else() {
        assert_eq!(version("v1.10.2").to_string(), "1.10.2");
        for wrong in
            ["", "1.2", "1.2.3.4", "1.2.x", "1.2.0-beta", "1.2.0-new.1", "+1.2.3", "latest"]
        {
            assert_eq!(Version::of(wrong), None, "{wrong}");
        }
        assert!(version("1.10.0").is_after("1.9.9"));
        let order =
            ["1.3.0", "2.0.0-alpha.3", "2.0.0-beta.2", "2.0.0-beta.10", "2.0.0-rc.1", "2.0.0"];
        for pair in order.windows(2) {
            assert!(version(pair[1]).is_after(pair[0]), "{pair:?}");
            assert!(!version(pair[0]).is_after(pair[1]), "{pair:?}");
            assert_eq!(version(pair[0]).to_string(), pair[0]);
        }
        assert!(version("1.2.0").is_after("1.2.0-mine"));
        let feed = "<a href=\"…/releases/tag/v1.3.1\"/><a href=\"…/releases/tag/v2.0.0-beta.1\"/>";
        assert_eq!(Version::in_feed(feed), [version("2.0.0-beta.1"), version("1.3.1")]);
        for other in ["1.2.0", "1.2.1", "2.0.0", "1.3.0-beta", "strange"] {
            assert!(!version("1.2.0").is_after(other), "{other}");
        }
        let page = "https://github.com/ghost-language/lumen/releases/tag/v1.3.0";
        assert_eq!(Version::in_address(page), Some(version("1.3.0")));
        assert_eq!(Version::in_address("https://github.com/ghost-language/lumen/releases"), None);
    }

    #[test]
    fn a_checksum_is_of_exactly_that_file() {
        let list =
            "aa  lumen_1.2.0_darwin_arm64.tar.gz\nbb *lumen-studio_1.2.0_darwin_arm64.tar.gz\n";
        assert_eq!(sum_of(list, "lumen-studio_1.2.0_darwin_arm64.tar.gz"), Some("bb"));
        assert_eq!(sum_of(list, "studio_1.2.0_darwin_arm64.tar.gz"), None);
    }

    #[test]
    fn a_new_app_takes_the_place_of_the_old_one() {
        let (at, updater) = installed("place");
        let (part, archive) = archive(&updater, "1.3.0");
        updater.unpack(&part, &archive, version("1.3.0")).unwrap();
        assert_eq!(updater.tidy(), Some(version("1.3.0")));
        // Until then everything is as it was.
        assert_eq!(version_of(&updater.app.join(COMMAND)).unwrap(), "1.2.0");

        assert_eq!(updater.put_in_place(version("1.3.0")), Ok(true));
        assert_eq!(version_of(&updater.app.join(COMMAND)).unwrap(), "1.3.0");
        assert_eq!(version_of(&at.join("home/bin/lumen")).unwrap(), "1.3.0");
        assert_eq!(fs::read(at.join("home/players/lumen-linux")).unwrap(), b"1.3.0");
        // Nothing is left of it, and a second time there is nothing to do.
        assert_eq!(fs::read_dir(at.join("Applications")).unwrap().count(), 1);
        assert_eq!(fs::read_dir(at.join("updates")).unwrap().count(), 0);
        assert_eq!(updater.put_in_place(version("1.3.0")), Ok(false));
        fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn what_somebody_else_has_installed_stays() {
        let (at, updater) = installed("other");
        let (part, archive) = archive(&updater, "1.3.0");
        updater.unpack(&part, &archive, version("1.3.0")).unwrap();
        make_command(&at.join("home/bin/lumen"), "1.1.0");
        make_command(&updater.app.join(COMMAND), "1.4.0");
        assert_eq!(updater.put_in_place(version("1.3.0")), Ok(false));
        assert_eq!(version_of(&updater.app.join(COMMAND)).unwrap(), "1.4.0");

        make_command(&updater.app.join(COMMAND), "1.2.0");
        assert_eq!(updater.put_in_place(version("1.3.0")), Ok(true));
        assert_eq!(version_of(&at.join("home/bin/lumen")).unwrap(), "1.1.0");
        fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn a_download_that_is_wrong_changes_nothing() {
        let (at, updater) = installed("wrong");
        let (part, other) = archive(&updater, "1.2.5");
        let why = updater.unpack(&part, &other, version("1.3.0")).unwrap_err();
        assert_eq!(why, "version 1.3.0 doesn't run on this computer");
        fs::write(&other, "no archive").unwrap();
        let why = updater.unpack(&part, &other, version("1.3.0")).unwrap_err();
        assert!(why.starts_with("can't unpack the download: "), "{why}");
        assert_eq!(updater.tidy(), None);
        assert_eq!(updater.put_in_place(version("1.3.0")), Ok(false));
        assert_eq!(version_of(&updater.app.join(COMMAND)).unwrap(), "1.2.0");
        fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn only_the_newest_that_was_downloaded_is_kept() {
        let (at, updater) = installed("tidy");
        for name in ["1.1.0", "1.2.0", "1.3.0", "1.10.0", "1.4.0", "part-1", "rest"] {
            fs::create_dir_all(updater.folder.join(name)).unwrap();
        }
        assert_eq!(updater.tidy(), Some(version("1.10.0")));
        let left = fs::read_dir(&updater.folder).unwrap().flatten();
        let mut left: Vec<String> = left.map(|it| it.file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["1.10.0", "part-1"]);
        fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn an_app_that_cant_be_exchanged_isnt() {
        let (at, updater) = installed("where");
        let hidden = at.join("AppTranslocation").join(APP);
        make_app(&hidden, "1.2.0");
        for app in [hidden, at.join("nowhere").join(APP)] {
            assert!(Updater::of(&app, "1.2.0", updater.folder.clone(), None).is_none());
        }
        fs::remove_dir_all(at).unwrap();
    }
}
