//! Which files to read when the command line has a folder.

use crate::gitignore::Ignored;
use crate::language::Language;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Folders with code of others, or made by a program.
const SKIPPED_FOLDERS: &[&str] = &["node_modules", "vendor", "third_party", "target", "dist", "build"];
const GENERATED_MARKS: &[&str] = &["DO NOT EDIT", "@generated"];
/// Go, protobuf and others put the mark in the first lines.
const LINES_WITH_MARK: usize = 20;

/// The files of a known language in a folder, in order. Hidden ones, links and those that Git ignores
/// are left out.
pub fn in_folder(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let (mut ignored, path) = Ignored::above(folder);
    let mut found = Vec::new();
    find(folder, &path, &mut ignored, &mut found)?;
    Ok(found)
}

/// `path` is the one of the folder from the root of the repository, with a `/` at the end.
fn find(folder: &Path, path: &str, ignored: &mut Ignored, found: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut entries = fs::read_dir(folder)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    ignored.enter(folder, path);
    for entry in entries {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let kind = entry.file_type()?;
        let is_folder = kind.is_dir() && !SKIPPED_FOLDERS.contains(&name.as_ref());
        let is_code = kind.is_file() && Language::of_file(&entry.path()).is_some();
        let entry_path = format!("{path}{name}");
        if name.starts_with('.') || !(is_folder || is_code) || ignored.contains(&entry_path, is_folder) {
            continue;
        }
        if is_folder {
            find(&entry.path(), &format!("{entry_path}/"), ignored, found)?;
        } else {
            found.push(entry.path());
        }
    }
    ignored.leave();
    Ok(())
}

pub fn is_generated(source: &str) -> bool {
    source.lines().take(LINES_WITH_MARK).any(|line| GENERATED_MARKS.iter().any(|mark| line.contains(mark)))
}
