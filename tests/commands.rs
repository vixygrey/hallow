//! The hallow binary against the output Python recorded for the same commands
//! (tests/golden/commands.json): exit code, exact stdout, and the error message.

use serde_json::Value;
use std::path::Path;
use std::process::Command;

#[test]
fn commands_match_python() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/commands.json");
    let cases: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    for case in cases.as_array().unwrap() {
        let arguments: Vec<&str> = case["arguments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap())
            .collect();
        let home = tempfile::tempdir().unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_hallow"))
            .args(&arguments)
            .env_clear()
            .env("HOME", home.path())
            .env("PATH", "")
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(
            output.status.code(),
            Some(case["exit_code"].as_i64().unwrap() as i32),
            "{arguments:?}: {stderr}"
        );
        assert!(
            stdout == case["stdout"].as_str().unwrap(),
            "{arguments:?}: stdout differs"
        );
        match case["failure"].as_object() {
            None => assert!(stderr.is_empty(), "{arguments:?}: {stderr}"),
            Some(failure) => {
                let message = failure["message"].as_str().unwrap();
                let expected = match failure["kind"].as_str().unwrap() {
                    "usage" => format!("error: {message}\n"),
                    _ => format!("ERROR: {message}\n"),
                };
                assert!(stderr.starts_with(&expected), "{arguments:?}: {stderr}");
            }
        }
        assert_eq!(
            std::fs::read_dir(home.path()).unwrap().count(),
            0,
            "{arguments:?}"
        );
    }
}
