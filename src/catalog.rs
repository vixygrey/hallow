//! The grimoire (catalog) and its circles (profiles): loading, validation, the
//! catalog digest, selection, and "did you mean" suggestions (#113).
//!
//! A port of `catalog()`, `validate_catalog()`, `profiles()`, `catalog_digest()`,
//! `select()`, and `suggest()` from `setup.py`. Every rule raises the same error
//! text, in the same order. Entries stay JSON objects in file order, as Python's
//! dicts do, because order shows up in output and the whole entry feeds the
//! identity-version-0 receipt digest.
//!
//! Where Python would crash on a value of the wrong type (a `TypeError` or
//! `KeyError`), this returns `<id>: invalid catalog entry` instead.

use crate::difflib;
use crate::embedded;
use crate::files::{self, Error, Result, relative_path};
use crate::pyfmt;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The install methods Hallow knows.
pub const METHODS: [&str; 5] = ["pacman", "flatpak", "pnpm", "uv", "archive"];

/// Architectures an archive must provide.
pub const ARCHITECTURES: [&str; 2] = ["x86_64", "aarch64"];

const REQUIRED: [&str; 7] = [
    "id",
    "name",
    "method",
    "package",
    "source",
    "notes",
    "third_party",
];

const VERSIONED: [&str; 3] = ["pnpm", "uv", "archive"];

fn safety<T>(message: String) -> Result<T> {
    Err(Error::Safety(message))
}

/// One catalog entry, as written in the grimoire.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry(Map<String, Value>);

impl Entry {
    /// An entry from raw fields, unvalidated, for tests.
    #[cfg(test)]
    pub(crate) fn from_raw(fields: Map<String, Value>) -> Self {
        Entry(fields)
    }

    /// The entry exactly as it appears in the catalog, keys in file order.
    pub fn raw(&self) -> &Map<String, Value> {
        &self.0
    }

    fn text(&self, key: &str) -> &str {
        self.0.get(key).and_then(Value::as_str).unwrap_or("")
    }

    fn texts(&self, key: &str) -> Vec<&str> {
        self.0
            .get(key)
            .and_then(Value::as_array)
            .map(|values| values.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default()
    }

    pub fn id(&self) -> &str {
        self.text("id")
    }

    pub fn name(&self) -> &str {
        self.text("name")
    }

    pub fn method(&self) -> &str {
        self.text("method")
    }

    pub fn package(&self) -> &str {
        self.text("package")
    }

    pub fn source(&self) -> &str {
        self.text("source")
    }

    pub fn notes(&self) -> &str {
        self.text("notes")
    }

    /// The pinned version, or `""` for methods that don't pin one.
    pub fn version(&self) -> &str {
        self.text("version")
    }

    /// Whether this is a stranger: a third-party source that must be invited.
    pub fn third_party(&self) -> bool {
        self.0.get("third_party").and_then(Value::as_bool) == Some(true)
    }

    pub fn aliases(&self) -> Vec<&str> {
        self.texts("aliases")
    }

    /// The Python a uv entry asks for, if any (`--python`).
    pub fn python(&self) -> Option<&str> {
        self.0
            .get("python")
            .and_then(Value::as_str)
            .filter(|python| !python.is_empty())
    }

    /// The executable a pnpm entry installs.
    pub fn command(&self) -> Option<&str> {
        self.0.get("command").and_then(Value::as_str)
    }

    pub fn runtime_libs(&self) -> Vec<&str> {
        self.texts("runtime_libs")
    }

    pub fn artifacts(&self) -> Option<&Map<String, Value>> {
        self.0.get("artifacts").and_then(Value::as_object)
    }

    pub fn commands(&self) -> Option<&Map<String, Value>> {
        self.0.get("commands").and_then(Value::as_object)
    }

    pub fn copies(&self) -> Option<&Map<String, Value>> {
        self.0.get("copies").and_then(Value::as_object)
    }
}

/// A circle (profile): a named set of entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Circle {
    pub name: String,
    pub members: Vec<String>,
}

/// The validated grimoire and its circles, in file order.
#[derive(Debug, Clone)]
pub struct Catalog {
    entries: Vec<Entry>,
    circles: Vec<Circle>,
}

impl Catalog {
    /// The grimoire embedded in this binary.
    pub fn load() -> Result<Self> {
        let catalog: Vec<(&str, &[u8])> = embedded::CATALOG
            .iter()
            .map(|file| (file.name, file.bytes))
            .collect();
        Self::from_sources(&catalog, embedded::PROFILES.bytes)
    }

    /// A grimoire from catalog files (in order) and a circles file, validated the
    /// way `catalog()` validates: every entry, then the circles, then each entry's
    /// own rules.
    pub fn from_sources(catalog: &[(&str, &[u8])], profiles: &[u8]) -> Result<Self> {
        let mut entries: Vec<Map<String, Value>> = Vec::new();
        for (name, bytes) in catalog {
            let values: Vec<Map<String, Value>> = serde_json::from_slice(bytes)
                .map_err(|error| Error::Safety(format!("Cannot read {name}: {error}")))?;
            entries.extend(values);
        }
        validate_catalog(&entries)?;
        let circles = parse_profiles(&entries, profiles)?;
        let mut seen = HashSet::new();
        for entry in &entries {
            check_entry(entry, &mut seen)?;
        }
        if entries.is_empty() {
            return safety("Application catalog is empty".to_string());
        }
        Ok(Catalog {
            entries: entries.into_iter().map(Entry).collect(),
            circles,
        })
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id() == id)
    }

    pub fn circles(&self) -> &[Circle] {
        &self.circles
    }

    /// The circles each entry belongs to, in circle order (`profile_memberships`).
    pub fn memberships(&self) -> HashMap<&str, Vec<&str>> {
        let mut memberships: HashMap<&str, Vec<&str>> = HashMap::new();
        for circle in &self.circles {
            for id in &circle.members {
                memberships.entry(id).or_default().push(&circle.name);
            }
        }
        memberships
    }

    /// Every entry in the named circles (`selected_profile_ids`). Names must
    /// already be known circles.
    pub fn circle_members(&self, names: &[String]) -> BTreeSet<String> {
        self.circles
            .iter()
            .filter(|circle| names.contains(&circle.name))
            .flat_map(|circle| circle.members.iter().cloned())
            .collect()
    }

    /// Every ID, name, and alias, lowercased and stripped, mapped to its ID: the
    /// map `main()` resolves `--summon`, `--banish`, and `--invite` against.
    pub fn aliases(&self) -> Result<BTreeMap<String, String>> {
        let mut aliases: BTreeMap<String, String> = BTreeMap::new();
        for entry in &self.entries {
            for name in [entry.id(), entry.name()]
                .into_iter()
                .chain(entry.aliases())
            {
                let key = alias_key(name);
                if aliases.get(&key).is_some_and(|id| id != entry.id()) {
                    return safety(format!("Ambiguous catalog alias: {name}"));
                }
                aliases.insert(key, entry.id().to_string());
            }
        }
        Ok(aliases)
    }
}

/// The entries a rite selects: those in the requested circles or summoned by
/// name (everything, if nothing was requested), minus the banished. Theme-only
/// rites select nothing.
pub fn select<'a>(
    entries: &'a [Entry],
    theme_only: bool,
    only: &BTreeSet<String>,
    skip: &BTreeSet<String>,
    circle_ids: &BTreeSet<String>,
) -> Vec<&'a Entry> {
    if theme_only {
        return Vec::new();
    }
    let requested: BTreeSet<&String> = only.iter().chain(circle_ids).collect();
    entries
        .iter()
        .filter(|entry| {
            let id = entry.id().to_string();
            (requested.is_empty() || requested.contains(&id)) && !skip.contains(&id)
        })
        .collect()
}

/// "Did you mean" hints for unknown names, best match for each, in sorted order:
/// `micro (not 'mcro'); terminal (not 'termnal')`. Empty when nothing is close.
pub fn suggest(unknown: &BTreeSet<String>, candidates: &BTreeMap<String, String>) -> String {
    unknown
        .iter()
        .filter_map(|name| {
            let best =
                difflib::get_close_matches(name, candidates.keys().map(String::as_str), 1, 0.6);
            best.first()
                .map(|key| format!("{} (not {})", candidates[*key], pyfmt::repr(name)))
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// SHA-256 over the catalog files and the circles file, each as a length-prefixed
/// name and length-prefixed content (8-byte big-endian lengths), as
/// `catalog_digest()` computes it. Plans record it so a changed grimoire refuses
/// an old plan.
pub fn digest() -> String {
    let files: Vec<(&str, &[u8])> = embedded::CATALOG
        .iter()
        .chain([&embedded::PROFILES])
        .map(|file| (file.name, file.bytes))
        .collect();
    digest_of(&files)
}

/// The catalog digest over these named files, in order.
pub fn digest_of(files: &[(&str, &[u8])]) -> String {
    let mut chunks = Vec::new();
    for (name, data) in files {
        chunks.extend_from_slice(&(name.len() as u64).to_be_bytes());
        chunks.extend_from_slice(name.as_bytes());
        chunks.extend_from_slice(&(data.len() as u64).to_be_bytes());
        chunks.extend_from_slice(data);
    }
    files::digest(&chunks)
}

// Python string semantics the rules depend on.

/// Python's `name.lower().strip()`.
fn alias_key(name: &str) -> String {
    pyfmt::strip(&name.to_lowercase()).to_string()
}

/// Python's `str()` of an ID in error messages.
fn py_str(value: Option<&Value>) -> String {
    match value {
        None => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) => "None".to_string(),
        Some(Value::Bool(true)) => "True".to_string(),
        Some(Value::Bool(false)) => "False".to_string(),
        Some(other) => other.to_string(),
    }
}

/// Python truthiness of a JSON value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

fn matches(text: &str, first: impl Fn(char) -> bool, rest: impl Fn(char) -> bool) -> bool {
    let mut characters = text.chars();
    characters.next().is_some_and(&first) && characters.all(rest)
}

/// `[a-z0-9][a-z0-9-]*`: catalog IDs and circle names.
fn is_identifier(text: &str) -> bool {
    let lower = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    matches(text, lower, |c| lower(c) || c == '-')
}

/// `[A-Za-z0-9][A-Za-z0-9.+_-]*`: pinned versions.
fn is_version(text: &str) -> bool {
    matches(
        text,
        |c| c.is_ascii_alphanumeric(),
        |c| c.is_ascii_alphanumeric() || ".+_-".contains(c),
    )
}

/// `[a-zA-Z0-9][a-zA-Z0-9._-]*`: command names.
fn is_command(text: &str) -> bool {
    matches(
        text,
        |c| c.is_ascii_alphanumeric(),
        |c| c.is_ascii_alphanumeric() || "._-".contains(c),
    )
}

/// `[a-z0-9][a-z0-9@+._-]*`: pacman package names in `runtime_libs`.
fn is_formula(text: &str) -> bool {
    let lower = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    matches(text, lower, |c| lower(c) || "@+._-".contains(c))
}

/// `[0-9a-f]{64}`.
fn is_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

fn str_of<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    map.get(key).and_then(Value::as_str)
}

/// `validate_catalog()`: required fields, HTTPS sources, methods, versions,
/// unique IDs and aliases, archive architectures, pinned artifacts, unique
/// commands per architecture, and `runtime_libs`.
fn validate_catalog(entries: &[Map<String, Value>]) -> Result<()> {
    let mut aliases: HashMap<String, String> = HashMap::new();
    let mut commands: HashMap<&str, HashSet<String>> = ARCHITECTURES
        .iter()
        .map(|architecture| (*architecture, HashSet::new()))
        .collect();
    for entry in entries {
        let identifier = py_str(entry.get("id"));
        let invalid = || safety(format!("{identifier}: invalid catalog entry"));
        let missing = REQUIRED.iter().any(|key| !entry.contains_key(*key));
        if missing || !entry.get("third_party").is_some_and(Value::is_boolean) {
            return safety(format!("{identifier}: missing required catalog fields"));
        }
        let Some(source) = str_of(entry, "source") else {
            return invalid();
        };
        if !source.starts_with("https://") {
            return safety(format!("{identifier}: source must use HTTPS"));
        }
        let method = str_of(entry, "method").unwrap_or("");
        if !METHODS.contains(&method) {
            return safety(format!("{identifier}: unsupported method"));
        }
        if VERSIONED.contains(&method) && !str_of(entry, "version").is_some_and(is_version) {
            return safety(format!("{identifier}: exact version required"));
        }
        let mut names = vec![entry.get("id"), entry.get("name")];
        match entry.get("aliases") {
            None => {}
            Some(Value::Array(values)) => names.extend(values.iter().map(Some)),
            Some(_) => return invalid(),
        }
        for name in names {
            let Some(name) = name.and_then(Value::as_str) else {
                return invalid();
            };
            let key = alias_key(name);
            if key.is_empty() || aliases.get(&key).is_some_and(|id| *id != identifier) {
                return safety(format!("{identifier}: duplicate ID or alias: {name}"));
            }
            aliases.insert(key, identifier.clone());
        }
        let empty = Map::new();
        let artifacts = match entry.get("artifacts") {
            None => &empty,
            Some(Value::Object(artifacts)) => artifacts,
            Some(_) => return invalid(),
        };
        if method == "archive" {
            let architectures: BTreeSet<&str> = artifacts.keys().map(String::as_str).collect();
            if architectures != ARCHITECTURES.into_iter().collect() {
                return safety(format!(
                    "{identifier}: archive requires x86_64 and aarch64 artifacts"
                ));
            }
        }
        for (architecture, artifact) in artifacts {
            let Some(seen) = commands.get_mut(architecture.as_str()) else {
                return safety(format!("{identifier}: unsupported artifact architecture"));
            };
            let Some(artifact) = artifact.as_object() else {
                return invalid();
            };
            let url = str_of(artifact, "url").unwrap_or("");
            let sha256 = str_of(artifact, "sha256").unwrap_or("");
            if !url.starts_with("https://") || !is_sha256(sha256) {
                return safety(format!("{identifier}: invalid pinned artifact"));
            }
            // An artifact's own commands replace the entry's for that architecture.
            let declared = match artifact.get("commands").or(entry.get("commands")) {
                None => &empty,
                Some(Value::Object(declared)) => declared,
                Some(_) => return invalid(),
            };
            for (command, member) in declared {
                if !seen.insert(command.clone()) {
                    return safety(format!("{identifier}: duplicate command: {command}"));
                }
                let Some(member) = member.as_str() else {
                    return invalid();
                };
                relative_path(member)?;
            }
        }
        match entry.get("runtime_libs") {
            None => {}
            Some(Value::Array(formulas)) => {
                for formula in formulas {
                    let Some(formula) = formula.as_str() else {
                        return invalid();
                    };
                    if !["archive", "pacman"].contains(&method) || !is_formula(formula) {
                        return safety(format!("{identifier}: invalid runtime_libs entry"));
                    }
                }
            }
            Some(_) => return invalid(),
        }
    }
    Ok(())
}

/// `profiles()`: a non-empty object of circle names to unique, non-empty lists
/// of canonical IDs.
fn parse_profiles(entries: &[Map<String, Value>], bytes: &[u8]) -> Result<Vec<Circle>> {
    let values: Value = serde_json::from_slice(bytes)
        .map_err(|error| Error::Safety(format!("Cannot read profiles: {error}")))?;
    let map = match values {
        Value::Object(map) if !map.is_empty() => map,
        _ => return safety("Profiles must be a non-empty object".to_string()),
    };
    let identifiers: HashSet<&str> = entries.iter().filter_map(|e| str_of(e, "id")).collect();
    let mut aliases: HashSet<String> = HashSet::new();
    for entry in entries {
        let names = ["id", "name"]
            .iter()
            .filter_map(|key| str_of(entry, key))
            .chain(
                entry
                    .get("aliases")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str),
            );
        aliases.extend(names.map(alias_key));
    }
    let mut circles = Vec::new();
    for (name, members) in map {
        if !is_identifier(&name) {
            return safety(format!("Invalid profile name: {}", pyfmt::repr(&name)));
        }
        let members: Option<Vec<String>> = members.as_array().and_then(|values| {
            values
                .iter()
                .map(|value| value.as_str().map(str::to_string))
                .collect()
        });
        let unique =
            |members: &Vec<String>| members.iter().collect::<HashSet<_>>().len() == members.len();
        let members = match members {
            Some(members) if !members.is_empty() && unique(&members) => members,
            _ => {
                return safety(format!(
                    "{name}: profile members must be a unique non-empty list"
                ));
            }
        };
        for id in &members {
            if !identifiers.contains(id.as_str()) {
                if aliases.contains(&alias_key(id)) {
                    return safety(format!(
                        "{name}: profile members must use canonical IDs: {id}"
                    ));
                }
                return safety(format!("{name}: unknown profile member: {id}"));
            }
        }
        circles.push(Circle { name, members });
    }
    Ok(circles)
}

/// The per-entry rules `catalog()` applies after validation and circles.
fn check_entry(entry: &Map<String, Value>, seen: &mut HashSet<String>) -> Result<()> {
    let identifier = py_str(entry.get("id"));
    let invalid = || safety(format!("{identifier}: invalid catalog entry"));
    if !is_identifier(&identifier) || !seen.insert(identifier.clone()) {
        return safety(format!("Duplicate or invalid catalog ID: {identifier}"));
    }
    let method = str_of(entry, "method").unwrap_or("");
    let source = str_of(entry, "source").unwrap_or("");
    if !METHODS.contains(&method) || !source.starts_with("https://") {
        return safety(format!("Invalid catalog source or method: {identifier}"));
    }
    let Some(package) = str_of(entry, "package") else {
        return invalid();
    };
    if package.is_empty() || package.starts_with('-') || package.chars().any(pyfmt::isspace) {
        return safety(format!("Invalid package: {identifier}"));
    }
    if VERSIONED.contains(&method) && !str_of(entry, "version").is_some_and(is_version) {
        return safety(format!("An exact version is required: {identifier}"));
    }
    if method == "pnpm" && !str_of(entry, "command").is_some_and(is_command) {
        return safety(format!(
            "pnpm entries need the executable they install: {identifier}"
        ));
    }
    if method == "archive" || entry.contains_key("artifacts") {
        let Some(artifacts) = entry.get("artifacts").and_then(Value::as_object) else {
            return invalid();
        };
        let mut command_sets = vec![entry.get("commands")];
        for artifact in artifacts.values() {
            let Some(artifact) = artifact.as_object() else {
                return invalid();
            };
            let url = str_of(artifact, "url").unwrap_or("");
            if !url.starts_with("https://") || !str_of(artifact, "sha256").is_some_and(is_sha256) {
                return safety(format!("Invalid pinned artifact: {identifier}"));
            }
            let format = artifact.get("format");
            let format_name = match format {
                None => "tar",
                Some(value) => value.as_str().unwrap_or(""),
            };
            if !["tar", "deb", "raw"].contains(&format_name) {
                return safety(format!("Unsupported artifact format: {identifier}"));
            }
            if format_name == "raw" {
                let Some(filename) = str_of(artifact, "filename") else {
                    return invalid();
                };
                relative_path(filename)?;
            }
            command_sets.push(artifact.get("commands"));
        }
        for commands in command_sets.into_iter().flatten() {
            let Some(commands) = commands.as_object() else {
                return invalid();
            };
            for (command, member) in commands {
                if !is_command(command) {
                    return safety(format!("Invalid command: {command}"));
                }
                let Some(member) = member.as_str() else {
                    return invalid();
                };
                relative_path(member)?;
            }
        }
    }
    let copies = entry.get("copies");
    if let Some(copies) = copies.filter(|copies| truthy(copies)) {
        let all_text = copies
            .as_object()
            .is_some_and(|map| map.values().all(Value::is_string));
        if method != "archive" || !all_text {
            return safety(format!("Invalid copies: {identifier}"));
        }
    }
    match copies {
        None => {}
        Some(Value::Object(copies)) => {
            for (name, source) in copies {
                let source = source.as_str().unwrap_or("");
                if name == source {
                    return safety(format!("Invalid copies: {identifier}"));
                }
                relative_path(name)?;
                relative_path(source)?;
            }
        }
        Some(_) => return invalid(),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alias_keys_lowercase_and_strip_like_python() {
        assert_eq!(alias_key("  Micro\u{1c}"), "micro");
    }

    #[test]
    fn patterns_follow_the_python_regexes() {
        assert!(is_identifier("aws-cli") && !is_identifier("-aws") && !is_identifier("Aws"));
        assert!(is_version("1.0.0+b_2-rc") && !is_version(".1") && !is_version(""));
        assert!(is_command("assumego") && !is_command("bad name"));
        assert!(is_formula("ggml-vulkan") && !is_formula("Not Valid!"));
        assert!(is_sha256(&"a".repeat(64)) && !is_sha256(&"A".repeat(64)));
    }
}
