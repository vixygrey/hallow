//! Plan documents against the plans Python inscribed (tests/golden/plans),
//! with the schema version moved from 4 to 5, plus loading and inscribing.

use hallow::cli;
use hallow::console::MemoryConsole;
use hallow::env::{Env, Vars};
use hallow::fetch::FixtureFetcher;
use hallow::plan::document::{self, SCHEMA_VERSION};
use hallow::rite;
use hallow::runner::RecordingRunner;
use serde_json::{Value, json};
use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

fn golden(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name)
}

/// A Python plan as the Rust rite writes it: schema version 5.
fn expected(name: &str) -> Vec<u8> {
    let text = std::fs::read_to_string(golden(&format!("plans/{name}.json"))).unwrap();
    let python = "\n  \"schema_version\": 4,\n";
    assert!(text.contains(python), "{name}");
    text.replace(
        python,
        &format!("\n  \"schema_version\": {SCHEMA_VERSION},\n"),
    )
    .into_bytes()
}

/// The machine plans.json records: an empty home, nothing on PATH, x86_64
/// Linux that isn't Ryoku.
fn machine(root: &Path) -> Env {
    let home = root.join("home");
    std::fs::create_dir(&home).unwrap();
    let vars: Vars = [(OsString::from("PATH"), OsString::new())]
        .into_iter()
        .collect();
    Env {
        home,
        cwd: root.to_path_buf(),
        vars,
        euid: 1000,
        os_release: Ok("ID=arch\n".to_string()),
        ryoku_installed: false,
        platform: "linux".to_string(),
        machine: "x86_64".to_string(),
    }
}

fn run(env: &Env, arguments: &[&str]) -> (Result<u8, rite::Failure>, MemoryConsole) {
    let args = cli::parse(std::iter::once("hallow").chain(arguments.iter().copied())).unwrap();
    let mut console = MemoryConsole::new();
    let mut runner = RecordingRunner::new();
    let result = rite::run(
        &args,
        env,
        &mut runner,
        &mut FixtureFetcher::new(),
        &mut console,
    );
    assert!(runner.calls.is_empty());
    (result, console)
}

fn cases() -> Vec<(String, Vec<String>, u8)> {
    let plans: Value =
        serde_json::from_slice(&std::fs::read(golden("plans.json")).unwrap()).unwrap();
    plans
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, case)| {
            let arguments = case["arguments"]
                .as_array()
                .unwrap()
                .iter()
                .map(|value| value.as_str().unwrap().to_string())
                .collect();
            (
                name.clone(),
                arguments,
                case["exit_code"].as_u64().unwrap() as u8,
            )
        })
        .collect()
}

#[test]
fn plans_match_python_apart_from_the_schema_version() {
    for (name, arguments, exit_code) in cases() {
        let root = tempfile::tempdir().unwrap();
        let env = machine(root.path());
        let mut list: Vec<&str> = arguments.iter().map(String::as_str).collect();
        list.extend(["--format", "json", "--inscribe", "plan.json"]);
        let (result, console) = run(&env, &list);
        assert_eq!(result, Ok(exit_code), "{name}");
        let expected = expected(&name);
        assert!(console.out == expected, "{name}: printed plan differs");
        let written = root.path().join("plan.json");
        assert!(
            std::fs::read(&written).unwrap() == expected,
            "{name}: inscribed plan differs"
        );
        let mode = std::fs::metadata(&written).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "{name}: private");
        assert_eq!(
            std::fs::read_dir(&env.home).unwrap().count(),
            0,
            "{name}: home untouched"
        );
        let loaded = document::load("plan.json", root.path()).unwrap();
        let printed: Value = serde_json::from_slice(&expected).unwrap();
        assert_eq!(loaded.intent.to_json(), printed["intent"], "{name}");
        assert_eq!(
            json!(loaded.selected_ids),
            printed["selected_ids"],
            "{name}"
        );
    }
}

#[test]
fn inscribing_needs_a_new_file_in_an_existing_directory() {
    let root = tempfile::tempdir().unwrap();
    let env = machine(root.path());
    std::fs::write(root.path().join("taken.json"), "mine").unwrap();
    std::os::unix::fs::symlink("nowhere", root.path().join("link.json")).unwrap();
    for (path, shown) in [
        ("taken.json", "taken.json"),
        ("link.json", "link.json"),
        ("./missing//plan.json", "missing/plan.json"),
        ("home", "home"),
    ] {
        let (result, console) = run(
            &env,
            &["--theme-only", "--format", "json", "--inscribe", path],
        );
        assert_eq!(
            result,
            Err(rite::Failure::Error(format!(
                "Plan output must be a new regular file in an existing directory: {shown}"
            ))),
            "{path}"
        );
        assert!(
            console.out.is_empty(),
            "nothing printed after a refused write"
        );
    }
    assert_eq!(
        std::fs::read(root.path().join("taken.json")).unwrap(),
        b"mine"
    );
    assert!(!root.path().join("nowhere").exists());
}

/// Load `document` written to a file, returning the error message.
fn refusal(document: &Value) -> String {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("plan.json"), document.to_string()).unwrap();
    document::load("plan.json", root.path())
        .unwrap_err()
        .to_string()
}

#[test]
fn loading_enforces_the_schema() {
    let valid: Value = serde_json::from_slice(&expected("apps-only-omp")).unwrap();
    let edit = |change: &dyn Fn(&mut Value)| {
        let mut document = valid.clone();
        change(&mut document);
        refusal(&document)
    };
    assert_eq!(
        edit(&|d| d["schema_version"] = json!(4)),
        "Unsupported plan schema"
    );
    assert_eq!(
        edit(&|d| d["schema_version"] = json!(5.0)),
        "Unsupported plan schema"
    );
    assert_eq!(
        edit(&|d| d["intent"] = json!([])),
        "Unsupported plan schema"
    );
    assert_eq!(
        edit(&|d| {
            d["intent"].as_object_mut().unwrap().remove("trust");
        }),
        "Unsupported plan schema"
    );
    assert_eq!(
        edit(&|d| d["intent"]["extra"] = json!([])),
        "Unsupported plan schema"
    );
    assert_eq!(edit(&|d| d["extra"] = json!(1)), "Invalid plan schema");
    assert_eq!(
        edit(&|d| {
            d.as_object_mut().unwrap().remove("blockers");
        }),
        "Invalid plan schema"
    );
    assert_eq!(refusal(&json!([])), "Invalid plan schema");
    for digest in [json!("A".repeat(64)), json!("a".repeat(63)), json!(7)] {
        assert_eq!(
            edit(&|d| d["catalog_digest"] = digest.clone()),
            "Invalid plan catalog digest"
        );
    }
    for (field, value) in [
        ("apps_only", json!(1)),
        ("fixed_theme", json!(null)),
        ("only", json!(["omp", "micro"])),
        ("profiles", json!(["a", "a"])),
        ("replace", json!("a")),
        ("skip", json!([1])),
        ("trust", json!(null)),
    ] {
        assert_eq!(
            edit(&|d| d["intent"][field] = value.clone()),
            format!("Invalid plan intent: {field}")
        );
    }
    for ids in [
        json!(["omp", "micro"]),
        json!(["omp", "omp"]),
        json!("omp"),
        json!([7]),
    ] {
        assert_eq!(
            edit(&|d| d["selected_ids"] = ids.clone()),
            "Invalid plan selected IDs"
        );
    }
}

#[test]
fn unreadable_plans_are_refused() {
    let root = tempfile::tempdir().unwrap();
    let error = document::load("missing.json", root.path())
        .unwrap_err()
        .to_string();
    assert!(error.starts_with("Cannot read plan: "), "{error}");
    std::fs::write(root.path().join("broken.json"), "{").unwrap();
    let error = document::load("broken.json", root.path())
        .unwrap_err()
        .to_string();
    assert!(error.starts_with("Cannot read plan: "), "{error}");
    std::fs::create_dir(root.path().join("folder")).unwrap();
    let error = document::load("folder", root.path())
        .unwrap_err()
        .to_string();
    assert_eq!(
        error,
        format!(
            "Not a regular file: {}",
            root.path().join("folder").display()
        )
    );
}

#[test]
fn a_python_plan_is_refused_and_a_rust_plan_binds_only_on_ryoku() {
    let root = tempfile::tempdir().unwrap();
    let env = machine(root.path());
    let python = std::fs::read(golden("plans/theme-only.json")).unwrap();
    std::fs::write(root.path().join("python.json"), python).unwrap();
    let (result, _) = run(&env, &["--bind-plan", "python.json"]);
    assert_eq!(
        result,
        Err(rite::Failure::Error("Unsupported plan schema".to_string()))
    );
    std::fs::write(root.path().join("rust.json"), expected("theme-only")).unwrap();
    let (result, _) = run(&env, &["--bind-plan", "rust.json"]);
    assert_eq!(
        result,
        Err(rite::Failure::Error(rite::BIND_HOST.to_string())),
        "the plan passed its checks; this machine isn't Ryoku"
    );
}
