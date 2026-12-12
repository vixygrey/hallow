//! `--divine` against the reports Python wrote for pinned machines
//! (tests/golden/doctor.json), and the Vulkan probe.

use hallow::env::{Env, Vars};
use hallow::files::Files;
use hallow::managers::Detector;
use hallow::report::{self, DiskUsage};
use hallow::runner::{Output, RecordingRunner};
use serde_json::Value;
use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn machine(home: &Path, architecture: &str, ryoku: bool, path: &Path) -> Env {
    let vars: Vars = [(OsString::from("PATH"), path.as_os_str().to_owned())]
        .into_iter()
        .collect();
    Env {
        home: home.to_path_buf(),
        cwd: home.to_path_buf(),
        vars,
        euid: 1000,
        os_release: Ok(if ryoku { "ID=cachyos\n" } else { "ID=arch\n" }.to_string()),
        ryoku_installed: ryoku,
        platform: "linux".to_string(),
        machine: architecture.to_string(),
    }
}

/// The doctor document for `env`, with this disk usage for `/` and home.
fn divine(env: &Env, runner: &mut RecordingRunner, root: DiskUsage, home: DiskUsage) -> Value {
    let files = Files::new(&env.home, Vec::<String>::new()).unwrap();
    let vars = env.command_vars(files.home());
    let mut detector = Detector::new(&files, &vars, runner, env.architecture());
    let mut space = |path: &Path| Ok(if path == Path::new("/") { root } else { home });
    report::doctor_document(&mut detector, env, &mut space).unwrap()
}

fn usage(values: &Value) -> DiskUsage {
    DiskUsage {
        total: values[0].as_u64().unwrap(),
        free: values[2].as_u64().unwrap(),
    }
}

fn printed(document: &Value, json: bool) -> String {
    let mut out = Vec::new();
    report::print_report(document, json, false, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn divine_matches_python() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/doctor.json");
    let cases: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    for case in cases.as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let root = tempfile::tempdir().unwrap();
        let env = machine(
            root.path(),
            case["architecture"].as_str().unwrap(),
            case["is_ryoku_cachyos"].as_bool().unwrap(),
            Path::new(""),
        );
        let mut runner = RecordingRunner::new();
        let disk = &case["disk"];
        let document = divine(
            &env,
            &mut runner,
            usage(&disk["root"]),
            usage(&disk["home"]),
        );
        assert_eq!(
            printed(&document, false),
            case["text"].as_str().unwrap(),
            "{name}"
        );
        assert_eq!(
            printed(&document, true),
            case["json"].as_str().unwrap(),
            "{name}"
        );
        assert!(runner.calls.is_empty(), "{name}: nothing on PATH runs");
    }
}

fn vulkan(stdout: &str, code: i32) -> (String, RecordingRunner) {
    let root = tempfile::tempdir().unwrap();
    let bin = root.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let llama = bin.join("llama-cli");
    std::fs::write(&llama, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&llama, std::fs::Permissions::from_mode(0o755)).unwrap();
    let env = machine(root.path(), "x86_64", true, &bin);
    let mut runner = RecordingRunner::new();
    runner.reply(
        &["llama-cli", "--list-devices"],
        Output {
            code,
            stdout: stdout.to_string(),
            ..Output::default()
        },
    );
    let space = DiskUsage { free: 1, total: 2 };
    let document = divine(&env, &mut runner, space, space);
    let check = document["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["id"] == "vulkan")
        .unwrap();
    (check["state"].as_str().unwrap().to_string(), runner)
}

#[test]
fn the_vulkan_probe_needs_a_listed_device() {
    for (stdout, code, expected) in [
        (
            "Available devices:\n  Vulkan0: AMD Radeon (RADV)\n",
            0,
            "ready",
        ),
        ("Vulkan12 : NVIDIA\n", 0, "ready"),
        (
            "ggml_vulkan: Found 1 Vulkan devices:\n\t\u{3000}Vulkan1:x\n",
            0,
            "ready",
        ),
        (
            "Available devices:\n  Vulkan0\n\n  : split across lines\n",
            0,
            "ready",
        ),
        (
            "Available devices:\n  Vulkan0: AMD Radeon (RADV)\n",
            1,
            "blocked",
        ),
        ("Available devices:\n  CPU: x86\n", 0, "blocked"),
        ("  Vulkan: no index\n", 0, "blocked"),
        ("  Vulkan0 AMD\n", 0, "blocked"),
        ("found Vulkan0: mid-line\n", 0, "blocked"),
        ("", 0, "blocked"),
    ] {
        let (state, runner) = vulkan(stdout, code);
        assert_eq!(state, expected, "{stdout:?} exit {code}");
        let call = &runner.calls[0];
        assert!(call.capture);
        let cache = Path::new(&call.vars[&OsString::from("XDG_CACHE_HOME")]);
        let folder = cache.file_name().unwrap().to_str().unwrap();
        assert!(folder.starts_with("hallow-llama-probe-"), "{folder}");
        assert!(!cache.exists(), "the throwaway cache is removed");
    }
}

#[test]
fn real_disk_usage_is_plausible() {
    let usage = report::disk_usage(Path::new("/")).unwrap();
    assert!(usage.total > 0 && usage.free <= usage.total, "{usage:?}");
}
