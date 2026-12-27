//! Cuts a text into the parts that cannot have a line break inside.

use crate::shape;

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub text: String,
    /// The spaces between this part and the one before, if both are in the same line.
    pub space: String,
}

/// The wide one and the narrow one, as in `10 km`.
const NO_BREAK_SPACES: &[char] = &['\u{A0}', '\u{202F}'];
const END_OF_CODE: &str = "</code>";

/// A part is a word, `code with spaces`, a `{@link Some thing}` or the `{some | type}` of a tag. A
/// word that would mean something else at the start of a line, such as `-` or `@param`, goes with
/// the one before it.
pub fn parts(lines: &[&str]) -> Vec<Part> {
    let mut found: Vec<Part> = Vec::new();
    let text = lines.join(" ");
    let mut rest = text.as_str();
    while !rest.trim_start().is_empty() {
        let word_start = rest.len() - rest.trim_start().len();
        let (space, from_word) = rest.split_at(word_start);
        let is_after_tag = found.last().is_some_and(|last| last.text.starts_with('@'));
        let type_length = if is_after_tag && from_word.starts_with('{') { braces_length(from_word) } else { 0 };
        let (word, after) = from_word.split_at(type_length + part_length(&from_word[type_length..]));
        match found.last_mut() {
            Some(last) if !shape::can_start_line(from_word) => {
                last.text.push_str(space);
                last.text.push_str(word);
            }
            _ => found.push(Part { text: word.to_string(), space: space.to_string() }),
        }
        rest = after;
    }
    found
}

/// The first part of a text that has no spaces at the start.
pub fn first_part(text: &str) -> &str {
    &text[..part_length(text)]
}

/// The bytes up to the first space that is not in code, in braces or in a tag.
fn part_length(text: &str) -> usize {
    let mut position = 0;
    while let Some(character) = text[position..].chars().next() {
        if character.is_whitespace() && !NO_BREAK_SPACES.contains(&character) {
            return position;
        }
        position += match character {
            '`' => code_length(&text[position..]),
            '{' if text[position..].starts_with("{@") => braces_length(&text[position..]),
            '<' => tag_length(&text[position..]).max(1),
            _ => character.len_utf8(),
        };
    }
    position
}

/// `<code>a b</code>`, or only the tag if it is another one.
fn tag_length(text: &str) -> usize {
    let end_of_code = text.strip_prefix("<code>").and_then(|code| code.find(END_OF_CODE));
    end_of_code.map_or(shape::inline_tag_length(text), |end| "<code>".len() + end + END_OF_CODE.len())
}

/// `` `a b` `` or ``` ``a ` b`` ```. If it has no end, only the marks.
fn code_length(text: &str) -> usize {
    let marks = text.len() - text.trim_start_matches('`').len();
    let mark = &text[..marks];
    let mut position = marks;
    while let Some(next) = text[position..].find('`') {
        position += next;
        let run = text[position..].len() - text[position..].trim_start_matches('`').len();
        position += run;
        if run == mark.len() {
            return position;
        }
    }
    marks
}

/// `{@code a { b } }`. If it has no end, only the first brace.
fn braces_length(text: &str) -> usize {
    let mut depth = 0;
    for (position, character) in text.char_indices() {
        match character {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return position + 1;
        }
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(line: &str) -> Vec<String> {
        parts(&[line]).into_iter().map(|part| part.text).collect()
    }

    #[test]
    fn code_and_links_are_one_part() {
        assert_eq!(texts("a `b c`, d"), ["a", "`b c`,", "d"]);
        assert_eq!(texts("see {@link A b} now"), ["see", "{@link A b}", "now"]);
        assert_eq!(texts("a ` b c"), ["a", "`", "b", "c"]);
    }

    #[test]
    fn a_tag_is_not_cut() {
        assert_eq!(texts("or <see cref=\"A\"/> if so"), ["or", "<see cref=\"A\"/>", "if", "so"]);
        assert_eq!(texts("the <a href=\"b\">c d</a>"), ["the", "<a href=\"b\">c", "d</a>"]);
        assert_eq!(texts("as <code>a(b, c)</code>, d"), ["as", "<code>a(b, c)</code>,", "d"]);
        assert_eq!(texts("if a <b and c> d"), ["if", "a <b", "and", "c>", "d"]);
    }

    #[test]
    fn a_no_break_space_is_inside_a_part() {
        assert_eq!(texts("after 10\u{A0}km or 5\u{202F}%"), ["after", "10\u{A0}km", "or", "5\u{202F}%"]);
    }

    #[test]
    fn braces_can_have_others_inside_and_the_type_of_a_tag_is_one_part() {
        assert_eq!(texts("as {@code if (a) { b }}, c"), ["as", "{@code if (a) { b }},", "c"]);
        assert_eq!(texts("@param {a | { b: c }} [d] the e"), ["@param", "{a | { b: c }}", "[d]", "the", "e"]);
        assert_eq!(texts("the {a b"), ["the", "{a", "b"]);
        assert_eq!(texts("@param {a b"), ["@param", "{a", "b"]);
    }

    #[test]
    fn a_word_that_would_start_a_list_or_a_tag_goes_with_the_one_before() {
        assert_eq!(texts("one - two"), ["one -", "two"]);
        assert_eq!(texts("since 2. Then @param is"), ["since 2.", "Then @param", "is"]);
    }
}
