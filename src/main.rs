use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod block;
mod code;
mod directive;
mod docstring;
mod files;
mod language;
mod options;
mod prose;
mod rewrite;
mod scan;
mod sentence;
mod shape;
mod words;
mod wrap;

use language::Language;
use options::{Action, Options, HELP};

const VERSION: &str = concat!("commentwrap ", env!("CARGO_PKG_VERSION"), "\n");
const WOULD_CHANGE: u8 = 1;
const FAILURE: u8 = 2;

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("commentwrap: {message}");
            ExitCode::from(FAILURE)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let options = match options::parse(std::env::args().skip(1))? {
        Action::Help => return print(HELP).map(|()| ExitCode::SUCCESS),
        Action::Version => return print(VERSION).map(|()| ExitCode::SUCCESS),
        Action::Wrap(options) => options,
    };
    if options.paths.is_empty() {
        return wrap_input(&options);
    }
    wrap_files(&options)
}

fn wrap_input(options: &Options) -> Result<ExitCode, String> {
    if io::stdin().is_terminal() {
        return Err("give it a file or a folder: commentwrap src/".to_string());
    }
    let language = options.language.ok_or("--lang is needed to read the standard input: --lang rust")?;
    let mut source = String::new();
    io::stdin().read_to_string(&mut source).map_err(|error| error.to_string())?;
    let new = wrap_source(&source, language, options)?;
    if options.check {
        return Ok(ExitCode::from(if new == source { 0 } else { WOULD_CHANGE }));
    }
    print(&new).map(|()| ExitCode::SUCCESS)
}

/// One file that fails does not stop the others.
fn wrap_files(options: &Options) -> Result<ExitCode, String> {
    let mut changed = 0;
    let mut has_failed = false;
    for path in &options.paths {
        for file in files_of(path)? {
            match wrap_file(&file, path.is_dir(), options) {
                Ok(true) => {
                    changed += 1;
                    print(&format!("{}\n", file.display()))?;
                }
                Ok(false) => {}
                Err(message) => {
                    // A folder can have templates that are not really of the language of their
                    // name.
                    has_failed |= !path.is_dir();
                    eprintln!("commentwrap: {}: {message}", file.display());
                }
            }
        }
    }
    let verb = if options.check { "would change" } else { "changed" };
    eprintln!("{changed} {} {verb}", if changed == 1 { "file" } else { "files" });
    if has_failed {
        return Ok(ExitCode::from(FAILURE));
    }
    Ok(ExitCode::from(if options.check && changed > 0 { WOULD_CHANGE } else { 0 }))
}

fn files_of(path: &Path) -> Result<Vec<PathBuf>, String> {
    if path.is_dir() {
        return files::in_folder(path).map_err(|error| format!("{}: {error}", path.display()));
    }
    Ok(vec![path.to_path_buf()])
}

/// `true` if the file changed, or would change with `--check`.
fn wrap_file(file: &Path, is_from_folder: bool, options: &Options) -> Result<bool, String> {
    let language = Language::of_file(file).or(options.language).ok_or("its language is not known. See --lang")?;
    let source = fs::read_to_string(file).map_err(|error| error.to_string())?;
    if is_from_folder && files::is_generated(&source) {
        return Ok(false);
    }
    let new = wrap_source(&source, language, options)?;
    if new == source {
        return Ok(false);
    }
    if !options.check {
        fs::write(file, new).map_err(|error| error.to_string())?;
    }
    Ok(true)
}

fn wrap_source(source: &str, language: &Language, options: &Options) -> Result<String, String> {
    rewrite::rewrite(source, language, &options.limits).map_err(|unfinished| {
        let line = source[..unfinished.start].lines().count().max(1);
        format!("not changed, because what starts in line {line} has no end")
    })
}

/// Writes the result. `commentwrap ... | head -1` closes the pipe early, and that is not a failure.
fn print(text: &str) -> Result<(), String> {
    let mut output = io::stdout();
    match output.write_all(text.as_bytes()).and_then(|()| output.flush()) {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => std::process::exit(0),
        written => written.map_err(|error| error.to_string()),
    }
}
