//! End-to-end checks of the mint-warren binary.

use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mint-warren"))
        .args(args)
        .output()
        .expect("the binary starts")
}

#[test]
fn smoke_run_succeeds_and_reports_json() {
    let output = run(&["--smoke"]);
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        text.contains("\"project\":\"mint-warren\""),
        "unexpected output: {text}"
    );
    assert!(
        text.contains("\"sound_bytes\":"),
        "the sounds were not synthesized: {text}"
    );
}

#[test]
fn smoke_run_is_repeatable() {
    assert_eq!(
        run(&["--smoke", "--seed", "5"]).stdout,
        run(&["--smoke", "--seed", "5"]).stdout
    );
}

#[test]
fn unknown_options_exit_with_usage_error() {
    let output = run(&["--definitely-not-an-option"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("USAGE"));
}

#[test]
fn help_and_version_work() {
    assert!(String::from_utf8_lossy(&run(&["--help"]).stdout).contains("arrow keys"));
    assert!(String::from_utf8_lossy(&run(&["--version"]).stdout).starts_with("mint-warren "));
}
