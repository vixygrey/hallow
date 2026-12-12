//! The rite's top-level flow: `main()` in `setup.py`, ported one command at a
//! time. `--validate-catalog`, `--grimoire` (#115), and `--completion` (#116)
//! are complete; every other command is refused until its port lands.

use crate::catalog::{self, Catalog};
use crate::cli::{self, Args, Format, Intent};
use crate::completion;
use crate::console::Console;
use crate::pyfmt::{self, Style};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

/// Why a rite stopped without finishing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// A usage error (Python's `parser.error`): exit 2 with usage.
    Usage(String),
    /// Any other refusal (Python's top-level `ERROR:`): exit 2.
    Error(String),
}

const NOT_READY: &str = "the Rust rite is not ready yet; run ./setup.sh";

fn error(message: impl std::fmt::Display) -> Failure {
    Failure::Error(message.to_string())
}

fn not_ready() -> Failure {
    error(NOT_READY)
}

/// Run the rite for parsed arguments, writing reports to the console. Returns
/// the exit code on success.
pub fn run(args: &Args, console: &mut dyn Console) -> Result<u8, Failure> {
    let terminal = console.is_terminal();
    let out = console.out();
    args.check(terminal).map_err(Failure::Usage)?;
    if args.validate_catalog {
        let catalog = Catalog::load().map_err(error)?;
        writeln!(
            out,
            "The grimoire is sound: {} entries",
            catalog.entries().len()
        )
        .map_err(error)?;
        return Ok(0);
    }
    if args.apply_plan.is_some() {
        return Err(not_ready());
    }
    args.check_selection().map_err(Failure::Usage)?;
    let catalog = Catalog::load().map_err(error)?;
    if let Some(shell) = args.completion {
        let flags = completion::flags(&cli::command());
        writeln!(out, "{}", completion::script(shell, &flags, &catalog)).map_err(error)?;
        return Ok(0);
    }
    if args.interactive(terminal) {
        return Err(not_ready());
    }
    let profiles = resolve_circles(&catalog, &args.profile)?;
    let aliases = catalog.aliases().map_err(error)?;
    let only = resolve_names(&aliases, "only", &args.only)?;
    let skip = resolve_names(&aliases, "skip", &args.skip)?;
    let trust = resolve_names(&aliases, "trust", &args.trust)?;
    let intent = Intent::new(args, profiles, only, skip, trust).map_err(error)?;
    let circle_ids = catalog.circle_members(&intent.profiles.iter().cloned().collect::<Vec<_>>());
    let selected = catalog::select(
        catalog.entries(),
        intent.theme_only,
        &intent.only,
        &intent.skip,
        &circle_ids,
    );
    if args.list {
        let json = args.format == Some(Format::Json);
        grimoire(&catalog, &selected, json, out).map_err(error)?;
        return Ok(0);
    }
    Err(not_ready())
}

/// `Unknown --<flag> entries: a, b; use --list`, with "did you mean" hints.
fn unknown(
    flag: &str,
    unknown: &BTreeSet<String>,
    candidates: &BTreeMap<String, String>,
) -> Failure {
    let names: Vec<&str> = unknown.iter().map(String::as_str).collect();
    let hint = catalog::suggest(unknown, candidates);
    let mut message = format!("Unknown --{flag} entries: {}; use --list", names.join(", "));
    if !hint.is_empty() {
        message.push_str(&format!("; did you mean {hint}?"));
    }
    Failure::Usage(message)
}

/// Circle names, lowercased, all of which must exist.
fn resolve_circles(catalog: &Catalog, values: &[String]) -> Result<BTreeSet<String>, Failure> {
    let names: BTreeSet<String> = cli::tokens(values)
        .iter()
        .map(|name| name.to_lowercase())
        .collect();
    let known: BTreeMap<String, String> = catalog
        .circles()
        .iter()
        .map(|circle| (circle.name.clone(), circle.name.clone()))
        .collect();
    let missing: BTreeSet<String> = names
        .iter()
        .filter(|name| !known.contains_key(*name))
        .cloned()
        .collect();
    if !missing.is_empty() {
        return Err(unknown("profile", &missing, &known));
    }
    Ok(names)
}

/// IDs, names, or aliases, lowercased and resolved to canonical IDs.
fn resolve_names(
    aliases: &BTreeMap<String, String>,
    flag: &str,
    values: &[String],
) -> Result<BTreeSet<String>, Failure> {
    let raw: BTreeSet<String> = cli::tokens(values)
        .iter()
        .map(|name| name.to_lowercase())
        .collect();
    let missing: BTreeSet<String> = raw
        .iter()
        .filter(|name| !aliases.contains_key(*name))
        .cloned()
        .collect();
    if !missing.is_empty() {
        return Err(unknown(flag, &missing, aliases));
    }
    Ok(raw.iter().map(|name| aliases[name].clone()).collect())
}

/// `--grimoire`: each selected entry with its method, circles, package, notes,
/// and source; or, as JSON, every entry field plus its circles.
fn grimoire(
    catalog: &Catalog,
    selected: &[&catalog::Entry],
    json: bool,
    out: &mut dyn Write,
) -> std::io::Result<()> {
    let memberships = catalog.memberships();
    if json {
        let entries: Vec<Value> = selected
            .iter()
            .map(|entry| {
                let mut fields = entry.raw().clone();
                let circles = memberships.get(entry.id()).cloned().unwrap_or_default();
                fields.insert("profiles".to_string(), json!(circles));
                Value::Object(fields)
            })
            .collect();
        let document = json!({ "entries": entries, "kind": "catalog" });
        let text =
            pyfmt::to_json(&document, Style::Indent2).expect("catalog entries contain no floats");
        return writeln!(out, "{text}");
    }
    for entry in selected {
        let circles = memberships
            .get(entry.id())
            .map(|names| format!("; profiles {}", names.join(",")))
            .unwrap_or_default();
        writeln!(
            out,
            "{} [{}{circles}] {}\n  {}\n  {}",
            entry.id(),
            entry.method(),
            entry.package(),
            entry.notes(),
            entry.source()
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console::MemoryConsole;

    fn run_with(list: &[&str]) -> (Result<u8, Failure>, String) {
        let args = cli::parse(std::iter::once("hallow").chain(list.iter().copied())).unwrap();
        let mut console = MemoryConsole::new();
        let result = run(&args, &mut console);
        (result, console.out_text())
    }

    #[test]
    fn unported_commands_are_refused_without_output() {
        for list in [
            &["--vigil"][..],
            &["--divine"][..],
            &["--bind-plan", "plan.json"][..],
            &["--theme-only"][..],
        ] {
            let (result, out) = run_with(list);
            assert_eq!(result, Err(not_ready()), "{list:?}");
            assert!(out.is_empty());
        }
    }
}
