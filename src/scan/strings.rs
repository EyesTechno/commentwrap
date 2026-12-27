//! Goes past the strings of each language, and past what looks like one.

use super::cursor::Cursor;
use super::Unfinished;
use crate::language::Syntax;

/// Goes past the string that starts here. `false` if there is none.
pub fn skip(cursor: &mut Cursor, syntax: Syntax) -> Result<bool, Unfinished> {
    let start = cursor.at;
    match (syntax, cursor.peek()) {
        (Syntax::Python | Syntax::Toml | Syntax::Java, Some(b'"')) if cursor.starts_with("\"\"\"") => {
            cursor.advance(3);
            cursor.skip_past_unescaped("\"\"\"", start)?;
        }
        (Syntax::Python, Some(b'\'')) if cursor.starts_with("'''") => {
            cursor.advance(3);
            cursor.skip_past_unescaped("'''", start)?;
        }
        (Syntax::Toml, Some(b'\'')) if cursor.starts_with("'''") => {
            cursor.advance(3);
            cursor.skip_past("'''", start)?;
        }
        (Syntax::Go, Some(b'`')) => {
            cursor.advance(1);
            cursor.skip_past("`", start)?;
        }
        (Syntax::JavaScript, Some(b'`')) => skip_template(cursor)?,
        (Syntax::JavaScript, Some(b'/')) => return Ok(skip_regular_expression(cursor)),
        (Syntax::C, Some(b'R')) if starts_raw_c_string(cursor) => skip_raw_c_string(cursor)?,
        // The mark in the middle of 1'000'000.
        (Syntax::C, Some(b'\'')) if cursor.previous().is_some_and(|byte| byte.is_ascii_digit()) => return Ok(false),
        (Syntax::Rust, Some(b'r')) => return skip_raw_rust_string(cursor),
        (Syntax::Rust, Some(b'"')) => {
            cursor.advance(1);
            cursor.skip_past_unescaped("\"", start)?;
        }
        (Syntax::Rust, Some(b'\'')) => return Ok(skip_rust_character(cursor)),
        (_, Some(quote @ (b'"' | b'\''))) => cursor.skip_one_line_string(quote),
        _ => return Ok(false),
    }
    Ok(true)
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// The name or the number that ends here, or nothing.
fn last_word(text: &[u8]) -> &[u8] {
    let start = text.iter().rposition(|&byte| !is_name_byte(byte)).map_or(0, |position| position + 1);
    &text[start..]
}

/// What a string of C++ can have before its `R`, to say its kind of characters.
const C_STRING_PREFIXES: &[&str] = &["", "u8", "u", "U", "L"];

fn starts_raw_c_string(cursor: &Cursor) -> bool {
    let prefix = last_word(cursor.before());
    cursor.starts_with("R\"") && C_STRING_PREFIXES.iter().any(|known| known.as_bytes() == prefix)
}

/// `R"delimiter( ... )delimiter"`
fn skip_raw_c_string(cursor: &mut Cursor) -> Result<(), Unfinished> {
    let start = cursor.at;
    cursor.advance(2);
    let length = cursor.rest().iter().position(|&byte| byte == b'(').ok_or(Unfinished { start })?;
    let delimiter = String::from_utf8_lossy(&cursor.rest()[..length]).into_owned();
    cursor.skip_past(&format!("){delimiter}\""), start)
}

/// `r"..."`, `r#"..."#` and with more `#`.
fn skip_raw_rust_string(cursor: &mut Cursor) -> Result<bool, Unfinished> {
    let start = cursor.at;
    let hashes = cursor.rest()[1..].iter().take_while(|&&byte| byte == b'#').count();
    let is_string = cursor.rest().get(1 + hashes) == Some(&b'"');
    // The `r` of `br"..."` has a letter before it. That of `number"` is not valid Rust.
    if !is_string {
        return Ok(false);
    }
    cursor.advance(hashes + 2);
    cursor.skip_past(&format!("\"{}", "#".repeat(hashes)), start)?;
    Ok(true)
}

/// `'a'` and `'\n'` are characters. The `'a` of `&'a str` is not.
fn skip_rust_character(cursor: &mut Cursor) -> bool {
    let rest = &cursor.rest()[1..];
    if rest.first() == Some(&b'\\') {
        cursor.skip_one_line_string(b'\'');
        return true;
    }
    let first_length = std::str::from_utf8(&rest[..rest.len().min(4)])
        .or_else(|error| std::str::from_utf8(&rest[..error.valid_up_to()]))
        .ok()
        .and_then(|text| text.chars().next())
        .map_or(0, char::len_utf8);
    let is_character = first_length > 0 && rest.get(first_length) == Some(&b'\'');
    if is_character {
        cursor.advance(first_length + 2);
    }
    is_character
}

/// `` `a ${b} c` ``, where `b` is code with its own strings and braces.
fn skip_template(cursor: &mut Cursor) -> Result<(), Unfinished> {
    let start = cursor.at;
    cursor.advance(1);
    loop {
        match cursor.peek() {
            None => return Err(Unfinished { start }),
            Some(b'`') => {
                cursor.advance(1);
                return Ok(());
            }
            Some(b'\\') => cursor.advance(2),
            Some(b'$') if cursor.starts_with("${") => skip_template_code(cursor, start)?,
            Some(_) => cursor.advance(1),
        }
    }
}

fn skip_template_code(cursor: &mut Cursor, start: usize) -> Result<(), Unfinished> {
    cursor.advance(2);
    let mut depth = 1;
    while depth > 0 {
        if cursor.starts_with("//") {
            cursor.take_line_comment();
            continue;
        }
        if cursor.starts_with("/*") {
            cursor.take_block_comment(false)?;
            continue;
        }
        if skip(cursor, Syntax::JavaScript)? {
            continue;
        }
        match cursor.peek() {
            None => return Err(Unfinished { start }),
            Some(b'{') => depth += 1,
            Some(b'}') => depth -= 1,
            Some(_) => {}
        }
        cursor.advance(1);
    }
    Ok(())
}

const WORDS_BEFORE_REGULAR_EXPRESSION: &[&str] =
    &["return", "typeof", "case", "in", "of", "delete", "void", "throw", "new", "else", "do", "yield", "await"];

/// Goes past `/[a-z]/g`. The `/` of a division and of `</b>` is something else.
fn skip_regular_expression(cursor: &mut Cursor) -> bool {
    if !can_start_regular_expression(cursor) {
        return false;
    }
    let mut is_in_class = false;
    let mut bytes = cursor.rest().iter().enumerate().skip(1);
    while let Some((position, byte)) = bytes.next() {
        match byte {
            b'\n' => return false,
            b'\\' => {
                bytes.next();
            }
            b'[' => is_in_class = true,
            b']' => is_in_class = false,
            b'/' if !is_in_class => {
                cursor.advance(position + 1);
                return true;
            }
            _ => {}
        }
    }
    false
}

fn can_start_regular_expression(cursor: &Cursor) -> bool {
    if cursor.starts_with("/>") {
        return false;
    }
    let before = cursor.before().trim_ascii_end();
    let Some(&last) = before.last() else { return true };
    if is_name_byte(last) {
        return WORDS_BEFORE_REGULAR_EXPRESSION.iter().any(|word| word.as_bytes() == last_word(before));
    }
    !matches!(last, b')' | b']' | b'<' | b'"' | b'\'' | b'`' | b'$')
}
