//! `difflib` against Python's get_close_matches (tests/golden/close-matches.json).

use hallow::difflib::get_close_matches;
use serde_json::Value;
use std::path::Path;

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
