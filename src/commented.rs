//! Knows the code that has a sentence inside, such as `title: "The first of the pages"`. Its words
//! say nothing, so only its form counts.

use crate::code::{has_sentence_word, is_assignment, is_name, is_setting};

const DECLARATIONS: &[&str] = &[
    "let", "const", "var", "static", "final", "auto", "export", "public", "private", "local", "int", "bool", "char",
    "float", "double", "unsigned",
];
/// The most words between the first one of a declaration and its `=`.
const MAX_DECLARATION_WORDS: usize = 4;
/// Before a call or a text, as in `throw new Error("text")`.
const CALL_STARTS: &[&str] = &["raise", "throw", "await", "yield", "return"];
const TEXT_STARTS: &[&str] = &["\"", "'", "f\"", "f'"];
/// Python, before a line with more indentation.
const BLOCK_STARTS: &[&str] = &["if ", "if(", "elif ", "for ", "while ", "with ", "def ", "class ", "except "];
/// What starts a comment after some code, and what the code before it can end with.
const COMMENT_MARKS: &[&str] = &[" //", " # ", " /*"];
const ENDS_BEFORE_COMMENT: &[char] = &[';', '{', '}', ',', '(', '[', ')', ':'];
/// The spaces that Python has before a comment. A sentence does not have them.
const PYTHON_COMMENT_MARK: &str = "  # ";
/// The start of a list or an object, and of a condition in a shell.
const LIST_STARTS: &[&str] = &["['", "[\"", "[{", "[ ", "[[", "{\"", "{'"];
/// What only a text inside code has: the values of a shell or Python, and the end of a line in C.
const VALUES_IN_TEXT: &[&str] = &["\"$(", " f\"", "(f\"", " f'", "(f'", "\\n\""];
/// What a sentence has only between backticks.
const CODE_MARKS: &[&str] = &[" := ", " || ", "]; then ", " >&2"];
/// A text that goes on in the next line of the code.
const JOINED_TEXT_ENDS: &[&str] = &["\" +", "' +"];
/// The columns of a line of data, as in `a|b|c`.
const MIN_BARS: usize = 2;

pub fn is_code(text: &str) -> bool {
    is_declaration(text)
        || is_assigned_call(text)
        || text.starts_with('}')
        || JOINED_TEXT_ENDS.iter().any(|end| text.ends_with(end))
        || !text.contains('`') && CODE_MARKS.iter().any(|mark| text.contains(mark))
        || has_code_before_comment(text)
        || is_open_call(text)
        || is_command_with_text(text)
        || is_row_of_data(text)
        || is_object(text)
        || is_text_argument(text)
        || LIST_STARTS.iter().any(|start| text.starts_with(start))
        || VALUES_IN_TEXT.iter().any(|mark| text.contains(mark))
}

/// `let a = b`, `static const int A = b`
fn is_declaration(text: &str) -> bool {
    let mut words = text.split_whitespace();
    words.next().is_some_and(|first| DECLARATIONS.contains(&first))
        && words.take(MAX_DECLARATION_WORDS).any(|word| word == "=")
}

/// `List<String> names = read("the text`
fn is_assigned_call(text: &str) -> bool {
    let Some((name, value)) = text.split_once(" = ") else { return false };
    let is_call_with_text = value.split(' ').next().is_some_and(|call| call.contains("(\""));
    is_call_with_text && name.split(' ').count() < MAX_DECLARATION_WORDS
}

/// `save(a);  // text`
pub fn has_code_before_comment(text: &str) -> bool {
    let Some((before, _)) = COMMENT_MARKS.iter().find_map(|mark| text.split_once(mark)) else { return false };
    let before = before.trim_end();
    let is_code = before.ends_with(ENDS_BEFORE_COMMENT) || is_assignment(before) || is_setting(before);
    is_code || text.contains(PYTHON_COMMENT_MARK)
}

/// `save(a, "the text` or `raise Error("the text`
fn is_open_call(text: &str) -> bool {
    let mut words = text.split_whitespace();
    let first = words.next().unwrap_or("");
    let second = words.next().unwrap_or("");
    let is_call = |word: &str| word.split_once('(').is_some_and(|(name, _)| is_name(name));
    let is_text = TEXT_STARTS.iter().any(|start| second.starts_with(start));
    let has_call = is_call(second) || words.next().is_some_and(is_call);
    let is_after_word = CALL_STARTS.contains(&first) && (is_text || has_call);
    let is_open = last_open_parenthesis(text).is_some_and(|open| text[..open].ends_with(char::is_alphanumeric));
    is_after_word || is_open && (is_call(first) || !has_sentence_word(text) && !text.contains("{@"))
}

fn last_open_parenthesis(text: &str) -> Option<usize> {
    let mut open = Vec::new();
    for (position, character) in text.char_indices() {
        match character {
            '(' => open.push(position),
            ')' => {
                open.pop();
            }
            _ => {}
        }
    }
    open.pop()
}

/// `echo "the text"`, but not `the "first" and the "last"`.
fn is_command_with_text(text: &str) -> bool {
    let Some((command, argument)) = text.split_once(' ') else { return false };
    let is_text = |quote: char| argument.len() > 1 && argument.starts_with(quote) && argument.ends_with(quote);
    let is_command = command.starts_with(char::is_lowercase) && is_name(command) && !has_sentence_word(command);
    is_command && (is_text('"') || is_text('\''))
}

fn is_row_of_data(text: &str) -> bool {
    let first = text.split(' ').next().unwrap_or("");
    first.matches('|').count() >= MIN_BARS && first.starts_with(char::is_alphanumeric)
}

/// `{ name: "first", text: "It is the first of the pages" },`, but not `{ a, b }. Both are pages`.
fn is_object(text: &str) -> bool {
    text.strip_prefix("{ ").and_then(|inside| inside.split(' ').next()).is_some_and(|name| name.ends_with(':'))
}

/// `"It is the first of the pages",`, but not `"first" or "last",`.
fn is_text_argument(text: &str) -> bool {
    let inside = text.strip_prefix('"').and_then(|text| text.strip_suffix("\","));
    inside.is_some_and(|inside| !inside.contains('"'))
}

/// `if a and b:`, before a line with more indentation. Without that line, it can be a sentence.
pub fn opens_block(lines: &[&str]) -> bool {
    let is_start = |line: &&str| BLOCK_STARTS.iter().any(|start| line.trim_start().starts_with(start));
    lines.last().is_some_and(|last| last.trim_end().ends_with(':')) && lines.iter().any(is_start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_with_a_sentence_inside_is_code() {
        let lines = [
            "save(a, b);  // for the first of the pages",
            "is_open: true  # it is not used when the page is new",
            "if not is_open:  # it is not used when the page is new",
            "MAX_PAGES: 3 # it is not used when the page is new",
            "static const int LAST = 3 * the_first(a)",
            "raise ValueError(\"the page is not in the list\")",
            "return \"the page is not in the list\"",
            "check(\"the page of \" + name,",
            "echo \"the page is not in the list\"",
            "write(f\"the page {name} is not in the list\") or stop()",
            "A-1|first|the first of the pages",
            "List<String> names = read(\"names\", \"The names of the pages\")",
            "first, last, err := read(pages, \"the names of the pages\", name)",
            "{ name: 'first', text: 'It is the first of the pages' },",
            "\"the page %d is not in the list\",",
            "}, 2*time.Minute, \"the page was not ready to be read\")",
            "\"the first of the pages that are in the list, or \" +",
            "if [ -z \"$name\" ]; then fail \"the page is not in the list\"; fi",
            "find_page \"$name\" > /dev/null || fail \"the page is not in the list\"",
        ];
        for line in lines {
            assert!(is_code(line), "{line}");
        }
    }

    #[test]
    fn sentences_with_some_code_are_not() {
        let lines = [
            "It calls foo(a, or the one that was given before",
            "Options for a command ({@link Page#find(String,",
            "Checked here because getParent() would drop it (e.g.",
            "the \"first\" and the \"last\"",
            "return the page when it is new",
            "see https://example.org/a # b",
            "a|b is one of the two",
            "\"first\" or \"last\",",
            "{ first, last }. Both are pages of the list",
            "The first call of the program is name = read(\"names\") and then the others",
            "It is the same as `name := read()` in the first page",
            "Waits until the page is ready; then reads it",
        ];
        for line in lines {
            assert!(!is_code(line), "{line}");
        }
    }
}
