//! Binding (#127): `Setup.apply()`. Take the setup lock, plan again inside it,
//! refuse if anything new blocks, then run each step in order. Package-manager
//! (#128) and archive (#129) installs are confirmed before the rite moves on.

use crate::archives;
use crate::catalog::Entry;
use crate::cli::Intent;
use crate::env::{Env, Vars};
use crate::fetch::Fetcher;
use crate::files::{Error, Files, Result};
use crate::managers::{self, Detector};
use crate::plan::{Planner, Step};
use crate::pyfmt;
use crate::report;
use crate::runner::{self, Runner};
use rustix::fs::OFlags;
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

/// Steps whose binding is still to be ported, and the issue porting each.
fn unported(step: &Step) -> Option<&'static str> {
    match step {
        Step::Dependency(_) | Step::Flathub => None,
        // Its Vulkan smoke check is ported with #132.
        Step::App(entry) if entry.id() == "llama-cpp-vulkan" => Some("#132"),
        Step::App(_) | Step::ReceiptMigrate(_) => None,
        Step::File { .. } | Step::BatCache | Step::GitDeltaConfig => Some("#130"),
    }
}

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
        let preserved = std::mem::take(&mut planner.preserved);
        // The binding confirms installs against the state planning read.
        let mut detector = planner.into_detector();
        // Refuse before anything runs, so an unported step never leaves a
        // rite half bound.
        if let Some((step, issue)) = steps
            .iter()
            .find_map(|step| unported(step).map(|issue| (step, issue)))
        {
            return Err(Error::Safety(format!(
                "binding {} steps is not ported yet ({issue}); run ./setup.sh",
                step.kind()
            )));
        }
        run_steps(&steps, &mut detector, fetcher, self.color, out, err)?;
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
/// stops because of Ctrl-C (a download, say) reports the interrupt.
fn run_steps(
    steps: &[Step],
    detector: &mut Detector,
    fetcher: &mut dyn Fetcher,
    color: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<()> {
    for step in steps {
        if detector.runner().0.interrupted() {
            return Err(Error::Interrupted);
        }
        let result = run_step(step, detector, fetcher, color, out, err);
        if detector.runner().0.interrupted() {
            return Err(Error::Interrupted);
        }
        result?;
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
        step => Err(Error::Safety(format!(
            "binding {} steps is not ported yet",
            step.kind()
        ))),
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
        let env = machine(files, bin);
        let vars = env.command_vars(files.home());
        let intent = Intent {
            apps_only: !theme,
            ..Intent::default()
        };
        let binding = Binding {
            env: &env,
            files,
            vars: &vars,
            intent: &intent,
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
    fn unported_steps_are_refused_before_anything_runs() {
        let (root, files) = home();
        tool(root.path(), "pacman");
        let mut runner = RecordingRunner::new();
        let (result, out) = bind(
            &files,
            root.path(),
            &[pacman_entry("ncdu")],
            true,
            &mut runner,
        );
        assert_eq!(
            result.unwrap_err().to_string(),
            "binding file steps is not ported yet (#130); run ./setup.sh"
        );
        assert!(out.contains("INSTALL ncdu via pacman: ncdu\n"), "{out}");
        assert!(
            runner.calls.iter().all(|call| call.capture),
            "only queries ran"
        );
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

    fn run_on(bench: &Bench, steps: &[Step], runner: &mut RecordingRunner) -> (Result<()>, String) {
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

    fn run(steps: &[Step], runner: &mut RecordingRunner) -> (Result<()>, String) {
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

    #[test]
    fn the_vulkan_check_waits_for_its_port() {
        let archive = entry(json!({"id": "omp", "method": "archive"}));
        assert_eq!(unported(&Step::App(archive)), None);
        let vulkan = entry(json!({"id": "llama-cpp-vulkan", "method": "pacman"}));
        assert_eq!(unported(&Step::App(vulkan)), Some("#132"));
        assert_eq!(unported(&Step::App(pacman_entry("ncdu"))), None);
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
