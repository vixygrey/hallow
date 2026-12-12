//! The command line against Python's argparse surface (tests/golden, #114).

use hallow::cli::{self, Args, Intent};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

fn golden(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn parse(list: &[&str]) -> Result<Args, clap::Error> {
    cli::parse(std::iter::once("hallow").chain(list.iter().copied()))
}

fn set(values: &[&str]) -> BTreeSet<String> {
    values.iter().map(|value| value.to_string()).collect()
}

#[test]
fn combination_rules_match_python() {
    for case in golden("cli-errors.json").as_array().unwrap() {
        let list: Vec<&str> = case["arguments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap())
            .collect();
        let args = parse(&list).unwrap_or_else(|error| panic!("{list:?}: {error}"));
        // Python's tests ran without a terminal.
        let result = args.check(false).and_then(|()| args.check_selection());
        assert_eq!(result.err().as_deref(), case["error"].as_str(), "{list:?}");
    }
}

// Ported from tests/test_interactive.py: themed aliases are exact synonyms.
#[test]
fn themed_aliases_match_plain_flags() {
    let pairs: [(&[&str], &[&str]); 6] = [
        (
            &[
                "--list",
                "--profile",
                "terminal",
                "--skip",
                "micro",
                "--format",
                "json",
            ],
            &[
                "--grimoire",
                "--circle",
                "terminal",
                "--banish",
                "micro",
                "--format",
                "json",
            ],
        ),
        (
            &["--list", "--only", "omp", "--trust", "omp"],
            &["--grimoire", "--summon", "omp", "--invite", "omp"],
        ),
        (&["--apply", "--diff", "x"], &["--bind", "--scry", "x"]),
        (&["--apply-plan", "p"], &["--bind-plan", "p"]),
        (
            &["--plan-out", "p", "--format", "json"],
            &["--inscribe", "p", "--format", "json"],
        ),
        (&["--status", "--doctor"], &["--vigil", "--divine"]),
    ];
    for (plain, themed) in pairs {
        assert_eq!(parse(plain).unwrap(), parse(themed).unwrap(), "{themed:?}");
    }
}

// Ported from tests/test_interactive.py: --bind is rejected wherever --apply is.
#[test]
fn bind_is_rejected_wherever_apply_is() {
    for flag in ["--apply", "--bind"] {
        for other in ["--validate-catalog", "--doctor"] {
            assert!(parse(&[other, flag]).unwrap().check(false).is_err());
        }
    }
}

#[test]
fn prefix_abbreviations_are_refused() {
    for list in [&["--prof", "terminal"][..], &["--grim"][..], &["--bin"][..]] {
        let error = parse(list).unwrap_err();
        assert_eq!(error.exit_code(), 2, "{list:?}");
    }
}

#[test]
fn usage_errors_exit_two() {
    for list in [
        &["--apps-only", "--theme-only"][..],
        &["--desktop", "--fixed-theme"][..],
        &["--format", "yaml"][..],
        &["--completion", "fish"][..],
        &["--only"][..],
        &["positional"][..],
        &["--version"][..],
    ] {
        assert_eq!(parse(list).unwrap_err().exit_code(), 2, "{list:?}");
    }
}

#[test]
fn intent_matches_the_plan_python_wrote() {
    let plans = golden("plans.json");
    let arguments: Vec<&str> = plans["apps-only-omp"]["arguments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap())
        .collect();
    let args = parse(&arguments).unwrap();
    let intent = Intent::new(&args, set(&[]), set(&["omp"]), set(&[]), set(&["omp"])).unwrap();
    assert_eq!(
        intent.to_json(),
        golden("plans/apps-only-omp.json")["intent"]
    );
}

#[test]
fn replacement_paths_are_normalized_in_the_intent() {
    let args = parse(&["--replace", "./.config//kitty/kitty.conf", "--replace", "a"]).unwrap();
    let intent = Intent::new(&args, set(&[]), set(&[]), set(&[]), set(&[])).unwrap();
    assert_eq!(intent.replace, set(&[".config/kitty/kitty.conf", "a"]));
    let unsafe_path = parse(&["--replace", "../escape"]).unwrap();
    assert!(Intent::new(&unsafe_path, set(&[]), set(&[]), set(&[]), set(&[])).is_err());
}
