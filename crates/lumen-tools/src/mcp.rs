//! Offers the tools to other programs with the Model Context Protocol: `lumen mcp`.
//!
//! A program such as Claude Code or VS Code starts it and writes a request on each line, in
//! JSON-RPC. Nothing else may be printed. Since its version of July 2026 every request says all
//! that is needed to answer it. The versions before that begin with a greeting, and most programs
//! still speak those, so both are answered.

use rune_json::Value;
use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use crate::list::ADVICE;
use crate::values::{object, text};
use crate::{Block, Player, TOOLS, Tools, base64};

/// The version in which each request stands alone.
const NEW: &str = "2026-07-28";
/// Those that begin with a greeting, the newest first.
const OLD: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// How long what is told of the tools is true, in milliseconds. It only changes with Lumen itself.
const FRESH: i64 = 3_600_000;

const NOT_JSON: i64 = -32700;
const NO_REQUEST: i64 = -32600;
const NO_METHOD: i64 = -32601;
const WRONG: i64 = -32602;
const NO_VERSION: i64 = -32022;

/// What went wrong with a request: its number, what it is, and more about it.
type Failure = (i64, String, Option<Value>);

/// Runs `lumen mcp`, for the games in a folder or in the one it is started in.
pub fn run(arguments: &[OsString]) -> Result<i32, String> {
    let folder = match arguments {
        [] => PathBuf::from("."),
        [folder] if !folder.to_string_lossy().starts_with('-') => PathBuf::from(folder),
        _ => return Err("usage: lumen mcp [directory]".to_owned()),
    };
    let program =
        std::env::current_exe().map_err(|why| format!("can't find Lumen itself: {why}"))?;
    serve(&folder, Player { program, flag: None })
}

/// Offers the tools for a folder to whoever has started this program, until they have no more to
/// ask. The player is what runs a game.
pub fn serve(folder: &Path, player: Player) -> Result<i32, String> {
    let mut server = Server::new(Tools::new(folder, player)?);
    let mut out = std::io::stdout();
    for line in std::io::stdin().lock().split(b'\n') {
        let line = line.map_err(|why| format!("can't read a request: {why}"))?;
        let line = String::from_utf8_lossy(&line);
        if line.trim().is_empty() {
            continue;
        }
        if let Some(answer) = server.answer(&line)
            && writeln!(out, "{answer}").and_then(|()| out.flush()).is_err()
        {
            // Nobody listens any longer.
            break;
        }
    }
    Ok(0)
}

/// Answers requests.
pub struct Server {
    tools: Tools,
}

impl Server {
    /// A server with these tools.
    pub fn new(tools: Tools) -> Server {
        Server { tools }
    }

    /// The answer to a line, which is a line as well. A message that needs none has none.
    pub fn answer(&mut self, line: &str) -> Option<String> {
        let answer = match rune_json::parse_owned(line) {
            Err(why) => Some(failed(
                Value::Null,
                (NOT_JSON, format!("can't read the request: {why}"), None),
            )),
            Ok(request) => match request.as_array() {
                // Several at once, which was only possible in 2025-03-26.
                Some(several) => {
                    let answers: Vec<Value> =
                        several.iter().filter_map(|it| self.follow(it)).collect();
                    (!answers.is_empty()).then(|| answers.into())
                }
                None => self.follow(&request),
            },
        };
        // What is made here can always be written.
        rune_json::to_string(&answer?).ok()
    }

    fn follow(&mut self, request: &Value) -> Option<Value> {
        let id = request.get("id").filter(|it| it.as_str().is_some() || it.as_f64().is_some());
        let Some(method) = request.get("method").and_then(Value::as_str) else {
            // An answer to something that was never asked needs none either.
            let is_answer = request.get("result").or(request.get("error")).is_some();
            let failure = (NO_REQUEST, "a request needs a `method`".to_owned(), None);
            return (!is_answer).then(|| failed(id.cloned().unwrap_or(Value::Null), failure));
        };
        let id = id?.clone();
        let nothing = Value::Null;
        let given = request.get("params").unwrap_or(&nothing);
        let version =
            given.get("_meta").and_then(|it| text(it, "io.modelcontextprotocol/protocolVersion"));
        Some(match self.result(method, given, version) {
            Ok(mut fields) => {
                if version.is_some() {
                    fields.insert(0, ("resultType".to_owned(), "complete".into()));
                    let about = object([("io.modelcontextprotocol/serverInfo", about())]);
                    fields.push(("_meta".to_owned(), about));
                }
                object([("jsonrpc", "2.0".into()), ("id", id), ("result", fields.into())])
            }
            Err(failure) => failed(id, failure),
        })
    }

    fn result(
        &mut self,
        method: &str,
        given: &Value,
        version: Option<&str>,
    ) -> Result<Vec<(String, Value)>, Failure> {
        if let Some(version) = version.filter(|it| *it != NEW) {
            let all: Vec<Value> = [NEW].iter().chain(&OLD).map(|it| (*it).into()).collect();
            let more = object([("supported", all.into()), ("requested", version.into())]);
            return Err((NO_VERSION, "Unsupported protocol version".to_owned(), Some(more)));
        }
        let field = |name: &str, value: Value| (name.to_owned(), value);
        let can = || {
            field("capabilities", object([("tools", Value::from(Vec::<(String, Value)>::new()))]))
        };
        // Only the newer version has a word for how long an answer can be kept.
        let fresh = || {
            let fields = [field("ttlMs", FRESH.into()), field("cacheScope", "public".into())];
            fields.into_iter().filter(|_| version.is_some())
        };
        match method {
            "initialize" => {
                let wanted = text(given, "protocolVersion").unwrap_or_default();
                let version = OLD.into_iter().find(|it| *it == wanted).unwrap_or(OLD[0]);
                Ok(vec![
                    field("protocolVersion", version.into()),
                    can(),
                    field("serverInfo", about()),
                    field("instructions", ADVICE.into()),
                ])
            }
            "server/discover" => {
                let mut all = vec![
                    field("supportedVersions", vec![NEW].into()),
                    can(),
                    field("instructions", ADVICE.into()),
                ];
                all.extend(fresh());
                Ok(all)
            }
            "ping" => Ok(Vec::new()),
            "tools/list" => {
                let mut all =
                    vec![field("tools", TOOLS.iter().map(tool).collect::<Vec<_>>().into())];
                all.extend(fresh());
                Ok(all)
            }
            "tools/call" => {
                let name = text(given, "name").unwrap_or_default();
                if !TOOLS.iter().any(|it| it.name == name) {
                    return Err((WRONG, format!("Unknown tool: {name}"), None));
                }
                Ok(self.call(name, given.get("arguments").unwrap_or(&Value::Null)))
            }
            _ => Err((NO_METHOD, format!("Method not found: {method}"), None)),
        }
    }

    /// Uses a tool. What it can't do is an answer too, so that the AI reads it and tries again.
    fn call(&mut self, name: &str, given: &Value) -> Vec<(String, Value)> {
        let answer = catch_unwind(AssertUnwindSafe(|| self.tools.call(name, given)));
        let answer = answer.unwrap_or_else(|_| {
            Err(format!("`{name}` stopped unexpectedly. This is a bug in Lumen; please report it"))
        });
        let is_error = answer.is_err();
        let blocks = answer.unwrap_or_else(|why| vec![Block::Text(why)]);
        let blocks: Vec<Value> = blocks.iter().map(block).collect();
        vec![("content".to_owned(), blocks.into()), ("isError".to_owned(), is_error.into())]
    }
}

fn failed(id: Value, (code, message, more): Failure) -> Value {
    let mut error = vec![("code".to_owned(), code.into()), ("message".to_owned(), message.into())];
    error.extend(more.map(|it| ("data".to_owned(), it)));
    object([("jsonrpc", "2.0".into()), ("id", id), ("error", error.into())])
}

fn about() -> Value {
    object([
        ("name", "lumen".into()),
        ("title", "Lumen".into()),
        ("version", lumen::engine::VERSION.into()),
    ])
}

fn tool(it: &crate::Tool) -> Value {
    object([
        ("name", it.name.into()),
        ("title", it.title.into()),
        ("description", it.about.into()),
        // A test reads every one of them.
        ("inputSchema", rune_json::parse_owned(it.takes).unwrap_or(Value::Null)),
        (
            "annotations",
            object([
                ("title", it.title.into()),
                ("readOnlyHint", it.only_reads.into()),
                ("openWorldHint", false.into()),
            ]),
        ),
    ])
}

fn block(it: &Block) -> Value {
    match it {
        Block::Text(text) => object([("type", "text".into()), ("text", (&**text).into())]),
        Block::Picture(png) => object([
            ("type", "image".into()),
            ("data", base64::encode(png).into()),
            ("mimeType", "image/png".into()),
        ]),
    }
}
