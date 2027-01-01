//! Looks for a new version of Lumen Studio, and has it take the place of this one. All of it goes on in
//! a thread: it asks GitHub for the last release, as `install.sh` does, downloads the app and checks it
//! against the checksums of the release. The new app is put in place when this one ends, or at once
//! when somebody starts it again. How the two are exchanged is in `studio_core::update`.

use std::fs::File;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

use rune::{Tx, Waker};
use studio_chat::net::is_near;
use studio_chat::{Net, Trouble};
use studio_core::Settings;
use studio_core::update::{Updater, Version, archive_of, sum_of};

use crate::app::App;
use crate::app_icon::this_app;
use crate::view::settings::Page;

/// Has the program look for a new version and put it in place, without a window: `package_test.sh`
/// tries that with the real app.
pub const UPDATE: &str = "--update";
/// Where the releases are. Who tries this has others, on the same computer.
const RELEASES: &str = "https://github.com/ghost-language/lumen/releases";
const OTHERS: &str = "LUMEN_RELEASES";
/// The version that runs.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// How long after the start it looks first, and how long until it looks again.
const SOON: Duration = Duration::from_secs(8);
const LATER: Duration = Duration::from_secs(4 * 60 * 60);

/// How far it is.
#[derive(Clone, Debug, Default)]
pub enum State {
    /// Nobody has asked.
    #[default]
    Quiet,
    Looking,
    /// There is none that is newer.
    Newest,
    /// It is being downloaded: how much of it is there, up to one.
    Coming(Version, f32),
    /// It takes the place of this one when this one ends.
    Ready(Version, Updater),
    /// There is one that has to be installed by hand, as this app can't be exchanged.
    Offered(Version),
    /// Why it couldn't be found or had.
    Failed(String),
}

/// What is known of other versions.
#[derive(Default)]
pub struct Updating {
    pub state: State,
    told: Option<Receiver<State>>,
    /// When it looks the next time. Without one it never does by itself, as in a test.
    due: Option<Instant>,
}

/// What a thread needs to look.
struct Search {
    /// The app that runs, if it is in one.
    app: Option<PathBuf>,
    /// Where new ones are kept.
    folder: Option<PathBuf>,
    home: Option<PathBuf>,
    releases: String,
    version: String,
    /// Whether it asks the server, or only looks for what is here already.
    asks: bool,
    /// Whether a beta is good as well.
    takes_betas: bool,
}

impl Search {
    fn here(asks: bool, takes_betas: bool) -> Search {
        let others = std::env::var(OTHERS).ok().filter(|it| is_near(it));
        Search {
            app: this_app(),
            folder: Settings::place().map(|it| it.with_file_name("updates")),
            home: std::env::var_os("HOME").map(|it| PathBuf::from(it).join(".lumen")),
            releases: others.unwrap_or_else(|| RELEASES.to_owned()),
            version: VERSION.to_owned(),
            asks,
            takes_betas,
        }
    }

    fn updater(&self) -> Option<Updater> {
        let (app, folder) = self.app.as_ref().zip(self.folder.clone())?;
        Updater::of(app, &self.version, folder, self.home.clone())
    }

    /// Goes all the way, and says in between how far it is.
    fn run(&self, tell: &dyn Fn(State)) -> State {
        let updater = self.updater();
        let here = updater.as_ref().and_then(Updater::tidy);
        // Somebody may not want betas any more.
        let here = here.filter(|it| self.takes_betas || !it.is_beta()).zip(updater.clone());
        // One that was downloaded before is good also if there is no connection now.
        let here = here.map(|(version, updater)| State::Ready(version, updater));
        if !self.asks {
            return here.unwrap_or_default();
        }
        match self.ask(updater, here.as_ref(), tell) {
            Ok(state) => state,
            Err(why) => here.unwrap_or(State::Failed(why)),
        }
    }

    fn ask(
        &self,
        updater: Option<Updater>,
        here: Option<&State>,
        tell: &dyn Fn(State),
    ) -> Result<State, String> {
        let net = Net::new()?;
        let said = |why: Trouble| why.text;
        let newest = if self.takes_betas {
            let feed = net.text(&format!("{}.atom", self.releases)).map_err(said)?;
            Version::in_feed(&feed).first().copied()
        } else {
            // The last release sends whoever asks for it to its own page.
            let page = net.follow(&format!("{}/latest", self.releases)).map_err(said)?.0;
            Version::in_address(&page)
        };
        let version = newest.ok_or("there is no release yet")?;
        if !version.is_after(&self.version) {
            return Ok(State::Newest);
        }
        if let Some(State::Ready(ready, _)) = here
            && *ready == version
        {
            return Ok(here.cloned().unwrap_or_default());
        }
        let files = format!("{}/download/v{version}", self.releases);
        // A release is there some minutes before its downloads are, and the checksums are the last of
        // them. Until then it is as if it weren't there.
        let none = || here.cloned().unwrap_or(State::Newest);
        let Ok(sums) = net.text(&format!("{files}/checksums.txt")) else { return Ok(none()) };
        let Some(updater) = updater else { return Ok(State::Offered(version)) };
        let name = archive_of(version);
        let Some(sum) = sum_of(&sums, &name) else { return Ok(none()) };
        tell(State::Coming(version, 0.0));
        let part = updater.begin().map_err(|why| format!("the download can't be kept: {why}"))?;
        let load = || {
            let archive = part.join(&name);
            let mut file = File::create(&archive)
                .map_err(|why| format!("the download can't be kept: {why}"))?;
            let mut shown = 0;
            let found = net.save(&format!("{files}/{name}"), &mut file, |done| {
                let percent = (done * 100.0) as u32;
                if percent > shown {
                    shown = percent;
                    tell(State::Coming(version, done));
                }
            });
            if found.map_err(said)? != sum {
                return Err("the download is damaged".to_owned());
            }
            updater.unpack(&part, &archive, version)
        };
        let loaded = load();
        // It has another name by now if everything went well.
        _ = std::fs::remove_dir_all(&part);
        loaded.map(|()| State::Ready(version, updater.clone()))
    }
}

/// Whether somebody wants betas. Who has installed one does until they say otherwise, as they would
/// stay with it until the release.
pub fn takes_betas(settings: &Settings) -> bool {
    settings.takes_betas.unwrap_or(VERSION.contains('-'))
}

fn start(search: Search, waker: Option<Waker>) -> Receiver<State> {
    let (tell, told): (Sender<State>, _) = channel();
    thread::spawn(move || {
        let say = |state| {
            // Nobody waits for it when the window is closed.
            _ = tell.send(state);
            if let Some(waker) = &waker {
                waker();
            }
        };
        let end = search.run(&say);
        say(end);
    });
    told
}

/// Looks for a new version and puts it in place, for `--update`.
pub fn without_window() -> i32 {
    let settings = Settings::place().map(|it| Settings::read(&it)).unwrap_or_default();
    let found = Search::here(true, takes_betas(&settings)).run(&|_| {});
    let done = match found {
        State::Ready(version, updater) => updater.put_in_place(version).map(|_| version),
        State::Failed(why) => Err(why),
        _ => Err("there is no new version for this app".to_owned()),
    };
    match &done {
        Ok(version) => println!("updated to {version}"),
        Err(why) => eprintln!("can't update: {why}"),
    }
    i32::from(done.is_err())
}

impl Updating {
    /// For an app that somebody has started: it looks by itself from now on. One that was built from
    /// its source is in no app, and its version says nothing.
    pub fn at_start() -> Updating {
        let due = this_app().map(|_| Instant::now() + SOON);
        Updating { due, ..Updating::default() }
    }

    /// Whether something is going on.
    pub fn is_busy(&self) -> bool {
        self.told.is_some()
    }

    /// The one that only waits for this one to end.
    pub fn ready(&self) -> Option<Version> {
        match &self.state {
            State::Ready(version, _) => Some(*version),
            _ => None,
        }
    }
}

impl App {
    /// Looks for a new version when it is time, and hears how that goes.
    pub fn follow_update(&mut self, tx: &mut Tx) -> bool {
        let mut has_heard = false;
        while let Some(told) = &self.updating.told {
            match told.try_recv() {
                Ok(state) => self.updating.state = state,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.updating.told = None,
            }
            has_heard = true;
        }
        let Some(due) = self.updating.due else { return has_heard };
        let left = due.saturating_duration_since(Instant::now());
        if !left.is_zero() {
            tx.wake_after(left);
            return has_heard;
        }
        self.updating.due = Some(Instant::now() + LATER);
        tx.wake_after(LATER);
        // One that was downloaded before is offered also to those who only look themselves.
        if !self.updating.is_busy() {
            let asks = !self.settings.holds_updates;
            self.updating.told =
                Some(start(Search::here(asks, takes_betas(&self.settings)), self.waker()));
        }
        has_heard
    }

    /// Shows what is known, and looks for a new version now.
    pub fn check_for_updates(&mut self, tx: &mut Tx) {
        if self.updating.ready().is_some() {
            return self.restart_to_update(tx);
        }
        self.open_settings(Some(Page::About), tx);
        self.look_for_update();
    }

    pub fn look_for_update(&mut self) {
        if !self.updating.is_busy() {
            self.updating.state = State::Looking;
            self.updating.told =
                Some(start(Search::here(true, takes_betas(&self.settings)), self.waker()));
        }
    }

    /// Whether new versions are found and installed without being asked for.
    pub fn update_alone(&mut self, does: bool) {
        self.settings.holds_updates = !does;
        if does && self.updating.due.is_some() {
            self.updating.due = Some(Instant::now());
        }
    }

    /// Whether betas are found as well. Somebody who wants them wants to know right away whether there
    /// is one.
    pub fn take_betas(&mut self, does: bool) {
        self.settings.takes_betas = Some(does);
        if does {
            self.look_for_update();
        }
    }

    /// Ends this version and starts the new one, with the same game open.
    pub fn restart_to_update(&mut self, tx: &mut Tx) {
        let State::Ready(version, updater) = &self.updating.state else { return };
        if let Err(why) = updater.put_in_place(*version) {
            self.updating.state = State::Failed(why);
            return self.open_settings(Some(Page::About), tx);
        }
        self.updating = Updating::default();
        self.settings.is_coming_back = self.project.is_some();
        self.close();
        tx.relaunch();
    }

    /// Puts the new version in place while this one ends. If that can't be done it is offered again.
    pub fn leave_for_update(&mut self) {
        if self.settings.holds_updates {
            return;
        }
        if let State::Ready(version, updater) = std::mem::take(&mut self.updating.state)
            && let Err(why) = updater.put_in_place(version)
        {
            eprintln!("can't update: {why}");
        }
    }

    /// Looks as if it were that far, for a picture of the window.
    pub fn sample_update(&mut self, state: fn(Version, Updater) -> State) {
        let version = Version::of("9.1.0").expect("it is one");
        let nowhere = PathBuf::from("/nowhere");
        let updater = Updater {
            app: nowhere.clone(),
            version: VERSION.to_owned(),
            folder: nowhere,
            home: None,
        };
        self.updating.state = state(version, updater);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::fs;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::process::Command;

    /// An app in a folder of its own, and releases on this computer.
    struct Tried {
        at: PathBuf,
        search: Search,
    }

    fn make_app(app: &Path, version: &str) {
        let command = app.join("Contents/MacOS/lumen");
        fs::create_dir_all(command.parent().unwrap()).unwrap();
        fs::write(&command, format!("#!/bin/sh\necho lumen {version}\n")).unwrap();
        fs::set_permissions(&command, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A server with these files, whose last release is this version. Like GitHub's it has the
    /// files somewhere else than where they are asked for.
    fn serve(version: &'static str, files: Vec<(String, Vec<u8>)>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let here = format!("http://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = BufReader::new(stream.unwrap());
                let mut first = String::new();
                stream.read_line(&mut first).unwrap();
                let mut line = String::new();
                while stream.read_line(&mut line).unwrap() > 2 {
                    line.clear();
                }
                let path = first.split(' ').nth(1).unwrap();
                let head = |status: &str, more: &str, long: usize| {
                    format!(
                        "HTTP/1.1 {status}\r\n{more}Content-Length: {long}\r\nConnection: close\r\n\r\n"
                    )
                };
                let to = |path: String| head("302 Found", &format!("Location: {path}\r\n"), 0);
                let file = files.iter().find(|it| path.ends_with(&format!("/{}", it.0)));
                let mut body: &[u8] = &[];
                let feed = format!(
                    "<link href=\"https://x/releases/tag/v1.2.9\"/><link href=\"https://x/releases/tag/v{version}\"/>"
                );
                let head = if path == "/releases.atom" {
                    body = feed.as_bytes();
                    head("200 OK", "", body.len())
                } else if path == "/releases/latest" {
                    to(format!("/releases/tag/v{version}"))
                } else if path == format!("/releases/tag/v{version}") {
                    head("200 OK", "", 0)
                } else if let Some((name, bytes)) = file {
                    if path.starts_with("/assets/") {
                        body = bytes;
                        head("200 OK", "", body.len())
                    } else {
                        to(format!("/assets/{name}"))
                    }
                } else {
                    head("404 Not Found", "", 0)
                };
                let stream = stream.get_mut();
                _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body));
            }
        });
        format!("{here}/releases")
    }

    fn archive(at: &Path, version: &str) -> (String, Vec<u8>) {
        let made = at.join("made");
        make_app(&made.join("Lumen Studio.app"), version);
        let packed = at.join("packed");
        let mut tar = Command::new("tar");
        tar.arg("-czf").arg(&packed).arg("-C").arg(&made).arg("Lumen Studio.app");
        assert!(tar.status().unwrap().success());
        (archive_of(Version::of(version).unwrap()), fs::read(&packed).unwrap())
    }

    impl Tried {
        fn new(name: &str) -> Tried {
            let at =
                std::env::temp_dir().join(format!("lumen-updating-{name}-{}", std::process::id()));
            _ = fs::remove_dir_all(&at);
            let app = at.join("Applications/Lumen Studio.app");
            make_app(&app, "1.2.0");
            let search = Search {
                app: Some(app),
                folder: Some(at.join("updates")),
                home: None,
                releases: String::new(),
                version: "1.2.0".to_owned(),
                asks: true,
                takes_betas: false,
            };
            Tried { at, search }
        }

        /// What it finds if the release has the app with the checksum it has, or another one.
        fn release(&mut self, sum: Option<&str>) -> State {
            let file = archive(&self.at, "1.3.0");
            let real = rune_sum(&file.1);
            let sums = format!("{}  {}\n", sum.unwrap_or(&real), file.0);
            let files = vec![file, ("checksums.txt".to_owned(), sums.into_bytes())];
            self.search.releases = serve("1.3.0", files);
            self.search.run(&|_| {})
        }
    }

    impl Drop for Tried {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.at);
        }
    }

    /// As `install.sh` computes it.
    fn rune_sum(bytes: &[u8]) -> String {
        let at = std::env::temp_dir().join(format!("lumen-sum-{:?}", thread::current().id()));
        fs::write(&at, bytes).unwrap();
        let (program, more) = if cfg!(target_os = "macos") {
            ("shasum", &["-a", "256"][..])
        } else {
            ("sha256sum", &[][..])
        };
        let said = Command::new(program).args(more).arg(&at).output().unwrap();
        fs::remove_file(&at).unwrap();
        String::from_utf8(said.stdout).unwrap().split(' ').next().unwrap().to_owned()
    }

    #[test]
    fn a_new_version_is_downloaded_and_put_in_place() {
        let mut tried = Tried::new("new");
        let State::Ready(version, updater) = tried.release(None) else { panic!("not ready") };
        assert_eq!(version.to_string(), "1.3.0");

        // Without a connection, and without asking, it is there still.
        tried.search.releases = "http://127.0.0.1:1/releases".to_owned();
        assert!(matches!(tried.search.run(&|_| {}), State::Ready(it, _) if it == version));
        tried.search.asks = false;
        assert!(matches!(tried.search.run(&|_| {}), State::Ready(it, _) if it == version));

        assert_eq!(updater.put_in_place(version), Ok(true));
        let command = fs::read_to_string(updater.app.join("Contents/MacOS/lumen")).unwrap();
        assert!(command.contains("lumen 1.3.0"));
    }

    #[test]
    fn it_says_how_far_it_is() {
        let mut tried = Tried::new("far");
        let file = archive(&tried.at, "1.3.0");
        let sums = format!("{}  {}\n", rune_sum(&file.1), file.0).into_bytes();
        tried.search.releases = serve("1.3.0", vec![file, ("checksums.txt".to_owned(), sums)]);
        let told = RefCell::new(Vec::new());
        tried.search.run(&|state| {
            if let State::Coming(_, part) = state {
                told.borrow_mut().push(part);
            }
        });
        let told = told.into_inner();
        assert_eq!((told.first(), told.last()), (Some(&0.0), Some(&1.0)));
    }

    #[test]
    fn a_beta_is_only_for_who_wants_one() {
        let mut tried = Tried::new("beta");
        let file = archive(&tried.at, "2.0.0-beta.2");
        assert!(file.0.starts_with("lumen-studio_2.0.0-beta.2_darwin_"), "{}", file.0);
        let sums = format!("{}  {}\n", rune_sum(&file.1), file.0).into_bytes();
        let files = vec![file, ("checksums.txt".to_owned(), sums)];
        tried.search.releases = serve("2.0.0-beta.2", files);
        tried.search.version = "2.0.0-beta.1".to_owned();
        make_app(tried.search.app.as_ref().unwrap(), "2.0.0-beta.1");
        tried.search.takes_betas = true;
        let found = tried.search.run(&|_| {});
        let State::Ready(version, updater) = found else { panic!("not ready: {found:?}") };
        assert!(version.is_beta());
        assert_eq!(updater.put_in_place(version), Ok(true));
    }

    #[test]
    fn a_damaged_download_is_thrown_away() {
        let mut tried = Tried::new("damaged");
        let State::Failed(why) = tried.release(Some("0123")) else { panic!("it was taken") };
        assert_eq!(why, "the download is damaged");
        assert_eq!(fs::read_dir(tried.at.join("updates")).unwrap().count(), 0);
    }

    #[test]
    fn a_release_without_its_downloads_isnt_one_yet() {
        let mut tried = Tried::new("early");
        tried.search.releases = serve("1.3.0", Vec::new());
        assert!(matches!(tried.search.run(&|_| {}), State::Newest));
        tried.search.releases = serve("1.2.0", Vec::new());
        assert!(matches!(tried.search.run(&|_| {}), State::Newest));
    }

    #[test]
    fn an_app_that_cant_be_exchanged_is_told_of_it() {
        let mut tried = Tried::new("offered");
        tried.search.app = None;
        assert!(matches!(tried.release(None), State::Offered(_)));
        tried.search.releases = "http://127.0.0.1:1/releases".to_owned();
        assert!(matches!(tried.search.run(&|_| {}), State::Failed(_)));
    }
}
