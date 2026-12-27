//! The files that Git does not look at, according to `.gitignore` and `.git/info/exclude`.

use crate::glob::Glob;
use std::fs;
use std::path::Path;

#[derive(Debug)]
struct Rule {
    glob: Glob,
    /// `!name`, which takes back what another rule ignores.
    is_exception: bool,
    /// `name/`
    is_only_for_folders: bool,
    /// `name`, which is in any folder. With a `/` before its end, it is a path.
    is_only_name: bool,
}

/// The rules of one file.
#[derive(Debug)]
struct Rules {
    /// The bytes of the path of its folder, with the last `/`.
    folder_length: usize,
    rules: Vec<Rule>,
}

/// The rules for a folder, those of the folders above included. Paths have `/` and start at the
/// root of the repository.
#[derive(Debug, Default)]
pub struct Ignored {
    files: Vec<Rules>,
}

impl Ignored {
    /// Reads the rules above a folder. Gives also its path from the root of the repository, or an
    /// empty one if it is not in a repository.
    pub fn above(folder: &Path) -> (Self, String) {
        let mut ignored = Ignored::default();
        let Ok(folder) = fs::canonicalize(folder) else { return (ignored, String::new()) };
        let Some(root) = folder.ancestors().find(|folder| folder.join(".git").exists()) else {
            return (ignored, String::new());
        };
        ignored.add(&root.join(".git/info/exclude"), "");
        let mut parent = root.to_path_buf();
        let mut path = String::new();
        for name in folder.strip_prefix(root).unwrap_or(Path::new("")) {
            ignored.add(&parent.join(".gitignore"), &path);
            parent.push(name);
            path = format!("{path}{}/", name.to_string_lossy());
        }
        (ignored, path)
    }

    /// `path` is the one of the folder, with a `/` at the end, or empty for the root.
    pub fn enter(&mut self, folder: &Path, path: &str) {
        self.add(&folder.join(".gitignore"), path);
    }

    pub fn leave(&mut self) {
        self.files.pop();
    }

    fn add(&mut self, file: &Path, path: &str) {
        let text = fs::read_to_string(file).unwrap_or_default();
        self.files.push(Rules { folder_length: path.len(), rules: text.lines().filter_map(rule).collect() });
    }

    /// The last rule that matches decides, and those of the closest folder come first.
    pub fn contains(&self, path: &str, is_folder: bool) -> bool {
        let rules = self.files.iter().rev().flat_map(|file| {
            let path = &path[file.folder_length..];
            file.rules.iter().rev().filter(move |rule| rule.matches(path, is_folder))
        });
        rules.map(|rule| !rule.is_exception).next().unwrap_or(false)
    }
}

impl Rule {
    fn matches(&self, path: &str, is_folder: bool) -> bool {
        let name = path.rsplit('/').next().unwrap_or(path);
        (is_folder || !self.is_only_for_folders) && self.glob.matches(if self.is_only_name { name } else { path })
    }
}

fn rule(line: &str) -> Option<Rule> {
    let line = without_spaces_at_end(line);
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let pattern = line.strip_prefix('!').unwrap_or(line);
    let path = pattern.strip_suffix('/').unwrap_or(pattern);
    Some(Rule {
        glob: Glob::new(path.strip_prefix('/').unwrap_or(path)),
        is_exception: pattern.len() < line.len(),
        is_only_for_folders: path.len() < pattern.len(),
        is_only_name: !path.contains('/'),
    })
}

/// `name\ ` ends in a space.
fn without_spaces_at_end(line: &str) -> &str {
    let trimmed = line.trim_end();
    if trimmed.ends_with('\\') && trimmed.len() < line.len() {
        &line[..=trimmed.len()]
    } else {
        trimmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ignored(files: &[(&str, &str)]) -> Ignored {
        let rules = |(path, text): &(&str, &str)| Rules {
            folder_length: path.len(),
            rules: text.lines().filter_map(rule).collect(),
        };
        Ignored { files: files.iter().map(rules).collect() }
    }

    #[test]
    fn a_name_is_ignored_in_any_folder_and_a_path_only_in_its_place() {
        let ignored = ignored(&[("", "# text\nout\n/gen\ndocs/api\n")]);
        assert!(ignored.contains("out", true) && ignored.contains("src/out", false));
        assert!(ignored.contains("gen", true) && !ignored.contains("src/gen", true));
        assert!(ignored.contains("docs/api", true) && !ignored.contains("src/docs/api", true));
        assert!(!ignored.contains("text", false));
    }

    #[test]
    fn a_slash_at_the_end_is_for_folders() {
        let ignored = ignored(&[("", "tmp/\n")]);
        assert!(ignored.contains("src/tmp", true) && !ignored.contains("src/tmp", false));
    }

    #[test]
    fn the_last_rule_and_the_closest_file_win() {
        let ignored = ignored(&[("", "*.py\n!a.py\n"), ("src/", "a.py\n!b.py\n")]);
        assert!(!ignored.contains("a.py", false) && ignored.contains("b.py", false));
        assert!(ignored.contains("src/a.py", false) && !ignored.contains("src/b.py", false));
    }
}
