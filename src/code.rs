//! Tells code that somebody commented out from text.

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

pub fn is_code(text: &str) -> bool {
    let is_sentence = text.ends_with(['.', '!', '?']) || has_sentence_word(text);
    if text.ends_with(LINE_ENDS) && !is_sentence_before_mark(text) {
        return true;
    }
    if is_assignment(text) || is_setting(text) || is_call(text) {
        return true;
    }
    let is_link = text.starts_with("{@");
    if !is_sentence && !is_link && LINE_STARTS.iter().any(|start| text.starts_with(start)) {
        return true;
    }
    has_program_option(text) && !is_sentence || is_mostly_symbols(text)
}

/// `text that goes on after a semicolon;` or `text with a {@link Name}`
fn is_sentence_before_mark(text: &str) -> bool {
    let has_only_words = text.ends_with(';') && plain_words_percent(text) == 100;
    has_only_words && has_sentence_word(text) || text.ends_with('}') && text.contains("{@")
}

pub fn has_sentence_word(text: &str) -> bool {
    text.split_whitespace().any(|word| SENTENCE_WORDS.contains(&word.trim_end_matches(SENTENCE_ENDS)))
}

/// `name = value`, `name="value"`
fn is_assignment(text: &str) -> bool {
    let mut words = text.split_whitespace();
    if words.clone().next().is_some_and(|word| word.contains('=')) {
        return true;
    }
    let is_name = words.next().is_some_and(is_name);
    is_name && matches!(words.next(), Some("=" | ":=" | "+=" | "==" | "=>" | "|="))
}

/// `name: value` or `"name": value`, as in YAML and JSON. A sentence can start with `Note:`, but it
/// has a capital letter, and other words with none of these signs.
fn is_setting(text: &str) -> bool {
    let Some((name, value)) = text.split_once(':') else { return false };
    let is_lower = name.trim_matches('"').starts_with(|character: char| character.is_lowercase());
    let is_value = value.is_empty() || value.starts_with(' ') && value.split_whitespace().count() <= 2;
    let is_quoted = name.starts_with('"') && name.ends_with('"');
    is_quoted || is_lower && is_name(name) && is_value
}

/// `name(...)` with nothing after it.
fn is_call(text: &str) -> bool {
    let text = text.trim_end_matches(',');
    let name = text.split('(').next().unwrap_or("");
    text.ends_with(')') && name.len() < text.len() && is_name(name)
}

fn is_name(word: &str) -> bool {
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
        ];
        for line in lines {
            assert!(is_code(line), "{line}");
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
        ];
        for line in lines {
            assert!(!is_code(line), "{line}");
        }
    }
}
