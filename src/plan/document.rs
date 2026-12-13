//! Plan documents (#121): what `--format json` prints and `--inscribe`
//! writes, and the checks `--bind-plan` makes before trusting one.
//!
//! The document keeps Python's structure and bytes (`indent=2`, sorted keys, a
//! trailing newline), but its schema version is 5, so a plan the Python rite
//! inscribed (version 4) is refused.

use super::{Planner, Step};
use crate::cli::Intent;
use crate::files::{Error, Files, Result, digest};
use crate::pyfmt::{self, Style};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Component, Path, PathBuf};

/// The plan schema the Rust rite writes and accepts.
pub const SCHEMA_VERSION: u64 = 5;

/// The facts about the machine a plan was made on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preflight {
    pub architecture: String,
    pub is_ryoku_cachyos: bool,
    pub platform: String,
}

impl Planner<'_> {
    /// `action_records`: each step as the document records it.
    pub fn actions(&self) -> Vec<Value> {
        self.steps
            .iter()
            .map(|step| match step {
                Step::App(entry) | Step::ReceiptMigrate(entry) => json!({
                    "id": entry.id(),
                    "kind": step.kind(),
                    "method": entry.method(),
                    "package": entry.package(),
                    "source": entry.source(),
                    "version": entry.version(),
                }),
                Step::File { path, data, mode } => json!({
                    "digest": digest(data),
                    "kind": "file",
                    "mode": mode,
                    "path": path,
                }),
                Step::Dependency(value) => {
                    json!({"kind": step.kind(), "value": value})
                }
                Step::FixedTheme(value) => json!({"kind": step.kind(), "value": value}),
                Step::Flathub | Step::GitDeltaConfig | Step::BatCache => {
                    json!({"kind": step.kind(), "value": null})
                }
            })
            .collect()
    }

    /// `plan_document`: the whole plan, for `--format json` and `--inscribe`.
    pub fn document(&self, catalog_digest: &str, preflight: &Preflight) -> Value {
        let selected: BTreeSet<&str> = self.selected.iter().map(|entry| entry.id()).collect();
        json!({
            "actions": self.actions(),
            "blockers": self.blocks,
            "catalog_digest": catalog_digest,
            "intent": self.intent.to_json(),
            "preflight": {
                "architecture": preflight.architecture,
                "is_ryoku_cachyos": preflight.is_ryoku_cachyos,
                "platform": preflight.platform,
            },
            "preserved_conflicts": self.preserved,
            "schema_version": SCHEMA_VERSION,
            "selected_ids": selected,
        })
    }
}

/// `plan_bytes`: the document as Python writes it.
pub fn bytes(document: &Value) -> Vec<u8> {
    let mut text = pyfmt::to_json(document, Style::Indent2).expect("plans contain no floats");
    text.push('\n');
    text.into_bytes()
}

/// `Path(value)` as Python prints it: repeated slashes and `.` parts dropped.
fn python_path(value: &str) -> PathBuf {
    let mut path = PathBuf::new();
    for component in Path::new(value).components() {
        if component != Component::CurDir {
            path.push(component);
        }
    }
    if path.as_os_str().is_empty() {
        path.push(".");
    }
    path
}

/// `write_plan` (`--inscribe`): write `data` to a new regular file in an
/// existing directory, never following or replacing anything. A relative
/// `path` is taken from `cwd`.
pub fn write(path: &str, cwd: &Path, data: &[u8]) -> Result<()> {
    let shown = python_path(path);
    let target = cwd.join(&shown);
    let parent_is_dir = target.parent().is_some_and(Path::is_dir);
    if !parent_is_dir || target.is_symlink() || target.exists() {
        return Err(Error::Safety(format!(
            "Plan output must be a new regular file in an existing directory: {}",
            shown.display()
        )));
    }
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
        .mode(0o600)
        .open(&target)?;
    file.write_all(data)?;
    file.sync_all()?;
    Ok(())
}

/// A plan that passed `load_plan`'s checks.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    /// The document exactly as read.
    pub document: Map<String, Value>,
    /// The intent it was made for.
    pub intent: Intent,
    pub catalog_digest: String,
    pub selected_ids: Vec<String>,
}

const KEYS: [&str; 8] = [
    "actions",
    "blockers",
    "catalog_digest",
    "intent",
    "preflight",
    "preserved_conflicts",
    "schema_version",
    "selected_ids",
];

const SWITCHES: [&str; 3] = ["apps_only", "fixed_theme", "theme_only"];
const LISTS: [&str; 5] = ["only", "profiles", "replace", "skip", "trust"];

fn refuse<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Safety(message.into()))
}

/// Whether `value` has exactly these keys.
fn has_exactly(value: &Map<String, Value>, keys: &[&str]) -> bool {
    value.len() == keys.len() && keys.iter().all(|key| value.contains_key(*key))
}

/// A list of strings in strictly increasing order: `sorted(set(...))`.
fn sorted_unique(value: &Value) -> Option<Vec<String>> {
    let items: Vec<String> = value
        .as_array()?
        .iter()
        .map(|item| item.as_str().map(str::to_string))
        .collect::<Option<_>>()?;
    items
        .windows(2)
        .all(|pair| pair[0] < pair[1])
        .then_some(items)
}

/// `load_plan` (`--bind-plan`): read and check an inscribed plan. Its exact
/// keys, schema version, intent fields, catalog digest, and sorted unique
/// lists are all required.
pub fn load(path: &str, cwd: &Path) -> Result<Loaded> {
    let data = match Files::read(&cwd.join(path)) {
        Ok(data) => data,
        Err(Error::Io(error)) => return refuse(format!("Cannot read plan: {error}")),
        Err(error) => return Err(error),
    };
    // json.loads(bytes) accepts a UTF-8 byte order mark.
    let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data);
    let text = pyfmt::decode_utf8(data).map_err(Error::Safety)?;
    let document: Value = match serde_json::from_str(text) {
        Ok(document) => document,
        Err(error) => return refuse(format!("Cannot read plan: {error}")),
    };
    let Value::Object(document) = document else {
        return refuse("Invalid plan schema");
    };
    if !has_exactly(&document, &KEYS) {
        return refuse("Invalid plan schema");
    }
    let intent = match &document["intent"] {
        Value::Object(intent)
            if document["schema_version"].as_u64() == Some(SCHEMA_VERSION)
                && has_exactly(intent, &[SWITCHES.as_slice(), LISTS.as_slice()].concat()) =>
        {
            intent
        }
        _ => return refuse("Unsupported plan schema"),
    };
    let catalog_digest = document["catalog_digest"].as_str().unwrap_or_default();
    if catalog_digest.len() != 64
        || !catalog_digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return refuse("Invalid plan catalog digest");
    }
    let mut switches = [false; 3];
    for (index, name) in SWITCHES.iter().enumerate() {
        match intent[*name].as_bool() {
            Some(value) => switches[index] = value,
            None => return refuse(format!("Invalid plan intent: {name}")),
        }
    }
    let mut lists: Vec<BTreeSet<String>> = Vec::new();
    for name in LISTS {
        match sorted_unique(&intent[name]) {
            Some(items) => lists.push(items.into_iter().collect()),
            None => return refuse(format!("Invalid plan intent: {name}")),
        }
    }
    let Some(selected_ids) = sorted_unique(&document["selected_ids"]) else {
        return refuse("Invalid plan selected IDs");
    };
    let [only, profiles, replace, skip, trust] = lists.try_into().expect("five lists");
    let [apps_only, fixed_theme, theme_only] = switches;
    Ok(Loaded {
        catalog_digest: catalog_digest.to_string(),
        selected_ids,
        intent: Intent {
            apps_only,
            fixed_theme,
            only,
            profiles,
            replace,
            skip,
            theme_only,
            trust,
        },
        document,
    })
}
