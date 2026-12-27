//! Comments of YAML. The lines under `script: |` are text, although they start with `#`.

use super::cursor::Cursor;
use super::{Comment, Unfinished};

pub fn comments(source: &str) -> Result<Vec<Comment>, Unfinished> {
    let mut cursor = Cursor::new(source);
    let mut found = Vec::new();
    while !cursor.is_at_end() {
        let start = cursor.at;
        let content_end = read_line(&mut cursor, &mut found)?;
        let content = &source[start..content_end];
        if let Some(parent) = block_text_parent(content) {
            skip_block_text(&mut cursor, parent);
        }
    }
    Ok(found)
}

/// Reads up to the end of the line, or further if a string has several. Gives the end of what is
/// not a comment.
fn read_line(cursor: &mut Cursor, found: &mut Vec<Comment>) -> Result<usize, Unfinished> {
    let mut can_start_string = true;
    while let Some(byte) = cursor.peek() {
        let start = cursor.at;
        let is_after_space = cursor.previous().is_none_or(|byte| byte.is_ascii_whitespace());
        match byte {
            b'\n' => {
                cursor.advance(1);
                return Ok(start);
            }
            b'#' if is_after_space => {
                found.push(cursor.take_line_comment());
                cursor.advance(1);
                return Ok(start);
            }
            b'"' if can_start_string => {
                cursor.advance(1);
                cursor.skip_past_unescaped("\"", start)?;
            }
            b'\'' if can_start_string => skip_single_quotes(cursor)?,
            _ => cursor.advance(1),
        }
        // A string starts after `a: `, `- `, `[`, `{` or `,`. In `a: don't` the quote is part of
        // the text.
        can_start_string = match byte {
            b' ' | b'\t' => {
                can_start_string || source_byte_before(cursor, start).is_some_and(|byte| b":-".contains(&byte))
            }
            _ => b"[{,".contains(&byte),
        };
    }
    Ok(cursor.at)
}

fn source_byte_before(cursor: &Cursor, position: usize) -> Option<u8> {
    cursor.before()[..position].last().copied()
}

/// `'it''s'`, where two quotes are one quote of the text.
fn skip_single_quotes(cursor: &mut Cursor) -> Result<(), Unfinished> {
    let start = cursor.at;
    while cursor.at == start || cursor.peek() == Some(b'\'') {
        cursor.advance(1);
        cursor.skip_past("'", start)?;
    }
    Ok(())
}

/// If the line ends in `|` or `>`, the column that the text under it has to pass.
fn block_text_parent(content: &str) -> Option<usize> {
    let content = content.trim_end();
    let is_option = |character: char| character.is_ascii_digit() || character == '+' || character == '-';
    let before = content.trim_end_matches(is_option).strip_suffix(['|', '>'])?;
    let owner = without_properties(before);
    let is_value = before.ends_with(' ') && (owner.ends_with([':', '-']) || owner.trim_start() == "?");
    if !is_value {
        return None;
    }
    let mut column = owner.len() - owner.trim_start().len();
    while let Some(item) = owner[column..].strip_prefix("- ") {
        column += 2 + item.len() - item.trim_start().len();
    }
    Some(column)
}

/// `script: ` in `script: !!str &name `: a value can have a type and a name before it.
fn without_properties(text: &str) -> &str {
    let text = text.trim_end();
    match text.rsplit_once(' ') {
        Some((before, last)) if last.starts_with(['!', '&']) => without_properties(before),
        _ => text,
    }
}

fn skip_block_text(cursor: &mut Cursor, parent: usize) {
    let mut text_indent = None;
    while !cursor.is_at_end() {
        let rest = cursor.rest();
        let length = rest.iter().position(|&byte| byte == b'\n').map_or(rest.len(), |position| position + 1);
        let line = &rest[..length];
        let indent = line.iter().take_while(|&&byte| byte == b' ').count();
        let is_blank = line.trim_ascii().is_empty();
        // Helm puts its commands at the start of the line, also in the middle of a text.
        let is_command = line[indent..].starts_with(b"{{");
        if !is_blank && indent > parent {
            text_indent.get_or_insert(indent);
        }
        if !is_blank && !is_command && indent < text_indent.unwrap_or(parent + 1) {
            return;
        }
        cursor.advance(length);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(source: &str) -> Vec<&str> {
        comments(source).unwrap().iter().map(|comment| &source[comment.start..comment.end]).collect()
    }

    #[test]
    fn the_text_under_a_bar_is_not_a_comment() {
        assert_eq!(found("run: | # one\n  # no\n\n  a\n# two\n"), ["# one", "# two"]);
        assert_eq!(found("- run: >-\n    # no\n  # yes\n"), ["# yes"]);
        assert_eq!(found("a: |\n  b\n{{- if c }}\n  # no\n"), Vec::<&str>::new());
    }

    #[test]
    fn a_text_can_have_a_name_and_a_type_and_can_be_a_key() {
        assert_eq!(found("a: &b |\n  # no\n# yes\n"), ["# yes"]);
        assert_eq!(found("- !!str &b >-\n  # no\n# yes\n"), ["# yes"]);
        assert_eq!(found("? |\n  # no\n: a # yes\n"), ["# yes"]);
    }

    #[test]
    fn a_quote_inside_a_text_does_not_start_a_string() {
        assert_eq!(found("a: don't # yes\nb: 'it''s # no' # yes"), ["# yes", "# yes"]);
        assert_eq!(found("a: {{ b \"-\" }} # yes\n"), ["# yes"]);
        assert_eq!(found("a: b#c\nd: \"\n # no\" # yes"), ["# yes"]);
    }
}
