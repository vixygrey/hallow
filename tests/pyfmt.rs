//! `pyfmt` against the golden fixtures Python wrote (tests/golden, #110).

use hallow::pyfmt::{Style, join, quote, repr, to_json};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn golden(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name)
}

fn fixture(name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(golden(name)).unwrap()).unwrap()
}

fn files_in(directory: &str) -> Vec<PathBuf> {
    let mut paths: Vec<_> = std::fs::read_dir(golden(directory))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no fixtures in {directory}");
    paths
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

#[test]
fn json_writer_matches_python_in_all_three_styles() {
    for case in fixture("json-writer.json").as_array().unwrap() {
        let name = text(&case["name"]);
        let value = &case["value"];
        assert_eq!(
            to_json(value, Style::Default).unwrap(),
            text(&case["default"]),
            "{name}: default"
        );
        assert_eq!(
            to_json(value, Style::Compact).unwrap(),
            text(&case["compact"]),
            "{name}: compact"
        );
        assert_eq!(
            to_json(value, Style::Indent2).unwrap() + "\n",
            text(&case["indent2"]),
            "{name}: indent=2"
        );
    }
}

#[test]
fn receipts_rewrite_to_identical_bytes() {
    for path in files_in("receipts") {
        let bytes = std::fs::read(&path).unwrap();
        let value: Value = serde_json::from_slice(&bytes).unwrap();
        let written = to_json(&value, Style::Default).unwrap() + "\n";
        assert_eq!(written.as_bytes(), bytes, "{}", path.display());
    }
}

#[test]
fn plans_rewrite_to_identical_bytes() {
    for path in files_in("plans") {
        let bytes = std::fs::read(&path).unwrap();
        let value: Value = serde_json::from_slice(&bytes).unwrap();
        let written = to_json(&value, Style::Indent2).unwrap() + "\n";
        assert_eq!(written.as_bytes(), bytes, "{}", path.display());
    }
}

#[test]
fn shell_quoting_matches_python() {
    let cases = fixture("shlex.json");
    for case in cases["quote"].as_array().unwrap() {
        assert_eq!(quote(text(&case["input"])), text(&case["output"]));
    }
    for case in cases["join"].as_array().unwrap() {
        let arguments: Vec<&str> = case["input"].as_array().unwrap().iter().map(text).collect();
        assert_eq!(join(arguments), text(&case["output"]));
    }
}

#[test]
fn launchers_quote_their_target_like_python() {
    // The launcher body is `exec <quoted path> "$@"`; check the quoting rule on
    // every launcher Python wrote, including homes that need quoting.
    for case in fixture("launchers.json").as_array().unwrap() {
        for (name, body) in case["launchers"].as_object().unwrap() {
            let body = text(body);
            let quoted = body
                .strip_prefix("#!/bin/sh\nexec ")
                .and_then(|rest| rest.strip_suffix(" \"$@\"\n"))
                .unwrap_or_else(|| panic!("unexpected launcher shape for {name}: {body:?}"));
            let target = if let Some(inner) = quoted.strip_prefix('\'') {
                inner.strip_suffix('\'').unwrap().replace("'\"'\"'", "'")
            } else {
                quoted.to_string()
            };
            assert!(target.starts_with(text(&case["home"])), "{name}: {target}");
            assert_eq!(quote(&target), quoted, "{name}");
        }
    }
}

#[test]
fn repr_matches_python() {
    for case in fixture("repr.json").as_array().unwrap() {
        assert_eq!(repr(text(&case["input"])), text(&case["output"]));
    }
}
