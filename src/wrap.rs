//! Puts the line breaks of a paragraph in their place.

use crate::prose::Paragraph;
use crate::sentence;
use crate::words::{self, Part};

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub width: usize,
    pub tab_width: usize,
    /// Also join the lines that are too short.
    pub fill: bool,
}

/// What comes before the text of a paragraph, in its first line and in the others, and after it in
/// the last one.
pub struct Margins<'a> {
    pub first: String,
    pub others: String,
    pub closing: &'a str,
}

const BREAK_TAGS: &[&str] = &["<br>", "<br/>", "<br />"];

/// The columns that a line takes.
pub fn columns(line: &str, tab_width: usize) -> usize {
    line.chars().fold(0, |column, character| match character {
        '\t' => (column / tab_width + 1) * tab_width,
        _ => column + 1,
    })
}

pub fn wrap(paragraph: &Paragraph, margins: &Margins, author_width: usize, limits: &Limits) -> Vec<String> {
    let mut wrapped = Vec::new();
    let mut start = 0;
    let texts: Vec<&str> = paragraph.lines.iter().map(|line| line.trim()).collect();
    let is_too_long =
        |line: usize| columns(margin_of(margins, line), limits.tab_width) + texts[line].chars().count() > limits.width;
    // If one of the sentences has to be cut, the lines are not one for each item any more, and a
    // second run would join them.
    let joins_sentences = limits.fill && ends_all_sentences(&texts) && (0..texts.len()).any(is_too_long);
    let has_line_per_item = is_line_per_item(&texts) && !joins_sentences;
    for end in 1..=texts.len() {
        let is_end_of_run = end == texts.len() || has_line_per_item || {
            let line_start = columns(margin_of(margins, end - 1), limits.tab_width);
            is_wanted_break(&texts, end, line_start, author_width, limits)
        };
        if is_end_of_run {
            let closing = if end == texts.len() { margins.closing } else { "" };
            wrapped.extend(wrap_run(&paragraph.lines[start..end], margins, start, closing, limits));
            start = end;
        }
    }
    wrapped
}

fn margin_of<'a>(margins: &'a Margins, line: usize) -> &'a str {
    if line == 0 {
        &margins.first
    } else {
        &margins.others
    }
}

/// The lines of a paragraph can all start with a capital letter by chance, if there are only two.
const MIN_ITEMS: usize = 3;

/// Lines that all end a sentence, or that all start with a capital letter, are not one paragraph.
fn is_line_per_item(lines: &[&str]) -> bool {
    let goes_on = |line: &str| line.starts_with(|character: char| character.is_lowercase() || "({".contains(character));
    let starts_item = |line: &&str| !goes_on(line);
    ends_all_sentences(lines) || lines.len() >= MIN_ITEMS && lines.iter().all(starts_item)
}

fn ends_all_sentences(lines: &[&str]) -> bool {
    lines.iter().all(|line| line.ends_with(['.', '!', '?', ':']))
}

/// If the first word of line `next`, or its first `{@link Some thing}`, had room in the line before
/// it, the author wanted the break, and also after a `<br>` and before a title or a link. With
/// `fill`, that is only so when the two lines also look like two sentences without a full stop.
fn is_wanted_break(lines: &[&str], next: usize, line_start: usize, author_width: usize, limits: &Limits) -> bool {
    let (before, next) = (lines[next - 1], lines[next]);
    let length_before = line_start + before.chars().count();
    let ends_in_break_tag = BREAK_TAGS.iter().any(|tag| before.ends_with(tag));
    if ends_in_break_tag || is_title_or_link(next) || sentence::starts_in(next, before) {
        return true;
    }
    // The line before is going to be cut, so its last words need the ones that come after.
    if length_before > limits.width && sentence::goes_on_in(next, before) {
        return false;
    }
    let next_word = words::first_part(next);
    let has_room = length_before + 1 + next_word.chars().count() <= author_width;
    let is_new_sentence = next_word.starts_with(char::is_uppercase) && before.ends_with(char::is_alphanumeric);
    has_room && (!limits.fill || is_new_sentence)
}

/// `Example:`, `https://example.org/page` or `Ref: https://example.org/page`
fn is_title_or_link(line: &str) -> bool {
    let is_link = |text: &str| text.contains("://") && !text.contains(' ');
    let (title, rest) = line.split_once(' ').unwrap_or((line, ""));
    let is_title = title.starts_with(char::is_uppercase) && title.ends_with(':');
    is_link(line) || is_title && (rest.is_empty() || is_link(rest))
}

/// Wraps lines that are one text. Without `fill`, only if it helps with a line that is too long.
fn wrap_run(lines: &[&str], margins: &Margins, first_line: usize, closing: &str, limits: &Limits) -> Vec<String> {
    let mut as_they_are: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(position, line)| format!("{}{}", margin_of(margins, first_line + position), line.trim_start()))
        .collect();
    if let Some(last) = as_they_are.last_mut() {
        last.push_str(closing);
    }
    let texts: Vec<&str> = lines.iter().map(|line| line.trim()).collect();
    // The name of a link in a line of its own says nothing.
    if matches!(texts[..], [text] if is_title_or_link(text)) {
        return as_they_are;
    }
    let mut parts = words::parts(&texts);
    if let Some(last) = parts.last_mut() {
        last.text.push_str(closing);
    }
    let filled = fill(&parts, margins, first_line, limits);
    if limits.fill || is_shorter(&filled, &as_they_are, limits) {
        filled
    } else {
        as_they_are
    }
}

/// `true` with fewer lines that are too long, or with much less text out of the width. The second is
/// for a sentence with a link that does not fit in any line.
fn is_shorter(filled: &[String], as_they_are: &[String], limits: &Limits) -> bool {
    let excesses = |lines: &[String]| -> Vec<usize> {
        let excess = |line: &String| columns(line, limits.tab_width).saturating_sub(limits.width);
        lines.iter().map(excess).filter(|&excess| excess > 0).collect()
    };
    let (after, before) = (excesses(filled), excesses(as_they_are));
    after.len() < before.len() || 2 * after.iter().sum::<usize>() < before.iter().sum::<usize>()
}

fn fill(parts: &[Part], margins: &Margins, first_line: usize, limits: &Limits) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for part in parts {
        let longer = lines.last().map(|line| format!("{line}{}{}", part.space, part.text));
        match longer.filter(|line| columns(line, limits.tab_width) <= limits.width) {
            Some(line) => {
                lines.pop();
                lines.push(line);
            }
            None => lines.push(format!("{}{}", margin_of(margins, first_line + lines.len()), part.text)),
        }
    }
    lines
}
