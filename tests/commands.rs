//! Runs the program as a person or a CI job would.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A folder of its own for each test, deleted at the end.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn command() -> Command {
    Command::new(env!("CARGO_BIN_EXE_commentwrap"))
}

fn run(arguments: &[&str], input: &str) -> Output {
    let mut child =
        command().args(arguments).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    // A wrong option ends the program before it reads.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    child.wait_with_output().unwrap()
}

/// The text after wrapping at 40 columns.
fn wrapped(language: &str, input: &str) -> String {
    let output = run(&["--lang", language, "--width", "40"], input);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
}

fn assert_unchanged(language: &str, input: &str) {
    assert_eq!(wrapped(language, input), input);
}

#[test]
fn a_long_line_becomes_several_with_the_same_mark() {
    assert_eq!(
        wrapped("rust", "    /// Gives the first value that the caller asked for.\n    fn a() {}\n"),
        "    /// Gives the first value that the\n    /// caller asked for.\n    fn a() {}\n"
    );
    assert_eq!(
        wrapped("python", "# Gives the first value that the caller asked for.\n"),
        "# Gives the first value that the caller\n# asked for.\n"
    );
}

#[test]
fn what_does_not_fit_goes_to_the_next_line_of_the_same_paragraph() {
    assert_eq!(
        wrapped("go", "// This line of the text is a little too long and\n// goes on here.\n//\n// Another one.\n"),
        "// This line of the text is a little too\n// long and goes on here.\n//\n// Another one.\n"
    );
}

#[test]
fn a_break_that_the_author_wanted_stays() {
    let input = "# Short line.\n# this one is a little too long for the width.\n# Last line.\n";
    let output = "# Short line.\n# this one is a little too long for the\n# width.\n# Last line.\n";
    assert_eq!(wrapped("yaml", input), output);
}

#[test]
fn a_block_comment_in_one_line_opens_only_if_it_does_not_fit() {
    assert_eq!(
        wrapped("ts", "  /** The name that the page shows to the visitors. */\n  a: string;\n"),
        "  /**\n   * The name that the page shows to the\n   * visitors.\n   */\n  a: string;\n"
    );
    assert_unchanged("ts", "/** The name. */\n");
}

#[test]
fn lists_and_tags_keep_their_indentation() {
    let input = "\
/**
 * @param {string} name the name that the page shows
 * - one item that is too long for the line
 */
";
    let output = "\
/**
 * @param {string} name the name that
 *   the page shows
 * - one item that is too long for the
 *   line
 */
";
    assert_eq!(wrapped("js", input), output);
}

#[test]
fn code_tables_and_drawings_do_not_change() {
    assert_unchanged("rust", "/// ```\n/// let a = first_function(second_function(1, 2));\n/// ```\n");
    assert_unchanged("js", "// const a = firstFunction(secondFunction(1, 2));\n");
    assert_unchanged("js", "/**\n * @example\n * call the function with the name and the page\n */\n");
    assert_unchanged("rust", "/// | the first column | the second column of it |\n");
    assert_unchanged("go", "// client ---> the server of the page ---> database\n");
    assert_unchanged("yaml", "# image: registry.example.com/team/project/image:latest\n");
}

#[test]
fn comments_for_other_programs_do_not_change() {
    assert_unchanged("ts", "// eslint-disable-next-line no-console, no-alert, no-eval\n");
    assert_unchanged("python", "# noqa: E501 because this line is really too long\n");
    assert_unchanged("go", "//go:generate stringer -type=Pill -output=pill_string.go\n");
    assert_unchanged("shell", "#!/usr/bin/env -S bash -euo pipefail -o errtrace\n");
    assert_unchanged("c", "/* Copyright 2026 The authors of this long program */\n");
}

#[test]
fn text_inside_a_string_does_not_change() {
    assert_unchanged("python", "a = \"\"\"\n# This is text of the program, and not a comment.\n\"\"\"\n");
    assert_unchanged("shell", "cat <<END\n# This is text of the program, and not a comment.\nEND\n");
    assert_unchanged("yaml", "run: |\n  # This is text of the program, and not a comment.\n");
}

#[test]
fn code_with_spaces_is_one_word_and_no_line_starts_like_a_list() {
    assert_eq!(
        wrapped("rust", "/// This text of mine has `a code with spaces`.\n"),
        "/// This text of mine has\n/// `a code with spaces`.\n"
    );
    assert_eq!(
        wrapped("js", "// It is the same since version number 2. Then it changed.\n"),
        "// It is the same since version\n// number 2. Then it changed.\n"
    );
}

#[test]
fn windows_line_ends_stay() {
    assert_eq!(
        wrapped("c", "// Gives the first value that the caller wants.\r\nint a;\r\n"),
        "// Gives the first value that the caller\r\n// wants.\r\nint a;\r\n"
    );
    // A file with the two kinds.
    assert_unchanged("c", "// One line.\r\n// Another.\nint a;\n");
}

#[test]
fn fill_joins_short_lines() {
    let output = run(&["--lang", "go", "--fill"], "// One line that is\n// short, and\n// another.\n");
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "// One line that is short, and another.\n");
}

#[test]
fn a_folder_is_rewritten_without_what_others_wrote() {
    let folder = Folder::new("folder");
    let long = "// Gives the first value that the caller wants.\n";
    let own = folder.write("src/own.go", long);
    let others = folder.write("vendor/others.go", long);
    let generated = folder.write("src/made.go", &format!("// Code generated by a tool. DO NOT EDIT.\n\n{long}"));
    let output = command().args(["-w", "40"]).arg(&folder.0).output().unwrap();
    assert!(output.status.success());
    assert_eq!(fs::read_to_string(own).unwrap(), "// Gives the first value that the caller\n// wants.\n");
    assert_eq!(fs::read_to_string(others).unwrap(), long);
    assert!(fs::read_to_string(generated).unwrap().ends_with(long));
}

#[test]
fn check_changes_nothing_and_fails() {
    let folder = Folder::new("check");
    let long = "// Gives the first value that the caller wants.\n";
    let file = folder.write("a.go", long);
    let check = |width: &str| command().args(["--check", "-w", width]).arg(&file).output().unwrap().status.code();
    assert_eq!(check("40"), Some(1));
    assert_eq!(fs::read_to_string(&file).unwrap(), long);
    assert_eq!(check("80"), Some(0));
}

#[test]
fn wrong_use_is_explained() {
    let message = |arguments: &[&str]| {
        let output = run(arguments, "a");
        assert_eq!(output.status.code(), Some(2));
        String::from_utf8(output.stderr).unwrap()
    };
    assert!(message(&["--widht", "3"]).contains("unknown option '--widht'"));
    assert!(message(&["--lang", "cobol"]).contains("--lang needs one of these: c, cpp, go"));
    assert!(message(&["-w", "no"]).contains("-w needs a number"));
    assert!(message(&["--lang", "go", "-w"]).contains("-w needs a number"));
}

#[test]
fn a_string_without_end_changes_nothing() {
    let output = run(&["--lang", "go", "-w", "20"], "a := 1\nb := `text\n// a comment that is long\n");
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8(output.stderr).unwrap().contains("what starts in line 2 has no end"));
}

#[test]
fn text_next_to_code_is_wrapped_and_the_code_is_not() {
    assert_eq!(
        wrapped("yaml", "# This is the text that explains the setting below.\n# limits:\n#   cpu: 100m\n"),
        "# This is the text that explains the\n# setting below.\n# limits:\n#   cpu: 100m\n"
    );
}
