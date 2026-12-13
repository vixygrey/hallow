//! The palette roles, the color math, the saved-theme check, and the Ryogami
//! client against a fake daemon. Expected values come from setup.py.

use super::*;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::thread::JoinHandle;

/// A fake Ryogami on a socket in its own runtime directory. It answers each
/// request line with whatever `reply` returns for it, and records requests.
pub(crate) struct FakeRyogami {
    pub runtime: tempfile::TempDir,
    server: JoinHandle<Vec<String>>,
}

impl FakeRyogami {
    /// Serve exactly `count` connections.
    pub fn serve(count: usize, reply: impl Fn(&Value) -> Vec<u8> + Send + 'static) -> Self {
        let runtime = tempfile::tempdir().unwrap();
        let listener = UnixListener::bind(runtime.path().join(SOCKET)).unwrap();
        let server = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for _ in 0..count {
                let (stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let request: Value = serde_json::from_str(&line).unwrap();
                reader.get_mut().write_all(&reply(&request)).unwrap();
                requests.push(line);
            }
            requests
        });
        FakeRyogami { runtime, server }
    }

    pub fn runtime(&self) -> &OsStr {
        self.runtime.path().as_os_str()
    }

    /// The request lines served, once all `count` have been.
    pub fn requests(self) -> Vec<String> {
        self.server.join().unwrap()
    }
}

/// A reply line with this `result`.
pub(crate) fn result(value: Value) -> Vec<u8> {
    format!("{}\n", json!({"id": 1, "result": value})).into_bytes()
}

/// Write the theme directory Ryogami saves for these roles.
pub(crate) fn save_theme(path: &Path, roles: &Map<String, Value>) {
    std::fs::create_dir_all(path).unwrap();
    std::fs::write(
        path.join("meta.json"),
        json!({"provider": "designer", "label": NAME}).to_string(),
    )
    .unwrap();
    std::fs::write(path.join("scheme.json"), scheme(roles).to_string()).unwrap();
}

#[test]
fn roles_come_from_the_palette_in_pythons_order() {
    let roles = roles().unwrap();
    let names: Vec<&str> = roles.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "primary",
            "primaryText",
            "surface",
            "surfaceText",
            "surfaceVariant",
            "surfaceContainer",
            "background",
            "outline",
            "tertiary"
        ]
    );
    assert_eq!(roles["primary"], "#a99bd8");
    assert_eq!(roles["tertiary"], "#e85d8f");
}

#[test]
fn the_color_math_matches_python() {
    for (color, expected) in [
        ("#808080", "#000000"),
        ("#7f7f7f", "#ffffff"),
        ("#ffffff", "#000000"),
        ("#000000", "#ffffff"),
        ("#e85d8f", "#000000"),
        ("#a99bd8", "#000000"),
    ] {
        assert_eq!(ink(color), expected, "{color}");
    }
    assert_eq!(mix("#ffffff", "#000000", 0.25), "#bfbfbf");
    assert_eq!(mix("#000000", "#ffffff", 0.25), "#3f3f3f");
    assert_eq!(mix("#0a0b0c", "#fffefd", 0.25), "#474748");
    let scheme = scheme(&roles().unwrap());
    assert_eq!(scheme["dark"]["mOnSecondary"], "#000000");
    assert_eq!(scheme["light"]["mOnSurfaceVariant"], "#c1b5b1");
    assert_eq!(scheme["light"]["mError"], "#ba1a1a");
}

#[test]
fn only_the_exact_saved_palette_matches() {
    let roles = roles().unwrap();
    let home = tempfile::tempdir().unwrap();
    let path = home.path().join("Estate");
    assert!(!matches(&path, &roles), "missing");
    save_theme(&path, &roles);
    assert!(matches(&path, &roles));
    let edited = |file: &str, text: &str| {
        let theme = home.path().join(file);
        save_theme(&theme, &roles);
        std::fs::write(theme.join("scheme.json"), text).unwrap();
        matches(&theme, &roles)
    };
    assert!(!edited("edited", r##"{"dark":{"mPrimary":"#abcdef"}}"##));
    assert!(!edited("broken", "{"));
    let linked = home.path().join("linked");
    save_theme(&linked, &roles);
    let real = linked.join("real.json");
    std::fs::rename(linked.join("scheme.json"), &real).unwrap();
    std::os::unix::fs::symlink(&real, linked.join("scheme.json")).unwrap();
    assert!(!matches(&linked, &roles), "a symlink is never followed");
}

const SAVE_REQUEST: &str = r##"{"id": 1, "method": "theme.designer.save", "params": {"name": "Estate", "dark": {"primary": "#a99bd8", "primaryText": "#14060b", "surface": "#241018", "surfaceText": "#f6ece4", "surfaceVariant": "#1d0a12", "surfaceContainer": "#361420", "background": "#14060b", "outline": "#4a1a2c", "tertiary": "#e85d8f"}, "light": {"primary": "#a99bd8", "primaryText": "#14060b", "surface": "#241018", "surfaceText": "#f6ece4", "surfaceVariant": "#1d0a12", "surfaceContainer": "#361420", "background": "#14060b", "outline": "#4a1a2c", "tertiary": "#e85d8f"}}}"##;

#[test]
fn a_request_is_one_line_in_pythons_bytes_and_its_result_is_returned() {
    let ryogami = FakeRyogami::serve(1, |_| result(json!({"id": NAME})));
    let roles = Value::Object(roles().unwrap());
    let reply = call(
        Some(ryogami.runtime()),
        "theme.designer.save",
        json!({"name": NAME, "dark": roles, "light": roles}),
    )
    .unwrap();
    assert_eq!(reply["id"], NAME);
    assert_eq!(ryogami.requests(), [format!("{SAVE_REQUEST}\n")]);
}

fn refusal(reply: Vec<u8>) -> String {
    let ryogami = FakeRyogami::serve(1, move |_| reply.clone());
    let error = call(Some(ryogami.runtime()), "settings.get", json!({})).unwrap_err();
    ryogami.requests();
    error.to_string()
}

#[test]
fn bad_replies_stop_the_rite() {
    let long = format!(
        "{{\"id\": 1, \"result\": {{\"x\": \"{}\"}}}}\n",
        "a".repeat(70000)
    );
    for (reply, expected) in [
        (b"".to_vec(), "Invalid Ryogami reply to settings.get"),
        (
            b"{\"id\": 1, \"result\": {}}".to_vec(),
            "Invalid Ryogami reply to settings.get",
        ),
        (long.into_bytes(), "Invalid Ryogami reply to settings.get"),
        (b"[1]\n".to_vec(), "Invalid Ryogami reply to settings.get"),
        (
            b"{\"id\": 2, \"result\": {}}\n".to_vec(),
            "Mismatched Ryogami reply to settings.get",
        ),
        (
            b"{\"id\": 1, \"error\": {\"code\": 3, \"message\": \"no such key\"}}\n".to_vec(),
            "Ryogami settings.get: no such key",
        ),
        (
            b"{\"id\": 1, \"error\": {\"code\": 3}}\n".to_vec(),
            "Ryogami settings.get: {'code': 3}",
        ),
        (
            b"{\"id\": 1, \"error\": null, \"result\": []}\n".to_vec(),
            "Invalid Ryogami result for settings.get",
        ),
    ] {
        assert_eq!(refusal(reply), expected);
    }
}

#[test]
fn a_reply_needs_a_desktop_session() {
    for runtime in [None, Some(OsStr::new(""))] {
        assert_eq!(
            call(runtime, "settings.get", json!({}))
                .unwrap_err()
                .to_string(),
            "Fixed Ryoku theme requires an active desktop session (XDG_RUNTIME_DIR)"
        );
    }
    let missing = PathBuf::from("/nonexistent-runtime");
    assert!(matches!(
        call(Some(missing.as_os_str()), "settings.get", json!({})),
        Err(Error::Io(_))
    ));
}
