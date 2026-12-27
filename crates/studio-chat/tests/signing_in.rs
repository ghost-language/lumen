//! Signs in at pages that are made up, as a browser would.

use lumen_tools::base64;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use studio_chat::net::Kind;
use studio_chat::provider::Keeper;
use studio_chat::sign_in::{Known, Site, Visit};
use studio_chat::{Net, Secret, Trouble};

/// Answers requests with what a function makes of their bodies.
fn server(answer: impl Fn(&str) -> String + Send + 'static) -> (String, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (tell, asked) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = BufReader::new(stream.unwrap());
            let (mut length, mut line) = (0, String::new());
            while stream.read_line(&mut line).unwrap() > 2 {
                if let Some(it) = line.to_lowercase().strip_prefix("content-length:") {
                    length = it.trim().parse().unwrap();
                }
                line.clear();
            }
            let mut body = vec![0; length];
            stream.read_exact(&mut body).unwrap();
            let body = String::from_utf8(body).unwrap();
            let said = answer(&body);
            _ = tell.send(body);
            let said = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}",
                said.len()
            );
            stream.get_mut().write_all(said.as_bytes()).unwrap();
        }
    });
    (url, asked)
}

/// A field of an address or a form.
fn field(of: &str, name: &str) -> String {
    let all = of.split(['?', '&']);
    let mut found = all.filter_map(|it| it.split_once('=')).filter(|it| it.0 == name);
    let value = found.next().unwrap_or_else(|| panic!("no `{name}` in {of}")).1;
    value.replace("%3A", ":").replace("%2F", "/")
}

/// Goes to an address as a browser does, and answers the page.
fn visit(url: &str) -> String {
    let rest = url.strip_prefix("http://").unwrap();
    let (host, path) = rest.split_once('/').unwrap();
    let mut stream = TcpStream::connect(host.replace("localhost", "127.0.0.1")).unwrap();
    write!(stream, "GET /{path} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
    let mut page = String::new();
    stream.read_to_string(&mut page).unwrap();
    page
}

fn token(of: &str) -> String {
    format!("x.{}.y", base64::encode(of.as_bytes()).trim_end_matches('='))
}

/// The pages of a provider, which know the visit that comes.
fn pages() -> (String, Receiver<String>, Arc<Mutex<String>>) {
    let nonce = Arc::new(Mutex::new(String::new()));
    let (nonces, home) = (nonce.clone(), Arc::new(Mutex::new(String::new())));
    let homes = home.clone();
    let (url, asked) = server(move |body| {
        if body.starts_with('{') {
            return r#"{"key": "sk-or-1"}"#.to_owned();
        }
        if body.is_empty() {
            let home = homes.lock().unwrap();
            return format!(r#"{{"revocation_endpoint": "{home}/revoke"}}"#);
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        let about = format!(
            r#"{{"iss": "{}", "aud": ["oaiapp_1"], "nonce": "{}", "exp": {}, "email": "a@b.c"}}"#,
            homes.lock().unwrap(),
            nonces.lock().unwrap(),
            now + 3600
        );
        // The first one is over at once.
        let is_first = body.contains("authorization_code");
        let (name, left) = if is_first { ("one", 0) } else { ("two", 3600) };
        format!(
            r#"{{"access_token": "a-{name}", "refresh_token": "r-{name}", "id_token": "{}",
                "expires_in": {left}, "scope": "openid chatgpt.tokens.use.direct"}}"#,
            token(&about)
        )
    });
    url.clone_into(&mut home.lock().unwrap());
    (url, asked, nonce)
}

/// Waits for a visit while the browser goes to an address.
fn come_back(visit_: Visit, url: &str) -> Result<(Secret, Known), Trouble> {
    let net = Net::new().unwrap();
    let waits = std::thread::spawn(move || visit_.wait(&net, &AtomicBool::new(false)));
    // Somebody else who comes by isn't taken for the browser.
    let other = url.replace("state=", "state=x");
    assert!(visit(&other).starts_with("HTTP/1.1 404"));
    assert!(visit(url).contains("go back to Lumen Studio"));
    waits.join().unwrap()
}

#[test]
fn one_signs_in_with_chatgpt_and_stays_so() {
    let (home, asked, nonce) = pages();
    let known = Known::new().unwrap();
    let begun = Visit::at(Site::ChatGpt, &home, &known).unwrap();
    let page = begun.page.clone();
    assert!(page.starts_with(&format!("{home}/api/accounts/authorize?")));
    *nonce.lock().unwrap() = field(&page, "nonce");
    let back = field(&page, "redirect_uri");
    assert!(back.starts_with("http://127.0.0.1:") && back.ends_with("/auth/callback"));
    let back = format!("{back}?code=c1&client_id=oaiapp_1&state={}", field(&page, "state"));
    let (secret, known) = come_back(begun, &back).unwrap();
    assert_eq!(known.client.as_deref(), Some("oaiapp_1"));
    let body = asked.recv().unwrap();
    assert_eq!((field(&body, "code"), field(&body, "client_id")), ("c1".into(), "oaiapp_1".into()));
    // Only who has begun it knows what the challenge was made of.
    let hash = rune_sha::Sha256::digest(field(&body, "code_verifier"));
    let hash = base64::encode(&hash).trim_end_matches('=').replace('+', "-").replace('/', "_");
    assert_eq!(field(&page, "code_challenge"), hash);
    let Secret::Login(login) = &secret else { panic!("no login") };
    assert_eq!((login.account.as_str(), login.access.as_str()), ("a@b.c", "a-one"));

    // It is over, so the next one is asked for, and kept. The one after that is still good.
    let kept = Arc::new(Mutex::new(Vec::new()));
    let (keeps, net) = (kept.clone(), Net::new().unwrap());
    let secret = Secret::of_text(&secret.to_text());
    let keeper = Keeper::new(secret, move |it| keeps.lock().unwrap().push(it.to_text()));
    for _ in 0..2 {
        let Secret::Login(login) = keeper.fresh(&net).unwrap() else { panic!("no login") };
        assert_eq!(login.access, "a-two");
    }
    assert_eq!(kept.lock().unwrap().len(), 1);
    assert_eq!(field(&asked.recv().unwrap(), "refresh_token"), "r-one");

    // Signing out ends the newest one.
    let Secret::Login(login) = keeper.fresh(&net).unwrap() else { panic!("no login") };
    login.end(&net).unwrap();
    assert_eq!(asked.recv().unwrap(), "");
    assert_eq!(field(&asked.recv().unwrap(), "token"), "r-two");
}

#[test]
fn an_answer_for_somebody_else_is_not_taken() {
    let (home, _asked, nonce) = pages();
    "another".clone_into(&mut nonce.lock().unwrap());
    let begun = Visit::at(Site::ChatGpt, &home, &Known::new().unwrap()).unwrap();
    let (back, state) = (field(&begun.page, "redirect_uri"), field(&begun.page, "state"));
    let url = format!("{back}?code=c1&client_id=oaiapp_1&state={state}");
    assert_eq!(come_back(begun, &url).unwrap_err().kind, Kind::Request);

    let begun = Visit::at(Site::ChatGpt, &home, &Known::new().unwrap()).unwrap();
    let (back, state) = (field(&begun.page, "redirect_uri"), field(&begun.page, "state"));
    let url = format!("{back}?error=access_denied&state={state}");
    assert_eq!(come_back(begun, &url).unwrap_err().kind, Kind::Stopped);
}

#[test]
fn openrouter_makes_a_key() {
    let (home, asked, _) = pages();
    let begun = Visit::at(Site::OpenRouter, &home, &Known::new().unwrap()).unwrap();
    let (back, state) = (field(&begun.page, "callback_url"), field(&begun.page, "state"));
    let (secret, _) = come_back(begun, &format!("{back}?code=c1&state={state}")).unwrap();
    assert_eq!(secret, Secret::Key("sk-or-1".into()));
    let body = rune_json::parse_owned(&asked.recv().unwrap()).unwrap();
    assert_eq!(body.get("code").and_then(|it| it.as_str()), Some("c1"));
    assert!(body.get("code_verifier").is_some());
}
