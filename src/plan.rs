//! The planner (#120): `Setup.plan()` and what it calls. It decides the steps
//! a binding would take, the blockers that stop it, and the home files left
//! alone, printing the text scrying as it goes. Planning never writes.
//!
//! Plan documents, `--inscribe`, and plan loading are in [`document`].

pub mod document;

use crate::archives;
use crate::catalog::Entry;
use crate::cli::Intent;
use crate::env::{self, Env};
use crate::files::{Error, Result, Status};
use crate::managers::{Detector, pnpm};
use crate::pyfmt;
use crate::report;
use crate::theme;
use serde_json::Value;
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io::Write;
use std::path::Path;

/// The Flathub remote Hallow adds and expects.
pub const FLATHUB: &str = "https://dl.flathub.org/repo/";

/// The catalog entry `--desktop` sets as the wallpaper.
pub const WALLPAPER_ID: &str = "dracula-sakura-wallpaper";

/// One step a binding would take.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Install a pacman package another step needs.
    Dependency(String),
    /// Add the Flathub remote for the user.
    Flathub,
    /// Point git's pager and diff filter at delta.
    GitDeltaConfig,
    /// Rewrite a version 0 archive receipt as version 1.
    ReceiptMigrate(Entry),
    /// Install an application.
    App(Entry),
    /// Deploy a home file.
    File {
        path: String,
        data: Vec<u8>,
        mode: u32,
    },
    /// Rebuild bat's theme cache.
    BatCache,
    /// Set the wallpaper at this path.
    Desktop(String),
}

impl Step {
    /// The step's kind, as plans and the scrying name it.
    pub fn kind(&self) -> &'static str {
        match self {
            Step::Dependency(_) => "dependency",
            Step::Flathub => "flathub",
            Step::GitDeltaConfig => "git-delta-config",
            Step::ReceiptMigrate(_) => "receipt-migrate",
            Step::App(_) => "app",
            Step::File { .. } => "file",
            Step::BatCache => "bat-cache",
            Step::Desktop(_) => "desktop",
        }
    }

    /// `f"{payload or ''}"`: the payload as Python prints it.
    fn payload(&self) -> String {
        match self {
            Step::Dependency(text) | Step::Desktop(text) => text.clone(),
            Step::ReceiptMigrate(entry) | Step::App(entry) => {
                pyfmt::repr_value(&Value::Object(entry.raw().clone()))
                    .expect("catalog entries contain no floats")
            }
            Step::File { .. } | Step::Flathub | Step::GitDeltaConfig | Step::BatCache => {
                String::new()
            }
        }
    }
}

/// Plans a rite for the selected entries.
pub struct Planner<'a> {
    detector: Detector<'a>,
    env: &'a Env,
    intent: &'a Intent,
    selected: Vec<&'a Entry>,
    /// `--quiet`: leave out entries and files that are already in place.
    quiet: bool,
    /// Whether this plan is for a binding (`--bind`).
    apply: bool,
    /// Whether status labels are colored.
    color: bool,
    pub steps: Vec<Step>,
    pub blocks: Vec<String>,
    pub preserved: Vec<String>,
    dependencies: BTreeSet<String>,
}

impl<'a> Planner<'a> {
    pub fn new(
        detector: Detector<'a>,
        env: &'a Env,
        intent: &'a Intent,
        selected: Vec<&'a Entry>,
        quiet: bool,
        apply: bool,
        color: bool,
    ) -> Self {
        Planner {
            detector,
            env,
            intent,
            selected,
            quiet,
            apply,
            color,
            steps: Vec::new(),
            blocks: Vec::new(),
            preserved: Vec::new(),
            dependencies: BTreeSet::new(),
        }
    }

    fn paint(&self, label: &str) -> String {
        report::paint_for(label, self.color)
    }

    fn trusted(&self, entry: &Entry) -> bool {
        !entry.third_party() || self.intent.trust.contains(entry.id())
    }

    /// `Setup.plan`: plan every selected entry and, unless `--apps-only`, the
    /// theme; then print the steps, the blockers, and the summary.
    pub fn plan(&mut self, out: &mut dyn Write) -> Result<()> {
        if !self.intent.profiles.is_empty() {
            let names: Vec<&str> = self.intent.profiles.iter().map(String::as_str).collect();
            writeln!(out, "CIRCLES {}", names.join(", "))?;
        }
        for entry in self.selected.clone() {
            self.plan_app(entry, out)?;
        }
        if !self.intent.apps_only {
            self.plan_theme(out)?;
        }
        for step in &self.steps {
            match step {
                Step::App(entry) => {
                    let line = format!(
                        "{} {} via {}: {} {}",
                        self.paint("INSTALL"),
                        entry.id(),
                        entry.method(),
                        entry.package(),
                        entry.version()
                    );
                    writeln!(out, "{}", pyfmt::rstrip(&line))?;
                }
                Step::File { .. } => {}
                step => writeln!(out, "PLAN {}: {}", step.kind(), step.payload())?,
            }
        }
        for block in &self.blocks {
            writeln!(out, "{} {block}", self.paint("BLOCKED"))?;
        }
        writeln!(
            out,
            "The scrying shows {} actions, {} blockers, {} preserved conflicts.{}",
            self.steps.len(),
            self.blocks.len(),
            self.preserved.len(),
            if self.apply {
                ""
            } else {
                " Nothing is bound yet."
            }
        )?;
        Ok(())
    }

    /// The detector, with the package-manager state planning read, for the
    /// binding to run and confirm its steps with.
    pub fn into_detector(self) -> Detector<'a> {
        self.detector
    }

    /// `Setup.dependency`: plan a pacman prerequisite once, unless installed.
    fn dependency(&mut self, formula: &str) -> Result<()> {
        let valid = formula.split_at_checked(1).is_some_and(|(first, rest)| {
            first
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                && rest
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"@+._-".contains(&b))
        });
        if !valid {
            return Err(Error::Safety(format!(
                "Implicit prerequisites must be pacman package names: {formula}"
            )));
        }
        if self.dependencies.contains(formula)
            || self.detector.pacman_installed()?.contains(formula)
        {
            return Ok(());
        }
        self.dependencies.insert(formula.to_string());
        if self.detector.executable("pacman").is_none() {
            self.blocks.push(format!(
                "pacman required for {formula}; apply requires a Ryoku CachyOS host"
            ));
        } else {
            self.steps.push(Step::Dependency(formula.to_string()));
        }
        Ok(())
    }

    /// `Setup.plan_app`: one entry's steps and blockers.
    fn plan_app(&mut self, entry: &'a Entry, out: &mut dyn Write) -> Result<()> {
        let (identifier, method, package) = (entry.id(), entry.method(), entry.package());
        let files = self.detector.files();
        let architecture = self.detector.architecture();
        if identifier == "d2" {
            let installed = self.detector.pacman_installed()?;
            if installed.contains("d2-bin") && !installed.contains("d2") {
                self.blocks.push(
                    "d2: existing d2-bin may conflict with pacman d2; review and remove it manually before applying"
                        .to_string(),
                );
            }
        }
        if identifier == "libreoffice" {
            for name in ["libreoffice", "soffice"] {
                let relative = format!(".local/bin/{name}");
                match files.target(&relative) {
                    Ok(command) => {
                        if command.exists() || command.is_symlink() {
                            self.blocks.push(format!(
                                "libreoffice: {relative} shadows the pacman command; review it manually before applying"
                            ));
                        }
                    }
                    Err(Error::Safety(message)) => {
                        self.blocks.push(format!("libreoffice: {message}"));
                    }
                    Err(error) => return Err(error),
                }
            }
        }
        if identifier == "delta" {
            self.steps.push(Step::GitDeltaConfig);
        }
        if method == "archive" {
            archives::artifact_for(entry, architecture)?;
        }
        if self.detector.is_installed(entry)? {
            if method == "archive" && archives::needs_receipt_migration(entry, files, architecture)?
            {
                self.steps.push(Step::ReceiptMigrate(entry.clone()));
            }
            if !self.quiet {
                writeln!(out, "{} {identifier}", self.paint("INSTALLED"))?;
            }
            return Ok(());
        }
        if method == "pacman" && self.dependencies.contains(package) {
            writeln!(
                out,
                "{} {identifier} as a prerequisite",
                self.paint("PLANNED")
            )?;
            return Ok(());
        }
        if !self.trusted(entry) {
            self.blocks.push(format!(
                "{identifier}: review {} and explicitly --trust {identifier}",
                entry.source()
            ));
        }
        if method == "pacman" && self.detector.executable("pacman").is_none() {
            self.blocks.push(format!(
                "{identifier}: pacman is unavailable in preview; apply requires a Ryoku CachyOS host"
            ));
        }
        if method == "flatpak" {
            self.plan_flathub(identifier);
        }
        if method == "pnpm" {
            self.plan_pnpm(entry)?;
        }
        if method == "uv" && self.detector.executable("uv").is_none() {
            self.dependency("uv")?;
        }
        if method == "archive" || method == "pacman" {
            for formula in entry.runtime_libs() {
                self.dependency(formula)?;
            }
        }
        if method == "archive" {
            for (name, data) in archives::launchers(entry, files.home(), architecture)? {
                if matches!(
                    files.status(&name, &data, 0o600)?,
                    Status::Preserve | Status::Protected
                ) {
                    self.blocks.push(format!(
                        "{identifier}: command path {name} conflicts; explicitly --replace it or skip the app"
                    ));
                }
            }
        }
        if method == "pacman" {
            self.dependencies.insert(package.to_string());
        }
        self.steps.push(Step::App(entry.clone()));
        Ok(())
    }

    /// A flatpak entry needs flatpak and the user's Flathub remote, added if
    /// missing and refused if it points elsewhere.
    fn plan_flathub(&mut self, identifier: &str) {
        if self.detector.executable("flatpak").is_none() {
            self.blocks
                .push(format!("{identifier}: Flatpak is missing"));
            return;
        }
        match self.detector.flatpak_remotes() {
            Err(error) => self.blocks.push(error.to_string()),
            Ok(remotes) => match remotes.get("flathub") {
                None => {
                    if self.dependencies.insert("flathub".to_string()) {
                        self.steps.push(Step::Flathub);
                    }
                }
                Some(url) if url.trim_end_matches('/') != FLATHUB.trim_end_matches('/') => {
                    self.blocks.push(
                        "User flathub remote has an unexpected URL; refusing to use or replace it"
                            .to_string(),
                    );
                }
                Some(_) => {}
            },
        }
    }

    /// A pnpm entry needs pacman's pnpm, and its command path must be free or
    /// already Hallow's.
    fn plan_pnpm(&mut self, entry: &Entry) -> Result<()> {
        let identifier = entry.id();
        self.dependency("pnpm")?;
        if self.detector.pacman_installed()?.contains("pnpm")
            && self.detector.executable("pnpm").is_none()
        {
            self.blocks.push(format!(
                "{identifier}: installed pnpm executable is unavailable"
            ));
        }
        let files = self.detector.files();
        let conflict = match files.target(&pnpm::command_path(entry)) {
            Ok(command) if command.exists() => {
                let unmanaged = if command.is_file() {
                    self.detector
                        .pnpm_version(entry.package())
                        .map(|version| version.is_none())
                } else {
                    Ok(true)
                };
                unmanaged.map(|unmanaged| {
                    unmanaged.then(|| {
                        format!(
                            "{identifier}: unmanaged pnpm command path conflicts: {}",
                            command.display()
                        )
                    })
                })
            }
            Ok(_) => Ok(None),
            Err(error) => Err(error),
        };
        match conflict {
            Ok(block) => self.blocks.extend(block),
            Err(Error::Safety(message)) => self.blocks.push(format!("{identifier}: {message}")),
            Err(error) => return Err(error),
        }
        Ok(())
    }

    /// `Setup.plan_file`: deploy `data` unless it's in place or a conflict.
    fn plan_file(&mut self, name: &str, data: &[u8], mode: u32, out: &mut dyn Write) -> Result<()> {
        let status = self.detector.files().status(name, data, mode)?;
        if !(self.quiet && status == Status::Unchanged) {
            let label = status.as_str().to_uppercase();
            writeln!(out, "{} {name}", self.paint(&label))?;
        }
        match status {
            Status::Preserve | Status::Protected => self.preserved.push(name.to_string()),
            Status::Unchanged => {}
            _ => self.steps.push(Step::File {
                path: name.to_string(),
                data: data.to_vec(),
                mode,
            }),
        }
        Ok(())
    }

    /// `Setup.plan_theme`: the dotfiles, bat's cache, and `--desktop`. A
    /// nonstandard XDG directory blocks, since the files would land where
    /// the tools don't look.
    fn plan_theme(&mut self, out: &mut dyn Write) -> Result<()> {
        let home = self.detector.files().home();
        for (variable, suffix) in [
            ("XDG_CONFIG_HOME", ".config"),
            ("XDG_DATA_HOME", ".local/share"),
        ] {
            let Some(value) = self.env.vars.get(OsStr::new(variable)) else {
                continue;
            };
            if !value.is_empty()
                && env::resolve(Path::new(value), &self.env.cwd)
                    != env::resolve(&home.join(suffix), &self.env.cwd)
            {
                self.blocks.push(format!(
                    "{variable} is nonstandard; refusing to deploy configuration to the wrong location"
                ));
            }
        }
        for (name, data) in theme::dotfiles() {
            self.plan_file(&name, data, 0o600, out)?;
        }
        if self.detector.executable("bat").is_some()
            || self.selected.iter().any(|entry| entry.id() == "bat")
        {
            self.steps.push(Step::BatCache);
        }
        if self.intent.desktop {
            self.plan_desktop()?;
        }
        if self.intent.fixed_theme {
            return Err(Error::Safety("--fixed-theme is not ported yet".to_string()));
        }
        Ok(())
    }

    /// `--desktop` needs the wallpaper entry selected and ryogami present.
    fn plan_desktop(&mut self) -> Result<()> {
        let Some(wallpaper) = self
            .selected
            .iter()
            .find(|entry| entry.id() == WALLPAPER_ID)
        else {
            self.blocks.push(format!(
                "--desktop requires the {WALLPAPER_ID} catalog entry to be selected and trusted"
            ));
            return Ok(());
        };
        if self.detector.executable("ryogami").is_none() {
            self.blocks.push(
                "--desktop requires ryogami (the Ryoku wallpaper daemon) to be available"
                    .to_string(),
            );
            return Ok(());
        }
        let artifact = archives::artifact_for(wallpaper, self.detector.architecture())?;
        let filename = artifact
            .get("filename")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let relative = format!(
            ".local/share/hallow/apps/{}/{}/{filename}",
            wallpaper.id(),
            wallpaper.version()
        );
        let path = self.detector.files().target(&relative)?;
        self.steps.push(Step::Desktop(path.display().to_string()));
        Ok(())
    }
}

#[cfg(test)]
mod tests;
