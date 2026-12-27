//! Signing in with an account, where a provider offers that to other apps.
//!
//! The browser shows the page of the provider. That sends the browser on to an address on this
//! computer, where [`Visit`] waits for it, with a code that only the one can use who has asked.

use crate::net::{Kind, Net, Trouble, secret_bytes};
use crate::provider::Secret;
use lumen_tools::base64;
use lumen_tools::values::{object, text};
use rune_http::Request;
use rune_json::Value;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How long one can take to sign in.
const PATIENCE: Duration = Duration::from_secs(600);
/// How long before its end a login is renewed, in seconds.
const EARLY: u64 = 300;
/// What ChatGPT knows an app by that it doesn't know yet.
const NEW_APP: &str = "dynamic_agent_client";
const SCOPES: &str =
    "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
/// What allows an app to use the plan.
const USE_PLAN: &str = "chatgpt.tokens.use.direct";
const RESOURCE: &str = "https://api.openai.com/v1";

/// Where one can sign in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    /// The plan of ChatGPT is used.
    ChatGpt,
    /// It makes a key.
    OpenRouter,
}

impl Site {
    /// What the button says.
    pub fn title(self) -> &'static str {
        match self {
            Site::ChatGpt => "Continue with ChatGPT",
            Site::OpenRouter => "Sign In with OpenRouter",
        }
    }

    /// Where its pages are.
    fn home(self) -> &'static str {
        match self {
            Site::ChatGpt => "https://auth.openai.com",
            Site::OpenRouter => "https://openrouter.ai",
        }
    }
}

/// What this copy of the app is known by at ChatGPT. It is no secret, and is kept also when
/// somebody signs out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Known {
    /// A name for this computer, made up here.
    pub host: String,
    /// The name that the app was given there, if it has one.
    pub client: Option<String>,
}

impl Known {
    /// A copy that nobody knows yet.
    pub fn new() -> Result<Known, String> {
        Ok(Known { host: format!("lumen-{}", word(&secret_bytes::<16>()?)), client: None })
    }
}

/// What came of signing in to ChatGPT.
#[derive(Clone, PartialEq)]
pub struct Login {
    /// What opens it for an hour.
    pub access: String,
    /// What gets the next one, once.
    refresh: String,
    /// What the app is called there.
    pub client: String,
    /// When it ends, in seconds since 1970.
    until: u64,
    /// Whose it is, as people know it.
    pub account: String,
    /// Where it is from.
    home: String,
}

impl Login {
    pub(crate) fn to_json(&self) -> Value {
        object([
            ("access", self.access.as_str().into()),
            ("refresh", self.refresh.as_str().into()),
            ("client", self.client.as_str().into()),
            ("until", self.until.into()),
            ("account", self.account.as_str().into()),
            ("home", self.home.as_str().into()),
        ])
    }

    pub(crate) fn of_json(from: &Value) -> Option<Login> {
        let word = |name: &str| text(from, name).map(str::to_owned);
        Some(Login {
            access: word("access")?,
            refresh: word("refresh")?,
            client: word("client")?,
            until: from.get("until").and_then(Value::as_u64)?,
            account: word("account").unwrap_or_default(),
            home: word("home")?,
        })
    }

    pub(crate) fn is_old(&self) -> bool {
        now() + EARLY >= self.until
    }

    /// The next one.
    pub(crate) fn renewed(&self, net: &Net) -> Result<Login, Trouble> {
        let fields = [
            ("grant_type", "refresh_token"),
            ("client_id", &self.client),
            ("refresh_token", &self.refresh),
            ("resource", RESOURCE),
        ];
        let answer = net.json(&form(&token(&self.home), &fields)).map_err(|why| {
            let is_over = matches!(why.kind, Kind::Request | Kind::Key);
            let over = || Trouble::new(Kind::Key, "you have been signed out. Sign in again");
            if is_over { over() } else { why }
        })?;
        let mut next = self.clone();
        next.take(&answer).ok_or_else(strange)?;
        Ok(next)
    }

    fn take(&mut self, answer: &Value) -> Option<()> {
        text(answer, "access_token")?.clone_into(&mut self.access);
        if let Some(refresh) = text(answer, "refresh_token") {
            refresh.clone_into(&mut self.refresh);
        }
        self.until = now() + answer.get("expires_in").and_then(Value::as_u64).unwrap_or(3600);
        Some(())
    }

    /// Ends it, so that nobody can use it any more.
    pub fn end(&self, net: &Net) -> Result<(), Trouble> {
        let about = format!("{}/.well-known/openid-configuration", self.home);
        let about = net.json(&Request::get(about))?;
        let url = text(&about, "revocation_endpoint").ok_or_else(strange)?;
        let fields = [
            ("token", self.refresh.as_str()),
            ("token_type_hint", "refresh_token"),
            ("client_id", &self.client),
        ];
        let answer = net.send(&form(url, &fields))?;
        match answer.status() {
            200..300 => Ok(()),
            status => Err(Trouble::of(status, "")),
        }
    }
}

/// Somebody who is on the way to a page and back.
pub struct Visit {
    /// The page to open in the browser.
    pub page: String,
    site: Site,
    home: String,
    /// The name of the app there, if it has one.
    known: Known,
    listener: TcpListener,
    /// The address on this computer.
    back: String,
    /// What only this visit knows, and what has to come back with it.
    verifier: String,
    state: String,
    nonce: String,
}

impl Visit {
    /// Begins one.
    pub fn new(site: Site, known: &Known) -> Result<Visit, String> {
        Visit::at(site, site.home(), known)
    }

    /// Begins one at pages that are somewhere else, for a test.
    #[doc(hidden)]
    pub fn at(site: Site, home: &str, known: &Known) -> Result<Visit, String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0));
        let listener = listener.map_err(|why| format!("can't wait for the browser: {why}"))?;
        let port = listener.local_addr().map_err(|why| why.to_string())?.port();
        listener.set_nonblocking(true).map_err(|why| why.to_string())?;
        let verifier = word(&secret_bytes::<48>()?);
        let (state, nonce) = (word(&secret_bytes::<24>()?), word(&secret_bytes::<24>()?));
        let challenge = word(&rune_sha::Sha256::digest(&verifier));
        let (back, page) = match site {
            Site::ChatGpt => {
                let back = format!("http://127.0.0.1:{port}/auth/callback");
                let mut fields = vec![
                    ("client_id", known.client.as_deref().unwrap_or(NEW_APP)),
                    ("ext_agent_host_id", &known.host),
                    ("response_type", "code"),
                    ("redirect_uri", &back),
                    ("scope", SCOPES),
                    ("resource", RESOURCE),
                    ("state", &state),
                    ("nonce", &nonce),
                    ("code_challenge_method", "S256"),
                    ("code_challenge", &challenge),
                ];
                if known.client.is_none() {
                    fields.push(("agent_name_hint", "Lumen Studio"));
                }
                let page = format!("{home}/api/accounts/authorize?{}", query(&fields));
                (back, page)
            }
            Site::OpenRouter => {
                let back = format!("http://localhost:{port}/callback");
                let fields = [
                    ("callback_url", back.as_str()),
                    ("code_challenge", &challenge),
                    ("code_challenge_method", "S256"),
                    ("key_label", "Lumen Studio"),
                    ("state", &state),
                ];
                let page = format!("{home}/auth?{}", query(&fields));
                (back, page)
            }
        };
        let (home, known) = (home.to_owned(), known.clone());
        Ok(Visit { page, site, home, known, listener, back, verifier, state, nonce })
    }

    /// Waits until the browser comes back, and gets what opens the provider. Also answers what
    /// the app is known by from then on.
    pub fn wait(self, net: &Net, stop: &AtomicBool) -> Result<(Secret, Known), Trouble> {
        let until = Instant::now() + PATIENCE;
        let fields = loop {
            if stop.load(Ordering::Relaxed) {
                return Err(Trouble::new(Kind::Stopped, "stopped"));
            }
            if Instant::now() > until {
                return Err(Trouble::new(Kind::Request, "it took too long to sign in"));
            }
            match self.listener.accept() {
                Ok((stream, _)) => {
                    if let Some(fields) = self.answer(stream) {
                        break fields;
                    }
                }
                Err(why) if why.kind() == ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(why) => {
                    let why = format!("can't wait for the browser: {why}");
                    return Err(Trouble::new(Kind::Request, why));
                }
            }
        };
        let word = |name: &str| {
            fields.iter().find(|it| it.0 == name && !it.1.is_empty()).map(|it| it.1.clone())
        };
        if let Some(why) = word("error") {
            return Err(match why.as_str() {
                "access_denied" => Trouble::new(Kind::Stopped, "you didn't allow it"),
                _ => Trouble::new(Kind::Request, word("error_description").unwrap_or(why)),
            });
        }
        let code = word("code").ok_or_else(strange)?;
        match self.site {
            Site::OpenRouter => {
                let body = object([
                    ("code", code.into()),
                    ("code_verifier", self.verifier.as_str().into()),
                    ("code_challenge_method", "S256".into()),
                ]);
                let url = format!("{}/api/v1/auth/keys", self.home);
                let answer = net.json(&crate::net::post(&url, &body))?;
                let key = text(&answer, "key").ok_or_else(strange)?;
                Ok((Secret::Key(key.to_owned()), self.known))
            }
            Site::ChatGpt => {
                let client = word("client_id").or(self.known.client.clone()).ok_or_else(strange)?;
                let login = self.login(net, &code, &client)?;
                let known = Known { client: Some(client), ..self.known };
                Ok((Secret::Login(Box::new(login)), known))
            }
        }
    }

    /// Changes the code into a login.
    fn login(&self, net: &Net, code: &str, client: &str) -> Result<Login, Trouble> {
        let fields = [
            ("grant_type", "authorization_code"),
            ("client_id", client),
            ("code", code),
            ("code_verifier", &self.verifier),
            ("redirect_uri", &self.back),
            ("resource", RESOURCE),
        ];
        let answer = net.json(&form(&token(&self.home), &fields))?;
        let granted = text(&answer, "scope").unwrap_or_default();
        if !granted.split_whitespace().any(|it| it == USE_PLAN) {
            let why = "this account can't use its ChatGPT plan in other apps";
            return Err(Trouble::new(Kind::Key, why));
        }
        // It came from the server itself over a safe connection, which is as good as its
        // signature. What it says still has to be about this visit.
        let about = text(&answer, "id_token").and_then(claims).ok_or_else(strange)?;
        let is_for = |it: &Value| {
            it.as_str() == Some(client)
                || it.as_array().is_some_and(|all| all.iter().any(|it| it.as_str() == Some(client)))
        };
        let is_ours = text(&about, "iss") == Some(&self.home)
            && about.get("aud").is_some_and(is_for)
            && text(&about, "nonce") == Some(&self.nonce)
            && about.get("exp").and_then(Value::as_u64).is_some_and(|it| it + EARLY > now());
        if !is_ours {
            return Err(strange());
        }
        let account = text(&about, "email").or(text(&about, "name")).unwrap_or_default();
        let mut login = Login {
            access: String::new(),
            refresh: String::new(),
            client: client.to_owned(),
            until: 0,
            account: account.to_owned(),
            home: self.home.clone(),
        };
        login.take(&answer).filter(|_| !login.refresh.is_empty()).ok_or_else(strange)?;
        Ok(login)
    }

    /// Answers the browser. Only what comes from this visit is taken.
    fn answer(&self, mut stream: TcpStream) -> Option<Vec<(String, String)>> {
        stream.set_nonblocking(false).ok()?;
        stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
        let (mut head, mut part) = (Vec::new(), [0; 2048]);
        while !head.windows(4).any(|it| it == b"\r\n\r\n") && head.len() < 32 << 10 {
            match stream.read(&mut part) {
                Ok(0) | Err(_) => break,
                Ok(count) => head.extend_from_slice(&part[..count]),
            }
        }
        let head = String::from_utf8_lossy(&head);
        let target = head.strip_prefix("GET ")?.split(' ').next()?;
        let (path, rest) = target.split_once('?').unwrap_or((target, ""));
        let fields: Vec<(String, String)> = rest
            .split('&')
            .filter_map(|it| it.split_once('='))
            .map(|(name, value)| (decoded(name), decoded(value)))
            .collect();
        let has = |name: &str, value: &str| fields.iter().any(|it| it.0 == name && it.1 == value);
        let is_ours = self.back.ends_with(path) && path.len() > 1 && has("state", &self.state);
        let (status, title, words) = if !is_ours {
            ("404 Not Found", "Not Found", "There is nothing here.")
        } else if fields.iter().any(|it| it.0 == "error") {
            ("200 OK", "Not Signed In", "You can close this page and go back to Lumen Studio.")
        } else {
            ("200 OK", "Signed In", "You can close this page and go back to Lumen Studio.")
        };
        let page = include_str!("signed_in.html").replace("{title}", title);
        let page = page.replace("{words}", words);
        let length = page.len();
        let answer = format!(
            "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
             Content-Length: {length}\r\nReferrer-Policy: no-referrer\r\n\
             Cache-Control: no-store\r\nConnection: close\r\n\r\n{page}"
        );
        _ = stream.write_all(answer.as_bytes());
        is_ours.then_some(fields)
    }
}

/// Where codes and logins are changed for new ones.
fn token(home: &str) -> String {
    format!("{home}/api/accounts/oauth/token")
}

fn strange() -> Trouble {
    Trouble::new(Kind::Request, "the page answered something else than was asked for")
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |it| it.as_secs())
}

/// Bytes as a word that can be in an address.
fn word(bytes: &[u8]) -> String {
    base64::encode(bytes).trim_end_matches('=').replace('+', "-").replace('/', "_")
}

/// What a signed token says, without a look at who signed it.
fn claims(token: &str) -> Option<Value> {
    let body = base64::decode(token.split('.').nth(1)?)?;
    rune_json::parse_owned(std::str::from_utf8(&body).ok()?).ok()
}

/// Fields as they are in an address.
fn query(fields: &[(&str, &str)]) -> String {
    let all: Vec<String> =
        fields.iter().map(|(name, value)| format!("{name}={}", encoded(value))).collect();
    all.join("&")
}

fn form(url: &str, fields: &[(&str, &str)]) -> Request {
    Request::post(url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("Accept", "application/json")
        .body(query(fields).into_bytes())
}

fn encoded(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(char::from(byte));
            }
            _ => out += &format!("%{byte:02X}"),
        }
    }
    out
}

fn decoded(text: &str) -> String {
    let (bytes, mut out, mut at) = (text.as_bytes(), Vec::new(), 0);
    while let Some(byte) = bytes.get(at) {
        let code = bytes.get(at + 1..at + 3).filter(|_| *byte == b'%');
        let code = code.and_then(|it| std::str::from_utf8(it).ok());
        let code = code.and_then(|it| u8::from_str_radix(it, 16).ok());
        at += if code.is_some() { 3 } else { 1 };
        out.push(code.unwrap_or(if *byte == b'+' { b' ' } else { *byte }));
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_written_and_read() {
        let text = "http://127.0.0.1:80/a b+ü%";
        assert_eq!(encoded(text), "http%3A%2F%2F127.0.0.1%3A80%2Fa%20b%2B%C3%BC%25");
        assert_eq!(decoded(&encoded(text)), text);
        assert_eq!(decoded("a+b%2"), "a b%2");
    }

    #[test]
    fn a_visit_has_a_secret_of_its_own() {
        let known = Known::new().unwrap();
        let visit = Visit::new(Site::ChatGpt, &known).unwrap();
        for part in ["client_id=dynamic_agent_client", "agent_name_hint=Lumen%20Studio", "S256"] {
            assert!(visit.page.contains(part), "{}", visit.page);
        }
        assert!(!visit.page.contains(&visit.verifier));
        assert!((43..=128).contains(&visit.verifier.len()));
        let client = Some("oaiapp_1".to_owned());
        let again = Visit::new(Site::ChatGpt, &Known { client, ..known }).unwrap();
        assert!(again.page.contains("client_id=oaiapp_1") && !again.page.contains("hint"));
        assert_ne!(visit.state, again.state);
    }
}
