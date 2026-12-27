//! Reads JSON and makes it.

use rune_json::Value;

/// An object with these fields.
pub fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::from(fields.map(|(name, value)| (name.to_owned(), value)).to_vec())
}

/// A text in an object, if it has something in it.
pub fn text<'a>(of: &'a Value, name: &str) -> Option<&'a str> {
    of.get(name).and_then(Value::as_str).filter(|it| !it.trim().is_empty())
}

/// A list in an object, which has nothing in it if there is none.
pub fn list<'a>(of: &'a Value, name: &str) -> &'a [Value] {
    of.get(name).and_then(Value::as_array).unwrap_or_default()
}

/// A whole number in an object that is from one to another, or nothing if there is none.
pub fn whole(of: &Value, name: &str, from: i64, to: i64) -> Result<Option<i64>, String> {
    let Some(value) = of.get(name).filter(|it| !matches!(it, Value::Null)) else { return Ok(None) };
    let number = value.as_i64().filter(|it| (from..=to).contains(it));
    number.map(Some).ok_or_else(|| format!("`{name}` has to be a whole number from {from} to {to}"))
}
