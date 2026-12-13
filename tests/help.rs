//! The hallow binary's exit codes and streams while the port is in progress.

use std::process::{Command, Output};

fn hallow(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hallow"))
        .args(args)
        .output()
        .expect("the hallow binary runs")
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[test]
fn help_exits_zero_and_points_to_the_python_rite() {
    let output = hallow(&["--help"]);
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("./setup.sh"));
    assert!(stdout.contains("--bind"), "themed aliases are listed");
    assert!(output.stderr.is_empty());
}

#[test]
fn binding_never_touches_the_real_home() {
    // Off Ryoku, --bind is refused; on Ryoku, nothing is on PATH, so the
    // scrying blocks before the lock. Either way the home stays empty, and
    // a test run on a real Ryoku machine never binds its owner's home.
    let home = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_hallow"))
        .arg("--bind")
        .env_clear()
        .env("HOME", home.path())
        .env("PATH", "")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 0);
}

#[test]
fn combination_errors_exit_two_with_pythons_message() {
    let output = hallow(&["--doctor", "--bind"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(
        stderr(&output)
            .contains("--doctor cannot be combined with selection, apply, or planning options")
    );
}

#[test]
fn unknown_and_abbreviated_flags_exit_two() {
    for args in [&["--nonsense"][..], &["--prof", "terminal"][..]] {
        let output = hallow(args);
        assert_eq!(output.status.code(), Some(2), "args: {args:?}");
        assert!(output.stdout.is_empty());
    }
}
