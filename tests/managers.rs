//! Install detection against the golden fixtures Python wrote (tests/golden, #110).

use hallow::files::Files;
use hallow::managers::Detector;
use hallow::runner::RecordingRunner;
use serde_json::{Value, json};
use std::ffi::OsString;
use std::path::Path;

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// The config bytes a case records: text, hex bytes, or a filler size.
fn config(case: &Value) -> Vec<u8> {
    if let Some(text) = case["config"].as_str() {
        return text.as_bytes().to_vec();
    }
    if let Some(hex) = case["bytes"].as_str() {
        return (0..hex.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
            .collect();
    }
    let size = case["filler"].as_u64().unwrap() as usize;
    [b"[a]\n".to_vec(), vec![b'#'; size - 4]].concat()
}

#[test]
fn flatpak_remotes_match_python() {
    for case in fixture("flatpak-remotes.json").as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let root = tempfile::tempdir().unwrap();
        let home = root.path().canonicalize().unwrap();
        let path = home.join(".local/share/flatpak/repo/config");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, config(case)).unwrap();
        let files = Files::new(&home, Vec::<String>::new()).unwrap();
        let vars = [(OsString::from("PATH"), OsString::new())]
            .into_iter()
            .collect();
        let mut runner = RecordingRunner::new();
        let detector = Detector::new(&files, &vars, &mut runner, "x86_64");
        let actual = match detector.flatpak_remotes() {
            Ok(remotes) => json!({ "remotes": remotes }),
            Err(error) => json!({
                "error": error.to_string().replace(path.to_str().unwrap(), "<config>")
            }),
        };
        let expected = match case.get("remotes") {
            Some(remotes) => json!({ "remotes": remotes }),
            None => json!({ "error": case["error"] }),
        };
        assert_eq!(actual, expected, "{name}");
    }
}
