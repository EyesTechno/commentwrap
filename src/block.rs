//! Groups the comments of a file into blocks: the lines that are read as one text.

use crate::directive;
use crate::language::Language;
use crate::prose::Markup;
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
    /// What ends the comment after its text, such as `"""`, with the spaces and lines before it.
    pub closing: &'a str,
    /// The indentation of the text, after the prefix.
    pub margin: String,
    pub markup: Markup,
    /// The first line comes after the mark that opens the comment, and not after the margin.
    pub opens_with_text: bool,
}

/// Most comments have one space between their mark and the text.
const COMMENT_MARGIN: &str = " ";

pub fn blocks<'a>(source: &'a str, comments: &[Comment], language: &Language) -> Vec<Block<'a>> {
    let mut found: Vec<Block> = Vec::new();
    for comment in comments {
        let Some(line_start) = start_of_whole_line(source, comment) else { continue };
        let next = match comment.kind {
            Kind::Line => line_block(source, comment, line_start, language),
            Kind::Block => {
                starred_block(source, comment, line_start).or_else(|| plain_block(source, comment, line_start))
            }
            Kind::Docstring => docstring_block(source, comment, line_start),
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
    found.retain(|block| !is_cgo(source, block));
    found
}

/// The start of the line, if the comment has nothing before it and nothing after it. It does not read
/// the rest of the line, because a file of only one line can have thousands of comments.
fn start_of_whole_line(source: &str, comment: &Comment) -> Option<usize> {
    let is_space = |character: char| character.is_whitespace() && character != '\n';
    let before = source[..comment.start].trim_end_matches(is_space);
    let after = source[comment.end..].trim_start_matches(is_space);
    let is_alone = (before.is_empty() || before.ends_with('\n')) && (after.is_empty() || after.starts_with('\n'));
    is_alone.then_some(before.len())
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
        closing: "",
        margin: COMMENT_MARGIN.to_string(),
        markup: if marker.len() == "///".len() { Markup::Tags } else { Markup::Plain },
        opens_with_text: false,
    })
}

/// `/* ... */` with a `*` at the start of each line, below the `*` or the `/` of the first one, or in
/// one line.
fn starred_block<'a>(source: &'a str, comment: &Comment, line_start: usize) -> Option<Block<'a>> {
    let text = &source[comment.start..comment.end];
    let opening = opening_mark(text);
    let indent = &source[line_start..comment.start];
    let mut block = Block {
        start: line_start,
        end: comment.end,
        first_prefix: format!("{indent}{opening}"),
        prefix: format!("{indent} *"),
        lines: Vec::new(),
        is_one_line: false,
        closing: "",
        margin: COMMENT_MARGIN.to_string(),
        markup: Markup::Tags,
        opens_with_text: false,
    };
    let mut lines = text[opening.len()..].lines();
    let first = lines.next()?;
    if let Some(only) = first.strip_suffix("*/") {
        block.is_one_line = true;
        block.lines.push(only.trim_end());
        return Some(block);
    }
    block.lines.push(first);
    let below_slash = format!("{indent}*");
    // A `*/` alone does not say where the others go.
    let has_other_stars = lines.clone().count() > 1;
    if has_other_stars && lines.clone().all(|line| line.starts_with(&below_slash)) {
        block.prefix = below_slash;
    }
    for line in lines {
        // The end of the last line, `*/`, stays as a word of the text.
        block.lines.push(line.strip_prefix(block.prefix.as_str())?);
    }
    Some(block)
}

fn opening_mark(comment: &str) -> &'static str {
    if comment.starts_with("/**") && comment.len() > "/**/".len() {
        "/**"
    } else {
        "/*"
    }
}

/// A line that starts with one of these is code that somebody commented out, or another kind of
/// comment.
const NOT_PLAIN_STARTS: &[&str] = &["*", "//", "/*", "#"];

/// `/* ... */` of several lines with only text in them. The lines keep their indentation.
fn plain_block<'a>(source: &'a str, comment: &Comment, line_start: usize) -> Option<Block<'a>> {
    let text = &source[comment.start..comment.end];
    let opening = opening_mark(text);
    let content = without_last_stars(&text[opening.len()..text.len() - "*/".len()]).trim_end();
    let first_line = content.lines().next()?;
    let spaces = indent_of(first_line);
    let first_text = &first_line[spaces.len()..];
    let is_unknown = |line: &str| NOT_PLAIN_STARTS.iter().any(|start| line.trim_start().starts_with(start));
    // `/*text` is usually code.
    let has_no_space = !first_text.is_empty() && spaces.is_empty();
    if has_no_space || directive::is_directive(first_text) || content.lines().any(is_unknown) {
        return None;
    }
    let first_prefix = format!("{}{opening}{spaces}", &source[line_start..comment.start]);
    let other_lines = || content.lines().skip(1).filter(|line| !line.trim().is_empty());
    let shortest_indent = other_lines().map(indent_of).min_by_key(|indent| indent.len());
    let margin = shortest_indent.map_or(" ".repeat(first_prefix.len()), String::from);
    if !other_lines().all(|line| line.starts_with(&margin)) {
        return None;
    }
    Some(Block {
        start: line_start,
        end: comment.end,
        first_prefix,
        prefix: String::new(),
        lines: content[spaces.len()..].lines().collect(),
        is_one_line: false,
        closing: &text[opening.len() + content.len()..],
        margin,
        markup: Markup::Tags,
        opens_with_text: true,
    })
}

/// Some projects close with `**/`. In `**bold***/` the stars are of the text.
fn without_last_stars(content: &str) -> &str {
    let without_stars = content.trim_end_matches('*');
    if without_stars.ends_with(char::is_whitespace) {
        without_stars
    } else {
        content
    }
}

pub fn indent_of(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

/// In Go, the comment before `import "C"` is code in C.
fn is_cgo(source: &str, block: &Block) -> bool {
    source[block.end..].trim_start().starts_with("import \"C\"")
}

/// The lines keep their indentation, because the blank ones have none.
fn docstring_block<'a>(source: &'a str, comment: &Comment, line_start: usize) -> Option<Block<'a>> {
    const QUOTES_LENGTH: usize = "\"\"\"".len();
    let text = &source[comment.start..comment.end];
    let opening = &text[..text.find(['"', '\''])? + QUOTES_LENGTH];
    let inside = &text[opening.len()..text.len() - QUOTES_LENGTH];
    let content = inside.trim_end();
    let is_raw = opening.starts_with(['r', 'R']);
    // A character by its name, which can have spaces.
    let has_named_character = !is_raw && content.contains("\\N{");
    if has_named_character {
        return None;
    }
    let indent = &source[line_start..comment.start];
    Some(Block {
        start: line_start,
        end: comment.end,
        first_prefix: format!("{indent}{opening}"),
        prefix: String::new(),
        lines: content.lines().collect(),
        is_one_line: false,
        closing: &text[opening.len() + content.len()..],
        margin: indent.to_string(),
        markup: Markup::Docstring { is_raw },
        opens_with_text: true,
    })
}
