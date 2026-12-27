//! Finds the comments of a file. A `#` or a `//` inside a string is not one, so the strings of each
//! language have to be read too.

mod cursor;
mod python;
mod shell;
mod strings;
mod yaml;

use crate::language::{Language, Syntax};
use cursor::Cursor;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// Up to the end of the line.
    Line,
    /// `/* ... */`
    Block,
    /// The string of Python that describes a file, a class or a function.
    Docstring,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Comment {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
}

/// A string or a comment that never ends: the file was not understood, and must not be changed.
#[derive(Debug, PartialEq)]
pub struct Unfinished {
    pub start: usize,
}

pub fn comments(source: &str, language: &Language) -> Result<Vec<Comment>, Unfinished> {
    match language.syntax {
        Syntax::Shell => shell::comments(source),
        Syntax::Yaml => yaml::comments(source),
        Syntax::Python => python::comments(source),
        Syntax::Toml => toml_comments(source),
        _ => slash_comments(source, language.syntax),
    }
}

fn toml_comments(source: &str) -> Result<Vec<Comment>, Unfinished> {
    let mut cursor = Cursor::new(source);
    let mut found = Vec::new();
    while !cursor.is_at_end() {
        if cursor.starts_with("#") {
            found.push(cursor.take_line_comment());
        } else if !strings::skip(&mut cursor, Syntax::Toml)? {
            cursor.advance(1);
        }
    }
    Ok(found)
}

fn slash_comments(source: &str, syntax: Syntax) -> Result<Vec<Comment>, Unfinished> {
    let mut cursor = Cursor::new(source);
    let mut found = Vec::new();
    while !cursor.is_at_end() {
        if cursor.starts_with("//") {
            found.push(cursor.take_line_comment());
        } else if cursor.starts_with("/*") {
            found.push(cursor.take_block_comment(syntax == Syntax::Rust)?);
        } else if !strings::skip(&mut cursor, syntax)? {
            cursor.advance(1);
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(language: &str, source: &str) -> Vec<String> {
        let comments = comments(source, Language::named(language).unwrap()).unwrap();
        comments.iter().map(|comment| source[comment.start..comment.end].to_string()).collect()
    }

    #[test]
    fn a_marker_in_a_string_is_not_a_comment() {
        assert_eq!(found("go", "a := `\n// no\n` // yes\n"), ["// yes"]);
        assert_eq!(found("python", "a = '''\n# no\n''' # yes\n"), ["# yes"]);
        assert_eq!(found("java", "a = \"\"\"\n// no\n\"\"\"; // yes"), ["// yes"]);
        assert_eq!(found("toml", "a = '#no' # yes"), ["# yes"]);
        assert_eq!(found("cpp", "a = R\"x(\n// )\" no\n)x\"; // yes"), ["// yes"]);
        assert_eq!(found("rust", "a = r#\"\n// \" no\n\"#; // yes"), ["// yes"]);
    }

    #[test]
    fn a_raw_string_of_cpp_can_say_its_characters() {
        for prefix in ["u8", "u", "U", "L"] {
            assert_eq!(found("cpp", &format!("a = {prefix}R\"(\n// no\n)\"; // yes")), ["// yes"], "{prefix}");
        }
        assert_eq!(found("cpp", "a = NAMER\"(\"; // yes"), ["// yes"]);
    }

    #[test]
    fn rust_has_lifetimes_and_comments_inside_comments() {
        assert_eq!(found("rust", "fn a<'a>(b: &'a str) {} // it's"), ["// it's"]);
        assert_eq!(found("rust", "let q = '\"'; /* a /* b */ c */"), ["/* a /* b */ c */"]);
    }

    #[test]
    fn javascript_has_templates_and_regular_expressions() {
        assert_eq!(found("javascript", "a = `\n// no ${b(`}`)}\n`; // yes"), ["// yes"]);
        assert_eq!(found("javascript", "a = /[/'\"`]/g; // yes"), ["// yes"]);
        assert_eq!(found("javascript", "a = b / c; d = '/'; // yes"), ["// yes"]);
        assert_eq!(found("typescript", "x = <b title=\"a\" />; // yes"), ["// yes"]);
    }

    #[test]
    fn a_string_that_does_not_end_is_an_error() {
        let go = Language::named("go").unwrap();
        assert_eq!(comments("a := `b", go), Err(Unfinished { start: 5 }));
    }
}
