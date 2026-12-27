//! The command line.

use crate::language::Language;
use std::path::PathBuf;

pub const HELP: &str = "\
Wrap the code comments that are too long, without touching the code.

  commentwrap src/                    rewrite the files of a folder
  commentwrap --check src/            only say which ones would change, for CI
  commentwrap --lang rust < main.rs   from a pipe or an editor

Usage: commentwrap [OPTIONS] [FILE|FOLDER...]

  -w, --width N        the longest line, with its indentation (.editorconfig, or 80)
      --tab-width N    the columns of a tab (.editorconfig, or 4)
      --fill           also join the lines that are too short
      --check          change nothing, and exit with 1 if a file would change
      --lang NAME      the language of the standard input, such as rust or ts
  -h, --help
  -V, --version

A folder is read without its hidden files, those that Git ignores, node_modules, vendor, third_party,
target, dist, build and generated files.
";

const OPTIONS_WITH_VALUE: &[&str] = &["--width", "--tab-width", "--lang"];

#[derive(Debug)]
pub enum Action {
    Help,
    Version,
    Wrap(Options),
}

#[derive(Debug, Default)]
pub struct Options {
    pub paths: Vec<PathBuf>,
    pub width: Option<usize>,
    pub tab_width: Option<usize>,
    pub fill: bool,
    pub check: bool,
    pub language: Option<&'static Language>,
}

pub fn parse(arguments: impl Iterator<Item = String>) -> Result<Action, String> {
    let mut options = Options::default();
    let mut arguments = arguments.flat_map(separated);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "-h" | "--help" => return Ok(Action::Help),
            "-V" | "--version" => return Ok(Action::Version),
            "-w" | "--width" => options.width = Some(number(&argument, arguments.next())?),
            "--tab-width" => options.tab_width = Some(number(&argument, arguments.next())?),
            "--fill" => options.fill = true,
            "--check" => options.check = true,
            "--lang" => options.language = Some(language(arguments.next())?),
            option if option.starts_with('-') => {
                return Err(format!("unknown option '{option}'. See commentwrap --help"));
            }
            path => options.paths.push(PathBuf::from(path)),
        }
    }
    Ok(Action::Wrap(options))
}

/// `--width=100` is `--width 100`. The name of a file can have a `=` too.
fn separated(argument: String) -> Vec<String> {
    match argument.split_once('=') {
        Some((option, value)) if OPTIONS_WITH_VALUE.contains(&option) => vec![option.to_string(), value.to_string()],
        _ => vec![argument],
    }
}

fn number(option: &str, value: Option<String>) -> Result<usize, String> {
    let number = value.and_then(|value| value.parse().ok()).filter(|&number| number > 0);
    number.ok_or(format!("{option} needs a number, such as {option} 100"))
}

fn language(name: Option<String>) -> Result<&'static Language, String> {
    let known = name.and_then(|name| Language::named(&name));
    known.ok_or(format!("--lang needs one of these: {}", Language::names()))
}
