//! Reads JSON, for the files that the editor makes.

pub use rune_json::Value;

/// Reads a text.
pub fn read(text: &[u8]) -> Result<Value, String> {
    let text = std::str::from_utf8(text).map_err(|_| "it is not text")?;
    rune_json::parse_owned(text).map_err(|why| why.to_string())
}

/// What a list in an object has, and nothing if there is none with that name.
pub fn list<'a>(of: &'a Value, name: &str) -> &'a [Value] {
    of.get(name).and_then(Value::as_array).unwrap_or_default()
}

/// A whole number in an object.
pub fn whole(of: &Value, name: &str) -> Option<i64> {
    of.get(name).and_then(Value::as_i64)
}

/// A text in an object.
pub fn text<'a>(of: &'a Value, name: &str) -> Option<&'a str> {
    of.get(name).and_then(Value::as_str)
}
