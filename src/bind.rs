//! Binding (#127): `Setup.apply()`. Take the setup lock, plan again inside it,
//! refuse if anything new blocks, then run each step in order. Package-manager
//! (#128) and archive (#129) installs are confirmed before the rite moves on.
//! Sigils go through the safe-file rules, and git is pointed at delta only
//! where you chose nothing else (#130). The fixed palette is saved and
//! selected through Ryogami (#131), and llama.cpp's Vulkan build must show a
//! working device (#132).

use crate::archives;
use crate::catalog::Entry;
use crate::cli::Intent;
use crate::env::{Env, Vars};
use crate::fetch::Fetcher;
use crate::files::{Error, Files, Result, Status};
use crate::managers::VULKAN_MARKER;
use crate::managers::{self, Detector};
use crate::plan::{Planner, Step};
use crate::pyfmt;
use crate::report;
use crate::runner::{self, Runner};
use crate::theme::ryoku;
use rustix::fs::OFlags;
use serde_json::{Value, json};
use std::ffi::OsStr;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;

/// The setup lock, relative to home.
pub const LOCK: &str = ".local/state/hallow/lock";

/// Why a second rite stops while another holds the lock.
pub const LOCK_HELD: &str =
    "Another rite already holds the circle (setup lock); let it finish first";

/// Why a binding stops when the plan made under the lock has blockers.
pub const OMENS_CHANGED: &str =
    "The omens changed since the scrying; nothing was bound (no installation was started)";

/// Where the Flathub remote's description lives.
const FLATHUB_REPO: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";

/// Everything a binding plans from: the same inputs as the scrying.
pub struct Binding<'a> {
    pub env: &'a Env,
    pub files: &'a Files,
    /// The command environment (`Env::command_vars`).
    pub vars: &'a Vars,
    pub intent: &'a Intent,
    pub selected: Vec<&'a Entry>,
    pub quiet: bool,
    pub color: bool,
}

impl Binding<'_> {
    /// `Setup.apply`: take the lock, plan again inside it (printing the
    /// scrying), stop if anything blocks, then run each step and print the
    /// sealed message. Returns the old wards left standing. Ctrl-C stops it
    /// with [`Error::Interrupted`]; what was bound stays bound. Archives
    /// download through `fetcher`, reporting progress on `err`.
    pub fn bind(
        &self,
        runner: &mut dyn Runner,
        fetcher: &mut dyn Fetcher,
        out: &mut dyn Write,
        err: &mut dyn Write,
    ) -> Result<Vec<String>> {
        let _lock = lock(self.files)?;
        runner.catch_interrupts()?;
        // Replan inside the lock, not from stale preflight state: a fresh
        // detector reads every package manager again.
        let detector = Detector::new(self.files, self.vars, runner, self.env.architecture());
        let mut planner = Planner::new(
            detector,
            self.env,
            self.intent,
            self.selected.clone(),
            self.quiet,
            true,
            self.color,
        );
        planner.plan(out)?;
        if !planner.blocks.is_empty() {
            return Err(Error::Safety(OMENS_CHANGED.to_string()));
        }
        let steps = std::mem::take(&mut planner.steps);
        let mut preserved = std::mem::take(&mut planner.preserved);
        // The binding confirms installs against the state planning read.
        let mut detector = planner.into_detector();
        // A file that changed since planning is left alone, and counted.
        preserved.extend(run_steps(
            &steps,
            &mut detector,
            fetcher,
            self.color,
            out,
            err,
        )?);
        if preserved.is_empty() {
            writeln!(out, "The rite is sealed. 🕯️")?;
        } else {
            writeln!(
                out,
                "The rite is sealed. {} old wards stand unbroken (preserved conflicts); review them before any --replace.",
                preserved.len()
            )?;
        }
        Ok(preserved)
    }
}

/// Run each step in order; the first failure stops the rite. A step that
/// stops because of Ctrl-C (a download, say) reports the interrupt. Returns
/// the home files left alone as old wards.
fn run_steps(
    steps: &[Step],
    detector: &mut Detector,
    fetcher: &mut dyn Fetcher,
    color: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Vec<String>> {
    let mut preserved = Vec::new();
    for step in steps {
        if detector.runner().0.interrupted() {
            return Err(Error::Interrupted);
        }
        let result = match step {
            Step::File { path, data, mode } => {
                put_file(detector.files(), path, data, *mode, color, out).map(|status| {
                    if matches!(status, Status::Preserve | Status::Protected) {
                        preserved.push(path.clone());
                    }
                })
            }
            step => run_step(step, detector, fetcher, color, out, err),
        };
        // Backups made by an archive or a receipt, even one that then failed.
        out.write_all(detector.files().take_notices().as_bytes())?;
        if detector.runner().0.interrupted() {
            return Err(Error::Interrupted);
        }
        result?;
    }
    Ok(preserved)
}

/// Deploy one sigil through the safe-file rules and print what happened.
fn put_file(
    files: &Files,
    path: &str,
    data: &[u8],
    mode: u32,
    color: bool,
    out: &mut dyn Write,
) -> Result<Status> {
    let status = files.put(path, data, mode)?;
    out.write_all(files.take_notices().as_bytes())?;
    let label = status.as_str().to_uppercase();
    writeln!(out, "{} {path}", report::paint_for(&label, color))?;
    Ok(status)
}

/// `Setup.apply_fixed_theme`: have Ryogami save the palette unless it is
/// already saved exactly, then select it unless it is already selected. A
/// palette that changed since planning stops the rite.
fn apply_fixed_theme(detector: &mut Detector, color: bool, out: &mut dyn Write) -> Result<()> {
    let roles = ryoku::roles()?;
    let path = detector.files().target(ryoku::PATH)?;
    let runtime = detector
        .runner()
        .1
        .get(OsStr::new("XDG_RUNTIME_DIR"))
        .cloned();
    let runtime = runtime.as_deref();
    let created = !path.exists();
    if created {
        let saved = ryoku::call(
            runtime,
            "theme.designer.save",
            json!({"name": ryoku::NAME, "dark": roles, "light": roles}),
        )?;
        if saved.get("id").and_then(Value::as_str) != Some(ryoku::NAME)
            || !ryoku::matches(&path, &roles)
        {
            return Err(Error::Safety(
                "Ryogami did not save the requested fixed palette".to_string(),
            ));
        }
    } else if !path.is_dir() || !ryoku::matches(&path, &roles) {
        return Err(Error::Safety(format!(
            "Ryoku palette changed during apply: {}",
            path.display()
        )));
    }
    let current = ryoku::call(
        runtime,
        "settings.get",
        json!({"keys": ["theme.policy", "theme.staticTheme"]}),
    )?;
    let values = current.get("values").cloned().unwrap_or(Value::Null);
    if created || values["theme.policy"] != "fixed" || values["theme.staticTheme"] != ryoku::NAME {
        ryoku::call(
            runtime,
            "settings.set",
            json!({"values": {"theme.policy": "fixed", "theme.staticTheme": ryoku::NAME}}),
        )?;
    }
    writeln!(
        out,
        "{} Ryoku fixed palette {}",
        report::paint_for("CONFIRMED", color),
        ryoku::NAME
    )?;
    Ok(())
}

/// `Setup.configure_delta_pager`: point git's pager and interactive diff
/// filter at delta, the minimal setup its docs give, unless you already
/// chose something else for either.
fn configure_delta(detector: &mut Detector, out: &mut dyn Write) -> Result<()> {
    for (key, value) in [
        ("core.pager", "delta"),
        ("interactive.diffFilter", "delta --color-only"),
    ] {
        let (runner, vars) = detector.runner();
        let current = runner::run(
            runner,
            vars,
            &["git", "config", "--global", "--get", key],
            true,
        )?;
        let existing = if current.code == 0 {
            current.stdout.trim()
        } else {
            ""
        };
        if existing.is_empty() {
            command(detector, &["git", "config", "--global", key, value], out)?;
        }
    }
    Ok(())
}

/// One step of a binding.
fn run_step(
    step: &Step,
    detector: &mut Detector,
    fetcher: &mut dyn Fetcher,
    color: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<()> {
    match step {
        Step::Dependency(package) => command(
            detector,
            &["sudo", "pacman", "-S", "--needed", package],
            out,
        ),
        Step::App(entry) => install_app(entry, detector, fetcher, color, out, err),
        Step::ReceiptMigrate(entry) => {
            archives::migrate_receipt(entry, detector.files(), detector.architecture())
        }
        Step::BatCache => command(detector, &["bat", "cache", "--build"], out),
        Step::GitDeltaConfig => configure_delta(detector, out),
        Step::FixedTheme(_) => apply_fixed_theme(detector, color, out),
        Step::Flathub => command(
            detector,
            &[
                "flatpak",
                "remote-add",
                "--user",
                "--if-not-exists",
                "flathub",
                FLATHUB_REPO,
            ],
            out,
        ),
        Step::File { .. } => unreachable!("run_steps deploys files"),
    }
}

/// `Setup.install_app`: install, then confirm it. A package manager runs its
/// install command; an archive is downloaded and deployed by Hallow, and any
/// conflict it left alone stops the rite. Package state was read before the
/// binding, so an install the cached report doesn't show is checked once more
/// with fresh reports.
fn install_app(
    entry: &Entry,
    detector: &mut Detector,
    fetcher: &mut dyn Fetcher,
    color: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<()> {
    if entry.method() == "archive" {
        out.flush()?;
        let (files, architecture) = (detector.files(), detector.architecture());
        let preserved = archives::install(entry, files, fetcher, architecture, err)?;
        if !preserved.is_empty() {
            return Err(Error::Safety(format!(
                "Archive installation preserved conflicts: {}",
                preserved.join(", ")
            )));
        }
    } else {
        let argv = managers::install_command(entry)?;
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        command(detector, &argv, out)?;
    }
    if entry.id() == VULKAN_ENTRY {
        verify_vulkan(detector, out, err)?;
    }
    if !detector.is_installed(entry)? {
        detector.forget();
        if !detector.is_installed(entry)? {
            return Err(Error::Safety(format!(
                "{}: package manager did not confirm the requested installation",
                entry.id()
            )));
        }
    }
    writeln!(
        out,
        "{} {}",
        report::paint_for("CONFIRMED", color),
        entry.id()
    )?;
    out.flush()?;
    Ok(())
}

/// The entry whose install must prove a working Vulkan device.
const VULKAN_ENTRY: &str = "llama-cpp-vulkan";

/// Package presence alone doesn't prove llama.cpp's GPU backend works, so
/// `llama-cli --list-devices` must list a Vulkan device. Its output is shown.
/// Success writes the marker the detector requires; failure removes it and
/// stops the rite.
fn verify_vulkan(detector: &mut Detector, out: &mut dyn Write, err: &mut dyn Write) -> Result<()> {
    let marker = detector.files().target(VULKAN_MARKER)?;
    let (runner, vars) = detector.runner();
    let result = runner::run(runner, vars, &["llama-cli", "--list-devices"], true)?;
    out.write_all(result.stdout.as_bytes())?;
    out.flush()?;
    err.write_all(result.stderr.as_bytes())?;
    if result.code != 0 || !report::lists_vulkan(&result.stdout) {
        match std::fs::remove_file(&marker) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        return Err(Error::Safety(
            "The Vulkan build was installed, but no working Vulkan device was detected; check Ryoku/CachyOS GPU drivers before rerunning"
                .to_string(),
        ));
    }
    detector.files().directory(".local/state/hallow")?;
    OpenOptions::new()
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(OFlags::NOFOLLOW.bits() as i32)
        .open(&marker)?;
    Ok(())
}

/// `Setup.command`: echo `argv` as `+ <shlex.join>`, then run it on the
/// terminal, so prompts such as sudo's work. A failure stops the rite before
/// anything is marked installed.
fn command(detector: &mut Detector, argv: &[&str], out: &mut dyn Write) -> Result<()> {
    writeln!(out, "+ {}", pyfmt::join(argv))?;
    // The command writes to the same terminal; everything before it goes first.
    out.flush()?;
    let (runner, vars) = detector.runner();
    let output = runner::run(runner, vars, argv, false)?;
    if output.code != 0 {
        return Err(Error::Safety(format!(
            "Command failed with exit {}; stopped without marking it installed",
            output.code
        )));
    }
    Ok(())
}

/// Take the setup lock, creating it (mode 0600, never through a symlink) if
/// needed. It is held until the returned file is dropped. The lock is an
/// advisory `flock`, the same one the Python rite takes, so the two exclude
/// each other.
pub fn lock(files: &Files) -> Result<File> {
    let path = files.target(LOCK)?;
    files.directory(".local/state/hallow")?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(OFlags::NOFOLLOW.bits() as i32)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(Error::Safety(LOCK_HELD.to_string())),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::FixtureFetcher;
    use crate::managers::testing::{entry, tool};
    use crate::runner::{Output, RecordingRunner};
    use crate::theme;
    use crate::theme::ryoku::tests::{FakeRyogami, result, save_theme};
    use serde_json::json;
    use std::ffi::OsString;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    fn home() -> (tempfile::TempDir, Files) {
        let root = tempfile::tempdir().unwrap();
        let files = Files::new(root.path(), Vec::<String>::new()).unwrap();
        (root, files)
    }

    /// A Ryoku machine whose home is `files` and whose PATH is only `bin`.
    fn machine(files: &Files, bin: &Path) -> Env {
        Env {
            home: files.home().to_path_buf(),
            cwd: files.home().to_path_buf(),
            vars: [(OsString::from("PATH"), bin.as_os_str().to_owned())]
                .into_iter()
                .collect(),
            euid: 1000,
            os_release: Ok("ID=cachyos\n".to_string()),
            ryoku_installed: true,
            platform: "linux".to_string(),
            machine: "x86_64".to_string(),
        }
    }

    /// Bind `entries` (apps only, unless `theme`) with `runner`, returning
    /// the outcome and what was printed.
    fn bind(
        files: &Files,
        bin: &Path,
        entries: &[Entry],
        theme: bool,
        runner: &mut RecordingRunner,
    ) -> (Result<Vec<String>>, String) {
        let intent = Intent {
            apps_only: !theme,
            ..Intent::default()
        };
        bind_with(files, bin, entries, &intent, None, runner)
    }

    /// Bind with this intent, in a desktop session at `runtime` if any.
    fn bind_with(
        files: &Files,
        bin: &Path,
        entries: &[Entry],
        intent: &Intent,
        runtime: Option<&OsStr>,
        runner: &mut RecordingRunner,
    ) -> (Result<Vec<String>>, String) {
        let mut env = machine(files, bin);
        if let Some(runtime) = runtime {
            env.vars
                .insert("XDG_RUNTIME_DIR".into(), runtime.to_owned());
        }
        let vars = env.command_vars(files.home());
        let binding = Binding {
            env: &env,
            files,
            vars: &vars,
            intent,
            selected: entries.iter().collect(),
            quiet: false,
            color: false,
        };
        let mut out = Vec::new();
        let result = binding.bind(
            runner,
            &mut FixtureFetcher::new(),
            &mut out,
            &mut std::io::sink(),
        );
        (result, String::from_utf8(out).unwrap())
    }

    fn pacman_entry(id: &str) -> Entry {
        entry(json!({
            "id": id, "method": "pacman", "package": id, "version": "",
            "source": "https://archlinux.org", "notes": "", "third_party": false,
        }))
    }

    #[test]
    fn an_empty_plan_is_sealed_under_the_lock() {
        let (root, files) = home();
        let mut runner = RecordingRunner::new();
        let (result, out) = bind(&files, root.path(), &[], false, &mut runner);
        assert_eq!(result.unwrap(), Vec::<String>::new());
        assert_eq!(
            out,
            "The scrying shows 0 actions, 0 blockers, 0 preserved conflicts.\nThe rite is sealed. 🕯️\n"
        );
        assert!(root.path().join(LOCK).is_file());
        lock(&files).expect("the lock is released when the rite ends");
    }

    #[test]
    fn a_held_lock_stops_the_rite_before_planning() {
        let (root, files) = home();
        let _held = lock(&files).unwrap();
        let mut runner = RecordingRunner::new();
        let (result, out) = bind(&files, root.path(), &[], false, &mut runner);
        assert_eq!(result.unwrap_err().to_string(), LOCK_HELD);
        assert!(out.is_empty());
    }

    #[test]
    fn a_new_blocker_under_the_lock_binds_nothing() {
        let (root, files) = home();
        let mut runner = RecordingRunner::new();
        // pacman went missing after the scrying.
        let (result, out) = bind(
            &files,
            root.path(),
            &[pacman_entry("ncdu")],
            false,
            &mut runner,
        );
        assert_eq!(result.unwrap_err().to_string(), OMENS_CHANGED);
        assert!(out.contains("BLOCKED ncdu: pacman is unavailable"), "{out}");
        assert!(!out.contains("+ "), "{out}");
        assert!(runner.calls.is_empty());
    }

    #[test]
    fn old_wards_are_counted_in_the_sealed_message() {
        let (root, files) = home();
        let mut names = Vec::new();
        for (name, data) in theme::dotfiles() {
            files.put(&name, data, 0o600).unwrap();
            names.push(name);
        }
        std::fs::write(root.path().join(&names[0]), "my own\n").unwrap();
        let mut runner = RecordingRunner::new();
        let (result, out) = bind(&files, &root.path().join("bin"), &[], true, &mut runner);
        assert_eq!(result.unwrap(), [names[0].clone()]);
        assert!(out.ends_with(
            "The rite is sealed. 1 old wards stand unbroken (preserved conflicts); review them before any --replace.\n"
        ), "{out}");
    }

    #[test]
    fn sigils_are_drawn_on_an_empty_home() {
        let (root, files) = home();
        let mut runner = RecordingRunner::new();
        let (result, out) = bind(&files, &root.path().join("bin"), &[], true, &mut runner);
        assert!(result.unwrap().is_empty());
        for (name, data) in theme::dotfiles() {
            let path = root.path().join(&name);
            assert_eq!(std::fs::read(&path).unwrap(), data, "{name}");
            assert_eq!(mode(&path), 0o600, "{name}");
            // Once in the scrying, once as it is drawn.
            assert_eq!(
                out.matches(&format!("CREATE {name}\n")).count(),
                2,
                "{name}"
            );
        }
        assert!(out.ends_with("The rite is sealed. 🕯️\n"), "{out}");
        assert!(runner.calls.is_empty(), "no bat, so no cache to rebuild");
    }

    #[test]
    fn a_replacement_is_backed_up_and_a_symlink_stays_protected_even_if_approved() {
        let root = tempfile::tempdir().unwrap();
        let approved = [".zshrc", ".config/bat/config"];
        let files = Files::new(root.path(), approved).unwrap();
        for (name, data) in theme::dotfiles() {
            files.put(&name, data, 0o600).unwrap();
        }
        let zshrc = root.path().join(".zshrc");
        std::fs::write(&zshrc, "# my own\n").unwrap();
        let bat = root.path().join(".config/bat/config");
        std::fs::remove_file(&bat).unwrap();
        let elsewhere = root.path().join("elsewhere");
        std::fs::write(&elsewhere, "mine\n").unwrap();
        std::os::unix::fs::symlink(&elsewhere, &bat).unwrap();
        let mut runner = RecordingRunner::new();
        let (result, out) = bind(&files, &root.path().join("bin"), &[], true, &mut runner);
        assert_eq!(result.unwrap(), [".config/bat/config"]);
        let backup = format!(
            "BACKUP .zshrc -> {}\nREPLACE .zshrc\n",
            files.backups()[0].display()
        );
        assert!(out.contains(&backup), "{out}");
        assert!(out.contains("PROTECTED .config/bat/config\n"), "{out}");
        let ours = theme::dotfiles()
            .find(|(name, _)| name == ".zshrc")
            .unwrap()
            .1;
        assert_eq!(std::fs::read(&zshrc).unwrap(), ours);
        let backups = files.backups();
        assert_eq!(backups.len(), 1);
        assert_eq!(std::fs::read(&backups[0]).unwrap(), b"# my own\n");
        assert_eq!(std::fs::read(&elsewhere).unwrap(), b"mine\n");
        assert!(bat.is_symlink());
    }

    #[test]
    fn bats_cache_is_rebuilt_when_bat_is_present() {
        let (root, files) = home();
        let bin = root.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        tool(&bin, "bat");
        let mut runner = RecordingRunner::new();
        let (result, out) = bind(&files, &bin, &[], true, &mut runner);
        result.unwrap();
        assert!(out.contains("PLAN bat-cache: \n"), "{out}");
        assert!(out.contains("\n+ bat cache --build\n"), "{out}");
        assert_eq!(runner.commands(), ["bat cache --build"]);
    }

    #[test]
    fn git_is_pointed_at_delta_only_where_you_chose_nothing_else() {
        let get = |key: &'static str| ["git", "config", "--global", "--get", key];
        let unset = Output {
            code: 1,
            ..Output::default()
        };
        for (pager, filter, expected) in [
            (
                unset.clone(),
                unset.clone(),
                &[
                    "git config --global core.pager delta",
                    "git config --global interactive.diffFilter delta --color-only",
                ][..],
            ),
            (
                listing("less -R\n"),
                listing("delta --color-only\n"),
                &[][..],
            ),
            (
                listing("delta\n"),
                listing("  \n"),
                &["git config --global interactive.diffFilter delta --color-only"][..],
            ),
        ] {
            let bench = bench();
            tool(&bench._root.path().join("bin"), "git");
            let mut runner = RecordingRunner::new();
            runner
                .reply(&get("core.pager"), pager)
                .reply(&get("interactive.diffFilter"), filter);
            let (result, out) = run_on(&bench, &[Step::GitDeltaConfig], &mut runner);
            result.unwrap();
            let set: Vec<String> = runner
                .calls
                .iter()
                .zip(runner.commands())
                .filter(|(call, _)| !call.capture)
                .map(|(_, command)| command)
                .collect();
            assert_eq!(set, expected);
            assert_eq!(out.lines().count(), expected.len(), "{out}");
        }
    }

    /// Bind `--theme-only --fixed-theme` with the Ryoku shell present, in a
    /// session whose Ryogami is `ryogami`, if any.
    fn bind_fixed_theme(
        files: &Files,
        ryogami: Option<&FakeRyogami>,
    ) -> (Result<Vec<String>>, String) {
        let bin = files.home().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        tool(&bin, "ryoku-shell");
        let intent = Intent {
            theme_only: true,
            fixed_theme: true,
            ..Intent::default()
        };
        let runtime = ryogami.map(FakeRyogami::runtime);
        bind_with(
            files,
            &bin,
            &[],
            &intent,
            runtime,
            &mut RecordingRunner::new(),
        )
    }

    /// A Ryogami that saves the palette into `home` when asked, and reports
    /// `selected` as the current theme settings.
    fn ryogami(count: usize, home: &Path, saves: bool, selected: Value) -> FakeRyogami {
        let theme = home.join(ryoku::PATH);
        FakeRyogami::serve(count, move |request| match request["method"].as_str() {
            Some("theme.designer.save") => {
                if saves {
                    save_theme(&theme, request["params"]["dark"].as_object().unwrap());
                }
                result(json!({"id": ryoku::NAME}))
            }
            Some("settings.get") => result(json!({"values": selected.clone()})),
            _ => result(json!({})),
        })
    }

    fn methods(ryogami: FakeRyogami) -> Vec<String> {
        ryogami
            .requests()
            .iter()
            .map(|line| {
                let request: Value = serde_json::from_str(line).unwrap();
                request["method"].as_str().unwrap().to_string()
            })
            .collect()
    }

    #[test]
    fn the_fixed_palette_is_saved_then_selected() {
        let (_root, files) = home();
        let ryogami = ryogami(3, files.home(), true, json!({"theme.policy": "dynamic"}));
        let (result, out) = bind_fixed_theme(&files, Some(&ryogami));
        result.unwrap();
        assert!(
            out.contains("\nPLAN fixed-theme: {'name': 'Estate', 'roles': {'primary': '#a99bd8', "),
            "{out}"
        );
        assert!(
            out.ends_with("CONFIRMED Ryoku fixed palette Estate\nThe rite is sealed. 🕯️\n"),
            "{out}"
        );
        assert_eq!(
            methods(ryogami),
            ["theme.designer.save", "settings.get", "settings.set"]
        );
    }

    #[test]
    fn a_saved_palette_is_selected_without_saving_it_again() {
        let (_root, files) = home();
        save_theme(&files.home().join(ryoku::PATH), &ryoku::roles().unwrap());
        let ryogami = ryogami(2, files.home(), true, json!({"theme.policy": "dynamic"}));
        bind_fixed_theme(&files, Some(&ryogami)).0.unwrap();
        assert_eq!(methods(ryogami), ["settings.get", "settings.set"]);
        // Ryogami already uses it, though its settings file says otherwise.
        let selected = json!({"theme.policy": "fixed", "theme.staticTheme": "Estate"});
        let ryogami = self::ryogami(1, files.home(), true, selected);
        let (result, out) = bind_fixed_theme(&files, Some(&ryogami));
        result.unwrap();
        assert!(
            out.contains("CONFIRMED Ryoku fixed palette Estate\n"),
            "{out}"
        );
        assert_eq!(methods(ryogami), ["settings.get"]);
    }

    #[test]
    fn a_palette_ryogami_did_not_save_stops_the_rite() {
        let (_root, files) = home();
        let ryogami = ryogami(1, files.home(), false, json!({}));
        let (result, _) = bind_fixed_theme(&files, Some(&ryogami));
        assert_eq!(
            result.unwrap_err().to_string(),
            "Ryogami did not save the requested fixed palette"
        );
        assert_eq!(methods(ryogami), ["theme.designer.save"]);
    }

    #[test]
    fn binding_the_fixed_palette_needs_ryogami_running() {
        let (_root, files) = home();
        let (result, out) = bind_fixed_theme(&files, None);
        assert_eq!(result.unwrap_err().to_string(), OMENS_CHANGED);
        assert!(
            out.contains("BLOCKED --fixed-theme requires an active Ryogami daemon\n"),
            "{out}"
        );
        assert!(!files.home().join(".zshrc").exists(), "nothing was bound");
    }

    /// An empty home, with sudo and every package manager on a PATH of
    /// their own; the recording runner answers for them.
    struct Bench {
        _root: tempfile::TempDir,
        files: Files,
        vars: Vars,
    }

    fn bench() -> Bench {
        let root = tempfile::tempdir().unwrap();
        let (home, bin) = (root.path().join("home"), root.path().join("bin"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        for name in ["sudo", "pacman", "flatpak", "pnpm", "uv"] {
            tool(&bin, name);
        }
        Bench {
            files: Files::new(&home, Vec::<String>::new()).unwrap(),
            vars: crate::managers::testing::path(&bin),
            _root: root,
        }
    }

    fn run_on(
        bench: &Bench,
        steps: &[Step],
        runner: &mut RecordingRunner,
    ) -> (Result<Vec<String>>, String) {
        let mut detector = Detector::new(&bench.files, &bench.vars, runner, "x86_64");
        let mut out = Vec::new();
        let result = run_steps(
            steps,
            &mut detector,
            &mut FixtureFetcher::new(),
            false,
            &mut out,
            &mut std::io::sink(),
        );
        (result, String::from_utf8(out).unwrap())
    }

    fn run(steps: &[Step], runner: &mut RecordingRunner) -> (Result<Vec<String>>, String) {
        run_on(&bench(), steps, runner)
    }

    fn listing(stdout: &str) -> Output {
        Output {
            stdout: stdout.to_string(),
            ..Output::default()
        }
    }

    #[test]
    fn each_manager_installs_its_entry_and_confirms_it() {
        let bench = bench();
        let mut runner = RecordingRunner::new();
        runner
            .reply(&["pacman", "-Qq"], listing("ncdu\n"))
            .reply(&["uv", "tool", "list"], listing("ruff v0.15.0\n"));
        let flatpak = bench
            .files
            .home()
            .join(".local/share/flatpak/app/md.obsidian.Obsidian/current/active");
        std::fs::create_dir_all(&flatpak).unwrap();
        std::fs::write(flatpak.join("metadata"), "").unwrap();
        let steps = [
            Step::App(pacman_entry("ncdu")),
            Step::App(entry(json!({
                "id": "obsidian", "method": "flatpak", "package": "md.obsidian.Obsidian",
            }))),
            Step::App(entry(json!({
                "id": "ruff", "method": "uv", "package": "ruff", "version": "0.15.0",
                "python": "3.13",
            }))),
        ];
        let (result, out) = run_on(&bench, &steps, &mut runner);
        result.unwrap();
        assert_eq!(
            out,
            "+ sudo pacman -S --needed ncdu\nCONFIRMED ncdu\n\
             + flatpak install --user --noninteractive --assumeyes flathub md.obsidian.Obsidian\n\
             CONFIRMED obsidian\n\
             + uv tool install --python 3.13 ruff==0.15.0\nCONFIRMED ruff\n"
        );
        let on_terminal = runner.calls.iter().filter(|call| !call.capture).count();
        assert_eq!(on_terminal, 3, "only the installs run on the terminal");
    }

    #[test]
    fn an_unconfirmed_install_is_checked_again_then_stops_the_rite() {
        let mut runner = RecordingRunner::new();
        runner.reply(&["pacman", "-Qq"], listing("pnpm\n"));
        let steps = [Step::App(pacman_entry("ncdu")), Step::Flathub];
        let (result, out) = run(&steps, &mut runner);
        assert_eq!(
            result.unwrap_err().to_string(),
            "ncdu: package manager did not confirm the requested installation"
        );
        assert_eq!(out, "+ sudo pacman -S --needed ncdu\n");
        assert_eq!(
            runner.commands(),
            ["sudo pacman -S --needed ncdu", "pacman -Qq", "pacman -Qq"],
            "the report is read again before giving up"
        );
    }

    fn llama() -> Entry {
        entry(json!({
            "id": "llama-cpp-vulkan", "method": "pacman", "package": "llama-cpp", "version": "",
            "source": "https://archlinux.org", "notes": "", "third_party": false,
        }))
    }

    /// Install llama.cpp's Vulkan build with `llama-cli` answering `devices`.
    fn install_llama(bench: &Bench, devices: Output) -> (Result<Vec<String>>, String) {
        tool(&bench._root.path().join("bin"), "llama-cli");
        let mut runner = RecordingRunner::new();
        runner
            .reply(&["pacman", "-Qq"], listing("llama-cpp\n"))
            .reply(&["llama-cli", "--list-devices"], devices);
        run_on(bench, &[Step::App(llama())], &mut runner)
    }

    #[test]
    fn a_vulkan_device_is_proven_before_llama_cpp_is_confirmed() {
        let bench = bench();
        let marker = bench.files.home().join(VULKAN_MARKER);
        let devices = listing("Available devices:\n  Vulkan0: AMD Radeon 890M (RADV GFX1150)\n");
        let (result, out) = install_llama(&bench, devices);
        result.unwrap();
        assert_eq!(
            out,
            "+ sudo pacman -S --needed llama-cpp\n\
             Available devices:\n  Vulkan0: AMD Radeon 890M (RADV GFX1150)\n\
             CONFIRMED llama-cpp-vulkan\n"
        );
        assert!(marker.is_file());
        assert_eq!(mode(&marker), 0o600);
    }

    #[test]
    fn no_vulkan_device_removes_the_marker_and_stops_the_rite() {
        let failing = Output {
            code: 1,
            stdout: "  Vulkan0: AMD Radeon\n".to_string(),
            ..Output::default()
        };
        for devices in [listing("Available devices:\n  CPU: AMD Ryzen\n"), failing] {
            let bench = bench();
            let marker = bench.files.home().join(VULKAN_MARKER);
            std::fs::create_dir_all(marker.parent().unwrap()).unwrap();
            std::fs::write(&marker, "").unwrap();
            let (result, out) = install_llama(&bench, devices);
            assert_eq!(
                result.unwrap_err().to_string(),
                "The Vulkan build was installed, but no working Vulkan device was detected; check Ryoku/CachyOS GPU drivers before rerunning"
            );
            assert!(!marker.exists());
            assert!(!out.contains("CONFIRMED"), "{out}");
        }
    }

    #[test]
    fn a_missing_llama_cli_stops_the_rite() {
        let bench = bench();
        let mut runner = RecordingRunner::new();
        runner.reply(&["pacman", "-Qq"], listing("llama-cpp\n"));
        let (result, _) = run_on(&bench, &[Step::App(llama())], &mut runner);
        assert_eq!(
            result.unwrap_err().to_string(),
            "Required executable is missing: llama-cli"
        );
    }

    #[test]
    fn commands_are_echoed_and_run_on_the_terminal() {
        let mut runner = RecordingRunner::new();
        let steps = [Step::Dependency("uv".to_string()), Step::Flathub];
        let (result, out) = run(&steps, &mut runner);
        result.unwrap();
        assert_eq!(
            out,
            "+ sudo pacman -S --needed uv\n\
             + flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo\n"
        );
        assert_eq!(
            runner.commands(),
            [
                "sudo pacman -S --needed uv",
                "flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo",
            ]
        );
        assert!(runner.calls.iter().all(|call| !call.capture));
    }

    #[test]
    fn a_failing_command_stops_the_rite() {
        let mut runner = RecordingRunner::new();
        runner.reply(
            &["sudo"],
            Output {
                code: 1,
                ..Output::default()
            },
        );
        let steps = [Step::Dependency("uv".to_string()), Step::Flathub];
        let (result, out) = run(&steps, &mut runner);
        assert_eq!(
            result.unwrap_err().to_string(),
            "Command failed with exit 1; stopped without marking it installed"
        );
        assert_eq!(out, "+ sudo pacman -S --needed uv\n");
        assert_eq!(runner.calls.len(), 1);
    }

    #[test]
    fn ctrl_c_stops_the_rite_after_the_running_command() {
        let mut runner = RecordingRunner::new();
        runner.caught = true;
        runner.interrupt_at = Some(1);
        let steps = [Step::Dependency("uv".to_string()), Step::Flathub];
        let (result, out) = run(&steps, &mut runner);
        assert!(matches!(result, Err(Error::Interrupted)));
        assert_eq!(out, "+ sudo pacman -S --needed uv\n");
        assert_eq!(runner.calls.len(), 1);
    }

    #[test]
    fn a_binding_catches_ctrl_c_once_it_holds_the_lock() {
        let (root, files) = home();
        let mut runner = RecordingRunner::new();
        bind(&files, root.path(), &[], false, &mut runner)
            .0
            .unwrap();
        assert!(runner.caught);
    }

    fn mode(path: &std::path::Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn the_lock_is_private_and_excludes_a_second_rite() {
        let (root, files) = home();
        let held = lock(&files).unwrap();
        let path = root.path().join(LOCK);
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(path.parent().unwrap()), 0o700);
        let second = lock(&files).unwrap_err();
        assert_eq!(second.to_string(), LOCK_HELD);
        drop(held);
        lock(&files).expect("a finished rite releases the lock");
    }

    #[test]
    fn the_lock_never_follows_a_symlink() {
        let (root, files) = home();
        let state = root.path().join(".local/state/hallow");
        std::fs::create_dir_all(&state).unwrap();
        let elsewhere = root.path().join("elsewhere");
        std::os::unix::fs::symlink(&elsewhere, state.join("lock")).unwrap();
        let error = lock(&files).unwrap_err();
        assert!(
            error.to_string().starts_with("Refusing symlink: "),
            "{error}"
        );
        assert!(!elsewhere.exists());
    }
}
