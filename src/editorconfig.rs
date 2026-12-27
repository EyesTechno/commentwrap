//! The settings of `.editorconfig` that say how long a line can be.
//! See <https://spec.editorconfig.org>.

use crate::glob::Glob;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const FILE_NAME: &str = ".editorconfig";
/// `{a,b}{c,d}...` can be a huge list. A section with more than this is not read.
const MAX_ALTERNATIVES: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MaxLength {
    Off,
    Columns(usize),
}

#[derive(Debug, Default, PartialEq)]
pub struct Settings {
    pub max_length: Option<MaxLength>,
    pub tab_width: Option<usize>,
}

/// The part that starts with `[*.py]`.
#[derive(Debug)]
struct Section {
    globs: Vec<Glob>,
    /// `*.py`, which is in any folder. With a `/`, it is a path.
    is_only_name: bool,
    values: Vec<(String, String)>,
}

#[derive(Debug)]
struct ConfigFile {
    /// The files of the folders above do not count.
    is_root: bool,
    sections: Vec<Section>,
}

/// Reads the file of each folder only once.
#[derive(Default)]
pub struct EditorConfig {
    folders: HashMap<PathBuf, Option<Rc<ConfigFile>>>,
}

impl EditorConfig {
    /// `file` is a complete path without links.
    pub fn settings(&mut self, file: &Path) -> Settings {
        let mut files = Vec::new();
        for folder in file.ancestors().skip(1) {
            let config = self.folders.entry(folder.to_path_buf()).or_insert_with(|| read(folder).map(Rc::new));
            files.extend(config.clone().map(|config| (path_in(folder, file), config)));
            if config.as_ref().is_some_and(|config| config.is_root) {
                break;
            }
        }
        combine(&files)
    }
}

/// The settings that some files give, the closest first. Each text comes after the path of the file
/// with the code from the folder of the `.editorconfig`.
pub fn settings_of_texts<'a>(texts: impl Iterator<Item = (&'a str, &'a str)>) -> Settings {
    let mut files = Vec::new();
    for (path, text) in texts {
        let config = parse(text);
        let is_root = config.is_root;
        files.push((path.to_string(), Rc::new(config)));
        if is_root {
            break;
        }
    }
    combine(&files)
}

/// The closest file, which is the first, wins, and in each file the last section.
fn combine(files: &[(String, Rc<ConfigFile>)]) -> Settings {
    let mut values = HashMap::new();
    for (path, config) in files.iter().rev() {
        for section in config.sections.iter().filter(|section| section.matches(path)) {
            values.extend(section.values.iter().map(|(name, value)| (name.as_str(), value.as_str())));
        }
    }
    interpret(&values)
}

fn read(folder: &Path) -> Option<ConfigFile> {
    let text = fs::read_to_string(folder.join(FILE_NAME)).ok()?;
    Some(parse(&text))
}

/// The path of a file from a folder, with `/` in all systems.
fn path_in(folder: &Path, file: &Path) -> String {
    let path = file.strip_prefix(folder).unwrap_or(file);
    let names: Vec<_> = path.iter().map(|name| name.to_string_lossy()).collect();
    names.join("/")
}

fn parse(text: &str) -> ConfigFile {
    let mut is_root = false;
    let mut sections: Vec<Section> = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if line.is_empty() || line.starts_with(['#', ';']) {
            continue;
        }
        if let Some(pattern) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
            sections.push(Section::new(pattern));
            continue;
        }
        let Some((name, value)) = line.split_once('=') else { continue };
        let (name, value) = (name.trim().to_lowercase(), value.trim().to_lowercase());
        match sections.last_mut() {
            Some(section) => section.values.push((name, value)),
            None => is_root |= name == "root" && value == "true",
        }
    }
    ConfigFile { is_root, sections }
}

fn interpret(values: &HashMap<&str, &str>) -> Settings {
    let number = |name: &str| values.get(name)?.parse().ok().filter(|&number: &usize| number > 0);
    let max_length = match values.get("max_line_length") {
        Some(&"off") => Some(MaxLength::Off),
        _ => number("max_line_length").map(MaxLength::Columns),
    };
    Settings { max_length, tab_width: number("tab_width").or(number("indent_size")) }
}

impl Section {
    fn new(pattern: &str) -> Self {
        let globs = alternatives(pattern).iter().map(|pattern| Glob::new(pattern.trim_start_matches('/'))).collect();
        Section { globs, is_only_name: !pattern.contains('/'), values: Vec::new() }
    }

    fn matches(&self, path: &str) -> bool {
        let name = path.rsplit('/').next().unwrap_or(path);
        self.globs.iter().any(|glob| glob.matches(if self.is_only_name { name } else { path }))
    }
}

/// `*.{js,ts}` is `*.js` and `*.ts`, and `a{1..3}` is `a1`, `a2` and `a3`. Empty if there are too
/// many.
fn alternatives(pattern: &str) -> Vec<String> {
    let mut done = Vec::new();
    let mut waiting = vec![pattern.to_string()];
    while let Some(pattern) = waiting.pop() {
        match first_braces(&pattern) {
            Some((start, end, options)) => {
                waiting
                    .extend(options.iter().map(|option| format!("{}{option}{}", &pattern[..start], &pattern[end..])));
            }
            None => done.push(pattern),
        }
        if done.len() + waiting.len() > MAX_ALTERNATIVES {
            return Vec::new();
        }
    }
    done
}

/// The first braces with several options: where they start and end, and the options.
fn first_braces(pattern: &str) -> Option<(usize, usize, Vec<String>)> {
    let starts = pattern.match_indices('{').map(|(start, _)| start);
    let mut starts = starts.filter(|&start| !pattern[..start].ends_with('\\'));
    starts.find_map(|start| {
        let (length, options) = options(&pattern[start + 1..])?;
        Some((start, start + 1 + length, options))
    })
}

/// The options of `a,b}` or `1..3}`, and the length with the brace. `None` if it is only text.
fn options(text: &str) -> Option<(usize, Vec<String>)> {
    let mut depth = 0;
    let mut options = Vec::new();
    let mut option_start = 0;
    for (position, character) in text.char_indices() {
        match character {
            '{' => depth += 1,
            '}' if depth > 0 => depth -= 1,
            ',' | '}' if depth == 0 => {
                options.push(text[option_start..position].to_string());
                option_start = position + 1;
            }
            _ => {}
        }
        if option_start == position + 1 && character == '}' {
            let has_several = options.len() > 1;
            let options = if has_several { Some(options) } else { numbers(&options[0]) };
            return Some((position + 1, options?));
        }
    }
    None
}

/// `1..3`
fn numbers(text: &str) -> Option<Vec<String>> {
    let (first, last) = text.split_once("..")?;
    let (first, last): (i64, i64) = (first.parse().ok()?, last.parse().ok()?);
    let numbers = first.min(last)..=first.max(last);
    Some(numbers.take(MAX_ALTERNATIVES + 1).map(|number| number.to_string()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(text: &str, path: &str) -> Settings {
        let config = parse(text);
        let matching = config.sections.iter().filter(|section| section.matches(path));
        let values = matching.flat_map(|section| section.values.iter());
        interpret(&values.map(|(name, value)| (name.as_str(), value.as_str())).collect())
    }

    fn columns(columns: usize) -> Option<MaxLength> {
        Some(MaxLength::Columns(columns))
    }

    #[test]
    fn the_last_section_that_matches_wins() {
        let text = "[*]\nmax_line_length = 100\n[*.{js,ts}]\nMax_Line_Length = 90\n[docs/**.js]\nmax_line_length=off\n";
        assert_eq!(settings(text, "a.py").max_length, columns(100));
        assert_eq!(settings(text, "src/a.ts").max_length, columns(90));
        assert_eq!(settings(text, "docs/b/a.js").max_length, Some(MaxLength::Off));
    }

    #[test]
    fn the_closest_file_wins_and_none_counts_above_the_root() {
        let closest = ("a.py", "[*]\nindent_size = 2\n");
        let root = ("src/a.py", "root = true\n[*]\nindent_size = 8\n[src/*.py]\nmax_line_length = 90\n");
        let above = ("own/src/a.py", "[*]\nmax_line_length = 60\ntab_width = 3\n");
        let settings = settings_of_texts([closest, root, above].into_iter());
        assert_eq!(settings, Settings { max_length: columns(90), tab_width: Some(2) });
    }

    #[test]
    fn a_value_that_is_not_known_or_is_unset_does_not_count() {
        let text = "[*]\nmax_line_length = 100\n[*.py]\nmax_line_length = unset\n[*.go]\nmax_line_length = a\n";
        assert_eq!(settings(text, "a.py").max_length, None);
        assert_eq!(settings(text, "a.go").max_length, None);
    }

    #[test]
    fn the_width_of_a_tab_is_the_one_of_the_indentation_unless_it_has_its_own() {
        assert_eq!(settings("[*]\nindent_size = 2\n", "a.py").tab_width, Some(2));
        assert_eq!(settings("[*]\nindent_size = 2\ntab_width = 8\n", "a.py").tab_width, Some(8));
        assert_eq!(settings("[*]\nindent_size = tab\n", "a.py").tab_width, None);
    }

    #[test]
    fn braces_have_options() {
        assert_eq!(alternatives("{a,b{c,d}}"), ["bd", "bc", "a"]);
        assert_eq!(alternatives("a{1..3}"), ["a3", "a2", "a1"]);
        assert_eq!(alternatives("{a}"), ["{a}"]);
        assert_eq!(alternatives("{1..9}{1..9}{1..9}{1..9}"), Vec::<String>::new());
    }
}
