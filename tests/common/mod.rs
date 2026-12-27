//! Runs the program with a text in its standard input.

use std::io::Write;
use std::process::{Command, Output, Stdio};

pub fn command() -> Command {
    Command::new(env!("CARGO_BIN_EXE_commentwrap"))
}

pub fn run(arguments: &[&str], input: &str) -> Output {
    let mut child =
        command().args(arguments).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    // A wrong option ends the program before it reads.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    child.wait_with_output().unwrap()
}

/// The text after wrapping at 40 columns.
pub fn wrapped(language: &str, input: &str) -> String {
    let output = run(&["--lang", language, "--width", "40"], input);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
}

pub fn assert_unchanged(language: &str, input: &str) {
    assert_eq!(wrapped(language, input), input);
}
