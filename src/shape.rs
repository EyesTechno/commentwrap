//! What a line is, from how it starts: an item of a list, a tag, a title, a drawing...

use crate::{code, directive};

/// The languages of comments: Markdown, HTML and the tags of JSDoc, Javadoc and Doxygen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Start {
    /// `- text` or `1. text`, with the length of its mark.
    Item(usize),
    /// `@param name text`
    Tag,
    /// `:param name: text` or `name: text`, in a docstring, with the length of what comes before
    /// the text.
    Field(usize),
    /// `TODO: text`
    Label,
    /// `<p>text`, `-- text` or `NAME  text`
    Marked,
    Text,
    /// It has to stay as it is.
    Fixed,
}

const LABELS: &[&str] = &["TODO", "FIXME", "NOTE", "XXX", "HACK", "BUG", "WARNING", "SAFETY", "IMPORTANT"];
const BULLETS: &[&str] = &["- ", "* ", "+ ", "• ", "– "];
/// The tags of HTML before a text, and the mark of helm-docs, as in `# -- The name of the page`.
const TEXT_MARKS: &[&str] = &["<p>", "<li>", "-- "];
/// Tags that are part of a sentence.
const INLINE_TAGS: &[&str] = &["a", "b", "c", "code", "em", "i", "strong", "tt"];
const REFERENCE_TAGS: &[&str] = &["<see ", "<paramref ", "<typeparamref "];
/// The documentation that Visual Studio reads in C++.
const XML_TAGS: &[&str] = &["exception", "param", "remarks", "returns", "summary", "typeparam", "value"];
/// `| a table`, `# a title`, `> a quote`, `<p>`, `[link]: address`...
const FIXED_STARTS: &[&str] = &["|", "#", ">", "<", "=", "~~~", "```", ":", "\\", "%", "$ ", "+-", "--", "&"];
const DRAWING_MARKS: &[&str] = &["   ", "\t", "-->", "<--", "---", "===", "***", "___", "...."];
const FIRST_BOX_CHARACTER: char = '\u{2190}';
const LAST_BOX_CHARACTER: char = '\u{25FF}';
/// The first letter of the scripts that have no spaces between words, or wide letters.
const FIRST_WIDE_CHARACTER: char = '\u{2E80}';
const LAST_WIDE_CHARACTER: char = '\u{FFEF}';
const MAX_NUMBER_LENGTH: usize = 3;
/// The tags that have the name of something before their text.
const TAGS_WITH_NAME: &[&str] = &["exception", "param", "retval", "throws", "tparam"];

/// `text` has no spaces at the start.
pub fn start(text: &str) -> Start {
    if let Some(length) = item_mark_length(text) {
        return if is_fixed(&text[length..]) { Start::Fixed } else { Start::Item(length) };
    }
    if let Some(inside) = TEXT_MARKS.iter().find_map(|mark| text.strip_prefix(mark)).or_else(|| text_of_xml(text)) {
        return if inside.is_empty() || is_fixed(inside.trim_start()) { Start::Fixed } else { Start::Marked };
    }
    // The spaces before the text of a tag do not make a drawing of it.
    if is_fixed(&text[tag_text_column(text).unwrap_or(0)..]) {
        return Start::Fixed;
    }
    if text.starts_with('@') {
        return Start::Tag;
    }
    if is_label(text) {
        return Start::Label;
    }
    if is_row_of_constant(text) {
        return Start::Marked;
    }
    Start::Text
}

/// `NOT_FOUND  There is no page`, in a list of values.
fn is_row_of_constant(text: &str) -> bool {
    let is_part_of_constant = |byte: u8| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_';
    text.split_once("  ").is_some_and(|(name, _)| name.len() > 1 && name.bytes().all(is_part_of_constant))
}

/// Where the text of `@param name    text` or `@return    text` starts, if two spaces or more put it
/// in a column.
pub fn tag_text_column(text: &str) -> Option<usize> {
    let tag = text.strip_prefix('@')?.split([' ', '[']).next()?;
    let after_tag = after_word(text)?;
    let before_text = if TAGS_WITH_NAME.contains(&tag) { after_tag } else { text };
    let column = text.len() - after_word(before_text)?.len();
    text[..column].ends_with("  ").then_some(column)
}

/// What comes after the first word and its spaces.
fn after_word(text: &str) -> Option<&str> {
    text.split_once(' ').map(|(_, rest)| rest.trim_start())
}

/// What comes after `<param name="a">`.
fn text_of_xml(text: &str) -> Option<&str> {
    let (tag, inside) = text.strip_prefix('<')?.split_once('>')?;
    let name = tag.split(' ').next()?;
    XML_TAGS.contains(&name).then_some(inside)
}

/// `false` if a line that starts here would be read as something else.
pub fn can_start_line(text: &str) -> bool {
    let word = text.split_whitespace().next().unwrap_or("");
    let is_bullet = BULLETS.iter().any(|bullet| bullet.trim_end() == word) || matches!(word, "*/" | "—");
    let starts_in_sentence = is_role(word) || inline_tag_length(text) > 0;
    let is_plain = !is_bullet
        && (starts_in_sentence || !FIXED_STARTS.iter().any(|mark| word.starts_with(mark.trim_end())))
        && number_length(word) != Some(word.len())
        && !word.starts_with(['@', '*'])
        && !is_label(word);
    is_plain && !directive::is_directive(text) && !is_link_address(text)
}

/// `true` if a line can be the rest of a sentence that had no more room in the line before. Then it
/// can start with any word, also with one that would be code in a line of its own.
pub fn can_go_on(text: &str) -> bool {
    let is_one_word = !text.contains(' ');
    let starts_in_sentence = is_role(text) || inline_tag_length(text) > 0;
    let has_other_start = item_mark_length(text).is_some() || text.starts_with('@') || is_label(text);
    !has_other_start && !has_fixed_mark(text, starts_in_sentence) && (is_one_word || text.contains(char::is_alphabetic))
}

fn is_fixed(text: &str) -> bool {
    let starts_in_sentence = is_role(text) || is_sentence_with_tag(text);
    has_fixed_mark(text, starts_in_sentence) || !text.contains(char::is_alphabetic) || code::is_code(text)
}

/// A drawing, a table, a comment for a program or another thing that is not a sentence, whatever its
/// words are.
fn has_fixed_mark(text: &str, starts_in_sentence: bool) -> bool {
    !starts_in_sentence && FIXED_STARTS.iter().any(|mark| text.starts_with(mark))
        || DRAWING_MARKS.iter().any(|mark| text.contains(mark))
        || text.chars().any(is_drawing_or_wide)
        || is_link_address(text)
        || is_version(text)
        || text.ends_with(['\\', '|'])
        || directive::is_directive(text)
}

fn is_drawing_or_wide(character: char) -> bool {
    let is_arrow_in_text = matches!(character, '→' | '←' | '↔' | '≤' | '≥' | '≠' | '≈' | '∞' | '−');
    let is_drawing = (FIRST_BOX_CHARACTER..=LAST_BOX_CHARACTER).contains(&character);
    is_drawing && !is_arrow_in_text || (FIRST_WIDE_CHARACTER..=LAST_WIDE_CHARACTER).contains(&character)
}

/// `` :class:`Name` `` or `` :py:func:`name` ``, which Sphinx reads as a word of the text.
pub fn is_role(text: &str) -> bool {
    let Some((name, _)) = text.strip_prefix(':').and_then(|text| text.split_once(":`")) else { return false };
    !name.is_empty() && name.chars().all(|character| character.is_ascii_alphabetic() || ":-+".contains(character))
}

/// `<b>One word</b> of a sentence`, but not `<a href="b">All the line</a>`, which can be code.
fn is_sentence_with_tag(text: &str) -> bool {
    let tag_length = inline_tag_length(text);
    let is_sentence = !text.ends_with('>') && code::has_sentence_word(&text[tag_length..]);
    tag_length > 0 && (is_reference(text) || is_sentence)
}

/// `<see cref="Name"/>`, which only the documentation in XML has.
fn is_reference(text: &str) -> bool {
    REFERENCE_TAGS.iter().any(|tag| text.starts_with(tag))
}

/// The length of the tag that starts here, with its attributes, or 0 if there is none that can be
/// in a sentence.
pub fn inline_tag_length(text: &str) -> usize {
    let Some((tag, _)) = text.strip_prefix('<').and_then(|text| text.split_once('>')) else { return 0 };
    let name = tag.split([' ', '/']).next().unwrap_or("");
    // Not `a <b and c> d`.
    let is_tag = tag.contains('=') || !tag.contains(' ');
    if is_tag && (INLINE_TAGS.contains(&name) || is_reference(text)) {
        tag.len() + "<>".len()
    } else {
        0
    }
}

/// `[name]: https://...`
fn is_link_address(text: &str) -> bool {
    text.starts_with('[') && text.contains("]:")
}

/// `0.9.1 - text`, in a list of versions.
fn is_version(text: &str) -> bool {
    let mut words = text.split(' ');
    let is_number =
        words.next().is_some_and(|word| word.contains('.') && !word.contains(|c| !"0123456789.".contains(c)));
    is_number && words.next() == Some("-")
}

fn item_mark_length(text: &str) -> Option<usize> {
    let bullet = BULLETS.iter().find(|bullet| text.starts_with(**bullet)).map(|bullet| bullet.len());
    let mark = bullet.or_else(|| number_length(text).filter(|&length| text[length..].starts_with(' ')))?;
    let spaces = text[mark..].len() - text[mark..].trim_start().len();
    Some(mark + spaces)
}

/// The length of `1.`, `12)`, `a)` or `(1)` at the start.
fn number_length(text: &str) -> Option<usize> {
    let inside = text.strip_prefix('(').unwrap_or(text);
    let opening = text.len() - inside.len();
    let digits = inside.bytes().take_while(u8::is_ascii_digit).count();
    let is_letter = inside.starts_with(|character: char| character.is_ascii_alphabetic());
    let (name, closings): (usize, &[u8]) = if digits > 0 { (digits, b".):") } else { (usize::from(is_letter), b")") };
    let is_number = (1..=MAX_NUMBER_LENGTH).contains(&name);
    let is_closed = inside.as_bytes().get(name).is_some_and(|byte| closings.contains(byte));
    (is_number && is_closed).then_some(opening + name + 1)
}

/// `TODO`, `TODO:`, `TODO(name):`
fn is_label(text: &str) -> bool {
    let word = text.split([' ', ':', '(']).next().unwrap_or("");
    LABELS.contains(&word) && (text.len() == word.len() || !text[word.len()..].starts_with(' ') || word == "TODO")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_tags_and_labels_are_seen() {
        assert_eq!(start("- one"), Start::Item(2));
        assert_eq!(start("10. one"), Start::Item(4));
        assert_eq!(start("(a) one"), Start::Item(4));
        assert_eq!(start("@param a the first"), Start::Tag);
        assert_eq!(start("TODO(ana): fix it"), Start::Label);
        assert_eq!(start("A line of text."), Start::Text);
    }

    #[test]
    fn a_sentence_can_start_with_a_tag() {
        assert_eq!(start("<b>Note:</b> it is not the first."), Start::Text);
        assert_eq!(start("<returns><see langword=\"true\"/> if it is the first.</returns>"), Start::Marked);
        assert_eq!(start("<a href=\"b\">Go to the page</a>"), Start::Fixed);
        assert_eq!(start("<div>This is a part of the page"), Start::Fixed);
    }

    #[test]
    fn the_text_of_a_tag_can_be_in_a_column() {
        assert_eq!(tag_text_column("@param[in]  name   the text"), Some("@param[in]  name   ".len()));
        assert_eq!(tag_text_column("@return    the text"), Some("@return    ".len()));
        assert_eq!(tag_text_column("@param  name the text"), None);
        assert_eq!(tag_text_column("@param name"), None);
        assert_eq!(start("@retval NONE      the text"), Start::Tag);
        assert_eq!(start("@retval NONE      a --> b"), Start::Fixed);
    }

    #[test]
    fn a_constant_before_two_spaces_starts_a_row() {
        assert_eq!(start("NOT_FOUND  There is no page."), Start::Marked);
        assert_eq!(start("NOT_FOUND is for a page."), Start::Text);
        assert_eq!(start("Done.  There is no page."), Start::Text);
    }

    #[test]
    fn what_is_not_text_stays() {
        let lines =
            ["| a | b |", "# Title", "a --> b", "┌ box", "=====", "[a]: https://b.c", "名前を変える", "return a;"];
        for line in lines {
            assert_eq!(start(line), Start::Fixed, "{line}");
        }
    }
}
