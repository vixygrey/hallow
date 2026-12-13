//! The Ryoku fixed theme (#131): the Estate palette saved and selected through
//! Ryogami, Ryoku's desktop daemon, over its Unix socket. A port of
//! `ryoku_theme_roles`, `ryogami_call`, and `ryoku_theme_matches`.

use crate::embedded;
use crate::files::{Error, Files, Result};
use crate::pyfmt::{self, Style};
use serde_json::{Map, Value, json};
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

/// The palette's name, as Ryoku shows it.
pub const NAME: &str = "Estate";

/// Where Ryogami keeps the saved palette, relative to home.
pub const PATH: &str = ".local/share/ryoku/themes/Estate";

/// Ryogami's settings, relative to home.
pub const SETTINGS: &str = ".config/ryoku/ryogami.json";

/// Ryogami's socket, in `XDG_RUNTIME_DIR`.
pub const SOCKET: &str = "ryogami.sock";

/// The most a Ryogami reply may be, newline included.
const REPLY_LIMIT: u64 = 65536;

fn refuse<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Safety(message.into()))
}

/// `ryoku_theme_roles`: Ryoku's theme roles from `theme/palette.json`, in
/// Python's order, as a JSON object.
pub fn roles() -> Result<Map<String, Value>> {
    let palette: Value = serde_json::from_slice(embedded::PALETTE.bytes)
        .map_err(|error| Error::Safety(format!("Invalid palette: {error}")))?;
    if palette["name"] != NAME {
        return refuse("Unexpected Ryoku palette name");
    }
    let mut roles = Map::new();
    for (role, color) in [
        ("primary", "lilac"),
        ("primaryText", "bg"),
        ("surface", "panel"),
        ("surfaceText", "fg"),
        ("surfaceVariant", "panel_soft"),
        ("surfaceContainer", "current"),
        ("background", "bg"),
        ("outline", "selection"),
        ("tertiary", "rose"),
    ] {
        let value = palette["colors"][color].as_str().unwrap_or_default();
        let valid = value.len() == 7
            && value.starts_with('#')
            && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit());
        if !valid {
            return refuse("Invalid Ryoku palette color");
        }
        roles.insert(role.to_string(), json!(value));
    }
    Ok(roles)
}

/// A `#rrggbb` color's channels.
fn channels(color: &str) -> [u8; 3] {
    let channel = |index: usize| u8::from_str_radix(&color[1 + 2 * index..3 + 2 * index], 16);
    [0, 1, 2].map(|index| channel(index).unwrap_or(0))
}

/// `mix`: each channel `ratio` of the way from `a` to `b`, truncated.
fn mix(a: &str, b: &str, ratio: f64) -> String {
    let (left, right) = (channels(a), channels(b));
    let mixed: String = (0..3)
        .map(|index| {
            let (x, y) = (f64::from(left[index]), f64::from(right[index]));
            format!("{:02x}", (x + (y - x) * ratio) as i64)
        })
        .collect();
    format!("#{mixed}")
}

/// `ink`: black on a light color, white on a dark one.
fn ink(color: &str) -> &'static str {
    let [red, green, blue] = channels(color).map(f64::from);
    if (0.299 * red + 0.587 * green + 0.114 * blue) / 255.0 > 0.5 {
        "#000000"
    } else {
        "#ffffff"
    }
}

/// The `scheme.json` Ryogami writes for these roles.
fn scheme(roles: &Map<String, Value>) -> Value {
    let role = |name: &str| roles[name].as_str().unwrap_or_default();
    let expected = json!({
        "mPrimary": role("primary"),
        "mOnPrimary": role("primaryText"),
        "mSecondary": role("tertiary"),
        "mOnSecondary": ink(role("tertiary")),
        "mTertiary": role("tertiary"),
        "mOnTertiary": ink(role("tertiary")),
        "mSurface": role("surface"),
        "mOnSurface": role("surfaceText"),
        "mSurfaceVariant": role("surfaceVariant"),
        "mOnSurfaceVariant": mix(role("surfaceText"), role("surface"), 0.25),
        "mOutline": role("outline"),
        "mShadow": "#000000",
    });
    let with = |error: &str, on_error: &str| {
        let mut colors = expected.as_object().expect("an object").clone();
        colors.insert("mError".into(), json!(error));
        colors.insert("mOnError".into(), json!(on_error));
        Value::Object(colors)
    };
    json!({"dark": with("#ffb4ab", "#690005"), "light": with("#ba1a1a", "#ffffff")})
}

/// A small JSON file, or nothing if it can't be read or parsed.
fn read_json(path: &Path, limit: u64) -> Option<Value> {
    let data = Files::read_bounded(path, limit).ok()?;
    let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data);
    serde_json::from_slice(data).ok()
}

/// `ryoku_theme_matches`: the theme directory at `path` holds exactly the
/// palette Ryogami saves for these roles. Anything unreadable doesn't match.
pub fn matches(path: &Path, roles: &Map<String, Value>) -> bool {
    let (Some(meta), Some(saved)) = (
        read_json(&path.join("meta.json"), 4096),
        read_json(&path.join("scheme.json"), 16384),
    ) else {
        return false;
    };
    meta == json!({"label": NAME, "provider": "designer"}) && saved == scheme(roles)
}

/// Python's truthiness of a JSON value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

/// Python's `str()` of a JSON value: a string as it is, anything else as its
/// repr.
fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        value => pyfmt::repr_value(value).unwrap_or_else(|_| value.to_string()),
    }
}

/// `ryogami_call`: one JSON request line to Ryogami's socket in `runtime`
/// (`XDG_RUNTIME_DIR`), and its one-line reply's `result`. Replies over
/// 64 KiB, without a newline, for another request, or reporting an error
/// stop the rite.
pub fn call(runtime: Option<&OsStr>, method: &str, params: Value) -> Result<Map<String, Value>> {
    let Some(runtime) = runtime.filter(|runtime| !runtime.is_empty()) else {
        return refuse("Fixed Ryoku theme requires an active desktop session (XDG_RUNTIME_DIR)");
    };
    let mut connection = UnixStream::connect(Path::new(runtime).join(SOCKET))?;
    connection.set_read_timeout(Some(Duration::from_secs(15)))?;
    connection.set_write_timeout(Some(Duration::from_secs(15)))?;
    let request = json!({"id": 1, "method": method, "params": params});
    let mut line = pyfmt::to_json(&request, Style::InOrder)
        .map_err(|error| Error::Safety(error.to_string()))?;
    line.push('\n');
    connection.write_all(line.as_bytes())?;
    let mut reply = Vec::new();
    BufReader::new(connection)
        .take(REPLY_LIMIT + 1)
        .read_until(b'\n', &mut reply)?;
    let invalid = || refuse(format!("Invalid Ryogami reply to {method}"));
    if reply.is_empty() || reply.len() as u64 > REPLY_LIMIT || !reply.ends_with(b"\n") {
        return invalid();
    }
    let Ok(Value::Object(reply)) = serde_json::from_slice::<Value>(&reply) else {
        return invalid();
    };
    if reply.get("id").and_then(Value::as_f64) != Some(1.0) {
        return refuse(format!("Mismatched Ryogami reply to {method}"));
    }
    if let Some(error) = reply.get("error").filter(|error| truthy(error)) {
        let message = match error {
            Value::Object(fields) => fields.get("message").unwrap_or(error),
            error => error,
        };
        return refuse(format!("Ryogami {method}: {}", text(message)));
    }
    match reply.get("result") {
        Some(Value::Object(result)) => Ok(result.clone()),
        _ => refuse(format!("Invalid Ryogami result for {method}")),
    }
}

#[cfg(test)]
pub(crate) mod tests;
