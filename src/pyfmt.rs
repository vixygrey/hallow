//! Byte-compatible Python JSON and `shlex` quoting (#111).
//!
//! Hallow's receipts, spec digests, plans, and launchers were written by Python.
//! Re-writing them with different bytes would make every receipt look changed and
//! every launcher look like someone else's file, so these helpers reproduce
//! Python's output exactly rather than using `serde_json`'s formatter.

use serde_json::Value;
use std::fmt::{self, Write as _};

/// The `json.dumps(value, ...)` styles Hallow writes, all with sorted keys
/// except [`Style::InOrder`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Python's default separators `", "` and `": "`: receipts and legacy identities.
    Default,
    /// `separators=(",", ":")`: deployment spec identities.
    Compact,
    /// `indent=2`: plans and reports. Callers add the trailing newline.
    Indent2,
    /// Python's default separators with keys in stored order (no
    /// `sort_keys`): Ryogami requests.
    InOrder,
}

/// A value Hallow never writes and this module therefore does not format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsupportedFloat(pub String);

impl fmt::Display for UnsupportedFloat {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Cannot write the non-integer number {}", self.0)
    }
}

impl std::error::Error for UnsupportedFloat {}

/// `json.dumps(value, sort_keys=True)` in the given style, with Python's default
/// `ensure_ascii=True`: everything outside printable ASCII is escaped as `\uXXXX`,
/// using surrogate pairs above U+FFFF.
///
/// Hallow's documents never contain floats, and Python formats them differently
/// from Rust, so a float is refused rather than written in a way Python wouldn't.
pub fn to_json(value: &Value, style: Style) -> Result<String, UnsupportedFloat> {
    let mut out = String::new();
    write_value(&mut out, value, style, 0)?;
    Ok(out)
}

fn write_value(
    out: &mut String,
    value: &Value,
    style: Style,
    depth: usize,
) -> Result<(), UnsupportedFloat> {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(number) => {
            if let Some(integer) = number.as_i64() {
                write!(out, "{integer}").unwrap();
            } else if let Some(integer) = number.as_u64() {
                write!(out, "{integer}").unwrap();
            } else {
                return Err(UnsupportedFloat(number.to_string()));
            }
        }
        Value::String(text) => write_string(out, text),
        Value::Array(items) => {
            write_container(out, style, depth, ('[', ']'), items.iter(), |out, item| {
                write_value(out, item, style, depth + 1)
            })?
        }
        Value::Object(map) => {
            // Python sorts keys by code point; Rust's str ordering (UTF-8 bytes)
            // gives the same order, unlike UTF-16 code units.
            let mut entries: Vec<_> = map.iter().collect();
            if style != Style::InOrder {
                entries.sort_by_key(|(key, _)| *key);
            }
            let key_separator = if style == Style::Compact { ":" } else { ": " };
            write_container(
                out,
                style,
                depth,
                ('{', '}'),
                entries.into_iter(),
                |out, (key, item)| {
                    write_string(out, key);
                    out.push_str(key_separator);
                    write_value(out, item, style, depth + 1)
                },
            )?
        }
    }
    Ok(())
}

fn write_container<T>(
    out: &mut String,
    style: Style,
    depth: usize,
    (open, close): (char, char),
    items: impl ExactSizeIterator<Item = T>,
    mut write_item: impl FnMut(&mut String, T) -> Result<(), UnsupportedFloat>,
) -> Result<(), UnsupportedFloat> {
    out.push(open);
    // Python writes empty containers inline, even with indent=2.
    if items.len() == 0 {
        out.push(close);
        return Ok(());
    }
    for (index, item) in items.enumerate() {
        match (style, index) {
            (Style::Indent2, 0) => newline(out, depth + 1),
            (Style::Indent2, _) => {
                out.push(',');
                newline(out, depth + 1);
            }
            (Style::Default | Style::InOrder | Style::Compact, 0) => {}
            (Style::Default | Style::InOrder, _) => out.push_str(", "),
            (Style::Compact, _) => out.push(','),
        }
        write_item(out, item)?;
    }
    if style == Style::Indent2 {
        newline(out, depth);
    }
    out.push(close);
    Ok(())
}

fn newline(out: &mut String, depth: usize) {
    out.push('\n');
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn write_string(out: &mut String, text: &str) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            ' '..='~' => out.push(character),
            _ => {
                let mut units = [0u16; 2];
                for unit in character.encode_utf16(&mut units) {
                    write!(out, "\\u{unit:04x}").unwrap();
                }
            }
        }
    }
    out.push('"');
}

/// Python's `shlex.quote`: unchanged when every character is in
/// `[A-Za-z0-9_@%+=:,./-]`, `''` when empty, otherwise wrapped in single quotes
/// with each `'` written as `'"'"'`.
pub fn quote(value: &str) -> String {
    if value.is_empty() {
        return "''".to_string();
    }
    let safe =
        |character: char| character.is_ascii_alphanumeric() || "_@%+=:,./-".contains(character);
    if value.chars().all(safe) {
        return value.to_string();
    }
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

/// Python's `shlex.join`: each argument quoted, separated by single spaces.
pub fn join<I, S>(arguments: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    arguments
        .into_iter()
        .map(|argument| quote(argument.as_ref()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Python's `repr()` of a string, as Hallow's error messages quote paths:
/// single quotes unless the text contains `'` and no `"`; backslash, the quote,
/// `\t`, `\n`, and `\r` escaped; other non-printable characters as `\xNN`,
/// `\uNNNN`, or `\UNNNNNNNN`.
///
/// Python decides "printable" from the full Unicode database. This covers the
/// categories Python escapes (control, format, separators other than the space,
/// and private use) for every assigned code point, but treats unassigned code
/// points as printable, where Python would escape them.
pub fn repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::new();
    out.push(quote);
    for character in text.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ if character == quote => {
                out.push('\\');
                out.push(character);
            }
            ' '..='~' => out.push(character),
            _ if character.is_ascii() || !python_printable(character) => {
                let code = u32::from(character);
                if code <= 0xff {
                    write!(out, "\\x{code:02x}").unwrap();
                } else if code <= 0xffff {
                    write!(out, "\\u{code:04x}").unwrap();
                } else {
                    write!(out, "\\U{code:08x}").unwrap();
                }
            }
            _ => out.push(character),
        }
    }
    out.push(quote);
    out
}

/// Python's `str.isprintable()` for one character: ASCII from the space to
/// `~`, and every other character outside the categories Python escapes.
/// Unassigned code points count as printable here (see [`repr`]).
pub fn isprintable(character: char) -> bool {
    if character.is_ascii() {
        (' '..='~').contains(&character)
    } else {
        python_printable(character)
    }
}

/// Non-ASCII code points Python's `str.isprintable()` rejects: categories Cc,
/// Cf, Zs (other than the space), Zl, Zp, and Co.
fn python_printable(character: char) -> bool {
    !matches!(
        u32::from(character),
        0x80..=0xa0
            | 0xad
            | 0x600..=0x605
            | 0x61c
            | 0x6dd
            | 0x70f
            | 0x890..=0x891
            | 0x8e2
            | 0x1680
            | 0x180e
            | 0x2000..=0x200f
            | 0x2028..=0x202f
            | 0x205f..=0x2064
            | 0x2066..=0x206f
            | 0x3000
            | 0xe000..=0xf8ff
            | 0xfeff
            | 0xfff9..=0xfffb
            | 0x110bd
            | 0x110cd
            | 0x13430..=0x1343f
            | 0x1bca0..=0x1bca3
            | 0x1d173..=0x1d17a
            | 0xe0001
            | 0xe0020..=0xe007f
            | 0xf0000..=0xffffd
            | 0x100000..=0x10fffd
    )
}

/// Python's `repr()` (and `str()`) of a JSON value: `None`, `True`, and
/// `False`, quoted strings, and `[...]` and `{...}` with `", "` and `": "`,
/// keys in their stored order. A float is refused, as in [`to_json`].
pub fn repr_value(value: &Value) -> Result<String, UnsupportedFloat> {
    Ok(match value {
        Value::Null => "None".to_string(),
        Value::Bool(true) => "True".to_string(),
        Value::Bool(false) => "False".to_string(),
        Value::Number(number) => match (number.as_i64(), number.as_u64()) {
            (Some(integer), _) => integer.to_string(),
            (_, Some(integer)) => integer.to_string(),
            _ => return Err(UnsupportedFloat(number.to_string())),
        },
        Value::String(text) => repr(text),
        Value::Array(items) => {
            let items: Result<Vec<String>, _> = items.iter().map(repr_value).collect();
            format!("[{}]", items?.join(", "))
        }
        Value::Object(map) => {
            let fields: Result<Vec<String>, UnsupportedFloat> = map
                .iter()
                .map(|(key, value)| Ok(format!("{}: {}", repr(key), repr_value(value)?)))
                .collect();
            format!("{{{}}}", fields?.join(", "))
        }
    })
}

/// Python's `str.isspace()`: Unicode whitespace plus the ASCII information
/// separators U+001C to U+001F, which Rust doesn't count.
pub fn isspace(character: char) -> bool {
    character.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&character)
}

/// Python's `str.strip()`.
pub fn strip(text: &str) -> &str {
    text.trim_matches(isspace)
}

/// Python's `str.rstrip()`.
pub fn rstrip(text: &str) -> &str {
    text.trim_end_matches(isspace)
}

/// Python's `bytes.decode("utf-8")`, failing with the message of the
/// `UnicodeDecodeError` it raises.
pub fn decode_utf8(bytes: &[u8]) -> Result<&str, String> {
    std::str::from_utf8(bytes).map_err(|error| {
        let start = error.valid_up_to();
        let (length, reason) = match error.error_len() {
            None => (bytes.len() - start, "unexpected end of data"),
            Some(length) => match bytes[start] {
                0x80..=0xc1 | 0xf5..=0xff => (length, "invalid start byte"),
                _ => (length, "invalid continuation byte"),
            },
        };
        let place = if length == 1 {
            format!("byte 0x{:02x} in position {start}", bytes[start])
        } else {
            format!("bytes in position {start}-{}", start + length - 1)
        };
        format!("'utf-8' codec can't decode {place}: {reason}")
    })
}

/// Python's `str.splitlines()`: splits on every line boundary Python knows
/// (`\n`, `\r`, `\r\n`, and the Unicode separators), with no trailing empty line.
pub fn splitlines(text: &str) -> Vec<&str> {
    let boundary = |c: char| {
        matches!(
            c,
            '\n' | '\r'
                | '\u{0b}'
                | '\u{0c}'
                | '\u{1c}'
                | '\u{1d}'
                | '\u{1e}'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        )
    };
    let mut lines = Vec::new();
    let mut start = 0;
    let mut characters = text.char_indices().peekable();
    while let Some((index, character)) = characters.next() {
        if boundary(character) {
            lines.push(&text[start..index]);
            let mut end = index + character.len_utf8();
            if character == '\r' && characters.peek().map(|(_, next)| *next) == Some('\n') {
                characters.next();
                end += 1;
            }
            start = end;
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Every string of up to three characters over an alphabet of quoting and
    /// escaping hazards: empty strings, quotes, backslashes, control characters,
    /// non-ASCII, and characters beyond the BMP.
    fn hazards() -> Vec<String> {
        let alphabet = ['a', ' ', '\'', '"', '\\', '\n', '\u{7f}', 'é', '🕯', '/'];
        let mut strings = vec![String::new()];
        let mut frontier = vec![String::new()];
        for _ in 0..3 {
            frontier = frontier
                .iter()
                .flat_map(|prefix| {
                    alphabet
                        .iter()
                        .map(move |character| format!("{prefix}{character}"))
                })
                .collect();
            strings.extend(frontier.iter().cloned());
        }
        strings
    }

    /// Undo POSIX single-quote and bare-word quoting, as a shell would.
    fn unquote(quoted: &str) -> String {
        let mut out = String::new();
        let mut characters = quoted.chars();
        while let Some(character) = characters.next() {
            match character {
                '\'' => out.extend(characters.by_ref().take_while(|&c| c != '\'')),
                '"' => out.extend(characters.by_ref().take_while(|&c| c != '"')),
                other => out.push(other),
            }
        }
        out
    }

    #[test]
    fn quoting_round_trips_through_a_shell_for_every_hazard() {
        for value in hazards() {
            let quoted = quote(&value);
            assert_eq!(unquote(&quoted), value, "quote({value:?}) = {quoted:?}");
            assert!(!quoted.is_empty());
        }
    }

    #[test]
    fn safe_strings_are_left_alone_and_others_are_wrapped() {
        assert_eq!(quote("a@b%c+d=e:f,g./h-i_j"), "a@b%c+d=e:f,g./h-i_j");
        assert_eq!(quote(""), "''");
        assert_eq!(quote("it's"), "'it'\"'\"'s'");
        assert_eq!(quote("zoë"), "'zoë'");
        assert_eq!(join(["echo", "a b", ""]), "echo 'a b' ''");
        assert_eq!(join(Vec::<&str>::new()), "");
    }

    #[test]
    fn every_hazard_writes_ascii_json_that_parses_back() {
        for value in hazards() {
            let original = json!({ value.clone(): [value.clone()] });
            for style in [Style::Default, Style::Compact, Style::Indent2] {
                let written = to_json(&original, style).unwrap();
                assert!(
                    written.is_ascii(),
                    "{style:?} wrote non-ASCII for {value:?}"
                );
                let parsed: Value = serde_json::from_str(&written).unwrap();
                assert_eq!(parsed, original, "{style:?} round trip for {value:?}");
            }
        }
    }

    #[test]
    fn escapes_match_python() {
        let text = json!("\u{7f}é🕯\u{8}\u{c}");
        assert_eq!(
            to_json(&text, Style::Default).unwrap(),
            "\"\\u007f\\u00e9\\ud83d\\udd6f\\b\\f\""
        );
    }

    #[test]
    fn whitespace_follows_python() {
        assert!(isspace('\u{1f}') && isspace(' ') && isspace('\u{85}'));
        assert!(!isspace('\u{200b}'));
        assert_eq!(strip("\u{1c} a b \t"), "a b");
    }

    #[test]
    fn splitlines_follows_python() {
        assert_eq!(
            splitlines("a\nb\r\nc\rd\u{2028}e\n"),
            ["a", "b", "c", "d", "e"]
        );
        assert_eq!(splitlines("a\n\nb"), ["a", "", "b"]);
        assert!(splitlines("").is_empty());
    }

    #[test]
    fn floats_are_refused() {
        let error = to_json(&json!({ "ratio": 0.5 }), Style::Default).unwrap_err();
        assert_eq!(error.to_string(), "Cannot write the non-integer number 0.5");
    }

    #[test]
    fn values_repr_like_python_dicts() {
        let value: Value = serde_json::from_str(
            r#"{"id": "app", "third_party": true, "none": null, "n": [0, -1, 9223372036854775808], "nested": {"s": "it's \"q\" é 🕯️", "e": {}}, "empty": []}"#,
        )
        .unwrap();
        assert_eq!(
            repr_value(&value).unwrap(),
            "{'id': 'app', 'third_party': True, 'none': None, 'n': [0, -1, 9223372036854775808], 'nested': {'s': 'it\\'s \"q\" é 🕯\u{fe0f}', 'e': {}}, 'empty': []}"
        );
        assert!(repr_value(&serde_json::json!([1.5])).is_err());
    }
}
