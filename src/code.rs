//! Tells code that somebody commented out from text.

use crate::commented;

const LINE_ENDS: &[char] = &[';', '{', '}', '='];
const LINE_STARTS: &[&str] = &[
    "}", "{", "]", ")", "if (", "for (", "while (", "return ", "const ", "let ", "var ", "def ", "class ", "func ",
    "fn ", "elif ", "else:", "else {", "sudo ", "docker ", "kubectl ", "npm ", "curl ", "git ", "pip ", "cargo ",
    "helm ", "/", "./", "public ", "private ", "static ", "struct ", "enum ", "typedef ", "from ", "print(", "assert ",
    "\"", "'", "$", "(",
];
/// Words that sentences have and commands do not.
const SENTENCE_WORDS: &[&str] = &[
    "the", "The", "to", "is", "are", "of", "and", "or", "with", "that", "this", "This", "be", "it", "It", "not", "we",
    "We", "you", "can", "will", "when", "an", "on", "by", "as", "was", "has", "have", "should", "which", "than", "but",
    "its",
];
/// Words with none of these are the words of a sentence.
const SENTENCE_ENDS: &[char] = &['.', ',', ':', ';', '!', '?', ')', '"', '\'', '”', '’'];
const SENTENCE_STARTS: &[char] = &['(', '"', '\'', '“', '‘'];
const MIN_PLAIN_WORDS_PERCENT: usize = 60;
/// A sentence can end with one or two names, as in `(see b.c)`.
const MIN_STATEMENT_WORDS: usize = 3;

pub fn is_code(text: &str) -> bool {
    let is_sentence = text.ends_with(['.', '!', '?']) || has_sentence_word(text);
    if text.ends_with(LINE_ENDS) && !is_sentence_before_mark(text) {
        return true;
    }
    if is_assignment(text) || is_setting(text) || is_call(text) || commented::is_code(text) {
        return true;
    }
    let is_link = text.starts_with("{@");
    if !is_sentence && !is_link && LINE_STARTS.iter().any(|start| text.starts_with(start)) {
        return true;
    }
    has_program_option(text) && !is_sentence || is_mostly_symbols(text)
}

/// Code that cannot be a part of the sentence of the line before. Others, such as `(a, b)` or
/// `"name" [0]`, are often the end of one.
pub fn is_statement(text: &str) -> bool {
    if text.ends_with('{') || is_entry(text) && is_setting(text) || commented::has_code_before_comment(text) {
        return true;
    }
    let ends_like_code = text.ends_with(LINE_ENDS) && !is_sentence_before_mark(text);
    let starts_like_code = !text.starts_with("{@") && LINE_STARTS.iter().any(|start| text.starts_with(start));
    let has_many_symbols = text.split_whitespace().count() >= MIN_STATEMENT_WORDS && is_mostly_symbols(text);
    let is_code = ends_like_code
        || is_assignment(text) && !text.ends_with('.')
        || is_setting(text)
        || is_call(text)
        || starts_like_code && !text.starts_with(SENTENCE_STARTS) && !text.starts_with('/')
        || has_program_option(text)
        || has_many_symbols && !text.contains("{@");
    is_code && !has_sentence_word(text)
}

/// `text that goes on after a semicolon;` or `text with a {@link Name}`
fn is_sentence_before_mark(text: &str) -> bool {
    let has_only_words = text.ends_with(';') && plain_words_percent(text) == 100;
    has_only_words && has_sentence_word(text) || text.ends_with('}') && text.contains("{@")
}

pub fn has_sentence_word(text: &str) -> bool {
    text.split_whitespace().any(|word| SENTENCE_WORDS.contains(&word.trim_end_matches(SENTENCE_ENDS)))
}

/// `name = value`, `name="value"`, but not `` `name=value` in a sentence ``
pub fn is_assignment(text: &str) -> bool {
    let mut words = text.split_whitespace();
    if words.clone().next().is_some_and(|word| word.contains('=') && !word.starts_with('`')) {
        return true;
    }
    let is_name = words.next().is_some_and(is_name);
    is_name && matches!(words.next(), Some("=" | ":=" | "+=" | "==" | "=>" | "|="))
}

/// `name: value` or `"name": value`, as in YAML and JSON. A sentence can start with `Note:`, but it
/// has a capital letter, and other words with none of these signs.
pub fn is_setting(text: &str) -> bool {
    let Some((name, value)) = text.split_once(':') else { return false };
    let is_quoted = name.starts_with('"') && name.ends_with('"');
    let is_short = value.split_whitespace().count() <= 2;
    is_quoted || is_entry(text) && (is_short || is_quoted_value(value.trim_start()))
}

/// `name: text`, which can be code or the explanation of a name.
pub fn is_entry(text: &str) -> bool {
    let Some((name, value)) = text.split_once(':') else { return false };
    let is_key = name.trim_matches('"').starts_with(char::is_lowercase) || name.contains('_');
    is_key && is_name(name) && (value.is_empty() || value.starts_with(' '))
}

/// A list, or a text in quotes, which can go on in the next line.
fn is_quoted_value(text: &str) -> bool {
    let ends_with_quote = |quote: char| {
        let inside = text.strip_prefix(quote);
        inside.is_some_and(|inside| inside.find(quote).is_none_or(|end| end + 1 == inside.len()))
    };
    let is_list = text.starts_with(['[', '{', '(']) && !text.starts_with("{@");
    is_list || ends_with_quote('"') || ends_with_quote('\'')
}

/// `name(...)` with nothing after it.
fn is_call(text: &str) -> bool {
    let text = text.trim_end_matches(',');
    let name = text.split('(').next().unwrap_or("");
    text.ends_with(')') && name.len() < text.len() && is_name(name)
}

pub fn is_name(word: &str) -> bool {
    let is_name_character = |character: char| character.is_alphanumeric() || "_-.[]$:>".contains(character);
    !word.is_empty() && word.chars().all(is_name_character)
}

/// `tool --option`
fn has_program_option(text: &str) -> bool {
    text.split_whitespace().skip(1).any(|word| {
        let name = word.trim_start_matches('-');
        name.len() < word.len() && name.starts_with(|character: char| character.is_ascii_alphabetic())
    })
}

fn is_mostly_symbols(text: &str) -> bool {
    plain_words_percent(text) < MIN_PLAIN_WORDS_PERCENT
}

fn plain_words_percent(text: &str) -> usize {
    // The name of a tag, `@return`, says nothing about what comes after it.
    let is_tag = |word: &str| word.starts_with('@');
    let words: Vec<&str> = text.split_whitespace().filter(|word| !is_quoted_code(word) && !is_tag(word)).collect();
    let plain = words.iter().filter(|word| is_plain(word)).count();
    if words.is_empty() {
        return 100;
    }
    plain * 100 / words.len()
}

fn is_quoted_code(word: &str) -> bool {
    word.contains('`')
        || word.contains("://")
        || word.starts_with("{@")
        // `<see cref="Name"/>` and `<paramref name="a"/>`
        || matches!(word, "<see" | "<paramref" | "<typeparamref")
        || word.ends_with("\"/>")
        || word.trim_end_matches(SENTENCE_ENDS).ends_with('}')
}

fn is_plain(word: &str) -> bool {
    let word = word.trim_start_matches(SENTENCE_STARTS).trim_end_matches(SENTENCE_ENDS);
    word.chars().all(|character| character.is_alphanumeric() || "-'’/&%+".contains(character))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_is_not_text() {
        let lines = [
            "let a = b;",
            "name = value",
            "replicas: 3",
            "\"name\": \"a\",",
            "foo.bar(a, b)",
            "class=\"wide\" for the title",
            "if (a) {",
            "docker run -it --rm web",
            "a[i] += b[i] * c[i]",
            "title: \"The first of the pages that we have\"",
            "when: (is_first or is_last) and that is the end",
        ];
        for line in lines {
            assert!(is_code(line), "{line}");
        }
    }

    #[test]
    fn the_end_of_a_sentence_is_not_a_statement() {
        let ends = [
            "org.example.Reader which",
            "(see `a.b[0]`)",
            "\"wide\" pages",
            "(like {@link Page#a(int)}).",
            "{@link Page}.<br>",
        ];
        for line in ends {
            assert!(!is_statement(line), "{line}");
        }
        for line in ["a[0] = first(b, c)", "if (a) {", "pages: 3", "[.pages[].size | add] | . > 10", "git add -A"] {
            assert!(is_statement(line), "{line}");
        }
    }

    #[test]
    fn sentences_with_some_code_are_text() {
        let lines = [
            "Return the first value, or null if there is none.",
            "Note: this is slow when `a = b` and the list is long",
            "for the callers that need it, and (sometimes) for the rest",
            "Use --force to write the file even when it exists.",
            "It calls foo(a, b) after the timeout of 10 seconds",
            "width: the most columns that a line can have",
            "title: \"none\" if the page is the first one",
        ];
        for line in lines {
            assert!(!is_code(line), "{line}");
        }
    }
}
