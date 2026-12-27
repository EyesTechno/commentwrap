//! Rewrites the comments of a file. Each comment is checked, and one that would not read the same
//! stays as it was.

use crate::block::{self, Block};
use crate::directive;
use crate::language::Language;
use crate::prose::{self, Piece};
use crate::scan::{self, Unfinished};
use crate::stable;
use crate::wrap::{self, Limits, Margins};
use std::iter::once;
use std::ops::Range;

/// A part of the file to replace. The words of the comments stay, and only what is between them
/// changes, so that an editor can keep its cursor in the same word.
#[derive(Debug, PartialEq)]
pub struct Change {
    pub start: usize,
    pub end: usize,
    pub text: String,
    /// The bytes of the file that its comment takes.
    pub comment: Range<usize>,
}

/// The new text of the file, or why it cannot be read.
pub fn rewrite(source: &str, language: &Language, limits: &Limits) -> Result<String, String> {
    Ok(apply(source, &changes(source, language, limits)?))
}

/// What to change in the file, in order, or why it cannot be read.
pub fn changes(source: &str, language: &Language, limits: &Limits) -> Result<Vec<Change>, String> {
    let mut changes = Vec::new();
    let comments = scan::comments(source, language).map_err(|unfinished| explain(source, &unfinished))?;
    for block in block::blocks(source, &comments, language) {
        let old = &source[block.start..block.end];
        // Most comments fit, and this is much faster than reading their text.
        let has_long_line = old.lines().any(|line| wrap::columns(line, limits.tab_width) > limits.width);
        if !has_long_line && !limits.fill {
            continue;
        }
        let style = Style { language, limits, line_end: line_end_after(&source[block.start..]) };
        if let Some(new) = stable::rewrite(&block, old, &style) {
            changes.extend(safe_changes(source, &block, &new, language).unwrap_or_default());
        }
    }
    Ok(changes)
}

pub fn apply(source: &str, changes: &[Change]) -> String {
    let mut changed = String::with_capacity(source.len());
    let mut copied = 0;
    for change in changes {
        changed.push_str(&source[copied..change.start]);
        changed.push_str(&change.text);
        copied = change.end;
    }
    changed.push_str(&source[copied..]);
    changed
}

fn explain(source: &str, unfinished: &Unfinished) -> String {
    let line = source[..unfinished.start].lines().count().max(1);
    format!("not changed, because what starts in line {line} has no end")
}

/// The end of the first line. A file can have lines that end in the two ways.
fn line_end_after(text: &str) -> &'static str {
    match text.split_once('\n') {
        Some((line, _)) if line.ends_with('\r') => "\r\n",
        _ => "\n",
    }
}

/// How to write a comment.
pub(crate) struct Style<'a> {
    pub language: &'a Language,
    pub limits: &'a Limits,
    pub line_end: &'static str,
}

/// The lines of a comment, and how many paragraphs were seen in it.
#[derive(PartialEq)]
pub(crate) struct Rewritten {
    pub text: String,
    pub paragraphs: usize,
}

/// `kept` has the numbers of the paragraphs that stay as they are.
pub(crate) fn rewrite_block(block: &Block, old: &str, style: &Style, kept: &[usize]) -> Rewritten {
    let lines = match (block.is_one_line, kept) {
        (true, []) => split_one_line(block, style.limits),
        (true, _) => None,
        (false, _) => Some(rewrite_lines(block, style.limits, kept)),
    };
    let Some((lines, paragraphs)) = lines else { return Rewritten { text: old.to_string(), paragraphs: 0 } };
    let closing_below = &block.closing[closing_in_line(block).len()..];
    Rewritten { text: lines.join(style.line_end) + closing_below, paragraphs }
}

/// The part of the closing that is in the same line as the end of the text.
fn closing_in_line<'a>(block: &Block<'a>) -> &'a str {
    block.closing.split(['\r', '\n']).next().unwrap_or("")
}

/// Puts the marks of `/** text */` in their own lines, if it does not fit in one.
fn split_one_line(block: &Block, limits: &Limits) -> Option<(Vec<String>, usize)> {
    let line = format!("{}{} */", block.first_prefix, block.lines[0]);
    // In `/** text **/` the first star of the end would stay in the text.
    let has_other_end = block.lines[0].ends_with('*');
    if has_other_end || wrap::columns(&line, limits.tab_width) <= limits.width {
        return None;
    }
    let inside = Block {
        first_prefix: block.prefix.clone(),
        prefix: block.prefix.clone(),
        lines: block.lines.clone(),
        margin: block.margin.clone(),
        ..*block
    };
    let (wrapped, paragraphs) = rewrite_lines(&inside, limits, &[]);
    let is_still_long = wrapped.len() == 1 && wrap::columns(&wrapped[0], limits.tab_width) > limits.width;
    if paragraphs == 0 || is_still_long {
        return None;
    }
    let opening = block.first_prefix.clone();
    let closing = format!("{}/", block.prefix);
    Some(([vec![opening], wrapped, vec![closing]].concat(), paragraphs))
}

fn rewrite_lines(block: &Block, limits: &Limits, kept: &[usize]) -> (Vec<String>, usize) {
    let prefix_of = |line: usize| if line == 0 { &block.first_prefix } else { &block.prefix };
    let original = || block.lines.iter().enumerate().map(|(position, line)| format!("{}{line}", prefix_of(position)));
    if directive::is_licence(&block.lines) {
        return (original().collect(), 0);
    }
    let lengths: Vec<usize> = original().map(|line| wrap::columns(line.trim_end(), limits.tab_width)).collect();
    let author_width = author_width(&lengths, limits.width);
    let pieces = prose::pieces(block, &lengths, author_width);
    let last_piece = pieces.len().saturating_sub(1);
    let mut paragraphs = 0;
    let mut lines = Vec::new();
    for (position, piece) in pieces.iter().enumerate() {
        let closing = if position == last_piece { closing_in_line(block) } else { "" };
        let paragraph = match piece {
            Piece::Fixed(fixed) => {
                add_as_they_are(&mut lines, fixed, block, closing);
                continue;
            }
            Piece::Paragraph(paragraph) => paragraph,
        };
        if kept.contains(&paragraphs) {
            add_as_they_are(&mut lines, paragraph.lines, block, closing);
        } else {
            let margins = Margins {
                first: format!("{}{}", prefix_of(lines.len()), paragraph.first_indent),
                others: format!("{}{}", block.prefix, paragraph.indent),
                closing,
            };
            lines.extend(wrap::wrap(paragraph, &margins, author_width, limits));
        }
        paragraphs += 1;
    }
    (lines, paragraphs)
}

fn add_as_they_are(lines: &mut Vec<String>, added: &[&str], block: &Block, closing: &str) {
    for line in added {
        let prefix = if lines.is_empty() { &block.first_prefix } else { &block.prefix };
        lines.push(format!("{prefix}{line}"));
    }
    if let Some(last) = lines.last_mut() {
        last.push_str(closing);
    }
}

/// The width that the author of the comment had in mind: its longest line. If only a few lines are
/// too long, they are the exception, and the longest of the others says it.
fn author_width(lengths: &[usize], width: usize) -> usize {
    let (fitting, long): (Vec<usize>, Vec<usize>) = lengths.iter().partition(|&&length| length <= width);
    let usual = if long.len() < fitting.len() { fitting } else { long };
    usual.into_iter().max().unwrap_or(width)
}

/// `None` if the new comment does not have the same words.
fn safe_changes(source: &str, old: &Block, new: &str, language: &Language) -> Option<Vec<Change>> {
    let block = only_block(new, language)?;
    words(old).eq(words(&block)).then(|| changes_between_words(source, old, new, &block))
}

/// The comment of a text that has only one.
pub(crate) fn only_block<'a>(text: &'a str, language: &Language) -> Option<Block<'a>> {
    let comments = scan::comments(text, language).ok()?;
    let mut blocks = block::blocks(text, &comments, language);
    blocks.pop().filter(|_| blocks.is_empty())
}

/// The two comments have the same words.
fn changes_between_words(source: &str, old: &Block, new_text: &str, new: &Block) -> Vec<Change> {
    let mut changes = Vec::new();
    let old_words = words(old).map(|word| place_in(source, word)).chain(once(old.end..old.end));
    let new_words = words(new).map(|word| place_in(new_text, word)).chain(once(new.end..new.end));
    let (mut old_end, mut new_end) = (old.start, new.start);
    for (old_word, new_word) in old_words.zip(new_words) {
        let text = &new_text[new_end..new_word.start];
        if text != &source[old_end..old_word.start] {
            let comment = old.start..old.end;
            changes.push(Change { start: old_end, end: old_word.start, text: text.to_string(), comment });
        }
        (old_end, new_end) = (old_word.end, new_word.end);
    }
    changes
}

/// Where `part`, which was cut from `text`, is in it.
fn place_in(text: &str, part: &str) -> Range<usize> {
    let start = part.as_ptr() as usize - text.as_ptr() as usize;
    start..start + part.len()
}

fn words<'a>(block: &'a Block) -> impl Iterator<Item = &'a str> {
    let words = block.lines.iter().flat_map(|line| line.split_whitespace());
    // The end of a comment is `*/` after a word, and `/` in its own line, after the ` *`.
    words.filter(|word| !matches!(*word, "*/" | "/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits { width: 20, tab_width: 4, fill: false };

    #[test]
    fn only_what_is_between_the_words_changes() {
        let source = "a();\n// The first and the last.\nb();\n";
        let changes = changes(source, Language::named("go").unwrap(), &LIMITS).unwrap();
        let start = source.find(" last").unwrap();
        let comment = source.find("//").unwrap()..source.find("\nb()").unwrap();
        assert_eq!(changes, [Change { start, end: start + 1, text: "\n// ".to_string(), comment }]);
        assert_eq!(apply(source, &changes), "a();\n// The first and the\n// last.\nb();\n");
    }

    #[test]
    fn the_marks_of_a_comment_can_go_to_their_own_lines() {
        let source = "/** The first and the last. */";
        let changes = changes(source, Language::named("js").unwrap(), &LIMITS).unwrap();
        let texts: Vec<&str> = changes.iter().map(|change| change.text.as_str()).collect();
        assert_eq!(texts, ["/**\n * ", "\n * ", "\n */"]);
    }
}
