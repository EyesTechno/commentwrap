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
        let line_end = line_end_after(&source[block.start..]);
        let new = rewrite_block(&block, old, limits, line_end);
        let has_changed = !new.lines().eq(old.lines());
        if has_changed && is_safe(&block, &new, language, limits, line_end) {
            rewritten.push_str(&source[copied..block.start]);
            rewritten.push_str(&new);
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

fn rewrite_block(block: &Block, old: &str, limits: &Limits, line_end: &str) -> String {
    let lines = if block.is_one_line { split_one_line(block, limits) } else { Some(rewrite_lines(block, limits)) };
    let closing_below = block.closing.trim_start_matches(closing_in_line(block));
    lines.map_or(old.to_string(), |lines| lines.join(line_end) + closing_below)
}

/// The part of the closing that is in the same line as the end of the text.
fn closing_in_line<'a>(block: &Block<'a>) -> &'a str {
    block.closing.split(['\r', '\n']).next().unwrap_or("")
}

/// Puts the marks of `/** text */` in their own lines, if it does not fit in one.
fn split_one_line(block: &Block, limits: &Limits) -> Option<Vec<String>> {
    let line = format!("{}{} */", block.first_prefix, block.lines[0]);
    if wrap::columns(&line, limits.tab_width) <= limits.width {
        return None;
    }
    let inside = Block {
        first_prefix: block.prefix.clone(),
        prefix: block.prefix.clone(),
        lines: block.lines.clone(),
        ..*block
    };
    let wrapped = rewrite_lines(&inside, limits);
    if wrapped.len() == 1 {
        return None;
    }
    let opening = block.first_prefix.clone();
    let closing = format!("{}/", block.prefix);
    Some([vec![opening], wrapped, vec![closing]].concat())
}

fn rewrite_lines(block: &Block, limits: &Limits) -> Vec<String> {
    let prefix_of = |line: usize| if line == 0 { &block.first_prefix } else { &block.prefix };
    let original = || block.lines.iter().enumerate().map(|(position, line)| format!("{}{line}", prefix_of(position)));
    if directive::is_licence(&block.lines) {
        return original().collect();
    }
    let pieces = prose::pieces(&block.lines, block.margin, block.markup);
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
    lines
}

/// The width that the author of the comment had in mind: its longest line. If only a few lines are
/// too long, they are the exception, and the longest of the others says it.
fn author_width(lengths: &[usize], width: usize) -> usize {
    let (fitting, long): (Vec<usize>, Vec<usize>) = lengths.iter().partition(|&&length| length <= width);
    let usual = if long.len() < fitting.len() { fitting } else { long };
    usual.into_iter().max().unwrap_or(width)
}

/// What has to be the same in the old comment and in the new one.
#[derive(PartialEq)]
struct Reading {
    words: Vec<String>,
    paragraphs: usize,
}

/// The new comment has the same words and the same paragraphs, and it would not change again.
fn is_safe(old: &Block, new: &str, language: &Language, limits: &Limits, line_end: &str) -> bool {
    let Ok(comments) = scan::comments(new, language) else { return false };
    let blocks = block::blocks(new, &comments, language);
    let [block] = blocks.as_slice() else { return false };
    reading(old) == reading(block) && rewrite_block(block, new, limits, line_end) == new
}

fn reading(block: &Block) -> Reading {
    let words = block.lines.iter().flat_map(|line| line.split_whitespace());
    let pieces = prose::pieces(&block.lines, block.margin, block.markup);
    Reading {
        // The end of a comment is `*/` after a word, and `/` in its own line, after the ` *`.
        words: words.filter(|word| !matches!(*word, "*/" | "/")).map(String::from).collect(),
        paragraphs: pieces.iter().filter(|piece| matches!(piece, Piece::Paragraph(_))).count(),
    }
}
