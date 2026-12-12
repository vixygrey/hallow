//! `difflib` against Python's get_close_matches and unified_diff
//! (tests/golden/close-matches.json and unified-diffs.json).

use hallow::difflib::{get_close_matches, unified_diff};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn golden(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name)
}

#[test]
fn close_matches_match_python() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/close-matches.json");
    let cases: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    for case in cases.as_array().unwrap() {
        let word = case["word"].as_str().unwrap();
        let possibilities = case["possibilities"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap());
        let n = case["n"].as_u64().unwrap() as usize;
        let cutoff = case["cutoff"].as_f64().unwrap();
        let expected: Vec<&str> = case["result"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap())
            .collect();
        assert_eq!(
            get_close_matches(word, possibilities, n, cutoff),
            expected,
            "word {word:?}"
        );
    }
}

#[test]
fn unified_diffs_match_python() {
    let cases: Value =
        serde_json::from_slice(&std::fs::read(golden("unified-diffs.json")).unwrap()).unwrap();
    for case in cases.as_array().unwrap() {
        let lines = |key: &str| -> Vec<String> {
            case[key]
                .as_str()
                .unwrap()
                .split_inclusive('\n')
                .map(str::to_string)
                .collect()
        };
        let (current, desired) = (lines("current"), lines("desired"));
        let current: Vec<&str> = current.iter().map(String::as_str).collect();
        let desired: Vec<&str> = desired.iter().map(String::as_str).collect();
        let expected: Vec<&str> = case["diff"]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| line.as_str().unwrap())
            .collect();
        assert_eq!(
            unified_diff(&current, &desired, "current/x", "desired/x"),
            expected,
            "{}",
            case["name"]
        );
    }
}
