//! Running commands (#117): the real runner, a recording fake for tests, and
//! `Setup.run`'s lookup-then-run with its missing-executable error. During a
//! binding the runner also notices Ctrl-C (#127).

use crate::env::{self, Vars};
use crate::files::{self, Error};
use std::ffi::OsStr;
use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

/// How a command ended.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Output {
    /// The exit code, or minus the signal number when a signal ended it, as
    /// Python's `returncode` reports.
    pub code: i32,
    /// Captured standard output; empty when stdio was inherited.
    pub stdout: String,
    /// Captured standard error; empty when stdio was inherited.
    pub stderr: String,
}

/// Runs commands.
pub trait Runner {
    /// Run `program` with `args` and exactly the environment `vars`. With
    /// `capture`, collect stdout and stderr as UTF-8 text; otherwise inherit the
    /// terminal, so prompts such as sudo's work.
    fn run(
        &mut self,
        program: &Path,
        args: &[String],
        vars: &Vars,
        capture: bool,
    ) -> io::Result<Output>;

    /// From now on, let Ctrl-C stop only the command running on the
    /// terminal, and remember it so the rite stops after that command.
    fn catch_interrupts(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Whether Ctrl-C was pressed since `catch_interrupts`.
    fn interrupted(&self) -> bool {
        false
    }
}

/// Set by the SIGINT handler; never cleared, since an interrupted rite ends.
static INTERRUPTED: AtomicBool = AtomicBool::new(false);

extern "C" fn record_interrupt(_signal: libc::c_int) {
    INTERRUPTED.store(true, Ordering::SeqCst);
}

/// The real runner: `subprocess.run`.
#[derive(Debug, Default)]
pub struct ProcessRunner;

impl Runner for ProcessRunner {
    fn run(
        &mut self,
        program: &Path,
        args: &[String],
        vars: &Vars,
        capture: bool,
    ) -> io::Result<Output> {
        let mut command = Command::new(program);
        command.args(args).env_clear().envs(vars);
        let code = |status: std::process::ExitStatus| {
            status
                .code()
                .unwrap_or_else(|| -status.signal().unwrap_or(0))
        };
        if !capture {
            let status = command
                .stdin(Stdio::inherit())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit())
                .status()?;
            return Ok(Output {
                code: code(status),
                ..Output::default()
            });
        }
        let output = command.stdin(Stdio::inherit()).output()?;
        let text = |bytes: Vec<u8>| {
            String::from_utf8(bytes)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
        };
        Ok(Output {
            code: code(output.status),
            stdout: text(output.stdout)?,
            stderr: text(output.stderr)?,
        })
    }

    /// Ctrl-C reaches every process in the terminal's foreground group: the
    /// command stops as it would anyway, and Hallow, instead of dying with
    /// it, records the interrupt. A handler (not `SIG_IGN`) is reset by
    /// `exec`, so commands still get the default Ctrl-C.
    fn catch_interrupts(&mut self) -> io::Result<()> {
        // SAFETY: the handler only stores to an atomic, which is
        // async-signal-safe, and the action is fully initialized.
        let status = unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = record_interrupt as extern "C" fn(libc::c_int) as usize;
            action.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut action.sa_mask);
            libc::sigaction(libc::SIGINT, &action, std::ptr::null_mut())
        };
        if status != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    fn interrupted(&self) -> bool {
        INTERRUPTED.load(Ordering::SeqCst)
    }
}

/// One command a [`RecordingRunner`] was asked to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub capture: bool,
    pub vars: Vars,
}

/// A fake runner for tests: records every call and replies with the output
/// scripted for the longest matching command prefix, or success otherwise.
#[derive(Debug, Default)]
pub struct RecordingRunner {
    pub calls: Vec<Call>,
    replies: Vec<(Vec<String>, Output)>,
    /// Whether `catch_interrupts` was called.
    pub caught: bool,
    /// Pretend Ctrl-C was pressed during this many-th call (from 1), once
    /// interrupts are caught.
    pub interrupt_at: Option<usize>,
}

impl RecordingRunner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reply with `output` to commands whose arguments (after the program
    /// name) start with `prefix`.
    pub fn reply(&mut self, prefix: &[&str], output: Output) -> &mut Self {
        self.replies
            .push((prefix.iter().map(|part| part.to_string()).collect(), output));
        self
    }

    /// The program names and arguments run so far, as `name arg arg ...`.
    pub fn commands(&self) -> Vec<String> {
        self.calls
            .iter()
            .map(|call| {
                let name = call
                    .program
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                std::iter::once(name)
                    .chain(call.args.iter().cloned())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    }
}

impl Runner for RecordingRunner {
    fn run(
        &mut self,
        program: &Path,
        args: &[String],
        vars: &Vars,
        capture: bool,
    ) -> io::Result<Output> {
        self.calls.push(Call {
            program: program.to_path_buf(),
            args: args.to_vec(),
            capture,
            vars: vars.clone(),
        });
        let name = program
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let command: Vec<String> = std::iter::once(name).chain(args.iter().cloned()).collect();
        let reply = self
            .replies
            .iter()
            .filter(|(prefix, _)| command.starts_with(prefix))
            .max_by_key(|(prefix, _)| prefix.len())
            .map(|(_, output)| output.clone())
            .unwrap_or_default();
        Ok(reply)
    }

    fn catch_interrupts(&mut self) -> io::Result<()> {
        self.caught = true;
        Ok(())
    }

    fn interrupted(&self) -> bool {
        self.caught
            && self
                .interrupt_at
                .is_some_and(|call| self.calls.len() >= call)
    }
}

/// `Setup.run`: find `argv[0]` on the `PATH` in `vars`, then run it with
/// exactly `vars`. A missing executable stops with Python's message, and
/// Ctrl-C during the command stops the rite once it returns.
pub fn run(
    runner: &mut dyn Runner,
    vars: &Vars,
    argv: &[&str],
    capture: bool,
) -> files::Result<Output> {
    let (name, args) = argv.split_first().expect("a command has a name");
    let path = vars
        .get(OsStr::new("PATH"))
        .map(|path| path.as_os_str())
        .unwrap_or_default();
    let Some(program) = env::which(name, path) else {
        return Err(Error::Safety(format!(
            "Required executable is missing: {name}"
        )));
    };
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let output = runner.run(&program, &args, vars, capture)?;
    if runner.interrupted() {
        return Err(Error::Interrupted);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    fn vars(path: &str) -> Vars {
        [(OsString::from("PATH"), OsString::from(path))]
            .into_iter()
            .collect()
    }

    fn shell(script: &str) -> io::Result<Output> {
        ProcessRunner.run(
            Path::new("/bin/sh"),
            &["-c".to_string(), script.to_string()],
            &vars("/usr/bin:/bin"),
            true,
        )
    }

    #[test]
    fn captured_output_and_exit_codes() {
        let output = shell("echo out; echo err >&2; exit 3").unwrap();
        assert_eq!(
            output,
            Output {
                code: 3,
                stdout: "out\n".to_string(),
                stderr: "err\n".to_string()
            }
        );
    }

    #[test]
    fn a_signal_is_a_negative_code_like_python() {
        assert_eq!(shell("kill -9 $$").unwrap().code, -9);
    }

    #[test]
    fn the_environment_is_exactly_vars() {
        let mut given = vars("/usr/bin:/bin");
        given.insert("HALLOW_SEAM".into(), "yes".into());
        let output = ProcessRunner
            .run(Path::new("/usr/bin/env"), &[], &given, true)
            .unwrap();
        let mut lines: Vec<&str> = output.stdout.lines().collect();
        lines.sort();
        assert_eq!(lines, ["HALLOW_SEAM=yes", "PATH=/usr/bin:/bin"]);
    }

    #[test]
    fn invalid_utf8_output_is_an_error() {
        let error = shell("printf '\\377'").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn run_finds_the_program_on_path_or_stops() {
        let mut runner = RecordingRunner::new();
        runner.reply(
            &["sh", "-c"],
            Output {
                code: 7,
                ..Output::default()
            },
        );
        let output = run(
            &mut runner,
            &vars("/usr/bin:/bin"),
            &["sh", "-c", "true"],
            true,
        )
        .unwrap();
        assert_eq!(output.code, 7);
        assert_eq!(runner.commands(), ["sh -c true"]);
        assert!(runner.calls[0].program.is_absolute());
        let missing = run(&mut runner, &vars("/nonexistent"), &["pacman", "-Qq"], true);
        assert_eq!(
            missing.unwrap_err().to_string(),
            "Required executable is missing: pacman"
        );
        assert_eq!(runner.calls.len(), 1, "nothing ran");
    }

    #[test]
    fn ctrl_c_during_a_command_is_caught_and_stops_the_rite() {
        // The only test that raises SIGINT in this process, so the only one
        // that reads the real runner's flag. The test harness is
        // multithreaded, so another thread may take the signal; the command
        // lingers to let the handler run before it returns. (Hallow itself is
        // single-threaded here, so the handler runs before `wait` returns.)
        let mut runner = ProcessRunner;
        assert!(!runner.interrupted());
        runner.catch_interrupts().unwrap();
        let error = run(
            &mut runner,
            &vars("/usr/bin:/bin"),
            &["sh", "-c", "kill -INT $PPID; sleep 1"],
            false,
        )
        .unwrap_err();
        assert!(matches!(error, Error::Interrupted), "{error}");
        assert!(runner.interrupted());
    }

    #[test]
    fn a_recording_runner_interrupts_only_once_caught() {
        let mut runner = RecordingRunner::new();
        runner.interrupt_at = Some(1);
        let vars = vars("/usr/bin:/bin");
        run(&mut runner, &vars, &["sh"], false).expect("not caught yet");
        runner.catch_interrupts().unwrap();
        let error = run(&mut runner, &vars, &["sh"], false).unwrap_err();
        assert!(matches!(error, Error::Interrupted));
    }

    #[test]
    fn the_longest_matching_reply_wins() {
        let mut runner = RecordingRunner::new();
        let reply = |code| Output {
            code,
            ..Output::default()
        };
        runner
            .reply(&["pnpm"], reply(1))
            .reply(&["pnpm", "list"], reply(2));
        let vars = vars("");
        let mut code = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
            runner
                .run(Path::new("/x/pnpm"), &args, &vars, true)
                .unwrap()
                .code
        };
        assert_eq!(code(&["list", "--global"]), 2);
        assert_eq!(code(&["add"]), 1);
        assert_eq!(runner.calls.len(), 2);
    }
}
