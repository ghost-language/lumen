//! Connections to servers, which are safe unless a server is on this computer or in its network.

use rune_http::{Client, ClientConfig, IoStream, ProxyConfig, Request, Response, TlsConnector};
use rune_json::Value;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConnection, RootCertStore, StreamOwned};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::Duration;

/// How often it is looked whether somebody wants an answer to stop.
const OFTEN: Duration = Duration::from_millis(50);
/// How long a connection may take, how long the first word of an answer, and a whole answer. A
/// model on this computer may have to be read from the disk before it says something.
const TO_CONNECT: Duration = Duration::from_secs(20);
const TO_ANSWER: Duration = Duration::from_secs(600);
const TO_FINISH: Duration = Duration::from_secs(3600);
/// The most that an answer has which is read at once.
const LONGEST: usize = 32 << 20;
/// How often a server may say that something is elsewhere.
const MOST_STEPS: usize = 6;

/// Why something can't be had from a server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    /// What to do about it.
    pub kind: Kind,
    /// What went wrong, in a sentence. The words of the server, if it had some.
    pub text: String,
}

/// What can be done about a trouble.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The key or the login isn't taken.
    Key,
    /// What the account may use is used up.
    Limit,
    /// It may work in a moment.
    Busy,
    /// There is no connection.
    Offline,
    /// The conversation is too long for the model.
    TooLong,
    /// The server doesn't take what it was asked.
    Request,
    /// The model didn't want to.
    Refused,
    /// Somebody stopped it.
    Stopped,
}

impl Trouble {
    /// A trouble with its words.
    pub fn new(kind: Kind, text: impl Into<String>) -> Trouble {
        Trouble { kind, text: text.into() }
    }

    /// What a server answered instead of what was wanted.
    pub fn of(status: u16, body: &str) -> Trouble {
        let answer = rune_json::parse_owned(body).unwrap_or(Value::Null);
        // Google puts it in a list.
        let answer = answer.index(0).unwrap_or(&answer);
        let error = answer.get("error").unwrap_or(answer);
        let word = |name: &str| error.get(name).and_then(Value::as_str);
        let said = word("message").or(word("detail")).or(error.as_str());
        let code = word("code").or(word("type")).unwrap_or_default();
        let text = match said {
            Some(said) if !said.trim().is_empty() => said.trim().to_owned(),
            _ => format!("the server answered {status}"),
        };
        let is_long = code == "context_length_exceeded"
            || text.contains("prompt is too long")
            || text.contains("maximum context length");
        let kind = match (status, code) {
            _ if is_long || status == 413 => Kind::TooLong,
            (_, "insufficient_quota" | "subscription_sharing_usage_limit_exceeded") => Kind::Limit,
            (401 | 403, _) => Kind::Key,
            (402, _) => Kind::Limit,
            (429 | 500.., _) => Kind::Busy,
            _ => Kind::Request,
        };
        Trouble { kind, text }
    }
}

impl From<rune_http::Error> for Trouble {
    fn from(why: rune_http::Error) -> Trouble {
        use rune_http::Error;
        let (kind, text) = match &why {
            Error::Dns(_) => (Kind::Offline, "the server can't be found".to_owned()),
            Error::Connect(_) => (Kind::Offline, "the server can't be reached".to_owned()),
            Error::Tls(why) => (Kind::Offline, format!("no safe connection can be made: {why}")),
            Error::InvalidUrl(_) => (Kind::Request, "the address isn't right".to_owned()),
            Error::InvalidHeader(_) => {
                (Kind::Key, "the key has characters that no key has".to_owned())
            }
            why if why.is_timeout() => (Kind::Offline, "the server doesn't answer".to_owned()),
            why => (Kind::Offline, format!("the connection broke off: {why}")),
        };
        Trouble { kind, text }
    }
}

/// Makes connections. It can be used from several threads.
#[derive(Clone)]
pub struct Net {
    far: Client,
    /// For servers on this computer, which are never behind a proxy.
    near: Client,
}

impl Net {
    /// What makes connections, or why it can't.
    pub fn new() -> Result<Net, String> {
        let config = ClientConfig::new()
            .connect_timeout(Some(TO_CONNECT))
            .header_timeout(Some(TO_ANSWER))
            .timeout(Some(TO_FINISH))
            .user_agent(concat!("Lumen-Studio/", env!("CARGO_PKG_VERSION")));
        let tls: Arc<dyn TlsConnector> = Arc::new(Secure(trusted()?));
        let near = Client::with_config(config.clone().proxy(ProxyConfig::None));
        Ok(Net { far: Client::with_config(config).with_tls(tls.clone()), near: near.with_tls(tls) })
    }

    /// Asks a server. What it answers may still be on its way.
    pub fn send(&self, request: &Request) -> Result<Response, Trouble> {
        let client = if is_near(&request.url) { &self.near } else { &self.far };
        Ok(client.send(request)?)
    }

    /// Asks for a page or a file, and goes where the server says that it is. Answers the address that
    /// this ended at too. It never leaves a safe connection.
    pub fn follow(&self, url: &str) -> Result<(String, Response), Trouble> {
        let mut url = url.to_owned();
        for _ in 0..MOST_STEPS {
            if !url.starts_with("https://") && !is_near(&url) {
                return Err(Trouble::new(Kind::Request, "the connection isn't safe"));
            }
            let answer = self.send(&Request::get(&url))?;
            let to = answer.header("Location").filter(|_| (300..400).contains(&answer.status()));
            let Some(to) = to else {
                if (200..300).contains(&answer.status()) {
                    return Ok((url, answer));
                }
                let status = answer.status();
                return Err(Trouble::of(status, ""));
            };
            url =
                if to.starts_with('/') { format!("{}{to}", host_of(&url)) } else { to.to_owned() };
        }
        Err(Trouble::new(Kind::Request, "the server sends it on and on"))
    }

    /// Asks for a short text.
    pub fn text(&self, url: &str) -> Result<String, Trouble> {
        let body = self.follow(url)?.1.read_to_end_limited(LONGEST)?;
        Ok(String::from_utf8_lossy(&body).into_owned())
    }

    /// Writes what is at an address into a file, and answers its checksum, as `sha256sum` writes it. It
    /// says meanwhile how much of it is there, up to one, if the server has told how long it is.
    pub fn save(
        &self,
        url: &str,
        to: &mut dyn Write,
        mut tell: impl FnMut(f32),
    ) -> Result<String, Trouble> {
        let mut answer = self.follow(url)?.1;
        let whole = answer.content_length().unwrap_or_default();
        let (mut sum, mut so_far) = (rune_sha::Sha256::new(), 0);
        let mut bytes = vec![0; 1 << 16];
        loop {
            let read = answer.body().read(&mut bytes).map_err(|why| broken(&why))?;
            if read == 0 {
                break;
            }
            sum.update(&bytes[..read]);
            to.write_all(&bytes[..read]).map_err(|why| {
                Trouble::new(Kind::Request, format!("the download can't be kept: {why}"))
            })?;
            so_far += read as u64;
            if whole > 0 {
                tell(so_far as f32 / whole as f32);
            }
        }
        Ok(rune_sha::hex_lower(&sum.finalize()))
    }

    /// Asks a server for JSON, and waits for all of it.
    pub fn json(&self, request: &Request) -> Result<Value, Trouble> {
        let answer = self.send(request)?;
        let status = answer.status();
        let body = answer.read_to_end_limited(LONGEST)?;
        let body = String::from_utf8_lossy(&body);
        if !(200..300).contains(&status) {
            return Err(Trouble::of(status, &body));
        }
        let strange = |_| Trouble::new(Kind::Request, "the server answered something else");
        rune_json::parse_owned(&body).map_err(strange)
    }
}

/// A request that sends JSON.
pub fn post(url: &str, body: &Value) -> Request {
    let body = rune_json::to_string(body).unwrap_or_default();
    Request::post(url).header("Content-Type", "application/json").body(body.into_bytes())
}

/// The start of an address, without the path: `https://github.com`.
fn host_of(url: &str) -> &str {
    let from = url.find("://").map_or(0, |at| at + 3);
    url[from..].find('/').map_or(url, |at| &url[..from + at])
}

/// Whether an address is on this computer.
pub fn is_near(url: &str) -> bool {
    let host = url.split("://").nth(1).unwrap_or_default();
    let host = host.split('/').next().unwrap_or_default();
    ["localhost", "127.0.0.1", "[::1]"].iter().any(|it| {
        host.strip_prefix(it).is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
    })
}

/// What comes from a server, one after the other.
enum Said {
    /// It doesn't answer, or not with what was asked for. It may say after how many seconds it
    /// wants to be asked again.
    No(Trouble, Option<u64>),
    Line(Vec<u8>),
    End,
}

impl Net {
    /// Asks a server that answers bit by bit, and gives each bit away with its name. It ends when
    /// the server does, or when somebody wants it to, also while the server says nothing.
    pub fn events(
        &self,
        request: Request,
        stop: &AtomicBool,
        mut each: impl FnMut(&str, &Value) -> Result<(), Trouble>,
    ) -> Result<(), (Trouble, Option<u64>)> {
        let (tell, heard) = channel();
        let net = self.clone();
        // Nothing can be read and be stopped at the same time, so another thread reads. It closes
        // the connection as soon as nobody listens any more.
        thread::spawn(move || {
            let last = read(&net, &request, &tell);
            tell.send(last)
        });
        let (mut name, mut data) = (String::new(), String::new());
        loop {
            if stop.load(Ordering::Relaxed) {
                return Err((Trouble::new(Kind::Stopped, "stopped"), None));
            }
            let (line, is_end) = match heard.recv_timeout(OFTEN) {
                Ok(Said::Line(line)) => (line, false),
                Ok(Said::No(why, wait)) => return Err((why, wait)),
                Err(RecvTimeoutError::Timeout) => continue,
                Ok(Said::End) | Err(RecvTimeoutError::Disconnected) => (Vec::new(), true),
            };
            let text = String::from_utf8_lossy(&line);
            let text = text.trim_end_matches(['\r', '\n']);
            if let Some(rest) = text.strip_prefix("event:") {
                rest.trim().clone_into(&mut name);
            } else if let Some(rest) = text.strip_prefix("data:") {
                if !data.is_empty() {
                    data.push('\n');
                }
                data += rest.strip_prefix(' ').unwrap_or(rest);
            }
            // An empty line ends an event, and so does the end.
            if text.is_empty() && !data.is_empty() {
                if data.trim() == "[DONE]" {
                    return Ok(());
                }
                // What isn't JSON is nothing that is known here.
                if let Ok(value) = rune_json::parse_owned(&data) {
                    each(&name, &value).map_err(|why| (why, None))?;
                }
                data.clear();
                name.clear();
            }
            if is_end {
                return Ok(());
            }
        }
    }
}

/// Asks a server, and tells each line of what it answers. What is left to say at the end is
/// answered.
fn read(net: &Net, request: &Request, tell: &Sender<Said>) -> Said {
    let answer = match net.send(request) {
        Ok(answer) => answer,
        Err(why) => return Said::No(why, None),
    };
    let status = answer.status();
    if !(200..300).contains(&status) {
        let wait = answer.header("retry-after").and_then(|it| it.trim().parse().ok());
        let body = answer.read_to_end_limited(1 << 20).unwrap_or_default();
        return Said::No(Trouble::of(status, &String::from_utf8_lossy(&body)), wait);
    }
    let mut lines = BufReader::new(answer.into_body());
    loop {
        let mut line = Vec::new();
        match lines.read_until(b'\n', &mut line) {
            Ok(0) => return Said::End,
            Ok(_) if tell.send(Said::Line(line)).is_ok() => {}
            Ok(_) => return Said::End,
            Err(why) => return Said::No(broken(&why), None),
        }
    }
}

fn broken(why: &io::Error) -> Trouble {
    Trouble::new(Kind::Offline, format!("the connection broke off: {why}"))
}

/// Whom to believe. It takes a moment to make, and never changes.
fn trusted() -> Result<Arc<rustls::ClientConfig>, String> {
    static ALL: OnceLock<Result<Arc<rustls::ClientConfig>, String>> = OnceLock::new();
    let make = || {
        let mut roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
        // A company may have authorities of its own.
        if let Some(path) = std::env::var_os("SSL_CERT_FILE").filter(|it| !it.is_empty()) {
            let found = CertificateDer::pem_file_iter(&path)
                .map_err(|why| format!("`SSL_CERT_FILE` can't be used: {why}"))?;
            roots.add_parsable_certificates(found.filter_map(Result::ok));
        }
        let config = rustls::ClientConfig::builder_with_provider(cipher())
            .with_safe_default_protocol_versions()
            .map_err(|why| why.to_string())?
            .with_root_certificates(roots)
            .with_no_client_auth();
        Ok(Arc::new(config))
    };
    ALL.get_or_init(make).clone()
}

/// What makes ciphers, the same as Ghost's.
#[allow(deprecated)]
fn cipher() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// Bytes that nobody can guess.
pub(crate) fn secret_bytes<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0; N];
    let fill = cipher().secure_random.fill(&mut bytes);
    fill.map_err(|_| "the system has no random numbers".to_owned())?;
    Ok(bytes)
}

struct Secure(Arc<rustls::ClientConfig>);

impl TlsConnector for Secure {
    fn connect(
        &self,
        host: &str,
        stream: Box<dyn IoStream>,
    ) -> rune_http::Result<Box<dyn IoStream>> {
        let wrong = |why: String| rune_http::Error::Tls(why);
        let name = ServerName::try_from(host.to_owned()).map_err(|why| wrong(why.to_string()))?;
        let line = ClientConnection::new(self.0.clone(), name);
        let mut stream = StreamOwned::new(line.map_err(|why| wrong(why.to_string()))?, stream);
        while stream.conn.is_handshaking() {
            match stream.conn.complete_io(&mut stream.sock) {
                Ok(_) => {}
                Err(why) if why.kind() == io::ErrorKind::InvalidData => {
                    return Err(wrong(why.to_string()));
                }
                Err(why) => return Err(why.into()),
            }
        }
        Ok(Box::new(Line(stream)))
    }
}

/// A safe connection.
struct Line(StreamOwned<ClientConnection, Box<dyn IoStream>>);

impl Read for Line {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.0.read(into)
    }
}

impl Write for Line {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl IoStream for Line {
    fn set_read_timeout(&mut self, timeout: Option<Duration>) -> io::Result<()> {
        self.0.sock.set_read_timeout(timeout)
    }
    fn set_write_timeout(&mut self, timeout: Option<Duration>) -> io::Result<()> {
        self.0.sock.set_write_timeout(timeout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_says_what_is_wrong() {
        let of = |status, body| {
            let it = Trouble::of(status, body);
            (it.kind, it.text)
        };
        let key = r#"{"type":"error","error":{"type":"authentication_error","message":"invalid"}}"#;
        assert_eq!(of(401, key), (Kind::Key, "invalid".into()));
        let google = r#"[{"error": {"code": 429, "message": "Quota"}}]"#;
        assert_eq!(of(429, google), (Kind::Busy, "Quota".into()));
        let used = r#"{"error": {"code": "insufficient_quota", "message": "Pay"}}"#;
        assert_eq!(of(429, used), (Kind::Limit, "Pay".into()));
        let long = r#"{"error": {"code": "context_length_exceeded", "message": "Long"}}"#;
        assert_eq!(of(400, long), (Kind::TooLong, "Long".into()));
        assert_eq!(of(403, r#"{"detail": "Not here"}"#), (Kind::Key, "Not here".into()));
        assert_eq!(of(502, "<html>"), (Kind::Busy, "the server answered 502".into()));
    }

    #[test]
    fn a_path_is_on_the_same_server() {
        assert_eq!(host_of("https://github.com/a/b"), "https://github.com");
        assert_eq!(host_of("http://127.0.0.1:80"), "http://127.0.0.1:80");
        let unsafe_one = Net::new().unwrap().follow("http://example.com/").unwrap_err();
        assert_eq!(unsafe_one.text, "the connection isn't safe");
    }

    #[test]
    fn near_is_this_computer() {
        for url in ["http://localhost:11434/v1", "http://127.0.0.1/", "http://[::1]:80/a"] {
            assert!(is_near(url), "{url}");
        }
        for url in ["https://localhost.example.com/", "https://api.openai.com/v1"] {
            assert!(!is_near(url), "{url}");
        }
    }
}
