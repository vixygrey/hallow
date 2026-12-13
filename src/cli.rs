//! The command line: every flag and its themed alias, the combination rules
//! `main()` enforces, and the rite's intent (#114).
//!
//! Themed flags are exact synonyms of the plain ones (`--bind` is `--apply`),
//! never separate code paths. Two deliberate changes from argparse: prefix
//! abbreviations such as `--prof` are refused, and usage errors use clap's
//! wording. Hallow's own combination messages keep Python's text.

use crate::files::{self, relative_path};
use crate::pyfmt;
use clap::{Arg, ArgAction, ArgMatches, Command};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::ffi::OsString;

const ABOUT: &str = "Hallow: a preview-first rite that consecrates a Ryoku (CachyOS) workstation.\n\nNothing enters uninvited.";

/// Shown until `setup.sh` switches to this binary (#137).
const IN_PROGRESS: &str =
    "The Rust port is in progress: run ./setup.sh, which still uses the Python version.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Bash,
    Zsh,
}

/// The parsed command line, before names are resolved against the grimoire.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Args {
    /// No arguments at all: the guided rite on a terminal.
    pub bare: bool,
    pub apply: bool,
    pub interactive: bool,
    /// `--plain`: the line-based guided rite, even where a full-screen one
    /// could run (Phase 6).
    pub plain: bool,
    pub apply_plan: Option<String>,
    pub format: Option<Format>,
    pub quiet: bool,
    pub diff: Vec<String>,
    pub plan_out: Option<String>,
    pub list: bool,
    pub validate_catalog: bool,
    pub status: bool,
    pub doctor: bool,
    pub profile: Vec<String>,
    pub only: Vec<String>,
    pub skip: Vec<String>,
    pub trust: Vec<String>,
    pub apps_only: bool,
    pub theme_only: bool,
    pub replace: Vec<String>,
    pub fixed_theme: bool,
    pub completion: Option<Shell>,
}

fn switch(name: &'static str, alias: Option<&'static str>, help: &'static str) -> Arg {
    let arg = Arg::new(name)
        .long(name)
        .action(ArgAction::SetTrue)
        .help(help);
    match alias {
        Some(alias) => arg.visible_alias(alias),
        None => arg,
    }
}

fn value(
    name: &'static str,
    alias: &'static str,
    metavar: &'static str,
    help: &'static str,
) -> Arg {
    Arg::new(name)
        .long(name)
        .visible_alias(alias)
        .value_name(metavar)
        .action(ArgAction::Set)
        .help(help)
}

/// A flag that may repeat and collects every value (argparse's `append`).
fn values(
    name: &'static str,
    alias: Option<&'static str>,
    metavar: &'static str,
    help: &'static str,
) -> Arg {
    let arg = Arg::new(name)
        .long(name)
        .value_name(metavar)
        .action(ArgAction::Append)
        .help(help);
    match alias {
        Some(alias) => arg.visible_alias(alias),
        None => arg,
    }
}

/// The clap command: every flag, with its themed alias where it has one.
pub fn command() -> Command {
    Command::new("hallow")
        .about(ABOUT)
        .after_help(IN_PROGRESS)
        .disable_version_flag(true)
        // argparse lets a switch repeat and lets the last value of a
        // single-value option win; repeating flags still collect every value.
        .args_override_self(true)
        .arg(switch(
            "apply",
            Some("bind"),
            "Bind the rite: execute the plan. Without it, Hallow only scries (read-only)",
        ))
        .arg(
            Arg::new("interactive")
                .long("interactive")
                .short('i')
                .action(ArgAction::SetTrue)
                .help("Guide the install with prompts; the default when ./setup.sh is run without arguments"),
        )
        .arg(switch(
            "plain",
            None,
            "Guide the install with plain line-by-line prompts, for screen readers and small terminals",
        ))
        .arg(value("apply-plan", "bind-plan", "FILE", "Bind a reviewed JSON plan"))
        .arg(
            Arg::new("format")
                .long("format")
                .value_parser(["text", "json"])
                .action(ArgAction::Set),
        )
        .arg(switch(
            "quiet",
            None,
            "Omit already-satisfied INSTALLED/UNCHANGED lines from text-format preview output",
        ))
        .arg(values(
            "diff",
            Some("scry"),
            "RELATIVE_PATH",
            "Scry one exactly selected managed file: a read-only diff",
        ))
        .arg(value("plan-out", "inscribe", "FILE", "Inscribe the JSON plan to a new file"))
        .arg(switch(
            "list",
            Some("grimoire"),
            "Open the grimoire: catalog entries with methods, notes, and sources",
        ))
        .arg(switch(
            "validate-catalog",
            None,
            "Check that the grimoire is sound, without planning",
        ))
        .arg(switch(
            "status",
            Some("vigil"),
            "Keep vigil: report read-only installation status",
        ))
        .arg(switch(
            "doctor",
            Some("divine"),
            "Divine the machine's readiness (read-only)",
        ))
        .arg(values(
            "profile",
            Some("circle"),
            "NAME[,NAME]",
            "Choose circles: checked-in application profiles",
        ))
        .arg(values(
            "only",
            Some("summon"),
            "ID[,ID]",
            "Summon specific catalog IDs or aliases",
        ))
        .arg(values(
            "skip",
            Some("banish"),
            "ID[,ID]",
            "Banish apps from the selection, including blocked entries",
        ))
        .arg(values(
            "trust",
            Some("invite"),
            "ID[,ID]",
            "Invite the named third-party sources across the threshold for this run",
        ))
        .arg(
            Arg::new("apps-only")
                .long("apps-only")
                .action(ArgAction::SetTrue)
                .conflicts_with("theme-only"),
        )
        .arg(
            Arg::new("theme-only")
                .long("theme-only")
                .action(ArgAction::SetTrue),
        )
        .arg(values(
            "replace",
            None,
            "RELATIVE_PATH",
            "Break one old ward: back up and replace exactly this conflicting home file; never symlinks",
        ))
        .arg(switch(
            "fixed-theme",
            None,
            "Save and select the fixed Estate palette through Ryogami",
        ))
        .arg(
            Arg::new("completion")
                .long("completion")
                .value_parser(["bash", "zsh"])
                .action(ArgAction::Set)
                .help("Print a shell completion script for the given shell and exit"),
        )
}

fn strings(matches: &ArgMatches, name: &str) -> Vec<String> {
    matches
        .get_many::<String>(name)
        .map(|values| values.cloned().collect())
        .unwrap_or_default()
}

fn string(matches: &ArgMatches, name: &str) -> Option<String> {
    matches.get_one::<String>(name).cloned()
}

/// Parse a command line, including the program name.
pub fn parse<I, T>(argv: I) -> Result<Args, clap::Error>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let argv: Vec<OsString> = argv.into_iter().map(Into::into).collect();
    let matches = command().try_get_matches_from(&argv)?;
    Ok(Args {
        bare: argv.len() <= 1,
        apply: matches.get_flag("apply"),
        interactive: matches.get_flag("interactive"),
        plain: matches.get_flag("plain"),
        apply_plan: string(&matches, "apply-plan"),
        format: string(&matches, "format").map(|format| match format.as_str() {
            "json" => Format::Json,
            _ => Format::Text,
        }),
        quiet: matches.get_flag("quiet"),
        diff: strings(&matches, "diff"),
        plan_out: string(&matches, "plan-out"),
        list: matches.get_flag("list"),
        validate_catalog: matches.get_flag("validate-catalog"),
        status: matches.get_flag("status"),
        doctor: matches.get_flag("doctor"),
        profile: strings(&matches, "profile"),
        only: strings(&matches, "only"),
        skip: strings(&matches, "skip"),
        trust: strings(&matches, "trust"),
        apps_only: matches.get_flag("apps-only"),
        theme_only: matches.get_flag("theme-only"),
        replace: strings(&matches, "replace"),
        fixed_theme: matches.get_flag("fixed-theme"),
        completion: string(&matches, "completion").map(|shell| match shell.as_str() {
            "zsh" => Shell::Zsh,
            _ => Shell::Bash,
        }),
    })
}

/// Comma-separated and repeated values, stripped, empty ones dropped
/// (`tokens()`), in sorted order.
pub fn tokens(values: &[String]) -> BTreeSet<String> {
    values
        .iter()
        .flat_map(|value| value.split(','))
        .map(pyfmt::strip)
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect()
}

fn refuse(message: &str) -> Result<(), String> {
    Err(message.to_string())
}

impl Args {
    /// The guided rite runs with `--interactive` or `--plain`, or bare on a
    /// terminal.
    pub fn interactive(&self, terminal: bool) -> bool {
        self.interactive || self.plain || (self.bare && terminal)
    }

    fn json(&self) -> bool {
        self.format == Some(Format::Json)
    }

    /// The combination rules `main()` checks before it reads a plan, in the same
    /// order, with the same messages. `terminal` is whether stdin and stdout are
    /// both terminals.
    pub fn check(&self, terminal: bool) -> Result<(), String> {
        if self.interactive(terminal) {
            if !terminal {
                return refuse("--interactive requires a terminal");
            }
            if self.apply
                || self.apply_plan.is_some()
                || self.status
                || self.doctor
                || self.list
                || self.validate_catalog
                || self.completion.is_some()
                || !self.diff.is_empty()
                || self.plan_out.is_some()
                || self.json()
            {
                return refuse(
                    "--interactive cannot be combined with apply, reports, JSON output, or plan output",
                );
            }
        }
        if !self.diff.is_empty()
            && (self.apply
                || self.apply_plan.is_some()
                || self.json()
                || self.plan_out.is_some()
                || self.status
                || self.doctor
                || self.list
                || self.validate_catalog
                || self.fixed_theme
                || !self.replace.is_empty()
                || self.completion.is_some())
        {
            return refuse(
                "--diff cannot be combined with apply, JSON, plan output, reports, listing, desktop, completion, or replacement",
            );
        }
        if self.validate_catalog
            && (self.apply
                || self.apply_plan.is_some()
                || self.format.is_some()
                || self.plan_out.is_some()
                || self.list
                || self.status
                || self.doctor
                || self.has_selection()
                || self.apps_only
                || self.theme_only
                || !self.replace.is_empty()
                || self.fixed_theme
                || self.completion.is_some())
        {
            return refuse("--validate-catalog cannot be combined with other options");
        }
        if self.apply_plan.is_some()
            && (self.apply
                || self.status
                || self.doctor
                || self.list
                || self.format.is_some()
                || self.plan_out.is_some()
                || self.has_selection()
                || self.apps_only
                || self.theme_only
                || !self.replace.is_empty()
                || self.fixed_theme
                || self.completion.is_some())
        {
            return refuse("--apply-plan cannot be combined with other plan options");
        }
        if self.status
            && (self.apply
                || self.apply_plan.is_some()
                || self.doctor
                || self.list
                || self.plan_out.is_some()
                || !self.replace.is_empty()
                || self.fixed_theme
                || self.completion.is_some())
        {
            return refuse(
                "--status cannot be combined with apply, planning, replacement, or desktop options",
            );
        }
        if self.doctor
            && (self.apply
                || self.apply_plan.is_some()
                || self.status
                || self.list
                || self.plan_out.is_some()
                || self.has_selection()
                || self.apps_only
                || self.theme_only
                || !self.replace.is_empty()
                || self.fixed_theme
                || self.completion.is_some())
        {
            return refuse(
                "--doctor cannot be combined with selection, apply, or planning options",
            );
        }
        if self.plan_out.is_some() && !self.json() {
            return refuse("--plan-out requires --format json");
        }
        Ok(())
    }

    fn has_selection(&self) -> bool {
        !(self.only.is_empty()
            && self.profile.is_empty()
            && self.skip.is_empty()
            && self.trust.is_empty())
    }

    /// These arguments with a plan's `intent` restored over them, as
    /// `main()` does for `--apply-plan`: the plan's selection, invitations,
    /// replacements, and switches, and a binding.
    pub fn restored(&self, intent: &Intent) -> Args {
        let list = |names: &BTreeSet<String>| names.iter().cloned().collect::<Vec<_>>();
        Args {
            apply: true,
            profile: list(&intent.profiles),
            only: list(&intent.only),
            skip: list(&intent.skip),
            trust: list(&intent.trust),
            replace: list(&intent.replace),
            apps_only: intent.apps_only,
            theme_only: intent.theme_only,
            fixed_theme: intent.fixed_theme,
            ..self.clone()
        }
    }

    /// The selection rules `main()` checks after restoring a plan's intent.
    pub fn check_selection(&self) -> Result<(), String> {
        if !self.only.is_empty() && tokens(&self.only).is_empty() {
            return refuse("--only requires at least one application");
        }
        if !self.profile.is_empty() && tokens(&self.profile).is_empty() {
            return refuse("--profile requires at least one profile");
        }
        if self.fixed_theme && self.apps_only {
            return refuse("--fixed-theme cannot be used with --apps-only");
        }
        if self.theme_only && self.has_selection() {
            return refuse("Application selection flags cannot be used with --theme-only");
        }
        Ok(())
    }
}

/// What a rite was asked to do, with names resolved to canonical IDs: the
/// `intent` plans record and `--bind-plan` restores.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Intent {
    pub apps_only: bool,
    pub fixed_theme: bool,
    pub only: BTreeSet<String>,
    pub profiles: BTreeSet<String>,
    pub replace: BTreeSet<String>,
    pub skip: BTreeSet<String>,
    pub theme_only: bool,
    pub trust: BTreeSet<String>,
}

impl Intent {
    /// The intent for these arguments, given the resolved selections.
    /// Replacement paths are normalized like `relative_path()`.
    pub fn new(
        args: &Args,
        profiles: BTreeSet<String>,
        only: BTreeSet<String>,
        skip: BTreeSet<String>,
        trust: BTreeSet<String>,
    ) -> files::Result<Self> {
        let replace = args
            .replace
            .iter()
            .map(|value| Ok(relative_path(value)?.display().to_string()))
            .collect::<files::Result<_>>()?;
        Ok(Intent {
            apps_only: args.apps_only,
            fixed_theme: args.fixed_theme,
            only,
            profiles,
            replace,
            skip,
            theme_only: args.theme_only,
            trust,
        })
    }

    /// `intent()` as JSON, lists sorted as Python sorts them.
    pub fn to_json(&self) -> Value {
        json!({
            "apps_only": self.apps_only,
            "fixed_theme": self.fixed_theme,
            "only": self.only,
            "profiles": self.profiles,
            "replace": self.replace,
            "skip": self.skip,
            "theme_only": self.theme_only,
            "trust": self.trust,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Args {
        parse(std::iter::once("hallow").chain(list.iter().copied())).unwrap()
    }

    #[test]
    fn repeated_values_collect_and_repeated_switches_are_fine() {
        let parsed = args(&["--only", "a,b", "--summon", "c", "--apply", "--bind"]);
        assert_eq!(parsed.only, ["a,b", "c"]);
        assert!(parsed.apply);
        let last = args(&["--format", "text", "--format", "json"]);
        assert_eq!(last.format, Some(Format::Json));
    }

    #[test]
    fn tokens_split_strip_and_drop_empties() {
        let values = [
            "a, b".to_string(),
            " c ,,".to_string(),
            "\u{1f}".to_string(),
        ];
        assert_eq!(
            tokens(&values),
            ["a", "b", "c"].map(String::from).into_iter().collect()
        );
    }

    #[test]
    fn bare_means_no_arguments() {
        assert!(args(&[]).bare);
        assert!(!args(&["--quiet"]).bare);
        assert!(args(&[]).interactive(true));
        assert!(!args(&[]).interactive(false));
    }

    #[test]
    fn interactive_cannot_be_combined_on_a_terminal() {
        for list in [
            &["-i", "--bind"][..],
            &["--interactive", "--format", "json"][..],
        ] {
            assert_eq!(
                args(list).check(true).unwrap_err(),
                "--interactive cannot be combined with apply, reports, JSON output, or plan output"
            );
        }
        assert_eq!(args(&["-i", "--quiet"]).check(true), Ok(()));
    }
}
