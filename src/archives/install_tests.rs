//! Installing archives: the write-side cases of
//! tests/test_receipt_identity.py, every case of tests/test_receipt_setup.py
//! (binding, receipt migration, and refusals), and the receipt bytes Python
//! writes.

use super::*;
use crate::bind::Binding;
use crate::cli::Intent;
use crate::env::Env;
use crate::fetch::FixtureFetcher;
use crate::managers::Detector;
use crate::plan::Planner;
use crate::report;
use crate::runner::RecordingRunner;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::SystemTime;
use tar::{Builder, Header};

const ARCH: &str = "x86_64";

fn entry(fields: Value) -> Entry {
    Entry::from_raw(fields.as_object().unwrap().clone())
}

/// An uncompressed tar of these executable files.
fn tar(members: &[(&str, &[u8])]) -> Vec<u8> {
    let mut builder = Builder::new(Vec::new());
    for (name, data) in members {
        let mut header = Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o755);
        builder.append_data(&mut header, name, *data).unwrap();
    }
    builder.into_inner().unwrap()
}

fn refusal<T: std::fmt::Debug>(result: Result<T>) -> String {
    match result {
        Err(Error::Safety(message)) => message,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn receipts_are_written_as_python_writes_them() {
    for name in ["version-1", "version-0", "copies", "non-ascii"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/golden/receipts")
            .join(format!("{name}.json"));
        let golden = std::fs::read(path).unwrap();
        let receipt: Value = serde_json::from_slice(&golden).unwrap();
        assert_eq!(receipt_bytes(&receipt), golden, "{name}");
    }
}

/// The app of test_receipt_identity.py in an empty home, its artifact served.
struct Home {
    _root: tempfile::TempDir,
    files: Files,
    fetcher: FixtureFetcher,
    tar: Vec<u8>,
}

const APP: &[u8] = b"#!/bin/sh\nexit 0\n";
const URL: &str = "https://example.invalid/app.tar";

impl Home {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let files = Files::new(root.path(), Vec::<String>::new()).unwrap();
        let tar = tar(&[("bin/app", APP)]);
        let mut fetcher = FixtureFetcher::new();
        fetcher.serve(URL, &tar);
        Home {
            _root: root,
            files,
            fetcher,
            tar,
        }
    }

    fn entry(&self, extra: Value) -> Entry {
        let mut fields = json!({
            "id": "app", "method": "archive", "version": "1",
            "artifacts": {ARCH: {"url": URL, "sha256": digest(&self.tar)}},
            "commands": {"app": "bin/app"},
        });
        let object = fields.as_object_mut().unwrap();
        for (key, value) in extra.as_object().unwrap() {
            object.insert(key.clone(), value.clone());
        }
        entry(fields)
    }

    fn install(&mut self, entry: &Entry) -> Result<Vec<String>> {
        install(
            entry,
            &self.files,
            &mut self.fetcher,
            ARCH,
            &mut std::io::sink(),
        )
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.files.home().join(relative)
    }
}

#[test]
fn an_install_deploys_the_payload_and_launchers_then_records_them() {
    let mut home = Home::new();
    let app = home.entry(json!({}));
    let mut err = Vec::new();
    let preserved = install(&app, &home.files, &mut home.fetcher, ARCH, &mut err).unwrap();
    assert!(preserved.is_empty());
    assert_eq!(
        String::from_utf8(err).unwrap(),
        "DOWNLOAD app: 0.0 MiB of 0.0 MiB\n"
    );
    let member = home.path(".local/share/hallow/apps/app/1/bin/app");
    assert_eq!(std::fs::read(&member).unwrap(), APP);
    let launcher = home.path(".local/bin/app");
    assert_eq!(
        std::fs::read_to_string(&launcher).unwrap(),
        format!("#!/bin/sh\nexec {} \"$@\"\n", member.display())
    );
    for path in [&member, &launcher] {
        let mode = std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755, "{}", path.display());
    }
    let receipt = read_receipt(&app, &home.files).unwrap().unwrap();
    assert_eq!(receipt.version(), SPEC_VERSION);
    assert_eq!(receipt.files().len(), 2);
    assert!(installed(&app, &home.files, ARCH).unwrap());
    let bytes = std::fs::read(home.path(&receipt_path(&app))).unwrap();
    assert_eq!(bytes, receipt_bytes(&Value::Object(receipt.raw().clone())));
}

#[test]
fn copies_deploy_a_renamed_member_and_get_their_own_launcher() {
    let mut home = Home::new();
    let app = home.entry(json!({
        "copies": {"bin/alias": "bin/app"},
        "commands": {"app": "bin/app", "alias": "bin/alias"},
    }));
    assert_ne!(
        deployment_spec(&app, ARCH).unwrap(),
        deployment_spec(&home.entry(json!({})), ARCH).unwrap()
    );
    assert!(home.install(&app).unwrap().is_empty());
    let base = home.path(".local/share/hallow/apps/app/1");
    assert_eq!(std::fs::read(base.join("bin/alias")).unwrap(), APP);
    let mode = std::fs::metadata(base.join("bin/alias"))
        .unwrap()
        .permissions()
        .mode();
    assert_ne!(mode & 0o111, 0);
    let launcher = std::fs::read_to_string(home.path(".local/bin/alias")).unwrap();
    assert!(launcher.contains(&base.join("bin/alias").display().to_string()));
    let receipt = read_receipt(&app, &home.files).unwrap().unwrap();
    assert!(
        receipt
            .files()
            .iter()
            .any(|(name, _)| name == ".local/share/hallow/apps/app/1/bin/alias")
    );
    assert!(installed(&app, &home.files, ARCH).unwrap());
}

#[test]
fn copies_need_their_source_and_a_new_path() {
    for (copies, expected) in [
        (
            json!({"bin/alias": "bin/missing"}),
            "Archive does not contain the source of copy bin/alias: bin/missing",
        ),
        (
            json!({"bin/app": "bin/app"}),
            "Duplicate payload path: bin/app",
        ),
    ] {
        let mut home = Home::new();
        let app = home.entry(json!({"copies": copies}));
        assert_eq!(refusal(home.install(&app)), expected);
        assert!(!home.path(".local/bin/app").exists(), "no launcher");
        assert!(!home.path(&receipt_path(&app)).exists(), "no receipt");
    }
}

#[test]
fn a_declared_command_must_be_in_the_payload() {
    let mut home = Home::new();
    let app = home.entry(json!({"commands": {"app": "bin/other"}}));
    assert_eq!(
        refusal(home.install(&app)),
        "Archive does not contain declared command: bin/other"
    );
    assert!(!home.path(&receipt_path(&app)).exists());
}

#[test]
fn a_conflicting_launcher_stops_before_anything_downloads() {
    let mut home = Home::new();
    let app = home.entry(json!({}));
    let launcher = home.path(".local/bin/app");
    std::fs::create_dir_all(launcher.parent().unwrap()).unwrap();
    std::fs::write(&launcher, "my own app\n").unwrap();
    assert_eq!(
        refusal(home.install(&app)),
        "Command path conflict: .local/bin/app; explicitly --replace it or preserve the existing tool"
    );
    assert!(home.fetcher.requests.is_empty());
    assert_eq!(std::fs::read_to_string(&launcher).unwrap(), "my own app\n");
}

#[test]
fn a_payload_conflict_is_left_alone_and_no_receipt_is_written() {
    let mut home = Home::new();
    let app = home.entry(json!({}));
    let member = home.path(".local/share/hallow/apps/app/1/bin/app");
    std::fs::create_dir_all(member.parent().unwrap()).unwrap();
    std::fs::write(&member, "edited by hand\n").unwrap();
    assert_eq!(
        home.install(&app).unwrap(),
        [".local/share/hallow/apps/app/1/bin/app"]
    );
    assert_eq!(
        std::fs::read_to_string(&member).unwrap(),
        "edited by hand\n"
    );
    assert!(!home.path(&receipt_path(&app)).exists());
    assert!(!installed(&app, &home.files, ARCH).unwrap());
}

#[test]
fn a_symlinked_receipt_is_never_migrated_through() {
    let mut home = Home::new();
    let app = home.entry(json!({}));
    home.install(&app).unwrap();
    let receipt = home.path(&receipt_path(&app));
    let external = home.path("external-receipt");
    std::fs::rename(&receipt, &external).unwrap();
    std::os::unix::fs::symlink(&external, &receipt).unwrap();
    let before = std::fs::read(&external).unwrap();
    assert!(refusal(migrate_receipt(&app, &home.files, ARCH)).starts_with("Refusing symlink"));
    assert_eq!(std::fs::read(&external).unwrap(), before);
}

/// The fixture archive of test_receipt_setup.py, bound through a real
/// binding on a machine with nothing else on PATH.
struct Rite {
    _root: tempfile::TempDir,
    home: PathBuf,
    env: Env,
    fetcher: FixtureFetcher,
    entry: Value,
}

const FIXTURE: &[u8] = b"#!/bin/sh\nexit 0\n";
const PAYLOAD: &str = ".local/share/hallow/apps/fixture-archive/1.0/bin/fixture";
const LAUNCHER: &str = ".local/bin/fixture-command";
const RECEIPT: &str = ".local/state/hallow/receipts/fixture-archive.json";

impl Rite {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().canonicalize().unwrap().join("home");
        std::fs::create_dir(&home).unwrap();
        let archive = tar(&[
            ("bin/fixture", FIXTURE),
            ("bin/alternate", b"#!/bin/sh\nexit 1\n"),
        ]);
        let url = "https://example.invalid/fixture.tar";
        let mut fetcher = FixtureFetcher::new();
        fetcher.serve(url, &archive);
        let entry = json!({
            "id": "fixture-archive", "name": "Fixture archive", "method": "archive",
            "package": "fixture-archive", "version": "1.0",
            "source": "https://example.invalid/release", "notes": "Original description",
            "third_party": true,
            "artifacts": {ARCH: {"url": url, "sha256": digest(&archive), "format": "tar"}},
            "commands": {"fixture-command": "bin/fixture"},
        });
        let env = Env {
            home: home.clone(),
            cwd: home.clone(),
            vars: [(OsString::from("PATH"), OsString::new())]
                .into_iter()
                .collect(),
            euid: 1000,
            os_release: Ok("ID=cachyos\n".to_string()),
            ryoku_installed: true,
            platform: "linux".to_string(),
            machine: ARCH.to_string(),
        };
        Rite {
            _root: root,
            home,
            env,
            fetcher,
            entry,
        }
    }

    fn intent(&self, trusted: bool) -> Intent {
        Intent {
            apps_only: true,
            trust: if trusted {
                ["fixture-archive".to_string()].into()
            } else {
                Default::default()
            },
            ..Intent::default()
        }
    }

    /// Bind `fields`; the files it used, so backups can be inspected.
    fn bind(&mut self, fields: &Value, trusted: bool) -> (Result<Vec<String>>, Files) {
        let files = Files::new(&self.home, Vec::<String>::new()).unwrap();
        let vars = self.env.command_vars(files.home());
        let intent = self.intent(trusted);
        let selected = entry(fields.clone());
        let binding = Binding {
            env: &self.env,
            files: &files,
            vars: &vars,
            intent: &intent,
            selected: vec![&selected],
            quiet: false,
            color: false,
        };
        let result = binding.bind(
            &mut RecordingRunner::new(),
            &mut self.fetcher,
            &mut std::io::sink(),
            &mut std::io::sink(),
        );
        (result, files)
    }

    /// The scrying's step kinds and blockers for `fields`.
    fn preview(&self, fields: &Value) -> (Vec<&'static str>, Vec<String>) {
        let files = Files::new(&self.home, Vec::<String>::new()).unwrap();
        let vars = self.env.command_vars(files.home());
        let intent = self.intent(true);
        let selected = entry(fields.clone());
        let mut runner = RecordingRunner::new();
        let detector = Detector::new(&files, &vars, &mut runner, ARCH);
        let mut planner = Planner::new(
            detector,
            &self.env,
            &intent,
            vec![&selected],
            false,
            false,
            false,
        );
        planner.plan(&mut std::io::sink()).unwrap();
        let kinds = planner.steps.iter().map(|step| step.kind()).collect();
        (kinds, planner.blocks)
    }

    /// What `--vigil` reports for `fields`.
    fn state(&self, fields: &Value) -> String {
        let files = Files::new(&self.home, Vec::<String>::new()).unwrap();
        let vars = self.env.command_vars(files.home());
        let selected = entry(fields.clone());
        let mut runner = RecordingRunner::new();
        let mut detector = Detector::new(&files, &vars, &mut runner, ARCH);
        let document =
            report::status_document(&mut detector, &self.intent(true), &[&selected]).unwrap();
        document["apps"][0]["state"].as_str().unwrap().to_string()
    }

    fn files(&self) -> Files {
        Files::new(&self.home, Vec::<String>::new()).unwrap()
    }

    fn receipt(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.home.join(RECEIPT)).unwrap()).unwrap()
    }

    fn write_receipt(&self, receipt: &Value) {
        std::fs::write(self.home.join(RECEIPT), receipt.to_string()).unwrap();
    }

    /// Rewrite the receipt as identity version 0 for `fields`.
    fn make_legacy(&self, fields: &Value) -> Value {
        let mut receipt = self.receipt();
        let object = receipt.as_object_mut().unwrap();
        object.remove("spec_version");
        object.insert("spec".into(), json!(legacy_spec(&entry(fields.clone()))));
        self.write_receipt(&receipt);
        receipt
    }

    fn stamp(&self, relative: &str) -> (Vec<u8>, SystemTime) {
        let path = self.home.join(relative);
        (
            std::fs::read(&path).unwrap(),
            std::fs::metadata(&path).unwrap().modified().unwrap(),
        )
    }

    fn downloads(&self) -> usize {
        self.fetcher.requests.len()
    }

    fn migration(&self, fields: &Value) -> Result<bool> {
        needs_receipt_migration(&entry(fields.clone()), &self.files(), ARCH)
    }

    fn migrate(&self, fields: &Value) -> Result<()> {
        migrate_receipt(&entry(fields.clone()), &self.files(), ARCH)
    }
}

#[test]
fn a_legacy_receipt_migrates_only_when_bound_and_without_redeploying() {
    let mut rite = Rite::new();
    let fields = rite.entry.clone();
    rite.bind(&fields, true).0.unwrap();
    assert_eq!(std::fs::read(rite.home.join(PAYLOAD)).unwrap(), FIXTURE);
    let status = std::process::Command::new(rite.home.join(LAUNCHER))
        .status()
        .unwrap();
    assert!(status.success(), "the launcher runs the payload");
    let old = rite.make_legacy(&fields);
    let (payload, launcher) = (rite.stamp(PAYLOAD), rite.stamp(LAUNCHER));
    assert!(rite.migration(&fields).unwrap());
    assert_eq!(rite.state(&fields), "installed");
    let (kinds, blocks) = rite.preview(&fields);
    assert_eq!(kinds, ["receipt-migrate"]);
    assert!(blocks.is_empty(), "{blocks:?}");
    assert_eq!(rite.downloads(), 1);

    let (result, files) = rite.bind(&fields, true);
    result.unwrap();
    let migrated = rite.receipt();
    assert_eq!(migrated["spec_version"], json!(SPEC_VERSION));
    assert_eq!(migrated["files"], old["files"]);
    let backups = files.backups();
    assert_eq!(backups.len(), 1);
    assert_eq!(backups[0].file_name().unwrap(), "fixture-archive.json");
    let backed_up: Value = serde_json::from_slice(&std::fs::read(&backups[0]).unwrap()).unwrap();
    assert_eq!(backed_up, old);
    assert_eq!(
        (rite.stamp(PAYLOAD), rite.stamp(LAUNCHER)),
        (payload, launcher)
    );
    assert_eq!(rite.downloads(), 1);
    assert!(!rite.migration(&fields).unwrap());

    let mut edited = fields.clone();
    for (key, value) in [
        ("name", json!("Renamed fixture")),
        ("package", json!("new catalog label")),
        ("source", json!("https://example.invalid/new-description")),
        ("notes", json!("Edited notes")),
        ("aliases", json!(["fixture alias"])),
    ] {
        edited[key] = value;
    }
    assert_eq!(rite.state(&edited), "installed");
    assert!(rite.preview(&edited).0.is_empty());
    rite.bind(&edited, true).0.unwrap();
    assert_eq!(rite.downloads(), 1);
    assert_eq!(rite.receipt(), migrated);
}

#[test]
fn an_uninvited_source_and_a_mismatched_legacy_receipt_cannot_migrate() {
    let mut rite = Rite::new();
    let fields = rite.entry.clone();
    let (result, _) = rite.bind(&fields, false);
    assert_eq!(refusal(result), crate::bind::OMENS_CHANGED);
    assert_eq!(rite.downloads(), 0);
    assert!(!rite.home.join(RECEIPT).exists());

    rite.bind(&fields, true).0.unwrap();
    let mut old = rite.make_legacy(&fields);
    old["spec"] = json!("0".repeat(64));
    rite.write_receipt(&old);
    assert_eq!(rite.state(&fields), "stale-receipt");
    assert!(!rite.migration(&fields).unwrap());
    assert_eq!(
        refusal(rite.migrate(&fields)),
        format!("Incompatible receipt: {RECEIPT}")
    );
    assert_eq!(rite.receipt(), old);

    old["spec"] = json!(legacy_spec(&entry(fields.clone())));
    rite.write_receipt(&old);
    let mut changed = fields.clone();
    changed["commands"] = json!({"fixture-command": "bin/alternate"});
    assert_eq!(rite.state(&changed), "stale-receipt");
    assert!(!rite.migration(&changed).unwrap());
    assert!(rite.migrate(&changed).is_err());
    assert_eq!(rite.receipt(), old);
    let (kinds, blocks) = rite.preview(&changed);
    assert!(!kinds.contains(&"receipt-migrate"));
    assert!(!blocks.is_empty());
    assert_eq!(
        refusal(rite.bind(&changed, true).0),
        crate::bind::OMENS_CHANGED
    );
    assert_eq!(rite.downloads(), 1);
    assert_eq!(rite.receipt(), old);
    let status = std::process::Command::new(rite.home.join(LAUNCHER))
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn a_legacy_receipt_needs_the_artifact_checksum_and_intact_files() {
    let mut rite = Rite::new();
    let fields = rite.entry.clone();
    rite.bind(&fields, true).0.unwrap();
    let old = rite.make_legacy(&fields);
    let mut mismatched = old.clone();
    mismatched["sha256"] = json!("0".repeat(64));
    rite.write_receipt(&mismatched);
    assert_eq!(rite.state(&fields), "stale-receipt");
    assert!(!rite.migration(&fields).unwrap());
    assert!(rite.migrate(&fields).is_err());
    assert_eq!(rite.receipt(), mismatched);

    rite.write_receipt(&old);
    std::fs::write(rite.home.join(PAYLOAD), "modified executable").unwrap();
    assert_eq!(rite.state(&fields), "stale-receipt");
    assert!(!rite.migration(&fields).unwrap());
    assert!(rite.migrate(&fields).is_err());
    assert_eq!(rite.receipt(), old);
    assert_eq!(rite.downloads(), 1);
}

#[test]
fn a_bound_archive_with_a_payload_conflict_stops_the_rite() {
    let mut rite = Rite::new();
    let fields = rite.entry.clone();
    let payload = rite.home.join(PAYLOAD);
    std::fs::create_dir_all(payload.parent().unwrap()).unwrap();
    std::fs::write(&payload, "edited by hand\n").unwrap();
    assert_eq!(
        refusal(rite.bind(&fields, true).0),
        format!("Archive installation preserved conflicts: {PAYLOAD}")
    );
    assert_eq!(
        std::fs::read_to_string(&payload).unwrap(),
        "edited by hand\n"
    );
    assert!(!rite.home.join(RECEIPT).exists());
}
