//! Groups the comments of a file into blocks: the lines that are read as one text.

use crate::language::Language;
use crate::scan::{Comment, Kind};

/// Comments that take whole lines. One that comes after code is not here.
#[derive(Debug, PartialEq)]
pub struct Block<'a> {
    /// The bytes of the file that it takes, from the start of its first line to the end of the
    /// last.
    pub start: usize,
    pub end: usize,
    /// What comes before the text in the first line, such as `  /**`, and in the others.
    pub first_prefix: String,
    pub prefix: String,
    /// The text of each line, with the space that separates it from the prefix.
    pub lines: Vec<&'a str>,
    /// `/** ... */` in one line, which becomes several if it does not fit.
    pub is_one_line: bool,
    /// `@param` has a meaning here.
    pub has_tags: bool,
}

pub fn blocks<'a>(source: &'a str, comments: &[Comment], language: &Language) -> Vec<Block<'a>> {
    let mut found: Vec<Block> = Vec::new();
    for comment in comments {
        let Some(line_start) = start_of_whole_line(source, comment) else { continue };
        let next = match comment.kind {
            Kind::Line => line_block(source, comment, line_start, language),
            Kind::Block => starred_block(source, comment, line_start),
        };
        let Some(next) = next else { continue };
        match found.last_mut() {
            Some(last) if comment.kind == Kind::Line && continues(source, last, &next) => {
                last.lines.extend(next.lines);
                last.end = next.end;
            }
            _ => found.push(next),
        }
    }
    found
}

/// The start of the line, if the comment has nothing before it and nothing after it.
fn start_of_whole_line(source: &str, comment: &Comment) -> Option<usize> {
    let line_start = source[..comment.start].rfind('\n').map_or(0, |position| position + 1);
    let after = source[comment.end..].lines().next().unwrap_or("");
    let is_alone = source[line_start..comment.start].trim().is_empty() && after.trim().is_empty();
    is_alone.then_some(line_start)
}

fn continues(source: &str, last: &Block, next: &Block) -> bool {
    let is_next_line = matches!(&source[last.end..next.start], "\n" | "\r\n");
    is_next_line && !last.first_prefix.contains("/*") && last.prefix == next.prefix
}

fn line_block<'a>(source: &'a str, comment: &Comment, line_start: usize, language: &Language) -> Option<Block<'a>> {
    let text = &source[comment.start..comment.end];
    let marker = language.line_markers.iter().find(|marker| text.starts_with(**marker))?;
    let prefix = format!("{}{marker}", &source[line_start..comment.start]);
    Some(Block {
        start: line_start,
        end: comment.end,
        first_prefix: prefix.clone(),
        prefix,
        lines: vec![&text[marker.len()..]],
        is_one_line: false,
        has_tags: marker.len() == "///".len(),
    })
}

/// `/* ... */` with a `*` at the start of each line, or in one line. The other shapes are left
/// alone.
fn starred_block<'a>(source: &'a str, comment: &Comment, line_start: usize) -> Option<Block<'a>> {
    let text = &source[comment.start..comment.end];
    let opening = if text.starts_with("/**") && text.len() > "/**/".len() { "/**" } else { "/*" };
    let indent = &source[line_start..comment.start];
    let mut block = Block {
        start: line_start,
        end: comment.end,
        first_prefix: format!("{indent}{opening}"),
        prefix: format!("{indent} *"),
        lines: Vec::new(),
        is_one_line: false,
        has_tags: true,
    };
    let mut lines = text[opening.len()..].lines();
    let first = lines.next()?;
    if let Some(only) = first.strip_suffix("*/") {
        block.is_one_line = true;
        block.lines.push(only.trim_end());
        return Some(block);
    }
    block.lines.push(first);
    for line in lines {
        // The end of the last line, `*/`, stays as a word of the text.
        block.lines.push(line.strip_prefix(block.prefix.as_str())?);
    }
    Some(block)
}
