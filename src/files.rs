//! Which files to read when the command line has a folder.

use crate::language::Language;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Folders with code of others, or made by a program.
const SKIPPED_FOLDERS: &[&str] = &["node_modules", "vendor", "third_party", "target", "dist", "build"];
const GENERATED_MARKS: &[&str] = &["DO NOT EDIT", "@generated"];
/// Go, protobuf and others put the mark in the first lines.
const LINES_WITH_MARK: usize = 20;

/// The files of a known language in a folder, in order. Hidden ones and links are left out.
pub fn in_folder(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut entries = fs::read_dir(folder)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    let mut found = Vec::new();
    for entry in entries {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let kind = entry.file_type()?;
        if kind.is_dir() && !name.starts_with('.') && !SKIPPED_FOLDERS.contains(&name.as_ref()) {
            found.extend(in_folder(&entry.path())?);
        } else if kind.is_file() && !name.starts_with('.') && Language::of_file(&entry.path()).is_some() {
            found.push(entry.path());
        }
    }
    Ok(found)
}

pub fn is_generated(source: &str) -> bool {
    source.lines().take(LINES_WITH_MARK).any(|line| GENERATED_MARKS.iter().any(|mark| line.contains(mark)))
}
