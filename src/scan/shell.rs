//! Comments of shell scripts. Quotes can have commands inside, and those can have quotes.

use super::cursor::Cursor;
use super::{Comment, Unfinished};

/// The text of `cat <<END`, which starts in the next line.
struct HereDocument {
    delimiter: String,
    can_be_indented: bool,
    start: usize,
}

pub fn comments(source: &str) -> Result<Vec<Comment>, Unfinished> {
    let mut cursor = Cursor::new(source);
    let mut found = Vec::new();
    let mut waiting = Vec::new();
    while let Some(byte) = cursor.peek() {
        match byte {
            b'#' if is_at_word_start(&cursor) => found.push(cursor.take_line_comment()),
            b'\n' => {
                cursor.advance(1);
                skip_here_documents(&mut cursor, &mut waiting)?;
            }
            b'<' if cursor.starts_with("<<<") => cursor.advance(3),
            b'<' if cursor.starts_with("<<") => waiting.extend(read_here_document(&mut cursor)),
            b'(' if cursor.starts_with("((") => skip_arithmetic(&mut cursor),
            _ => skip_word_part(&mut cursor)?,
        }
    }
    Ok(found)
}

fn is_at_word_start(cursor: &Cursor) -> bool {
    cursor.previous().is_none_or(|byte| byte.is_ascii_whitespace() || b";&|()".contains(&byte))
}

/// Goes past a quoted part, an escaped character or one byte.
fn skip_word_part(cursor: &mut Cursor) -> Result<(), Unfinished> {
    let start = cursor.at;
    match cursor.peek() {
        Some(b'\\') => cursor.advance(2),
        Some(b'\'') => {
            cursor.advance(1);
            cursor.skip_past("'", start)?;
        }
        Some(b'$') if cursor.starts_with("$'") => {
            cursor.advance(2);
            cursor.skip_past_unescaped("'", start)?;
        }
        Some(b'"') => skip_double_quotes(cursor)?,
        _ => cursor.advance(1),
    }
    Ok(())
}

fn skip_double_quotes(cursor: &mut Cursor) -> Result<(), Unfinished> {
    let start = cursor.at;
    cursor.advance(1);
    loop {
        match cursor.peek() {
            None => return Err(Unfinished { start }),
            Some(b'"') => {
                cursor.advance(1);
                return Ok(());
            }
            Some(b'\\') => cursor.advance(2),
            Some(b'$') if cursor.starts_with("$(") => skip_nested(cursor, b'(', b')')?,
            Some(b'$') if cursor.starts_with("${") => skip_nested_expansion(cursor)?,
            Some(b'`') => {
                cursor.advance(1);
                cursor.skip_past_unescaped("`", start)?;
            }
            Some(_) => cursor.advance(1),
        }
    }
}

/// `$( ... )` inside double quotes.
fn skip_nested(cursor: &mut Cursor, open: u8, close: u8) -> Result<(), Unfinished> {
    let start = cursor.at;
    // In `$((1 << a))` the `<<` does not start a text.
    let is_arithmetic = cursor.starts_with("$((");
    let mut waiting = Vec::new();
    cursor.advance(2);
    let mut depth = 1;
    while depth > 0 {
        match cursor.peek() {
            None => return Err(Unfinished { start }),
            Some(b'#') if is_at_word_start(cursor) => {
                cursor.take_line_comment();
            }
            Some(b'\n') => {
                cursor.advance(1);
                skip_here_documents(cursor, &mut waiting)?;
            }
            Some(b'<') if cursor.starts_with("<<<") => cursor.advance(3),
            Some(b'<') if cursor.starts_with("<<") && !is_arithmetic => waiting.extend(read_here_document(cursor)),
            Some(byte) if byte == open || byte == close => {
                depth = if byte == open { depth + 1 } else { depth - 1 };
                cursor.advance(1);
            }
            Some(_) => skip_word_part(cursor)?,
        }
    }
    Ok(())
}

/// `${name:-value}` inside double quotes, where a single quote is only a character.
fn skip_nested_expansion(cursor: &mut Cursor) -> Result<(), Unfinished> {
    let start = cursor.at;
    cursor.advance(2);
    loop {
        match cursor.peek() {
            None => return Err(Unfinished { start }),
            Some(b'}') => {
                cursor.advance(1);
                return Ok(());
            }
            Some(b'\\') => cursor.advance(2),
            Some(b'"') => skip_double_quotes(cursor)?,
            Some(b'$') if cursor.starts_with("${") => skip_nested_expansion(cursor)?,
            Some(b'$') if cursor.starts_with("$(") => skip_nested(cursor, b'(', b')')?,
            Some(_) => cursor.advance(1),
        }
    }
}

/// `((1 << 2))`, so that its `<<` is not taken for a text.
fn skip_arithmetic(cursor: &mut Cursor) {
    let line_length = cursor.rest().iter().position(|&byte| byte == b'\n').unwrap_or(cursor.rest().len());
    let end = cursor.rest()[..line_length].windows(2).position(|bytes| bytes == b"))");
    cursor.advance(end.map_or(2, |position| position + 2));
}

fn read_here_document(cursor: &mut Cursor) -> Option<HereDocument> {
    let start = cursor.at;
    cursor.advance(2);
    let can_be_indented = cursor.peek() == Some(b'-');
    if can_be_indented {
        cursor.advance(1);
    }
    while cursor.peek() == Some(b' ') {
        cursor.advance(1);
    }
    let is_delimiter = |byte: &&u8| byte.is_ascii_alphanumeric() || b"_'\"\\-.!".contains(byte);
    let length = cursor.rest().iter().take_while(is_delimiter).count();
    let word = String::from_utf8_lossy(&cursor.rest()[..length]).into_owned();
    cursor.advance(length);
    let delimiter: String = word.chars().filter(|character| !"'\"\\".contains(*character)).collect();
    let is_number = delimiter.starts_with(|character: char| character.is_ascii_digit());
    if delimiter.is_empty() || is_number {
        return None;
    }
    Some(HereDocument { delimiter, can_be_indented, start })
}

/// Goes past the texts that the last line announced.
fn skip_here_documents(cursor: &mut Cursor, waiting: &mut Vec<HereDocument>) -> Result<(), Unfinished> {
    for document in waiting.drain(..) {
        skip_here_document(cursor, &document)?;
    }
    Ok(())
}

fn skip_here_document(cursor: &mut Cursor, document: &HereDocument) -> Result<(), Unfinished> {
    while !cursor.is_at_end() {
        let length = cursor.rest().iter().position(|&byte| byte == b'\n').unwrap_or(cursor.rest().len());
        let mut line = cursor.rest()[..length].trim_ascii_end();
        while document.can_be_indented && line.first() == Some(&b'\t') {
            line = &line[1..];
        }
        cursor.advance(length + 1);
        if line == document.delimiter.as_bytes() {
            return Ok(());
        }
    }
    Err(Unfinished { start: document.start })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(source: &str) -> Vec<&str> {
        comments(source).unwrap().iter().map(|comment| &source[comment.start..comment.end]).collect()
    }

    #[test]
    fn a_hash_inside_a_word_or_a_string_is_not_a_comment() {
        assert_eq!(found("echo $# ${a#b} a#b '\n# no\n' # yes\n"), ["# yes"]);
        assert_eq!(found("a=\"$(echo \"\n# no\n\")\" # yes"), ["# yes"]);
        assert_eq!(found("a=\"${b:-it's}\" # yes"), ["# yes"]);
    }

    #[test]
    fn the_text_after_two_angles_is_not_code() {
        assert_eq!(found("cat <<'END' | sort # one\n# no\nEND\n# two"), ["# one", "# two"]);
        assert_eq!(found("cat <<-END\n# no\n\tEND\n# yes"), ["# yes"]);
        assert_eq!(found("a=$((1 << b))\n# yes"), ["# yes"]);
        assert_eq!(found("cat <<< text\n# yes"), ["# yes"]);
    }

    #[test]
    fn a_text_inside_quotes_can_have_quotes_and_brackets() {
        assert_eq!(found("a=\"$(cat <<END\nit's :)\n# no\nEND\n)\"\n# yes\n'# no'"), ["# yes"]);
        assert_eq!(found("a=\"$((1 << b))\"\n# yes"), ["# yes"]);
        assert_eq!(found("a=\"$(cat <<< b)\"\n# yes"), ["# yes"]);
    }
}
