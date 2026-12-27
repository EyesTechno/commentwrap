//! The languages, and how each one writes its comments.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Syntax {
    C,
    Go,
    Java,
    JavaScript,
    Python,
    Rust,
    Shell,
    Toml,
    Yaml,
}

#[derive(Debug)]
pub struct Language {
    pub name: &'static str,
    pub syntax: Syntax,
    extensions: &'static [&'static str],
    /// The longest first, because `///` also starts with `//`.
    pub line_markers: &'static [&'static str],
}

const SLASHES: &[&str] = &["///", "//!", "//"];
/// Many charts of Helm have `## text`.
const HASH: &[&str] = &["##", "#"];
/// Sphinx takes `#: text` for the documentation of a variable.
const PYTHON_HASH: &[&str] = &["#:", "##", "#"];

const LANGUAGES: &[Language] = &[
    slashes("c", Syntax::C, &["c", "h"]),
    slashes("cpp", Syntax::C, &["cc", "cpp", "cxx", "hh", "hpp", "hxx"]),
    slashes("go", Syntax::Go, &["go"]),
    slashes("java", Syntax::Java, &["java"]),
    slashes("javascript", Syntax::JavaScript, &["js", "jsx", "mjs", "cjs"]),
    slashes("typescript", Syntax::JavaScript, &["ts", "tsx", "mts", "cts"]),
    slashes("rust", Syntax::Rust, &["rs"]),
    Language { line_markers: PYTHON_HASH, ..hash("python", Syntax::Python, &["py", "pyi"]) },
    hash("shell", Syntax::Shell, &["sh", "bash"]),
    hash("toml", Syntax::Toml, &["toml"]),
    hash("yaml", Syntax::Yaml, &["yaml", "yml"]),
];

const fn slashes(name: &'static str, syntax: Syntax, extensions: &'static [&'static str]) -> Language {
    Language { name, syntax, extensions, line_markers: SLASHES }
}

const fn hash(name: &'static str, syntax: Syntax, extensions: &'static [&'static str]) -> Language {
    Language { name, syntax, extensions, line_markers: HASH }
}

impl Language {
    pub fn of_file(path: &Path) -> Option<&'static Language> {
        let extension = path.extension()?.to_str()?;
        LANGUAGES.iter().find(|language| language.extensions.contains(&extension))
    }

    /// Finds `rust` and also `rs`.
    pub fn named(name: &str) -> Option<&'static Language> {
        LANGUAGES.iter().find(|language| language.name == name || language.extensions.contains(&name))
    }

    pub fn names() -> String {
        let names: Vec<&str> = LANGUAGES.iter().map(|language| language.name).collect();
        names.join(", ")
    }
}
