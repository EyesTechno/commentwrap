//! Rewrites the comments of a file. Each comment is checked, and one that would not read the same
//! stays as it was.

use crate::block::{self, Block};
use crate::directive;
use crate::language::Language;
use crate::prose::{self, Piece};
use crate::scan::{self, Unfinished};
use crate::wrap::{self, Limits, Margins};

pub fn rewrite(source: &str, language: &Language, limits: &Limits) -> Result<String, Unfinished> {
    let mut rewritten = String::with_capacity(source.len());
    let mut copied = 0;
    let comments = scan::comments(source, language)?;
    for block in block::blocks(source, &comments, language) {
        let old = &source[block.start..block.end];
        // Most comments fit, and this is much faster than reading their text.
        let has_long_line = old.lines().any(|line| wrap::columns(line, limits.tab_width) > limits.width);
        if !has_long_line && !limits.fill {
            continue;
        }
        let line_end = line_end_after(&source[block.start..]);
        let new = rewrite_block(&block, old, limits, line_end);
        let has_changed = !new.text.lines().eq(old.lines());
        if has_changed && is_safe(&block, &new, language, limits, line_end) {
            rewritten.push_str(&source[copied..block.start]);
            rewritten.push_str(&new.text);
            copied = block.end;
        }
    }
    rewritten.push_str(&source[copied..]);
    Ok(rewritten)
}

/// The end of the first line. A file can have lines that end in the two ways.
fn line_end_after(text: &str) -> &'static str {
    match text.split_once('\n') {
        Some((line, _)) if line.ends_with('\r') => "\r\n",
        _ => "\n",
    }
}

/// The lines of a comment, and how many paragraphs were seen in it.
#[derive(PartialEq)]
struct Rewritten {
    text: String,
    paragraphs: usize,
}

fn rewrite_block(block: &Block, old: &str, limits: &Limits, line_end: &str) -> Rewritten {
    let lines = if block.is_one_line { split_one_line(block, limits) } else { Some(rewrite_lines(block, limits)) };
    let Some((lines, paragraphs)) = lines else { return Rewritten { text: old.to_string(), paragraphs: 0 } };
    let closing_below = &block.closing[closing_in_line(block).len()..];
    Rewritten { text: lines.join(line_end) + closing_below, paragraphs }
}

/// The part of the closing that is in the same line as the end of the text.
fn closing_in_line<'a>(block: &Block<'a>) -> &'a str {
    block.closing.split(['\r', '\n']).next().unwrap_or("")
}

/// Puts the marks of `/** text */` in their own lines, if it does not fit in one.
fn split_one_line(block: &Block, limits: &Limits) -> Option<(Vec<String>, usize)> {
    let line = format!("{}{} */", block.first_prefix, block.lines[0]);
    if wrap::columns(&line, limits.tab_width) <= limits.width {
        return None;
    }
    let inside = Block {
        first_prefix: block.prefix.clone(),
        prefix: block.prefix.clone(),
        lines: block.lines.clone(),
        margin: block.margin.clone(),
        ..*block
    };
    let (wrapped, paragraphs) = rewrite_lines(&inside, limits);
    if wrapped.len() == 1 {
        return None;
    }
    let opening = block.first_prefix.clone();
    let closing = format!("{}/", block.prefix);
    Some(([vec![opening], wrapped, vec![closing]].concat(), paragraphs))
}

fn rewrite_lines(block: &Block, limits: &Limits) -> (Vec<String>, usize) {
    let prefix_of = |line: usize| if line == 0 { &block.first_prefix } else { &block.prefix };
    let original = || block.lines.iter().enumerate().map(|(position, line)| format!("{}{line}", prefix_of(position)));
    if directive::is_licence(&block.lines) {
        return (original().collect(), 0);
    }
    let pieces = prose::pieces(block);
    let paragraphs = pieces.iter().filter(|piece| matches!(piece, Piece::Paragraph(_))).count();
    let last_piece = pieces.len().saturating_sub(1);
    let lengths: Vec<usize> = original().map(|line| wrap::columns(&line, limits.tab_width)).collect();
    let author_width = author_width(&lengths, limits.width);
    let mut lines = Vec::new();
    for (position, piece) in pieces.into_iter().enumerate() {
        let closing = if position == last_piece { closing_in_line(block) } else { "" };
        match piece {
            Piece::Fixed(fixed) => {
                for line in fixed {
                    lines.push(format!("{}{line}", prefix_of(lines.len())));
                }
                if let Some(last) = lines.last_mut() {
                    last.push_str(closing);
                }
            }
            Piece::Paragraph(paragraph) => {
                let margins = Margins {
                    first: format!("{}{}", prefix_of(lines.len()), paragraph.first_indent),
                    others: format!("{}{}", block.prefix, paragraph.indent),
                    closing,
                };
                lines.extend(wrap::wrap(&paragraph, &margins, author_width, limits));
            }
        }
    }
    (lines, paragraphs)
}

/// The width that the author of the comment had in mind: its longest line. If only a few lines are
/// too long, they are the exception, and the longest of the others says it.
fn author_width(lengths: &[usize], width: usize) -> usize {
    let (fitting, long): (Vec<usize>, Vec<usize>) = lengths.iter().partition(|&&length| length <= width);
    let usual = if long.len() < fitting.len() { fitting } else { long };
    usual.into_iter().max().unwrap_or(width)
}

/// The new comment has the same words and the same paragraphs, and it would not change again.
fn is_safe(old: &Block, new: &Rewritten, language: &Language, limits: &Limits, line_end: &str) -> bool {
    let Ok(comments) = scan::comments(&new.text, language) else { return false };
    let blocks = block::blocks(&new.text, &comments, language);
    let [block] = blocks.as_slice() else { return false };
    words(old).eq(words(block)) && rewrite_block(block, &new.text, limits, line_end) == *new
}

fn words<'a>(block: &'a Block) -> impl Iterator<Item = &'a str> {
    let words = block.lines.iter().flat_map(|line| line.split_whitespace());
    // The end of a comment is `*/` after a word, and `/` in its own line, after the ` *`.
    words.filter(|word| !matches!(*word, "*/" | "/"))
}
