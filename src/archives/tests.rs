//! Receipt reading against the golden fixtures and the read-side cases of
//! tests/test_receipt_identity.py.

use super::*;
use serde_json::json;
use std::path::PathBuf;

const ARCH: &str = "x86_64";

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn entry(fields: Value) -> Entry {
    Entry::from_raw(fields.as_object().unwrap().clone())
}

#[test]
fn spec_digests_match_python() {
    for case in fixture("spec-digests.json").as_array().unwrap() {
        let entry = entry(case["entry"].clone());
        let architecture = case["architecture"].as_str().unwrap();
        let name = format!("{} on {architecture}", case["name"]);
        assert_eq!(
            deployment_spec(&entry, architecture).unwrap(),
            case["spec"].as_str().unwrap(),
            "{name}"
        );
        assert_eq!(
            legacy_spec(&entry),
            case["legacy_spec"].as_str().unwrap(),
            "{name}"
        );
    }
}

#[test]
fn launchers_match_python() {
    for case in fixture("launchers.json").as_array().unwrap() {
        let entry = entry(case["entry"].clone());
        let home = Path::new(case["home"].as_str().unwrap());
        let architecture = case["architecture"].as_str().unwrap();
        let actual: Map<String, Value> = launchers(&entry, home, architecture)
            .unwrap()
            .into_iter()
            .map(|(name, body)| (name, Value::from(String::from_utf8(body).unwrap())))
            .collect();
        assert_eq!(
            &actual,
            case["launchers"].as_object().unwrap(),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn a_missing_artifact_stops() {
    let tool = entry(json!({"id": "tool", "artifacts": {"aarch64": {}, "x86_64": {}}}));
    for architecture in ["x86_64", "riscv64"] {
        assert_eq!(
            deployment_spec(&tool, architecture)
                .unwrap_err()
                .to_string(),
            format!("tool: no verified artifact for {architecture}")
        );
    }
}

/// A home with the app of `test_receipt_identity.py` deployed and recorded.
struct Install {
    _root: tempfile::TempDir,
    files: Files,
    entry: Value,
    receipt: Value,
}

const PAYLOAD: &[u8] = b"#!/bin/sh\nexit 0\n";
const MEMBER: &str = ".local/share/hallow/apps/app/1/bin/app";

impl Install {
    /// The raw or tar app, installed with a version 1 receipt.
    fn new(format: &str) -> Self {
        let artifact = if format == "raw" {
            json!({"url": "https://example.invalid/app", "sha256": digest(b"raw"),
                   "format": "raw", "filename": "bin/app"})
        } else {
            json!({"url": "https://example.invalid/app.tar", "sha256": digest(b"tar"),
                   "commands": {"app": "bin/app"}})
        };
        let entry = json!({
            "id": "app", "method": "archive", "version": "1",
            "artifacts": {
                ARCH: artifact,
                "unused-architecture": {"url": "https://example.invalid/unused", "sha256": "0".repeat(64)}
            },
            "commands": {"app": "bin/app"},
            "notes": "original", "name": "Original", "aliases": ["original"],
            "source": "https://example.invalid/docs"
        });
        let root = tempfile::tempdir().unwrap();
        let files = Files::new(root.path(), Vec::<String>::new()).unwrap();
        let home = files.home().to_path_buf();
        let mut records = Map::new();
        let launcher = &launchers(&self::entry(entry.clone()), &home, ARCH).unwrap()[0];
        for (name, data) in [
            (MEMBER, PAYLOAD),
            (launcher.0.as_str(), launcher.1.as_slice()),
        ] {
            let path = home.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, data).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            records.insert(name.into(), json!({"sha256": digest(data), "mode": 0o755}));
        }
        let receipt = json!({
            "sha256": entry["artifacts"][ARCH]["sha256"],
            "spec": deployment_spec(&self::entry(entry.clone()), ARCH).unwrap(),
            "spec_version": 1,
            "files": records,
        });
        let install = Install {
            _root: root,
            files,
            entry,
            receipt,
        };
        install.save(&install.receipt);
        assert!(install.installed(&install.entry).unwrap());
        install
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.files.home().join(relative)
    }

    fn save(&self, receipt: &Value) {
        let path = self.path(".local/state/hallow/receipts/app.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, receipt.to_string()).unwrap();
    }

    fn installed(&self, fields: &Value) -> Result<bool> {
        installed(&entry(fields.clone()), &self.files, ARCH)
    }

    fn migration(&self, fields: &Value) -> Result<bool> {
        needs_receipt_migration(&entry(fields.clone()), &self.files, ARCH)
    }

    /// The receipt rewritten as identity version 0 for `fields`.
    fn legacy(&self, fields: &Value) -> Value {
        let mut receipt = self.receipt.clone();
        let object = receipt.as_object_mut().unwrap();
        object.remove("spec_version");
        object.insert(
            "spec".into(),
            Value::from(legacy_spec(&entry(fields.clone()))),
        );
        receipt
    }
}

#[test]
fn metadata_is_not_deployment_identity() {
    for format in ["raw", "tar"] {
        let install = Install::new(format);
        let mut edited = install.entry.clone();
        edited["notes"] = json!("different");
        edited["name"] = json!("Changed");
        edited["aliases"] = json!(["new"]);
        edited["source"] = json!("https://example.invalid/new-docs");
        edited["artifacts"]["unused-architecture"]["sha256"] = json!("f".repeat(64));
        assert!(install.installed(&edited).unwrap(), "{format}");
        assert!(!install.migration(&edited).unwrap(), "{format}");
        let mut changed = edited.clone();
        changed["artifacts"][ARCH]["url"] = json!("https://example.invalid/new-artifact");
        assert!(!install.installed(&changed).unwrap(), "{format}");
        let mut changed = edited.clone();
        changed["version"] = json!("2");
        assert!(!install.installed(&changed).unwrap(), "{format}");
    }
}

#[test]
fn tar_defaults_and_override_precedence() {
    let install = Install::new("tar");
    let mut equivalent = install.entry.clone();
    equivalent["artifacts"][ARCH]["format"] = json!("tar");
    equivalent["commands"] = json!({"ignored": "other"});
    assert!(install.installed(&equivalent).unwrap());
    for (key, value) in [
        ("format", json!("raw")),
        ("commands", json!({"renamed": "bin/app"})),
        ("sha256", json!("f".repeat(64))),
    ] {
        let mut changed = equivalent.clone();
        changed["artifacts"][ARCH][key] = value;
        if key == "format" {
            changed["artifacts"][ARCH]["filename"] = json!("bin/app");
        }
        assert!(!install.installed(&changed).unwrap(), "{key}");
    }
}

#[test]
fn raw_filename_and_effective_commands_are_meaningful() {
    let install = Install::new("raw");
    let mut equivalent = install.entry.clone();
    equivalent["artifacts"][ARCH]["filename"] = json!("bin/./app");
    equivalent["commands"]["app"] = json!("bin/./app");
    equivalent["third_party"] = json!(true);
    assert!(install.installed(&equivalent).unwrap());
    let mut changed = install.entry.clone();
    changed["artifacts"][ARCH]["filename"] = json!("bin/another");
    assert!(!install.installed(&changed).unwrap());
    let mut changed = install.entry.clone();
    changed["commands"] = json!({"new": "bin/app"});
    assert!(!install.installed(&changed).unwrap());
}

#[test]
fn the_selected_architecture_is_identity() {
    let install = Install::new("raw");
    let mut changed = install.entry.clone();
    changed["artifacts"]["other-architecture"] = changed["artifacts"][ARCH].clone();
    assert!(install.installed(&changed).unwrap());
    let other = installed(&entry(changed), &install.files, "other-architecture").unwrap();
    assert!(!other);
}

#[test]
fn deployed_payload_and_executable_integrity() {
    let install = Install::new("raw");
    let payload = install.path(MEMBER);
    std::fs::write(&payload, b"changed").unwrap();
    assert!(!install.installed(&install.entry).unwrap());
    std::fs::write(&payload, PAYLOAD).unwrap();
    std::fs::set_permissions(&payload, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert!(!install.installed(&install.entry).unwrap());
    std::fs::set_permissions(&payload, std::fs::Permissions::from_mode(0o711)).unwrap();
    assert!(
        install.installed(&install.entry).unwrap(),
        "only non-executable bits differ"
    );
    std::fs::remove_file(&payload).unwrap();
    assert!(!install.installed(&install.entry).unwrap());
}

#[test]
fn non_executable_records_ignore_modes_and_empty_records_match_nothing() {
    let install = Install::new("raw");
    let mut receipt = install.receipt.clone();
    for record in receipt["files"].as_object_mut().unwrap().values_mut() {
        record["mode"] = json!(0o600);
    }
    install.save(&receipt);
    assert!(
        install.installed(&install.entry).unwrap(),
        "0755 files, 0600 records"
    );
    receipt["files"] = json!({});
    install.save(&receipt);
    assert!(!install.installed(&install.entry).unwrap());
}

#[test]
fn legacy_receipts_need_the_exact_entry_and_report_migration() {
    let install = Install::new("tar");
    install.save(&install.legacy(&install.entry));
    assert!(install.installed(&install.entry).unwrap());
    assert!(install.migration(&install.entry).unwrap());
    let mut changed = install.entry.clone();
    changed["commands"] = json!({"different": "bin/app"});
    assert!(!install.installed(&changed).unwrap());
    assert!(!install.migration(&changed).unwrap());
    let mut changed = install.entry.clone();
    changed["notes"] = json!("new");
    assert!(
        !install.installed(&changed).unwrap(),
        "v0 hashes even the notes"
    );
    std::fs::write(install.path(MEMBER), b"corrupted").unwrap();
    assert!(!install.installed(&install.entry).unwrap());
    assert!(!install.migration(&install.entry).unwrap());
}

#[test]
fn old_version_inventories_still_read() {
    let install = Install::new("raw");
    let mut old = install.legacy(&install.entry);
    let files: Map<String, Value> = old["files"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, record)| (name.replace("/app/1/", "/app/old/"), record.clone()))
        .collect();
    old["files"] = Value::Object(files.clone());
    install.save(&old);
    let receipt = read_receipt(&entry(install.entry.clone()), &install.files)
        .unwrap()
        .unwrap();
    assert_eq!(receipt.raw()["files"], Value::Object(files));
    assert_eq!(receipt.version(), 0);
    assert!(!install.installed(&install.entry).unwrap());
}

#[test]
fn malformed_unsupported_and_unrelated_receipts_fail_closed() {
    let install = Install::new("raw");
    let record = json!({"sha256": "0".repeat(64), "mode": 0o600});
    let with = |key: &str, value: Value| {
        let mut receipt = install.receipt.clone();
        receipt[key] = value;
        receipt
    };
    let without = |key: &str| {
        let mut receipt = install.receipt.clone();
        receipt.as_object_mut().unwrap().remove(key);
        receipt
    };
    let unsupported = "Unsupported receipt identity version";
    let invalid = "Invalid archive receipt: ";
    for (receipt, message) in [
        (with("spec_version", json!(true)), unsupported),
        (with("spec_version", json!(2)), unsupported),
        (with("spec_version", json!(0)), unsupported),
        (with("spec_version", json!(1.0)), unsupported),
        (with("spec_version", json!("1")), unsupported),
        (with("files", json!({"/tmp/unrelated": record})), invalid),
        (with("files", json!({"other/path": record})), invalid),
        (
            with("files", json!({".local/bin/nested/command": record})),
            invalid,
        ),
        (with("files", json!({".local/bin/..": record})), invalid),
        (
            with(
                "files",
                json!({".local/share/hallow/apps/app/only": record}),
            ),
            invalid,
        ),
        (
            with(
                "files",
                json!({".local/share/hallow/apps/app/1//x": record}),
            ),
            invalid,
        ),
        (
            with(
                "files",
                json!({".local/share/hallow/apps/other/1/x": record}),
            ),
            invalid,
        ),
        (
            with(
                "files",
                json!({".local/bin/command": {"sha256": "bad", "mode": 0o600}}),
            ),
            invalid,
        ),
        (
            with(
                "files",
                json!({".local/bin/command": {"sha256": "0".repeat(64), "mode": 0o1000}}),
            ),
            invalid,
        ),
        (
            with(
                "files",
                json!({".local/bin/command": {"sha256": "0".repeat(64), "mode": -1}}),
            ),
            invalid,
        ),
        (
            with(
                "files",
                json!({".local/bin/command": {"sha256": "0".repeat(64), "mode": false}}),
            ),
            invalid,
        ),
        (
            with(
                "files",
                json!({".local/bin/command": {"sha256": "A".repeat(64), "mode": 0}}),
            ),
            invalid,
        ),
        (with("files", json!([])), invalid),
        (with("sha256", json!("0".repeat(63))), invalid),
        (without("spec"), invalid),
        (json!([]), invalid),
    ] {
        install.save(&receipt);
        let error = install.installed(&install.entry).unwrap_err().to_string();
        assert!(error.starts_with(message), "{receipt}: {error}");
        let error = install.migration(&install.entry).unwrap_err().to_string();
        assert!(error.starts_with(message), "{receipt}: {error}");
    }
    let path = install.path(".local/state/hallow/receipts/app.json");
    for broken in [&b"{broken"[..], b"\xff", b""] {
        std::fs::write(&path, broken).unwrap();
        let error = read_receipt(&entry(install.entry.clone()), &install.files).unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("Invalid archive receipt: {}", path.display())
        );
    }
}

#[test]
fn a_byte_order_mark_is_accepted_like_json_loads_bytes() {
    let install = Install::new("raw");
    let path = install.path(".local/state/hallow/receipts/app.json");
    let bytes = [&b"\xef\xbb\xbf"[..], install.receipt.to_string().as_bytes()].concat();
    std::fs::write(&path, bytes).unwrap();
    assert!(install.installed(&install.entry).unwrap());
}

#[test]
fn copies_change_identity_only_when_declared() {
    let plain = entry(Install::new("tar").entry);
    let spec = deployment_spec(&plain, ARCH).unwrap();
    let mut fields = plain.raw().clone();
    fields.insert("copies".into(), json!({}));
    assert_eq!(
        deployment_spec(&entry(Value::Object(fields.clone())), ARCH).unwrap(),
        spec
    );
    fields.insert("copies".into(), json!({"bin/alias": "bin/app"}));
    fields.insert(
        "commands".into(),
        json!({"app": "bin/app", "alias": "bin/alias"}),
    );
    fields["artifacts"][ARCH]
        .as_object_mut()
        .unwrap()
        .remove("commands");
    assert_ne!(
        deployment_spec(&entry(Value::Object(fields)), ARCH).unwrap(),
        spec
    );
}

#[test]
fn a_symlinked_receipt_is_refused() {
    let install = Install::new("raw");
    let external = install.path("external-receipt");
    std::fs::write(&external, install.receipt.to_string()).unwrap();
    let path = install.path(".local/state/hallow/receipts/app.json");
    std::fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(&external, &path).unwrap();
    let error = install.installed(&install.entry).unwrap_err().to_string();
    assert!(error.starts_with("Refusing symlink: "), "{error}");
    let error = install.migration(&install.entry).unwrap_err().to_string();
    assert!(error.starts_with("Refusing symlink: "), "{error}");
}

#[test]
fn no_receipt_is_not_installed() {
    let install = Install::new("raw");
    std::fs::remove_file(install.path(".local/state/hallow/receipts/app.json")).unwrap();
    assert!(!install.installed(&install.entry).unwrap());
    assert!(!install.migration(&install.entry).unwrap());
}
