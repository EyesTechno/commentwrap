//! Reads the text of a comment: which lines are a paragraph, and which have to stay as they are.

use crate::code;
use crate::shape::{self, Start};

#[derive(Debug, PartialEq)]
pub enum Piece<'a> {
    /// Lines that do not change: blank, code, tables, drawings...
    Fixed(Vec<&'a str>),
    Paragraph(Paragraph<'a>),
}

#[derive(Debug, PartialEq)]
pub struct Paragraph<'a> {
    /// The lines as they are in the comment, after its prefix.
    pub lines: &'a [&'a str],
    /// The spaces between the prefix of the comment and the text, in the first line and in the
    /// others.
    pub first_indent: String,
    pub indent: String,
}

const BLOCK_CODE_TAGS: &[&str] = &["@example", "@code", "\\code", "@verbatim", "@startuml", "@dot", "@snippet"];
const TAG_INDENT: usize = 2;
/// Markdown reads a line with these spaces as code.
const CODE_INDENT: usize = 4;

struct Reader<'a> {
    lines: &'a [&'a str],
    has_tags: bool,
    at: usize,
    pieces: Vec<Piece<'a>>,
    has_item_before: bool,
}

pub fn pieces<'a>(lines: &'a [&'a str], has_tags: bool) -> Vec<Piece<'a>> {
    let mut reader = Reader { lines, has_tags, at: 0, pieces: Vec::new(), has_item_before: false };
    while reader.at < lines.len() {
        reader.read_piece();
    }
    reader.pieces
}

impl<'a> Reader<'a> {
    fn read_piece(&mut self) {
        let line = self.lines[self.at];
        let text = line.trim();
        if let Some(end) = self.end_of_code(text) {
            self.keep_until(end);
            return;
        }
        if !self.is_text_line(line) {
            self.keep_until(self.at + 1);
            return;
        }
        let end = self.end_of_paragraph();
        match self.paragraph(end) {
            Some(paragraph) => {
                self.has_item_before |= matches!(shape::start(text), Start::Item(_));
                self.pieces.push(Piece::Paragraph(paragraph));
                self.at = end;
            }
            None => self.keep_until(end),
        }
    }

    fn keep_until(&mut self, end: usize) {
        self.pieces.push(Piece::Fixed(self.lines[self.at..end].to_vec()));
        self.at = end;
    }

    /// If a piece of code starts here, the line after it: ` ``` `, `<pre>` or `@example`.
    fn end_of_code(&self, text: &str) -> Option<usize> {
        let find_end = |is_end: &dyn Fn(&str) -> bool| {
            let rest = &self.lines[self.at + 1..];
            rest.iter().position(|line| is_end(line.trim())).map(|position| self.at + 1 + position)
        };
        for fence in ["```", "~~~"] {
            if text.starts_with(fence) {
                return Some(find_end(&|line| line.starts_with(fence)).map_or(self.lines.len(), |end| end + 1));
            }
        }
        if text.contains("<pre") && !text.contains("</pre>") {
            return Some(find_end(&|line| line.contains("</pre>")).map_or(self.lines.len(), |end| end + 1));
        }
        if self.has_tags && BLOCK_CODE_TAGS.iter().any(|tag| text.starts_with(tag)) {
            return Some(find_end(&|line| line.starts_with('@')).unwrap_or(self.lines.len()));
        }
        None
    }

    fn is_text_line(&self, line: &str) -> bool {
        let text = line.trim();
        // `//text` without a space is code that somebody commented out.
        if text.is_empty() || !line.starts_with(' ') {
            return false;
        }
        let extra_indent = indent_of(line).len() - 1;
        match shape::start(text) {
            Start::Fixed => false,
            Start::Item(_) => extra_indent < CODE_INDENT || self.has_item_before,
            Start::Tag => self.has_tags && extra_indent == 0,
            Start::Label | Start::Html | Start::Text => extra_indent == 0,
        }
    }

    /// The line after the last one that continues the text of this one.
    fn end_of_paragraph(&self) -> usize {
        let first = self.lines[self.at];
        let first_start = shape::start(first.trim());
        let mut end = self.at + 1;
        while let Some(line) = self.lines.get(end) {
            let is_deeper = indent_of(line).len() > indent_of(first).len();
            let is_same = indent_of(line) == indent_of(first);
            let is_continuation = match first_start {
                Start::Text => is_same,
                // Text at the margin after an item is a new paragraph for who reads it.
                Start::Item(_) => is_deeper,
                _ => is_deeper || is_same,
            };
            let is_text = shape::start(line.trim()) == Start::Text;
            if !is_text || !is_continuation || has_wanted_end(self.lines[end - 1]) {
                break;
            }
            end += 1;
        }
        end
    }

    /// `None` if it is not text after all.
    fn paragraph(&self, end: usize) -> Option<Paragraph<'a>> {
        let lines = &self.lines[self.at..end];
        let line_before = self.at.checked_sub(1).map_or("", |before| self.lines[before].trim());
        let line_after = self.lines.get(end).map_or("", |after| after.trim());
        let touches_code = code::is_code(line_before) || code::is_code(line_after);
        let is_sentence = lines.iter().any(|line| code::has_sentence_word(line));
        // `Title` and then `-----`
        let is_title = is_underline(line_after);
        if is_title || touches_code && !is_sentence {
            return None;
        }
        let first_indent = indent_of(lines[0]);
        let indent = match lines.get(1) {
            Some(second) => indent_of(second).to_string(),
            None => format!("{first_indent}{}", " ".repeat(hanging_indent(lines[0].trim()))),
        };
        if lines[1..].iter().any(|line| indent_of(line) != indent) {
            return None;
        }
        Some(Paragraph { lines, first_indent: first_indent.to_string(), indent })
    }
}

fn hanging_indent(text: &str) -> usize {
    match shape::start(text) {
        Start::Item(length) => length,
        Start::Tag => TAG_INDENT,
        _ => 0,
    }
}

/// Two spaces at the end of a line are a line break in Markdown, and a word cut with a hyphen
/// cannot be joined with its other half.
fn has_wanted_end(line: &str) -> bool {
    line.ends_with("  ") || line.trim_end().ends_with('-')
}

fn is_underline(text: &str) -> bool {
    text.len() >= 2 && (text.bytes().all(|byte| byte == b'-') || text.bytes().all(|byte| byte == b'='))
}

fn indent_of(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}
