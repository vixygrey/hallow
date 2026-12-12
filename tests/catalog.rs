//! The catalog port against Python's behavior (tests/golden, #110 and #113).

use hallow::catalog::{self, Catalog};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn golden(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/golden")
            .join(name),
    )
    .unwrap()
}

fn set(values: &[&str]) -> BTreeSet<String> {
    values.iter().map(|value| value.to_string()).collect()
}

#[test]
fn the_embedded_grimoire_is_valid() {
    let catalog = Catalog::load().unwrap();
    assert!(catalog.entries().len() > 50);
    assert!(
        catalog
            .circles()
            .iter()
            .any(|circle| circle.name == "terminal")
    );
}

#[test]
fn catalog_digest_matches_python() {
    let expected = String::from_utf8(golden("catalog-digest.txt")).unwrap();
    assert_eq!(catalog::digest(), expected.trim_end());
}

#[test]
fn every_validation_rule_fails_like_python() {
    let cases: Value = serde_json::from_slice(&golden("catalog-errors.json")).unwrap();
    for case in cases.as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let entries = case["catalog"].as_str().unwrap().as_bytes();
        let profiles = case["profiles"].as_str().unwrap().as_bytes();
        let result = Catalog::from_sources(&[("catalog/core.json", entries)], profiles);
        match (result, case.get("error")) {
            (Ok(catalog), None) => {
                assert_eq!(
                    catalog.entries().len() as u64,
                    case["entries"].as_u64().unwrap()
                )
            }
            (Err(error), Some(expected)) => {
                assert_eq!(error.to_string(), expected.as_str().unwrap(), "{name}")
            }
            (Ok(_), Some(expected)) => panic!("{name}: expected {expected}, but it loaded"),
            (Err(error), None) => panic!("{name}: expected success, got {error}"),
        }
    }
}

#[test]
fn suggestions_match_python() {
    let catalog = Catalog::load().unwrap();
    let aliases = catalog.aliases().unwrap();
    let circles: BTreeMap<String, String> = catalog
        .circles()
        .iter()
        .map(|circle| (circle.name.clone(), circle.name.clone()))
        .collect();
    let cases: Value = serde_json::from_slice(&golden("suggestions.json")).unwrap();
    for case in cases.as_array().unwrap() {
        let unknown: BTreeSet<String> = case["unknown"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_string())
            .collect();
        let candidates = match case["candidates"].as_str().unwrap() {
            "aliases" => &aliases,
            _ => &circles,
        };
        assert_eq!(
            catalog::suggest(&unknown, candidates),
            case["hint"].as_str().unwrap()
        );
    }
}

// Ported from tests/test_safety.py: circles expand to canonical IDs, and
// banishment removes an entry from them.
#[test]
fn circles_expand_canonical_ids_and_allow_banishment() {
    let catalog = Catalog::load().unwrap();
    let members = catalog.circle_members(&["terminal".to_string()]);
    let selected = catalog::select(
        catalog.entries(),
        false,
        &set(&[]),
        &set(&["duf"]),
        &members,
    );
    let ids: Vec<&str> = selected.iter().map(|entry| entry.id()).collect();
    assert!(ids.contains(&"micro") && ids.contains(&"zellij"));
    assert!(!ids.contains(&"duf"));
}

#[test]
fn selection_rules_match_python() {
    let catalog = Catalog::load().unwrap();
    let entries = catalog.entries();
    let none = set(&[]);
    // Nothing requested selects everything; theme-only selects nothing.
    assert_eq!(
        catalog::select(entries, false, &none, &none, &none).len(),
        entries.len()
    );
    assert!(catalog::select(entries, true, &set(&["micro"]), &none, &none).is_empty());
    // Summoned entries join the circles' members, in catalog order.
    let members = catalog.circle_members(&["ai".to_string()]);
    let selected = catalog::select(entries, false, &set(&["micro"]), &none, &members);
    let ids: Vec<&str> = selected.iter().map(|entry| entry.id()).collect();
    let mut expected: Vec<&str> = entries
        .iter()
        .map(|entry| entry.id())
        .filter(|id| *id == "micro" || members.contains(*id))
        .collect();
    expected.dedup();
    assert_eq!(ids, expected);
}

#[test]
fn memberships_follow_circle_order() {
    let catalog = Catalog::load().unwrap();
    let memberships = catalog.memberships();
    let expected: Vec<&str> = catalog
        .circles()
        .iter()
        .filter(|circle| circle.members.iter().any(|id| id == "zed"))
        .map(|circle| circle.name.as_str())
        .collect();
    assert_eq!(expected.len(), 2);
    assert_eq!(memberships["zed"], expected);
}
