//! `.editorconfig` and `.gitignore`.

mod common;

use common::{command, Folder};
use std::fs;
use std::path::Path;

/// 47 columns.
const LONG: &str = "// Gives the first value that the caller wants.\n";
const WRAPPED_AT_40: &str = "// Gives the first value that the caller\n// wants.\n";

fn wrap(options: &[&str], path: &Path) {
    let output = command().args(options).arg(path).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn the_width_is_the_one_of_the_editorconfig_that_is_closest() {
    let folder = Folder::new("editorconfig");
    folder.write(".editorconfig", "root = true\n[*]\nmax_line_length = 40\n[*.go]\nmax_line_length = 60\n");
    folder.write("own/.editorconfig", "[{a,b}.go]\nmax_line_length = 40\n");
    let files = ["a.rs", "a.go", "own/a.go", "own/c.go"].map(|name| folder.write(name, LONG));
    wrap(&[], &folder.0);
    assert_eq!(files.map(|file| read(&file)), [WRAPPED_AT_40, LONG, WRAPPED_AT_40, LONG]);
}

#[test]
fn an_option_wins_over_editorconfig() {
    let folder = Folder::new("editorconfig_option");
    folder.write(".editorconfig", "root = true\n[*]\nmax_line_length = 60\n");
    let file = folder.write("a.go", LONG);
    wrap(&[], &file);
    assert_eq!(read(&file), LONG);
    wrap(&["-w", "40"], &file);
    assert_eq!(read(&file), WRAPPED_AT_40);
}

#[test]
fn an_option_can_have_its_value_after_an_equals_sign() {
    let folder = Folder::new("equals_sign");
    let file = folder.write("width=1.go", LONG);
    wrap(&["--width=40", "--tab-width=8"], &file);
    assert_eq!(read(&file), WRAPPED_AT_40);
}

#[test]
fn a_tab_has_the_columns_of_editorconfig() {
    let folder = Folder::new("editorconfig_tab");
    folder.write(".editorconfig", "root = true\n[*]\nindent_size = 8\nmax_line_length = 52\n");
    let file = folder.write("a.go", &format!("\t{LONG}"));
    wrap(&["--tab-width", "4"], &file);
    assert_eq!(read(&file), format!("\t{LONG}"));
    wrap(&[], &file);
    assert_eq!(read(&file), "\t// Gives the first value that the caller\n\t// wants.\n");
}

#[test]
fn a_file_without_limit_does_not_change() {
    let folder = Folder::new("editorconfig_off");
    folder.write(".editorconfig", "root = true\n[*]\nmax_line_length = off\n");
    let long = LONG.replace("wants", "wants, in a line that is longer than the usual limit of 80 columns");
    let file = folder.write("a.go", &long);
    wrap(&["--fill"], &file);
    assert_eq!(read(&file), long);
}

#[test]
fn a_folder_is_read_without_what_git_ignores() {
    let folder = Folder::new("gitignore");
    folder.write(".git/info/exclude", "excluded.go\n");
    folder.write(".gitignore", "*.gen.go\n/out/\n");
    folder.write("src/.gitignore", "!keep.gen.go\n");
    let ignored = ["a.gen.go", "out/a.go", "src/b.gen.go", "src/excluded.go"].map(|name| folder.write(name, LONG));
    let own = ["src/a.go", "src/keep.gen.go", "src/out/a.go"].map(|name| folder.write(name, LONG));
    wrap(&["-w", "40"], &folder.0.join("src"));
    wrap(&["-w", "40"], &folder.0);
    assert_eq!(ignored.each_ref().map(|file| read(file)), [LONG; 4]);
    assert_eq!(own.map(|file| read(&file)), [WRAPPED_AT_40; 3]);
    // A file with its name in the command is not a mistake.
    wrap(&["-w", "40"], &ignored[0]);
    assert_eq!(read(&ignored[0]), WRAPPED_AT_40);
}
