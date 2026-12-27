//! Who runs the models, and which they have.

use crate::claude;
use crate::net::{Kind, Net, Trouble, post};
use crate::sign_in::{Login, Site};
use lumen_tools::values::{list, object, text};
use rune_http::Request;
use rune_json::Value;
use std::sync::Mutex;

/// How a provider is spoken to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speaks {
    /// The Messages API, which is Anthropic's.
    Messages,
    /// The Responses API, which is OpenAI's.
    Responses,
    /// The older Chat Completions API of OpenAI, which nearly all others understand.
    Completions,
}

impl Speaks {
    /// Every way, in the order they are offered.
    pub const ALL: [Speaks; 3] = [Speaks::Completions, Speaks::Responses, Speaks::Messages];

    /// What it is called.
    pub fn title(self) -> &'static str {
        match self {
            Speaks::Messages => "Messages",
            Speaks::Responses => "Responses",
            Speaks::Completions => "Chat Completions",
        }
    }

    /// How it is written in a file.
    pub fn word(self) -> &'static str {
        match self {
            Speaks::Messages => "messages",
            Speaks::Responses => "responses",
            Speaks::Completions => "completions",
        }
    }

    /// The one that is written like this.
    pub fn of(word: &str) -> Option<Speaks> {
        Speaks::ALL.into_iter().find(|it| it.word() == word)
    }
}

/// A company or a program that is known here.
#[derive(Debug)]
pub struct Maker {
    /// What it is known by in files.
    pub id: &'static str,
    /// Its name.
    pub name: &'static str,
    /// What somebody has to know before they choose it.
    pub about: &'static str,
    /// How it is spoken to.
    pub speaks: Speaks,
    /// Where it is, or nothing if that has to be asked.
    pub url: &'static str,
    /// Where one signs in, if one can.
    pub site: Option<Site>,
    /// Where one gets a key. Nothing if no key is needed.
    pub keys: Option<&'static str>,
}

/// Those that are offered.
pub const MAKERS: &[Maker] = &[
    Maker {
        id: claude::ID,
        name: "Claude Code",
        about: "The Claude Code on this computer, with the plan or key you use there.",
        // It is spoken to in a way of its own.
        speaks: Speaks::Messages,
        url: "",
        site: None,
        keys: None,
    },
    Maker {
        id: "anthropic",
        name: "Anthropic",
        about: "Claude, with an API key. For a Claude subscription, use Claude Code.",
        speaks: Speaks::Messages,
        url: "https://api.anthropic.com/v1",
        site: None,
        keys: Some("https://platform.claude.com/settings/keys"),
    },
    Maker {
        id: "openai",
        name: "OpenAI",
        about: "GPT, with your ChatGPT plan or an API key.",
        speaks: Speaks::Responses,
        url: "https://api.openai.com/v1",
        site: Some(Site::ChatGpt),
        keys: Some("https://platform.openai.com/api-keys"),
    },
    Maker {
        id: "google",
        name: "Google",
        about: "Gemini, with an API key. There is a free tier.",
        speaks: Speaks::Completions,
        url: "https://generativelanguage.googleapis.com/v1beta/openai",
        site: None,
        keys: Some("https://aistudio.google.com/apikey"),
    },
    Maker {
        id: "openrouter",
        name: "OpenRouter",
        about: "Models of many companies with one account.",
        speaks: Speaks::Completions,
        url: "https://openrouter.ai/api/v1",
        site: Some(Site::OpenRouter),
        keys: Some("https://openrouter.ai/settings/keys"),
    },
    Maker {
        id: "ollama",
        name: "Ollama",
        about: "Models that run on this computer, for free and without an account.",
        speaks: Speaks::Completions,
        url: "http://localhost:11434/v1",
        site: None,
        keys: None,
    },
    Maker {
        id: "custom",
        name: "Custom Endpoint",
        about: "Any other server that speaks like OpenAI or Anthropic, such as LM Studio.",
        speaks: Speaks::Completions,
        url: "",
        site: None,
        keys: Some(""),
    },
];

/// The one that is written like this.
pub fn maker(id: &str) -> Option<&'static Maker> {
    MAKERS.iter().find(|it| it.id == id)
}

/// Somebody that was added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provider {
    /// What it is known by, which no other has.
    pub id: String,
    /// Which [`Maker`] it is of.
    pub maker: String,
    /// Its name.
    pub name: String,
    /// How it is spoken to.
    pub speaks: Speaks,
    /// Where it is, without what comes after the version. Of Claude Code it is the program, or
    /// nothing if that is to be found.
    pub url: String,
}

impl Provider {
    /// The one that a maker has, if one doesn't have to be asked where it is.
    pub fn of(maker: &Maker) -> Provider {
        Provider {
            id: maker.id.to_owned(),
            maker: maker.id.to_owned(),
            name: maker.name.to_owned(),
            speaks: maker.speaks,
            url: maker.url.to_owned(),
        }
    }

    /// Whether it is no server, but Claude Code on this computer.
    pub fn is_claude_code(&self) -> bool {
        self.maker == claude::ID
    }

    /// The address of a part of it.
    pub fn at(&self, path: &str) -> String {
        format!("{}/{path}", self.url.trim_end_matches('/'))
    }
}

/// What opens a provider.
#[derive(Clone, PartialEq)]
pub enum Secret {
    /// It is open.
    None,
    /// An API key.
    Key(String),
    /// What came of signing in.
    Login(Box<Login>),
}

/// It is never shown, also not in a report.
impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Secret::None => "None",
            Secret::Key(_) => "Key(…)",
            Secret::Login(_) => "Login(…)",
        })
    }
}

impl Secret {
    /// As it is kept in the Keychain.
    pub fn to_text(&self) -> String {
        let json = match self {
            Secret::None => return String::new(),
            Secret::Key(key) => object([("key", key.as_str().into())]),
            Secret::Login(login) => object([("login", login.to_json())]),
        };
        rune_json::to_string(&json).unwrap_or_default()
    }

    /// Reads what was kept.
    pub fn of_text(kept: &str) -> Secret {
        let Ok(json) = rune_json::parse_owned(kept) else { return Secret::None };
        if let Some(key) = text(&json, "key") {
            return Secret::Key(key.to_owned());
        }
        let login = json.get("login").and_then(Login::of_json);
        login.map_or(Secret::None, |it| Secret::Login(Box::new(it)))
    }
}

/// What is told of a secret that has changed.
type Told = Box<dyn Fn(&Secret) + Send + Sync>;

/// Keeps the secret of a provider while it is used. A login gets new parts now and then, which
/// only one thread may ask for, as each part is good for one time.
pub struct Keeper {
    secret: Mutex<Secret>,
    changed: Told,
}

impl Keeper {
    /// Keeps a secret, and tells when it is another one.
    pub fn new(secret: Secret, changed: impl Fn(&Secret) + Send + Sync + 'static) -> Keeper {
        Keeper { secret: Mutex::new(secret), changed: Box::new(changed) }
    }

    /// The secret as it can be used now.
    pub fn fresh(&self, net: &Net) -> Result<Secret, Trouble> {
        let mut secret = self.secret.lock().unwrap_or_else(|it| it.into_inner());
        if let Secret::Login(login) = &*secret
            && login.is_old()
        {
            let new = Secret::Login(Box::new(login.renewed(net)?));
            (self.changed)(&new);
            *secret = new;
        }
        Ok(secret.clone())
    }
}

/// Adds what opens a provider to a request.
pub(crate) fn opened(request: Request, provider: &Provider, secret: &Secret) -> Request {
    let request = match provider.speaks {
        Speaks::Messages => request.header("anthropic-version", "2026-10-21"),
        _ => request,
    };
    // This is how OpenRouter knows which app it is.
    let request = match provider.maker.as_str() {
        "openrouter" => request
            .header("HTTP-Referer", "https://github.com/ghost-language/studio")
            .header("X-Title", "Lumen Studio"),
        _ => request,
    };
    match (secret, provider.speaks) {
        (Secret::None, _) => request,
        (Secret::Key(key), Speaks::Messages) => request.header("x-api-key", key.trim()),
        (Secret::Key(key), _) => request.header("Authorization", format!("Bearer {}", key.trim())),
        (Secret::Login(login), _) => {
            request.header("Authorization", format!("Bearer {}", login.access))
        }
    }
}

/// A model that somebody can talk to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    /// What its provider calls it.
    pub id: String,
    /// What people call it.
    pub name: String,
    /// How long a conversation can be, in tokens, if that is known.
    pub room: Option<u64>,
    /// How long an answer can be.
    pub longest: Option<u64>,
    /// Whether it can look at pictures.
    pub sees: bool,
    /// Whether it decides by itself how much to think, which has to be asked for.
    pub adapts: bool,
    /// How much it can be told to think, from the least. Nothing if it can't be told.
    pub efforts: Vec<String>,
}

impl Model {
    /// One of which nothing but its name is known.
    pub fn named(id: &str) -> Model {
        Model {
            id: id.to_owned(),
            name: id.strip_prefix("models/").unwrap_or(id).to_owned(),
            room: None,
            longest: None,
            sees: true,
            adapts: false,
            efforts: Vec::new(),
        }
    }

    /// The model as it is kept in a file.
    pub fn to_json(&self) -> Value {
        let number = |it: Option<u64>| it.map_or(Value::Null, Value::from);
        let efforts: Vec<Value> = self.efforts.iter().map(|it| it.as_str().into()).collect();
        object([
            ("id", self.id.as_str().into()),
            ("name", self.name.as_str().into()),
            ("room", number(self.room)),
            ("longest", number(self.longest)),
            ("sees", self.sees.into()),
            ("adapts", self.adapts.into()),
            ("efforts", efforts.into()),
        ])
    }

    /// Reads one from a file.
    pub fn of_json(from: &Value) -> Option<Model> {
        let number = |name: &str| from.get(name).and_then(Value::as_u64);
        let is = |name: &str| from.get(name).and_then(Value::as_bool);
        let mut model = Model::named(text(from, "id")?);
        if let Some(name) = text(from, "name") {
            name.clone_into(&mut model.name);
        }
        model.room = number("room");
        model.longest = number("longest");
        model.sees = is("sees").unwrap_or(true);
        model.adapts = is("adapts").unwrap_or(false);
        let efforts = list(from, "efforts").iter();
        model.efforts = efforts.filter_map(|it| it.as_str().map(str::to_owned)).collect();
        Some(model)
    }
}

/// What a model's name has in it when it isn't one that writes.
const OTHERS: [&str; 18] = [
    "embed",
    "tts",
    "whisper",
    "dall-e",
    "moderation",
    "audio",
    "realtime",
    "image",
    "transcribe",
    "sora",
    "davinci",
    "babbage",
    "instruct",
    "imagen",
    "veo",
    "aqa",
    "live",
    "lyria",
];
/// How much the models of OpenAI and Google can be told to think.
const EFFORTS: [&str; 3] = ["low", "medium", "high"];

/// Asks a provider for its models.
pub fn models(net: &Net, provider: &Provider, secret: &Secret) -> Result<Vec<Model>, Trouble> {
    let ask = |url: String| net.json(&opened(Request::get(url), provider, secret));
    let mut found = match (provider.maker.as_str(), secret) {
        (_, Secret::Login(_)) => {
            let answer = ask(provider.at("models"))?;
            let listed = |it: &&Value| text(it, "visibility").is_none_or(|it| it == "list");
            let all = list(&answer, "models").iter().filter(listed);
            all.filter_map(|it| {
                let mut model = Model::named(text(it, "slug")?);
                if let Some(name) = text(it, "display_name") {
                    name.clone_into(&mut model.name);
                }
                model.efforts = EFFORTS.map(str::to_owned).to_vec();
                Some(model)
            })
            .collect()
        }
        _ if provider.speaks == Speaks::Messages => {
            let answer = ask(provider.at("models?limit=1000"))?;
            list(&answer, "data").iter().filter_map(of_messages).collect()
        }
        ("ollama", _) => {
            let answer = ask(provider.at("models"))?;
            let ids = list(&answer, "data").iter().filter_map(|it| text(it, "id"));
            ids.filter_map(|id| of_ollama(net, provider, id)).collect()
        }
        (maker, _) => {
            let mut answer = ask(provider.at("models"))?;
            if let Some(Value::Array(all)) = answer.get_mut("data") {
                // The newest are the first, where it is said how old they are.
                let age = |it: &Value| it.get("created").and_then(Value::as_u64).unwrap_or(0);
                all.sort_by_key(|it| std::cmp::Reverse(age(it)));
            }
            let all = list(&answer, "data").iter();
            all.filter_map(|it| of_others(it, maker)).collect::<Vec<_>>()
        }
    };
    // Some are listed twice, once with a date.
    let mut seen = std::collections::HashSet::new();
    found.retain(|it| seen.insert(it.id.clone()));
    if found.is_empty() {
        let why = match provider.maker.as_str() {
            "ollama" => "Ollama has no models yet. Get one with `ollama pull`",
            _ => "it has no models that this key can use",
        };
        return Err(Trouble::new(Kind::Request, why));
    }
    Ok(found)
}

/// A model of Anthropic, which tells all there is to know.
fn of_messages(from: &Value) -> Option<Model> {
    let mut model = Model::named(text(from, "id")?);
    if let Some(name) = text(from, "display_name") {
        name.clone_into(&mut model.name);
    }
    model.room = from.get("max_input_tokens").and_then(Value::as_u64);
    model.longest = from.get("max_tokens").and_then(Value::as_u64);
    let Some(can) = from.get("capabilities") else { return Some(model) };
    let does = |of: Option<&Value>| {
        of.and_then(|it| it.get("supported")).and_then(Value::as_bool).unwrap_or(false)
    };
    model.sees = does(can.get("image_input"));
    let types = can.get("thinking").and_then(|it| it.get("types"));
    model.adapts = does(types.and_then(|it| it.get("adaptive")));
    if let Some(effort) = can.get("effort").filter(|it| does(Some(it))) {
        let all = ["low", "medium", "high", "xhigh", "max"].into_iter();
        model.efforts = all.filter(|it| does(effort.get(it))).map(str::to_owned).collect();
    }
    Some(model)
}

/// A model on this computer. Those that only make numbers of texts are left out.
fn of_ollama(net: &Net, provider: &Provider, id: &str) -> Option<Model> {
    let mut model = Model::named(id);
    let url = provider.url.trim_end_matches('/').trim_end_matches("/v1");
    let about = net.json(&post(&format!("{url}/api/show"), &object([("model", id.into())])));
    let Ok(about) = about else { return Some(model) };
    let can: Vec<&str> = list(&about, "capabilities").iter().filter_map(Value::as_str).collect();
    if can.is_empty() {
        return Some(model);
    }
    model.sees = can.contains(&"vision");
    if can.contains(&"thinking") {
        model.efforts = EFFORTS.map(str::to_owned).to_vec();
    }
    can.contains(&"completion").then_some(model)
}

fn of_others(from: &Value, maker: &str) -> Option<Model> {
    let id = text(from, "id")?;
    let mut model = Model::named(id);
    if let Some(name) = text(from, "name").or(text(from, "display_name")) {
        name.clone_into(&mut model.name);
    }
    model.room = from.get("context_length").and_then(Value::as_u64);
    if maker == "openrouter" {
        let takes = |name: &str| {
            list(from, "supported_parameters").iter().any(|it| it.as_str() == Some(name))
        };
        let inputs = from.get("architecture").map(|it| list(it, "input_modalities"));
        model.sees = inputs.unwrap_or_default().iter().any(|it| it.as_str() == Some("image"));
        if takes("reasoning") {
            model.efforts = EFFORTS.map(str::to_owned).to_vec();
        }
        // Without tools it could only talk.
        return takes("tools").then_some(model);
    }
    if maker == "openai" || maker == "google" {
        let small = model.name.to_ascii_lowercase();
        let id = id.to_ascii_lowercase();
        if OTHERS.iter().any(|it| small.contains(it) || id.contains(it)) {
            return None;
        }
        model.efforts = EFFORTS.map(str::to_owned).to_vec();
    }
    Some(model)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_kept_and_not_shown() {
        for secret in [Secret::None, Secret::Key("sk-1\"2".into())] {
            assert_eq!(Secret::of_text(&secret.to_text()), secret);
        }
        assert_eq!(format!("{:?}", Secret::Key("sk-12".into())), "Key(…)");
    }

    #[test]
    fn models_tell_what_they_can_do() {
        let from = rune_json::parse_owned(
            r#"{"id": "a-1", "display_name": "A 1", "max_input_tokens": 200000, "max_tokens": 64000,
                "capabilities": {"image_input": {"supported": true},
                    "thinking": {"supported": true, "types": {"adaptive": {"supported": true}}},
                    "effort": {"supported": true, "low": {"supported": true},
                        "medium": {"supported": true}, "xhigh": {"supported": false}}}}"#,
        );
        let model = of_messages(&from.unwrap()).unwrap();
        assert_eq!((model.name.as_str(), model.room), ("A 1", Some(200_000)));
        assert!(model.sees && model.adapts);
        assert_eq!(model.efforts, ["low", "medium"]);
        assert_eq!(Model::of_json(&model.to_json()), Some(model));

        let draws = rune_json::parse_owned(r#"{"id": "some-image-1"}"#).unwrap();
        assert_eq!(of_others(&draws, "openai"), None);
        assert!(of_others(&draws, "custom").is_some());
    }
}
