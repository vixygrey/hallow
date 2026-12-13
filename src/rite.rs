//! The rite's top-level flow: `main()` in `setup.py`, ported one command at a
//! time. `--validate-catalog`, `--grimoire` (#115), `--completion` (#116), the
//! scrying and its plans (#120, #121), `--vigil` (#122), `--divine` (#123),
//! `--scry` (#124), `--bind` (#127 to #132), `--bind-plan` (#133), and the
//! plain guided rite (#135) are complete.

use crate::bind::Binding;
use crate::catalog::{self, Catalog};
use crate::cli::{self, Args, Format, Intent};
use crate::completion;
use crate::console::Console;
use crate::diff;
use crate::env::Env;
use crate::fetch::Fetcher;
use crate::files::{self, Files};
use crate::managers::Detector;
use crate::plan::Planner;
use crate::plan::document::{self, Preflight};
use crate::prompts;
use crate::pyfmt::{self, Style};
use crate::report;
use crate::runner::Runner;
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
    /// Ctrl-C stopped a binding: exit 130 with the interrupt message.
    Interrupted,
}

/// Why `--bind` stops anywhere but on Ryoku, as a non-root user.
pub const BIND_HOST: &str = "The rite binds only on Ryoku (CachyOS edition), as a non-root user. Scrying (preview) works on any host.";

fn error(message: impl std::fmt::Display) -> Failure {
    Failure::Error(message.to_string())
}

/// Run the rite for parsed arguments on the machine `env`, running commands
/// through `runner`, downloading through `fetcher`, and writing reports to
/// the console. Returns the exit code
/// on success.
pub fn run(
    args: &Args,
    env: &Env,
    runner: &mut dyn Runner,
    fetcher: &mut dyn Fetcher,
    console: &mut dyn Console,
) -> Result<u8, Failure> {
    let terminal = console.is_terminal();
    let color = console.stdout_is_terminal() && env.var("NO_COLOR").is_none_or(str::is_empty);
    args.check(terminal).map_err(Failure::Usage)?;
    if args.validate_catalog {
        let catalog = Catalog::load().map_err(error)?;
        writeln!(
            console.out(),
            "The grimoire is sound: {} entries",
            catalog.entries().len()
        )
        .map_err(error)?;
        return Ok(0);
    }
    // A reviewed plan supplies the intent; its saved actions are never run.
    // The binding plans again from that intent, under the lock.
    let approved = match &args.apply_plan {
        Some(path) => Some(document::load(path, &env.cwd).map_err(error)?),
        None => None,
    };
    let restored;
    let args = match &approved {
        Some(plan) => {
            restored = args.restored(&plan.intent);
            &restored
        }
        None => args,
    };
    args.check_selection().map_err(Failure::Usage)?;
    let catalog = Catalog::load().map_err(error)?;
    if let Some(shell) = args.completion {
        let flags = completion::flags(&cli::command());
        let script = completion::script(shell, &flags, &catalog);
        writeln!(console.out(), "{script}").map_err(error)?;
        return Ok(0);
    }
    // The guided rite asks for the circles and the sigils first, unless the
    // command line already says.
    let interactive = args.interactive(terminal);
    let answered;
    let args = if interactive {
        let mut guided = args.clone();
        if guided.profile.is_empty() && guided.only.is_empty() {
            guided.profile = prompts::ask_profiles(console, catalog.circles()).map_err(error)?;
        }
        if !(guided.apps_only || guided.theme_only) {
            guided.apps_only = !prompts::ask_deploy_files(console).map_err(error)?;
        }
        answered = guided;
        &answered
    } else {
        args
    };
    let profiles = resolve_circles(&catalog, &args.profile)?;
    let aliases = catalog.aliases().map_err(error)?;
    let only = resolve_names(&aliases, "only", &args.only)?;
    let skip = resolve_names(&aliases, "skip", &args.skip)?;
    let trust = resolve_names(&aliases, "trust", &args.trust)?;
    let mut intent = Intent::new(args, profiles, only, skip, trust).map_err(error)?;
    let circle_ids = catalog.circle_members(&intent.profiles.iter().cloned().collect::<Vec<_>>());
    let selected = catalog::select(
        catalog.entries(),
        intent.theme_only,
        &intent.only,
        &intent.skip,
        &circle_ids,
    );
    // Then each stranger the selection would let in, one at a time.
    if interactive && !intent.theme_only {
        for entry in &selected {
            if entry.third_party()
                && !intent.trust.contains(entry.id())
                && prompts::ask_trust(console, entry).map_err(error)?
            {
                intent.trust.insert(entry.id().to_string());
            }
        }
    }
    let intent = intent;
    let (out, err) = console.streams();
    if args.list {
        let json = args.format == Some(Format::Json);
        grimoire(&catalog, &selected, json, out).map_err(error)?;
        return Ok(0);
    }
    let files = Files::new(&env.home, &intent.replace).map_err(error)?;
    if !args.diff.is_empty() {
        let text = diff::scry(&args.diff, &files, env, intent.apps_only).map_err(error)?;
        out.write_all(text.as_bytes()).map_err(error)?;
        return Ok(0);
    }
    let vars = env.command_vars(files.home());
    let binding = Binding {
        env,
        files: &files,
        vars: &vars,
        intent: &intent,
        selected: selected.clone(),
        quiet: args.quiet,
        color,
    };
    let mut detector = Detector::new(&files, &vars, runner, env.architecture());
    let json = args.format == Some(Format::Json);
    if args.doctor {
        let document =
            report::doctor_document(&mut detector, env, &mut report::disk_usage).map_err(error)?;
        report::print_report(&document, json, color, out).map_err(error)?;
        return Ok(0);
    }
    if args.status {
        let document = report::status_document(&mut detector, &intent, &selected).map_err(error)?;
        report::print_report(&document, json, color, out).map_err(error)?;
        return Ok(0);
    }
    if let Some(plan) = &approved
        && plan.catalog_digest != catalog::digest()
    {
        return Err(error("Plan catalog digest does not match this checkout"));
    }
    if args.apply && (env.euid == 0 || !env.ryoku_cachyos().map_err(error)?) {
        return Err(error(BIND_HOST));
    }
    if let Some(plan) = &approved {
        let mut ids: Vec<&str> = selected.iter().map(|entry| entry.id()).collect();
        ids.sort_unstable();
        if plan.selected_ids != ids {
            return Err(error(
                "Plan selection intent does not match the current catalog",
            ));
        }
        // Binding a plan skips the preview; the binding prints its scrying.
        drop(detector);
        return bound(binding.bind(runner, fetcher, out, err));
    }
    let mut planner = Planner::new(
        detector,
        env,
        &intent,
        selected.clone(),
        args.quiet,
        args.apply,
        color,
    );
    if args.format == Some(Format::Json) {
        // The scrying is planned silently; the document is the output.
        planner.plan(&mut std::io::sink()).map_err(error)?;
        let preflight = Preflight {
            architecture: env.architecture().to_string(),
            is_ryoku_cachyos: env.ryoku_cachyos().map_err(error)?,
            platform: env.platform.clone(),
        };
        let data = document::bytes(&planner.document(&catalog::digest(), &preflight));
        if let Some(path) = &args.plan_out {
            document::write(path, &env.cwd, &data).map_err(error)?;
        }
        out.write_all(&data).map_err(error)?;
    } else {
        planner.plan(out).map_err(error)?;
    }
    if !planner.blocks.is_empty() {
        return Ok(2);
    }
    let mut apply = args.apply;
    if interactive && prompts::ask_apply(console, planner.steps.len()).map_err(error)? {
        if env.euid == 0 || !env.ryoku_cachyos().map_err(error)? {
            return Err(error(BIND_HOST));
        }
        apply = true;
    }
    if apply {
        drop(planner);
        let (out, err) = console.streams();
        return bound(binding.bind(runner, fetcher, out, err));
    }
    Ok(if planner.preserved.is_empty() { 0 } else { 3 })
}

/// A binding's exit code: 3 when old wards stand, 130 for Ctrl-C.
fn bound(result: files::Result<Vec<String>>) -> Result<u8, Failure> {
    match result {
        Ok(preserved) => Ok(if preserved.is_empty() { 0 } else { 3 }),
        Err(files::Error::Interrupted) => Err(Failure::Interrupted),
        Err(stop) => Err(error(stop)),
    }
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
    use crate::env::Vars;
    use crate::fetch::FixtureFetcher;
    use crate::runner::RecordingRunner;
    use serde_json::json;
    use std::ffi::OsString;

    /// A machine with an empty home and nothing on `PATH`.
    fn machine(home: &std::path::Path, vars: &[(&str, &str)]) -> Env {
        let mut all: Vars = [(OsString::from("PATH"), OsString::new())]
            .into_iter()
            .collect();
        all.extend(
            vars.iter()
                .map(|(name, value)| ((*name).into(), (*value).into())),
        );
        Env {
            home: home.to_path_buf(),
            cwd: home.to_path_buf(),
            vars: all,
            euid: 1000,
            os_release: Ok(String::new()),
            ryoku_installed: false,
            platform: "linux".to_string(),
            machine: "x86_64".to_string(),
        }
    }

    fn run_in(
        console: &mut MemoryConsole,
        list: &[&str],
        vars: &[(&str, &str)],
    ) -> Result<u8, Failure> {
        let home = tempfile::tempdir().unwrap();
        let args = cli::parse(std::iter::once("hallow").chain(list.iter().copied())).unwrap();
        let mut runner = RecordingRunner::new();
        let result = run(
            &args,
            &machine(home.path(), vars),
            &mut runner,
            &mut FixtureFetcher::new(),
            console,
        );
        assert!(runner.calls.is_empty(), "nothing on PATH runs");
        assert_eq!(
            std::fs::read_dir(home.path()).unwrap().count(),
            0,
            "{list:?} wrote"
        );
        result
    }

    fn run_with(list: &[&str]) -> (Result<u8, Failure>, String) {
        let mut console = MemoryConsole::new();
        let result = run_in(&mut console, list, &[]);
        (result, console.out_text())
    }

    #[test]
    fn the_fixed_theme_is_scried_and_blocked_without_the_ryoku_shell() {
        let (result, out) = run_with(&["--theme-only", "--fixed-theme"]);
        assert_eq!(result, Ok(2));
        assert!(
            out.contains("\nBLOCKED --fixed-theme requires the Ryoku shell\n"),
            "{out}"
        );
    }

    #[test]
    fn binding_needs_ryoku_and_a_non_root_user() {
        let (result, out) = run_with(&["--bind", "--theme-only"]);
        assert_eq!(result, Err(error(BIND_HOST)));
        assert!(out.is_empty());
        let home = tempfile::tempdir().unwrap();
        let mut ryoku = machine(home.path(), &[]);
        ryoku.os_release = Ok("ID=cachyos\n".to_string());
        ryoku.ryoku_installed = true;
        ryoku.euid = 0;
        let args = cli::parse(["hallow", "--bind", "--theme-only"]).unwrap();
        let mut console = MemoryConsole::new();
        let result = run(
            &args,
            &ryoku,
            &mut RecordingRunner::new(),
            &mut FixtureFetcher::new(),
            &mut console,
        );
        assert_eq!(result, Err(error(BIND_HOST)), "not as root");
        ryoku.euid = 1000;
        let result = run(
            &args,
            &ryoku,
            &mut RecordingRunner::new(),
            &mut FixtureFetcher::new(),
            &mut console,
        );
        assert_eq!(result, Ok(0), "the sigils are drawn");
        let out = console.out_text();
        assert_eq!(
            out.matches("The scrying shows ").count(),
            2,
            "a binding plans again under the lock: {out}"
        );
        assert!(out.ends_with("The rite is sealed. 🕯️\n"), "{out}");
        assert!(home.path().join(".zshrc").is_file());
        assert!(!out.contains("Nothing is bound yet."), "{out}");
        assert!(home.path().join(crate::bind::LOCK).is_file());
    }

    #[test]
    fn a_preview_scrys_without_binding() {
        let (result, out) = run_with(&["--theme-only"]);
        assert_eq!(result, Ok(0));
        assert!(out.starts_with("CREATE .config/bat/config\n"), "{out}");
        assert!(out.contains("CREATE .config/hallow/starship.toml\n"));
        assert!(out.ends_with(" 0 blockers, 0 preserved conflicts. Nothing is bound yet.\n"));
        let (result, out) = run_with(&["--apps-only", "--only", "omp"]);
        assert_eq!(result, Ok(2), "a stranger not invited blocks");
        assert!(out.contains("BLOCKED omp: review "), "{out}");
    }

    /// A Ryoku machine with an empty home that is also the working directory.
    fn ryoku(home: &std::path::Path) -> Env {
        let mut env = machine(home, &[]);
        env.os_release = Ok("ID=cachyos\n".to_string());
        env.ryoku_installed = true;
        env
    }

    fn run_on(env: &Env, list: &[&str]) -> (Result<u8, Failure>, String, RecordingRunner) {
        let args = cli::parse(std::iter::once("hallow").chain(list.iter().copied())).unwrap();
        let mut console = MemoryConsole::new();
        let mut runner = RecordingRunner::new();
        let result = run(
            &args,
            env,
            &mut runner,
            &mut FixtureFetcher::new(),
            &mut console,
        );
        (result, console.out_text(), runner)
    }

    /// Inscribe a theme-only plan in `home`, then edit it with `change`.
    fn inscribe(env: &Env, change: impl FnOnce(&mut Value)) {
        // Inscribing never overwrites a plan.
        let _ = std::fs::remove_file(env.home.join("plan.json"));
        let (result, _, _) = run_on(
            env,
            &[
                "--theme-only",
                "--format",
                "json",
                "--inscribe",
                "plan.json",
            ],
        );
        assert_eq!(result, Ok(0));
        let path = env.home.join("plan.json");
        let mut plan: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        change(&mut plan);
        std::fs::write(&path, document::bytes(&plan)).unwrap();
    }

    #[test]
    fn a_reviewed_plan_binds_from_its_intent_alone() {
        let home = tempfile::tempdir().unwrap();
        let env = ryoku(home.path());
        // A saved action is never run as written: only the intent counts.
        inscribe(&env, |plan| {
            plan["actions"] = json!([{"kind": "dependency", "value": "evil"}]);
        });
        let (result, out, runner) = run_on(&env, &["--bind-plan", "plan.json"]);
        assert_eq!(result, Ok(0), "{out}");
        assert_eq!(out.matches("The scrying shows ").count(), 1, "{out}");
        assert!(out.ends_with("The rite is sealed. 🕯️\n"), "{out}");
        assert!(runner.calls.is_empty(), "{:?}", runner.commands());
        assert!(home.path().join(".zshrc").is_file());
    }

    #[test]
    fn a_plan_for_another_catalog_or_selection_is_refused() {
        let home = tempfile::tempdir().unwrap();
        let env = ryoku(home.path());
        inscribe(&env, |plan| plan["catalog_digest"] = json!("0".repeat(64)));
        let (result, out, _) = run_on(&env, &["--bind-plan", "plan.json"]);
        assert_eq!(
            result,
            Err(error("Plan catalog digest does not match this checkout"))
        );
        inscribe(&env, |plan| plan["selected_ids"] = json!(["omp"]));
        let (result, _, _) = run_on(&env, &["--bind-plan", "plan.json"]);
        assert_eq!(
            result,
            Err(error(
                "Plan selection intent does not match the current catalog"
            ))
        );
        assert!(out.is_empty());
        assert!(!home.path().join(".zshrc").exists());
    }

    #[test]
    fn a_plan_binds_only_on_ryoku_and_takes_no_extra_selection() {
        let home = tempfile::tempdir().unwrap();
        let mut env = ryoku(home.path());
        inscribe(&env, |_| {});
        let args = cli::parse(["hallow", "--bind-plan", "plan.json", "--only", "micro"]);
        let refused = args.map(|args| args.check(false)).unwrap().unwrap_err();
        assert_eq!(
            refused,
            "--apply-plan cannot be combined with other plan options"
        );
        env.ryoku_installed = false;
        let (result, _, _) = run_on(&env, &["--bind-plan", "plan.json"]);
        assert_eq!(result, Err(error(BIND_HOST)));
        assert!(!home.path().join(".zshrc").exists());
    }

    /// The guided rite on a terminal, answering with `answers`, in `env`.
    fn guided(env: &Env, list: &[&str], answers: &[&str]) -> (Result<u8, Failure>, String) {
        let args = cli::parse(std::iter::once("hallow").chain(list.iter().copied())).unwrap();
        let mut console = MemoryConsole::answering(answers);
        let result = run(
            &args,
            env,
            &mut RecordingRunner::new(),
            &mut FixtureFetcher::new(),
            &mut console,
        );
        (result, console.out_text())
    }

    fn untouched(home: &std::path::Path) -> bool {
        std::fs::read_dir(home).unwrap().count() == 0
    }

    #[test]
    fn a_bare_run_on_a_terminal_guides_and_declining_changes_nothing() {
        let home = tempfile::tempdir().unwrap();
        // Uncolored, so the labels can be checked as words.
        let env = machine(home.path(), &[("NO_COLOR", "1")]);
        let no = ["n"; 40];
        let answers: Vec<&str> = ["", ""].into_iter().chain(no).collect();
        let (result, out) = guided(&env, &[], &answers);
        assert!(matches!(result, Ok(0 | 2)), "{result:?}");
        assert!(
            out.contains("The circles of Hallow (available profiles):\n"),
            "{out}"
        );
        assert!(out.contains("[terminal]: Draw the sigils too? "), "{out}");
        assert!(
            out.contains("CREATE .zshrc"),
            "the sigils are scried: {out}"
        );
        assert!(untouched(home.path()));
        let answers: Vec<&str> = ["", "n"].into_iter().chain(no).collect();
        let (result, out) = guided(&env, &[], &answers);
        assert!(matches!(result, Ok(0 | 2)), "{result:?}");
        assert!(!out.contains("CREATE .config"), "apps only: {out}");
        assert!(untouched(home.path()));
    }

    #[test]
    fn an_uninvited_stranger_blocks_and_nothing_is_bound() {
        let home = tempfile::tempdir().unwrap();
        let env = ryoku(home.path());
        let answers = ["y"].into_iter().chain(["n"; 40]).collect::<Vec<_>>();
        let (result, out) = guided(&env, &["--interactive", "--profile", "terminal"], &answers);
        assert_eq!(result, Ok(2));
        assert!(
            out.contains("\nA stranger waits at the threshold: third-party source for "),
            "{out}"
        );
        assert!(out.contains("Invite it in for this rite? [y/N] "), "{out}");
        assert!(
            !out.contains("Bind the rite now?"),
            "blocked rites aren't offered: {out}"
        );
        assert!(untouched(home.path()));
    }

    #[test]
    fn explicit_circles_skip_the_circle_prompt() {
        let home = tempfile::tempdir().unwrap();
        let env = machine(home.path(), &[]);
        let (result, out) = guided(&env, &["--interactive", "--profile", "ai"], &["n"; 10]);
        assert!(matches!(result, Ok(0 | 2)), "{result:?}");
        assert!(!out.contains("The circles of Hallow"), "{out}");
    }

    #[test]
    fn without_a_terminal_a_bare_run_stays_a_scrying_and_plain_is_refused() {
        let home = tempfile::tempdir().unwrap();
        let env = machine(home.path(), &[]);
        let mut console = MemoryConsole::new();
        console.input.push_back(String::new());
        let args = cli::parse(["hallow"]).unwrap();
        let result = run(
            &args,
            &env,
            &mut RecordingRunner::new(),
            &mut FixtureFetcher::new(),
            &mut console,
        );
        assert_eq!(result, Ok(2));
        assert!(!console.out_text().contains("The circles of Hallow"));
        assert_eq!(console.input.len(), 1, "nothing was asked");
        let (result, _) = run_with(&["--plain"]);
        assert_eq!(
            result,
            Err(Failure::Usage(
                "--interactive requires a terminal".to_string()
            ))
        );
    }

    #[test]
    fn accepting_the_binding_binds_on_ryoku_only() {
        let home = tempfile::tempdir().unwrap();
        let mut env = ryoku(home.path());
        env.vars.insert("NO_COLOR".into(), "1".into());
        // The circles are asked even for the theme alone, as Python does.
        let (result, out) = guided(&env, &["--plain", "--theme-only"], &["", "y"]);
        assert_eq!(result, Ok(0), "{out}");
        assert!(
            out.contains("Nothing is bound yet.\nBind the rite now? ("),
            "{out}"
        );
        assert_eq!(out.matches("The scrying shows ").count(), 2, "{out}");
        assert!(out.ends_with("The rite is sealed. 🕯️\n"), "{out}");
        assert!(home.path().join(".zshrc").is_file());
        let elsewhere = tempfile::tempdir().unwrap();
        let env = machine(elsewhere.path(), &[]);
        let (result, _) = guided(&env, &["--plain", "--theme-only"], &["", "yes"]);
        assert_eq!(result, Err(error(BIND_HOST)));
        assert!(untouched(elsewhere.path()));
    }

    #[test]
    fn running_out_of_answers_leaves_the_rite_unfinished() {
        let home = tempfile::tempdir().unwrap();
        let env = machine(home.path(), &[]);
        let (result, _) = guided(&env, &["--plain"], &[""]);
        assert_eq!(result, Err(error(prompts::UNFINISHED)));
        assert!(untouched(home.path()));
    }

    #[test]
    fn labels_are_colored_on_a_terminal_unless_no_color() {
        let mut console = MemoryConsole::terminal();
        console.stdin_terminal = false;
        run_in(&mut console, &["--theme-only"], &[]).unwrap();
        assert!(console.out_text().starts_with("\x1b[32mCREATE\x1b[0m "));
        for no_color in [("NO_COLOR", "1"), ("NO_COLOR", "")] {
            let mut console = MemoryConsole::terminal();
            console.stdin_terminal = false;
            run_in(&mut console, &["--theme-only"], &[no_color]).unwrap();
            let colored = console.out_text().starts_with("\x1b[");
            assert_eq!(colored, no_color.1.is_empty(), "{no_color:?}");
        }
    }
}
