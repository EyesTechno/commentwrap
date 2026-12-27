//! Reads the text of a comment: which lines are a paragraph, and which have to stay as they are.

use crate::block::{indent_of, Block};
use crate::docstring::FieldIndent;
use crate::shape::{self, Start};
use crate::{code, commented, docstring, sentence, words};

/// How the text is written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Markup {
    Plain,
    /// `@param` has a meaning here.
    Tags,
    /// The text of a Python string. If it is not raw, `\` has a meaning.
    Docstring {
        is_raw: bool,
    },
}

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

/// Tags with code after them, up to the next tag.
const CODE_TAGS: &[&str] = &["@example", "@snippet"];
/// Tags with code, a drawing or a formula after them, and the tag that ends it. They start with `@` or `\`.
const CLOSED_CODE_TAGS: &[(&str, &str)] = &[
    ("code", "endcode"),
    ("verbatim", "endverbatim"),
    ("startuml", "enduml"),
    ("dot", "enddot"),
    ("msc", "endmsc"),
    ("f[", "f]"),
    ("f{", "f}"),
];
const OUTPUT_TITLES: &[&str] = &["output:", "unordered output:"];
/// Between the columns of a table that has no bars at its sides.
const COLUMN_MARK: &str = " | ";
const TAG_INDENT: usize = 2;
/// One space more than the margin has no meaning. Some have it before all the text, but not after
/// `/**` nor before `@param`.
const LOOSE_INDENT: &str = " ";
/// Markdown reads a line with these spaces as code.
const CODE_INDENT: usize = 4;

pub struct Reader<'a> {
    pub lines: &'a [&'a str],
    /// The columns of each line, with its prefix.
    lengths: &'a [usize],
    /// The longest line that the author wanted.
    author_width: usize,
    pub at: usize,
    pub pieces: Vec<Piece<'a>>,
    /// The indentation of the text. More than this has a meaning.
    pub margin: &'a str,
    /// In a docstring, this part has `name: text` for each argument.
    pub has_entries: bool,
    pub field_indent: FieldIndent,
    markup: Markup,
    opens_with_text: bool,
    has_item_before: bool,
}

pub fn pieces<'a>(block: &'a Block, lengths: &'a [usize], author_width: usize) -> Vec<Piece<'a>> {
    let mut reader = Reader {
        lines: &block.lines,
        lengths,
        author_width,
        at: 0,
        pieces: Vec::new(),
        margin: &block.margin,
        has_entries: false,
        field_indent: FieldIndent::Spaces(0),
        markup: block.markup,
        opens_with_text: block.opens_with_text,
        has_item_before: false,
    };
    if reader.is_docstring() {
        return docstring::pieces(reader, &block.margin);
    }
    while reader.at < block.lines.len() {
        reader.read_piece();
    }
    reader.pieces
}

impl<'a> Reader<'a> {
    pub fn read_piece(&mut self) {
        let text = self.lines[self.at].trim();
        if let Some(end) = self.end_of_code(text) {
            self.keep_until(end);
            return;
        }
        if !self.is_text_line(self.at) {
            self.keep_until(self.at + 1);
            return;
        }
        let end = self.end_of_paragraph();
        match self.paragraph(end) {
            Some(paragraph) => {
                self.has_item_before |= matches!(self.start_of(self.at), Start::Item(_));
                self.pieces.push(Piece::Paragraph(paragraph));
                self.at = end;
            }
            None => self.keep_until(end),
        }
    }

    pub fn keep_until(&mut self, end: usize) {
        if end > self.at {
            self.pieces.push(Piece::Fixed(self.lines[self.at..end].to_vec()));
            self.at = end;
        }
    }

    fn is_docstring(&self) -> bool {
        matches!(self.markup, Markup::Docstring { .. })
    }

    /// A first line that comes after the opening mark counts as one with the margin.
    pub fn indent_at(&self, line: usize) -> &'a str {
        if line == 0 && self.opens_with_text {
            self.margin
        } else {
            indent_of(self.lines[line])
        }
    }

    fn start_of(&self, line: usize) -> Start {
        let text = self.lines[line].trim();
        if self.is_docstring() {
            docstring::start(text, self.has_entries)
        } else {
            shape::start(text)
        }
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
        if self.markup == Markup::Tags {
            let next_tag = || find_end(&|line| line.starts_with('@')).unwrap_or(self.lines.len());
            if let Some(closing) = closing_tag(text) {
                if has_tag(text, closing) {
                    return Some(self.at + 1);
                }
                return Some(find_end(&|line| has_tag(line, closing)).map_or_else(next_tag, |end| end + 1));
            }
            if CODE_TAGS.iter().any(|tag| text.starts_with(tag)) {
                return Some(next_tag());
            }
        }
        if !self.is_docstring() && starts_program_output(text) {
            return Some(self.lines.len());
        }
        None
    }

    fn is_text_line(&self, line: usize) -> bool {
        let indent = self.indent_at(line);
        // `//text` without a space is code that somebody commented out.
        if self.lines[line].trim().is_empty() || !indent.starts_with(self.margin) {
            return false;
        }
        let extra_indent = indent.len() - self.margin.len();
        match self.start_of(line) {
            Start::Fixed => false,
            Start::Item(_) => extra_indent < CODE_INDENT || self.has_item_before || self.is_docstring(),
            Start::Tag => self.markup == Markup::Tags && extra_indent == 0,
            Start::Text => extra_indent == 0 || self.has_loose_indent(line),
            Start::Field(_) | Start::Label | Start::Marked => extra_indent == 0,
        }
    }

    fn has_loose_indent(&self, line: usize) -> bool {
        !self.is_docstring() && self.indent_at(line).strip_prefix(self.margin) == Some(LOOSE_INDENT)
    }

    /// The line after the last one that continues the text of this one.
    fn end_of_paragraph(&self) -> usize {
        let first_indent = self.indent_at(self.at);
        let first_start = self.start_of(self.at);
        let mut end = self.at + 1;
        while end < self.lines.len() {
            let is_deeper = self.indent_at(end).len() > first_indent.len();
            let is_same = self.indent_at(end) == first_indent;
            let is_continuation = match first_start {
                Start::Text => is_same || self.at == 0 && self.has_loose_indent(end),
                // Text at the margin after an item is a new paragraph for who reads it.
                Start::Item(_) | Start::Field(_) => is_deeper,
                _ => is_deeper || is_same,
            };
            let is_text = self.start_of(end) == Start::Text || self.goes_on_at(end);
            if !is_text || !is_continuation || has_wanted_end(self.lines[end - 1]) {
                break;
            }
            end += 1;
        }
        end
    }

    /// If this line, which looks like something else, is the rest of the sentence of the one before.
    fn goes_on_at(&self, line: usize) -> bool {
        let (before, text) = (self.lines[line - 1].trim(), self.lines[line].trim());
        if text.is_empty() || self.is_docstring() && docstring::has_own_mark(text) {
            return false;
        }
        let needed = self.lengths[line - 1] + 1 + words::first_part(text).chars().count();
        let had_no_room = needed > self.author_width;
        let is_statement = code::is_statement(text) && !sentence::ends_in_joining_word(before);
        had_no_room && !is_statement && shape::can_go_on(text) && !before.ends_with([':', ';'])
    }

    /// `None` if it is not text after all.
    fn paragraph(&self, end: usize) -> Option<Paragraph<'a>> {
        let lines = &self.lines[self.at..end];
        let line_before = self.at.checked_sub(1).map_or("", |before| self.lines[before].trim());
        // The `/` that ends a block is not a line of code.
        let line_after = self.lines.get(end).map(|after| after.trim()).filter(|after| *after != "/").unwrap_or("");
        let touches_code = code::is_code(line_before) || code::is_code(line_after);
        let is_sentence = lines.iter().any(|line| code::has_sentence_word(line));
        // `name: text` can be the explanation of a name, but not next to `name: 3`.
        let without_bullet = |line: &'a str| line.trim().trim_start_matches("- ");
        let is_setting = code::is_entry(without_bullet(lines[0]))
            && [line_before, line_after].iter().any(|line| code::is_setting(without_bullet(line)));
        // Settings with a text as their value, one in each line.
        let has_only_entries = lines.len() > 1 && lines.iter().all(|line| code::is_entry(without_bullet(line)));
        let is_before_deeper = end < self.lines.len() && self.indent_at(end).len() > self.indent_at(end - 1).len();
        let opens_block = is_before_deeper && commented::opens_block(lines);
        // `Title` and then `-----`
        let is_title = is_underline(line_after);
        let is_table = is_table_rule(line_before) || is_table_rule(line_after) || lines.len() > 1;
        let is_row = is_table && lines.iter().all(|line| line.contains(COLUMN_MARK));
        let is_code = is_setting || has_only_entries || opens_block || touches_code && !is_sentence;
        if is_title || is_row || is_code || self.is_unclear_in_docstring(end) {
            return None;
        }
        let first_indent = indent_of(lines[0]);
        let indent = match lines.get(1) {
            Some(second) => indent_of(second).to_string(),
            None => format!("{}{}", self.indent_at(self.at), " ".repeat(self.hanging_indent())),
        };
        if lines[1..].iter().any(|line| indent_of(line) != indent) {
            return None;
        }
        Some(Paragraph { lines, first_indent: first_indent.to_string(), indent })
    }

    fn is_unclear_in_docstring(&self, end: usize) -> bool {
        let Markup::Docstring { is_raw } = self.markup else { return false };
        let has_escape = !is_raw && self.lines[self.at..end].iter().any(|line| line.contains('\\'));
        let has_text_after = self.lines.get(end).is_some_and(|line| !line.trim().is_empty());
        let is_part = has_text_after && {
            let (indent, next_indent) = (self.indent_at(self.at), self.indent_at(end));
            let is_deeper = next_indent.len() > indent.len();
            let is_same = next_indent == indent;
            docstring::is_part_of_something_else(self.start_of(self.at), self.lines[end].trim(), is_deeper, is_same)
        };
        has_escape || is_part
    }

    fn hanging_indent(&self) -> usize {
        match self.start_of(self.at) {
            Start::Item(length) => length,
            Start::Tag => shape::tag_text_column(self.lines[self.at].trim()).unwrap_or(TAG_INDENT),
            Start::Field(name_length) => match self.field_indent {
                FieldIndent::Spaces(spaces) => spaces,
                FieldIndent::UnderText => name_length,
            },
            _ => 0,
        }
    }
}

/// `endcode` for a line that starts with `@code` or `\code{.cpp}`, but nothing for `@codeowner`.
fn closing_tag(text: &str) -> Option<&'static str> {
    let text = text.strip_prefix(['@', '\\'])?;
    let is_opening = |name: &str| {
        let is_word = name.ends_with(|last: char| last.is_ascii_alphabetic());
        let rest = text.strip_prefix(name);
        rest.is_some_and(|rest| !is_word || !rest.starts_with(|next: char| next.is_ascii_alphanumeric()))
    };
    CLOSED_CODE_TAGS.iter().find(|(name, _)| is_opening(name)).map(|(_, closing)| *closing)
}

fn has_tag(line: &str, name: &str) -> bool {
    line.match_indices(name).any(|(start, _)| line[..start].ends_with(['@', '\\']))
}

/// `go test` compares what an example prints with the lines after this one.
fn starts_program_output(text: &str) -> bool {
    OUTPUT_TITLES.iter().any(|title| text.get(..title.len()).is_some_and(|start| start.eq_ignore_ascii_case(title)))
}

/// Two spaces at the end of a line are a line break in Markdown, and a word cut with a hyphen
/// cannot be joined with its other half.
fn has_wanted_end(line: &str) -> bool {
    line.ends_with("  ") || line.trim_end().ends_with('-')
}

/// `--- | :---:`, below the titles of a table.
fn is_table_rule(text: &str) -> bool {
    text.contains('|') && text.contains('-') && text.bytes().all(|byte| b"|-: ".contains(&byte))
}

fn is_underline(text: &str) -> bool {
    let mark = text.bytes().next().filter(|byte| b"-=~^".contains(byte));
    text.len() >= 2 && text.bytes().all(|byte| Some(byte) == mark)
}
