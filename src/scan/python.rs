//! Comments and docstrings of Python.

use super::cursor::Cursor;
use super::{strings, Comment, Kind, Unfinished};
use crate::language::Syntax;

/// The statement that is being read. Inside brackets it goes on in the next line.
#[derive(Default)]
struct Statement {
    start: Option<usize>,
    last_byte: u8,
    open_brackets: usize,
}

impl Statement {
    fn add(&mut self, position: usize, byte: u8) {
        self.start.get_or_insert(position);
        self.last_byte = byte;
        match byte {
            b'(' | b'[' | b'{' => self.open_brackets += 1,
            b')' | b']' | b'}' => self.open_brackets = self.open_brackets.saturating_sub(1),
            _ => {}
        }
    }

    /// `def name():` or `class Name:`, with nothing after it.
    fn is_definition(&self, source: &str) -> bool {
        let text = self.start.map_or("", |start| &source[start..]);
        self.last_byte == b':' && ["def ", "class ", "async def "].iter().any(|word| text.starts_with(word))
    }
}

pub fn comments(source: &str) -> Result<Vec<Comment>, Unfinished> {
    let mut cursor = Cursor::new(source);
    let mut found = Vec::new();
    let mut statement = Statement::default();
    // The first statement of a file, a class or a function is its docstring, if it is a string.
    let mut is_first_statement = true;
    while let Some(byte) = cursor.peek() {
        let start = cursor.at;
        let can_be_docstring = is_first_statement && statement.start.is_none();
        match byte {
            b'#' => found.push(cursor.take_line_comment()),
            b'\n' => {
                cursor.advance(1);
                if statement.start.is_some() && statement.open_brackets == 0 {
                    is_first_statement = statement.is_definition(source);
                    statement = Statement::default();
                }
            }
            b'\\' => cursor.advance(if cursor.starts_with("\\\r\n") { 3 } else { 2 }),
            _ if byte.is_ascii_whitespace() => cursor.advance(1),
            _ if can_be_docstring && starts_docstring(&cursor) => {
                cursor.advance(source[start..].find(['"', '\'']).unwrap_or(0));
                strings::skip(&mut cursor, Syntax::Python)?;
                statement.add(start, b'"');
                found.push(Comment { start, end: cursor.at, kind: Kind::Docstring });
            }
            _ => {
                if !strings::skip(&mut cursor, Syntax::Python)? {
                    cursor.advance(1);
                }
                statement.add(start, byte);
            }
        }
    }
    Ok(found)
}

/// Also `r"""`, but not the strings that Python does not take for a docstring, such as `f"""`.
fn starts_docstring(cursor: &Cursor) -> bool {
    let has_prefix = matches!(cursor.peek(), Some(b'r' | b'R' | b'u' | b'U'));
    let quotes = &cursor.rest()[usize::from(has_prefix)..];
    quotes.starts_with(b"\"\"\"") || quotes.starts_with(b"'''")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn docstrings(source: &str) -> Vec<&str> {
        let comments = comments(source).unwrap();
        let docstrings = comments.iter().filter(|comment| comment.kind == Kind::Docstring);
        docstrings.map(|comment| &source[comment.start..comment.end]).collect()
    }

    #[test]
    fn the_first_string_of_a_file_a_class_and_a_function_is_a_docstring() {
        assert_eq!(docstrings("#!python\n\n'''a'''\n"), ["'''a'''"]);
        assert_eq!(docstrings("class A:\n    r\"\"\"b\"\"\"\n"), ["r\"\"\"b\"\"\""]);
        assert_eq!(docstrings("async def a(\n    b: int,\n) -> int:  # c\n\n    \"\"\"d\"\"\"\n"), ["\"\"\"d\"\"\""]);
    }

    #[test]
    fn other_strings_are_not_docstrings() {
        assert_eq!(docstrings("a = 1\n\"\"\"b\"\"\"\n"), Vec::<&str>::new());
        assert_eq!(docstrings("def a():\n    b = \"\"\"c\"\"\"\n"), Vec::<&str>::new());
        assert_eq!(docstrings("def a():\n    f\"\"\"b\"\"\"\n"), Vec::<&str>::new());
        assert_eq!(docstrings("if a:\n    \"\"\"b\"\"\"\n"), Vec::<&str>::new());
        assert_eq!(docstrings("a = {\n    \"class \":\n    \"\"\"b\"\"\"\n}\n"), Vec::<&str>::new());
    }
}
