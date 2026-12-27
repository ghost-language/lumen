//! `lumen:system`: the machine that the game runs on.

use crate::bind::{self, Bound};
use crate::clipboard;
use crate::engine::Engine;
use ghost_lang::host::{Module, Value};
use std::process::{Command, Stdio};
use std::rc::Rc;

/// The battery: what it is doing, how full it is and for how many seconds it lasts.
/// What is not known is -1.
struct Power {
    state: &'static str,
    percent: i64,
    seconds: i64,
}

const UNKNOWN: Power = Power { state: "unknown", percent: -1, seconds: -1 };

/// What Linux says of its batteries.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn power() -> Power {
    let Ok(supplies) = std::fs::read_dir("/sys/class/power_supply") else {
        return UNKNOWN;
    };
    for supply in supplies.flatten() {
        let read = |name: &str| {
            std::fs::read_to_string(supply.path().join(name)).map(|text| text.trim().to_owned())
        };
        // A mouse has a battery too, but the machine does not run on it.
        if read("type").is_ok_and(|kind| kind == "Battery")
            && read("scope").map_or(true, |scope| scope != "Device")
        {
            let number =
                |name: &str| read(name).ok().and_then(|text| text.parse().ok()).unwrap_or(-1);
            let state = match read("status").as_deref() {
                Ok("Discharging") => "battery",
                Ok("Charging") => "charging",
                Ok("Full" | "Not charging") => "charged",
                _ => "unknown",
            };
            return Power {
                state,
                percent: number("capacity"),
                seconds: number("time_to_empty_now"),
            };
        }
    }
    Power { state: "nobattery", ..UNKNOWN }
}

/// What `pmset` says: `-InternalBattery-0 (id=1)	85%; discharging; 4:32 remaining`.
#[cfg(target_os = "macos")]
fn power() -> Power {
    let Ok(output) = Command::new("pmset").args(["-g", "batt"]).output() else {
        return UNKNOWN;
    };
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let Some(line) = text.lines().find(|line| line.contains("InternalBattery")) else {
        return Power { state: "nobattery", ..UNKNOWN };
    };
    let mut parts = line.split(';').map(str::trim);
    let first = parts.next().unwrap_or_default();
    let percent =
        first.split_whitespace().last().and_then(|part| part.strip_suffix('%')?.parse().ok());
    let state = match parts.next().unwrap_or_default() {
        "discharging" => "battery",
        "charging" | "finishing charge" => "charging",
        "charged" | "AC attached" => "charged",
        _ => "unknown",
    };
    let left = parts.next().and_then(|part| {
        let (hours, minutes) = part.split_whitespace().next()?.split_once(':')?;
        Some((hours.parse::<i64>().ok()? * 60 + minutes.parse::<i64>().ok()?) * 60)
    });
    let seconds = left.filter(|_| state == "battery").unwrap_or(-1);
    Power { state, percent: percent.unwrap_or(-1), seconds }
}

/// Windows only says to a call that Rust can't make safely.
#[cfg(target_os = "windows")]
fn power() -> Power {
    UNKNOWN
}

/// The name of the system, which games compare with `darwin`, `linux` or `windows`.
const SYSTEM: &str = if cfg!(target_os = "macos") { "darwin" } else { std::env::consts::OS };

/// Opens an address in the browser.
fn open(address: &str) -> std::io::Result<()> {
    let mut command = if cfg!(target_os = "macos") {
        Command::new("open")
    } else if cfg!(target_os = "windows") {
        let mut command = Command::new("rundll32");
        command.arg("url.dll,FileProtocolHandler");
        command
    } else {
        Command::new("xdg-open")
    };
    let mut child = command
        .arg(address)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Somebody has to wait for it, or it stays behind as a zombie.
    std::thread::spawn(move || child.wait());
    Ok(())
}

fn is_web_address(address: &str) -> bool {
    let rest = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://"));
    rest.is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'))
        && !address.contains(|character: char| {
            character.is_control() || character.is_whitespace() || character == '"'
        })
}

pub fn module(engine: &Rc<Engine>) -> Module {
    Bound::new(engine, Module::new("system"))
        .function("getClipboardText", 0, |_, _| Ok(clipboard::read()))
        .function("setClipboardText", 1, |_, call| {
            clipboard::write(call.string(0)?.to_owned()).or_else(|why| bind::failed(call, why))
        })
        .function("openUrl", 1, |_, call| {
            let address = call.string(0)?;
            if !is_web_address(address) {
                let help = "only addresses that begin with `http://` or `https://` are opened";
                return bind::wrong(call, 0, format!("can't open `{address}`"), help);
            }
            open(address).or_else(|why| bind::failed(call, why))
        })
        .function("getPowerInfo", 0, |_, _| {
            let Power { state, percent, seconds } = power();
            Ok(Value::List(vec![state.into(), percent.into(), seconds.into()]))
        })
        .property("os", |_| SYSTEM)
        .property("processorCount", |_| {
            std::thread::available_parallelism().map_or(1, |count| count.get() as i64)
        })
        .done()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_addresses_are_opened() {
        assert!(is_web_address("https://ghostlang.org/docs?a=b&c=d"));
        for wrong in [
            "",
            "https://",
            "file:///etc/passwd",
            "https:///x",
            "javascript:1",
            "--help",
            "http://a b",
        ] {
            assert!(!is_web_address(wrong), "{wrong}");
        }
    }
}
