//! Archive installs: how Hallow recognizes one (#119), downloading an
//! artifact ([`download`]), and reading its payload ([`payload`], #129).
//!
//! An archive install is recognized by its receipt in
//! `~/.local/state/hallow/receipts/<id>.json`: the artifact's SHA-256, a digest
//! of the deployment's identity (`spec`), and the hash and mode of every file
//! deployed. Receipts are read exactly as Python reads them, and anything
//! malformed fails closed.

use crate::catalog::Entry;
use crate::files::{self, Error, Files, Result, digest};
use crate::pyfmt::{self, Style};
use serde_json::{Map, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

pub mod download;
pub mod payload;

/// The receipt identity version current receipts carry as `spec_version`.
/// Version 0 receipts have no `spec_version` and hash the whole entry.
pub const SPEC_VERSION: u64 = 1;

fn safety<T>(message: String) -> Result<T> {
    Err(Error::Safety(message))
}

/// Whether `value` is a lowercase hex SHA-256.
fn is_sha256(value: Option<&Value>) -> bool {
    value.and_then(Value::as_str).is_some_and(|text| {
        text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// `relative_path(value)` as the string Python's `str(Path)` gives.
fn normalized(value: &str) -> Result<String> {
    Ok(files::relative_path(value)?
        .to_str()
        .expect("built from a str")
        .to_string())
}

/// The text of a string field, or `""`.
fn text<'a>(map: &'a Map<String, Value>, key: &str) -> &'a str {
    map.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Name/value string pairs of a JSON object, in order.
fn pairs(map: &Map<String, Value>) -> Vec<(String, String)> {
    map.iter()
        .map(|(name, value)| (name.clone(), value.as_str().unwrap_or_default().to_string()))
        .collect()
}

/// Where an entry's receipt lives, relative to home.
pub fn receipt_path(entry: &Entry) -> String {
    format!(".local/state/hallow/receipts/{}.json", entry.id())
}

/// The artifact for `architecture`; a missing or empty one stops.
pub fn artifact_for<'e>(entry: &'e Entry, architecture: &str) -> Result<&'e Map<String, Value>> {
    match entry
        .artifacts()
        .and_then(|artifacts| artifacts.get(architecture))
        .and_then(Value::as_object)
    {
        Some(artifact) if !artifact.is_empty() => Ok(artifact),
        _ => safety(format!(
            "{}: no verified artifact for {architecture}",
            entry.id()
        )),
    }
}

/// Command name to payload member: the artifact's `commands` when it has
/// any (even empty), otherwise the entry's.
pub fn commands_for(entry: &Entry, architecture: &str) -> Result<Vec<(String, String)>> {
    let artifact = artifact_for(entry, architecture)?;
    Ok(artifact
        .get("commands")
        .and_then(Value::as_object)
        .or(entry.commands())
        .map(pairs)
        .unwrap_or_default())
}

/// Renamed copies: payload path to the member it copies.
pub fn copies_for(entry: &Entry) -> Vec<(String, String)> {
    entry.copies().map(pairs).unwrap_or_default()
}

/// `deployment_spec`: the SHA-256 of the deployment's identity, everything
/// that decides which files land where, and nothing else.
pub fn deployment_spec(entry: &Entry, architecture: &str) -> Result<String> {
    let artifact = artifact_for(entry, architecture)?;
    let format = match artifact.get("format") {
        Some(value) => value.clone(),
        None => Value::from("tar"),
    };
    let mut identity = Map::new();
    identity.insert("id".into(), Value::from(entry.id()));
    identity.insert("method".into(), Value::from(entry.method()));
    identity.insert("version".into(), Value::from(entry.version()));
    identity.insert("architecture".into(), Value::from(architecture));
    for key in ["url", "sha256"] {
        identity.insert(
            key.into(),
            artifact.get(key).cloned().unwrap_or(Value::Null),
        );
    }
    let mut commands = Map::new();
    for (command, member) in commands_for(entry, architecture)? {
        commands.insert(command, Value::from(normalized(&member)?));
    }
    identity.insert("commands".into(), Value::Object(commands));
    if format == "raw" {
        let filename = normalized(text(artifact, "filename"))?;
        identity.insert("filename".into(), Value::from(filename));
    }
    identity.insert("format".into(), format);
    // Only entries that declare copies carry the key, so existing receipts
    // keep their identity.
    if entry.copies().is_some_and(|copies| !copies.is_empty()) {
        let mut copies = Map::new();
        for (name, source) in copies_for(entry) {
            copies.insert(normalized(&name)?, Value::from(normalized(&source)?));
        }
        identity.insert("copies".into(), Value::Object(copies));
    }
    Ok(json_digest(&Value::Object(identity), Style::Compact))
}

/// The identity a version 0 receipt records: the SHA-256 of the whole entry.
pub fn legacy_spec(entry: &Entry) -> String {
    json_digest(&Value::Object(entry.raw().clone()), Style::Default)
}

fn json_digest(value: &Value, style: Style) -> String {
    let text = pyfmt::to_json(value, style).expect("catalog entries contain no floats");
    digest(text.as_bytes())
}

/// One deployed file a receipt records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRecord {
    pub sha256: String,
    pub mode: u32,
}

/// A receipt that passed validation.
#[derive(Debug, Clone, PartialEq)]
pub struct Receipt {
    raw: Map<String, Value>,
    /// Home-relative path to record, in receipt order.
    files: Vec<(String, FileRecord)>,
}

impl Receipt {
    /// The receipt exactly as read.
    pub fn raw(&self) -> &Map<String, Value> {
        &self.raw
    }

    pub fn sha256(&self) -> &str {
        text(&self.raw, "sha256")
    }

    pub fn spec(&self) -> &str {
        text(&self.raw, "spec")
    }

    /// The identity version: 0 or [`SPEC_VERSION`].
    pub fn version(&self) -> u64 {
        receipt_version(&self.raw).expect("checked when read")
    }

    pub fn files(&self) -> &[(String, FileRecord)] {
        &self.files
    }
}

/// `_receipt_version`: no `spec_version` is version 0; otherwise it must be
/// the integer [`SPEC_VERSION`] (an explicit 0, a boolean, or a float is not).
fn receipt_version(receipt: &Map<String, Value>) -> Result<u64> {
    match receipt.get("spec_version") {
        None => Ok(0),
        Some(value) if value.as_u64() == Some(SPEC_VERSION) => Ok(SPEC_VERSION),
        Some(_) => safety("Unsupported receipt identity version".to_string()),
    }
}

/// `_archive_name`: a receipt may only name files under the entry's app
/// directory or launchers directly in `~/.local/bin`.
fn archive_name(entry: &Entry, name: &str) -> bool {
    let base = format!(".local/share/hallow/apps/{}/", entry.id());
    if let Some(suffix) = name.strip_prefix(&base) {
        let parts: Vec<&str> = suffix.split('/').collect();
        return parts.len() >= 2 && parts.iter().all(|part| !matches!(*part, "" | "." | ".."));
    }
    name.strip_prefix(".local/bin/")
        .is_some_and(|command| !matches!(command, "" | "." | "..") && !command.contains('/'))
}

/// `_file_record`: a SHA-256 and an integer mode from 0 to 0o777.
fn file_record(record: &Value) -> Option<FileRecord> {
    let record = record.as_object()?;
    let mode = record.get("mode")?.as_u64().filter(|mode| *mode <= 0o777)?;
    is_sha256(record.get("sha256")).then(|| FileRecord {
        sha256: text(record, "sha256").to_string(),
        mode: mode as u32,
    })
}

/// `read_receipt`: the entry's receipt, `None` if there is none. A receipt
/// that isn't valid JSON, lacks the hashes or file list, or names a file
/// outside the entry's own paths is refused.
pub fn read_receipt(entry: &Entry, files: &Files) -> Result<Option<Receipt>> {
    let path = files.target(&receipt_path(entry))?;
    if !path.exists() {
        return Ok(None);
    }
    let invalid = || safety(format!("Invalid archive receipt: {}", path.display()));
    let data = Files::read(&path)?;
    // json.loads(bytes) accepts a UTF-8 byte order mark.
    let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data);
    let Ok(Value::Object(raw)) = serde_json::from_slice::<Value>(data) else {
        return invalid();
    };
    if !is_sha256(raw.get("sha256"))
        || !is_sha256(raw.get("spec"))
        || !raw.get("files").is_some_and(Value::is_object)
    {
        return invalid();
    }
    receipt_version(&raw)?;
    let mut records = Vec::new();
    for (name, record) in raw["files"].as_object().expect("checked above") {
        match file_record(record) {
            Some(record) if archive_name(entry, name) => records.push((name.clone(), record)),
            _ => return invalid(),
        }
    }
    Ok(Some(Receipt {
        raw,
        files: records,
    }))
}

/// `_receipt_identity_matches`: the receipt was written for this artifact and
/// this deployment identity, in the receipt's own identity version.
fn identity_matches(entry: &Entry, receipt: &Receipt, architecture: &str) -> Result<bool> {
    let expected = if receipt.version() == SPEC_VERSION {
        deployment_spec(entry, architecture)?
    } else {
        legacy_spec(entry)
    };
    let artifact = artifact_for(entry, architecture)?;
    Ok(
        artifact.get("sha256").and_then(Value::as_str) == Some(receipt.sha256())
            && receipt.spec() == expected,
    )
}

/// `_deployed_files_match`: every recorded file is still in place with its
/// hash, and keeps its executable bits when it had any. A receipt that
/// records nothing matches nothing.
fn deployed_files_match(receipt: &Receipt, files: &Files) -> Result<bool> {
    if receipt.files().is_empty() {
        return Ok(false);
    }
    for (name, record) in receipt.files() {
        let path = files.target(name)?;
        if !path.is_file() || digest(&Files::read(&path)?) != record.sha256 {
            return Ok(false);
        }
        if record.mode & 0o111 != 0
            && std::fs::metadata(&path)?.permissions().mode() & 0o111 != record.mode & 0o111
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `installed`: a valid receipt for this identity whose files are all intact.
pub fn installed(entry: &Entry, files: &Files, architecture: &str) -> Result<bool> {
    let Some(receipt) = read_receipt(entry, files)? else {
        return Ok(false);
    };
    Ok(identity_matches(entry, &receipt, architecture)? && deployed_files_match(&receipt, files)?)
}

/// `needs_receipt_migration`: an intact install recorded under identity
/// version 0, which the `receipt-migrate` step rewrites as version 1.
pub fn needs_receipt_migration(entry: &Entry, files: &Files, architecture: &str) -> Result<bool> {
    let Some(receipt) = read_receipt(entry, files)? else {
        return Ok(false);
    };
    Ok(receipt.version() == 0
        && identity_matches(entry, &receipt, architecture)?
        && deployed_files_match(&receipt, files)?)
}

/// `wrappers`: the launcher each command gets in `~/.local/bin`, a shell
/// script that execs the payload member, in command order.
pub fn launchers(entry: &Entry, home: &Path, architecture: &str) -> Result<Vec<(String, Vec<u8>)>> {
    let base = home
        .join(".local/share/hallow/apps")
        .join(entry.id())
        .join(entry.version());
    commands_for(entry, architecture)?
        .into_iter()
        .map(|(command, member)| {
            let target = base.join(files::relative_path(&member)?);
            let Some(target) = target.to_str() else {
                return safety(format!(
                    "Launcher target is not UTF-8: {}",
                    target.display()
                ));
            };
            let body = format!("#!/bin/sh\nexec {} \"$@\"\n", pyfmt::quote(target));
            Ok((format!(".local/bin/{command}"), body.into_bytes()))
        })
        .collect()
}

#[cfg(test)]
mod tests;
