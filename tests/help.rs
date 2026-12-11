use std::process::Command;

fn hallow(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_hallow"))
        .args(args)
        .output()
        .expect("the hallow binary runs")
}

#[test]
fn help_exits_zero_and_points_to_the_python_rite() {
    let output = hallow(&["--help"]);
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("./setup.sh"));
    assert!(output.stderr.is_empty());
}

#[test]
fn anything_else_is_refused_with_exit_code_two() {
    for args in [&[][..], &["--bind"][..], &["--help", "--bind"][..]] {
        let output = hallow(args);
        assert_eq!(output.status.code(), Some(2), "args: {args:?}");
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.starts_with("ERROR: "), "stderr: {stderr}");
    }
}
