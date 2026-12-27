//! Reads the text of a Python docstring, which has more structure than a comment: the sections of
//! Google and NumPy, the fields of Sphinx, examples with `>>>` and blocks that depend on their
//! indentation. What is not clearly text stays as it is.

use crate::prose::{Piece, Reader};
use crate::shape::{self, Start};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Section {
    /// `name (type): text`, one for each argument.
    Entries,
    /// Text.
    Prose,
    Code,
}

const GOOGLE_SECTIONS: &[(&str, Section)] = &[
    ("Args:", Section::Entries),
    ("Arguments:", Section::Entries),
    ("Attributes:", Section::Entries),
    ("Keyword Args:", Section::Entries),
    ("Keyword Arguments:", Section::Entries),
    ("Other Parameters:", Section::Entries),
    ("Parameters:", Section::Entries),
    ("Raises:", Section::Entries),
    ("Warns:", Section::Entries),
    ("Note:", Section::Prose),
    ("Notes:", Section::Prose),
    ("Return:", Section::Prose),
    ("Returns:", Section::Prose),
    ("Warning:", Section::Prose),
    ("Warnings:", Section::Prose),
    ("Yield:", Section::Prose),
    ("Yields:", Section::Prose),
    ("Example:", Section::Code),
    ("Examples:", Section::Code),
];
/// Sections of NumPy that have a line such as `name : type` for each thing, and its text below.
const NUMPY_TERM_SECTIONS: &[&str] = &[
    "Attributes",
    "Methods",
    "Other Parameters",
    "Parameters",
    "Raises",
    "Receives",
    "Returns",
    "See Also",
    "Warns",
    "Yields",
];
/// `:param name: text`
const TEXT_FIELDS: &[&str] = &[
    "arg",
    "argument",
    "cvar",
    "except",
    "exception",
    "ivar",
    "key",
    "keyword",
    "param",
    "parameter",
    "raise",
    "raises",
    "return",
    "returns",
    "var",
    "yields",
];
/// Click does not touch the paragraph that comes after this line.
const CLICK_FIXED_MARK: &str = "\\b";
/// The first word of the text that docopt reads to know the options of a program.
const DOCOPT_MARK: &str = "usage:";
/// The second word of `name : type` and `name -- text`.
const TERM_MARKS: &[&str] = &[":", "-", "--"];

/// Where the second line of an argument starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldIndent {
    /// These spaces after the start of the first line.
    Spaces(usize),
    /// Below the text of the first line, after its name.
    UnderText,
}

const DEFAULT_FIELD_INDENT: FieldIndent = FieldIndent::Spaces(4);

/// `margin` is the indentation of the docstring.
pub fn pieces<'a>(mut reader: Reader<'a>, margin: &'a str) -> Vec<Piece<'a>> {
    if reader.lines.iter().any(|line| is_docopt_mark(line.trim())) {
        reader.keep_until(reader.lines.len());
        return reader.pieces;
    }
    reader.field_indent = usual_field_indent(&reader);
    reader.keep_until(end_of_summary(&reader));
    let mut sections = Sections { reader, margin, has_terms: false, entries_margin: None };
    while sections.reader.at < sections.reader.lines.len() {
        sections.read_part();
    }
    sections.reader.pieces
}

/// The part of the docstring where the reader is. The margin of the reader is the one of the text in
/// that part.
struct Sections<'a> {
    reader: Reader<'a>,
    /// The indentation of the docstring.
    margin: &'a str,
    /// In a section of NumPy such as `Parameters`.
    has_terms: bool,
    /// The indentation of the arguments, in a section of Google such as `Args:`.
    entries_margin: Option<&'a str>,
}

impl Sections<'_> {
    fn read_part(&mut self) {
        let text = self.reader.lines[self.reader.at].trim();
        let is_at_margin = has_indent(&self.reader, self.margin);
        let is_entry = self.entries_margin.is_some_and(|margin| has_indent(&self.reader, margin));
        if is_at_margin {
            self.leave_section();
        } else if is_entry {
            self.go_back_to_entries();
        }
        if let Some(end) = end_of_fixed_part(&self.reader) {
            self.reader.keep_until(end);
        } else if is_at_margin && is_numpy_title(&self.reader) {
            self.enter_numpy_section(text);
        } else if is_at_margin && (self.has_terms || google_section(text).is_some()) {
            self.enter_deeper_text(text);
        } else if is_entry && text.ends_with(':') {
            self.enter_text_of_entry();
        } else {
            self.reader.read_piece();
        }
    }

    fn leave_section(&mut self) {
        self.reader.margin = self.margin;
        self.reader.has_entries = false;
        self.entries_margin = None;
    }

    /// After the text of an argument, which can be deeper than its name.
    fn go_back_to_entries(&mut self) {
        self.reader.margin = self.entries_margin.unwrap_or(self.margin);
        self.reader.has_entries = true;
    }

    /// `title` has a line below it, which stays with it.
    fn enter_numpy_section(&mut self, title: &str) {
        self.has_terms = NUMPY_TERM_SECTIONS.contains(&title);
        self.reader.keep_until(self.reader.at + 2);
    }

    /// `owner` is a title of Google or a term of NumPy.
    fn enter_deeper_text(&mut self, owner: &str) {
        self.reader.keep_until(self.reader.at + 1);
        self.reader.margin = deeper_margin(&self.reader, self.margin);
        self.reader.has_entries = google_section(owner) == Some(Section::Entries);
        self.entries_margin = self.reader.has_entries.then_some(self.reader.margin);
    }

    /// `name:` alone, with its text in the next lines.
    fn enter_text_of_entry(&mut self) {
        self.reader.keep_until(self.reader.at + 1);
        self.reader.margin = deeper_margin(&self.reader, self.reader.margin);
        self.reader.has_entries = false;
    }
}

fn is_docopt_mark(text: &str) -> bool {
    let is_mark = text.get(..DOCOPT_MARK.len()).is_some_and(|start| start.eq_ignore_ascii_case(DOCOPT_MARK));
    is_mark && !text.ends_with("::")
}

/// What a line of a docstring is. `has_entries` if it is in a section such as `Args:`.
pub fn start(text: &str, has_entries: bool) -> Start {
    if let Some(description) = field_description(text, has_entries) {
        let is_text = shape::start(without_note(description)) == Start::Text;
        return if is_text { Start::Field(text.len() - description.len()) } else { Start::Fixed };
    }
    if has_own_mark(text) {
        return Start::Fixed;
    }
    match shape::start(text) {
        Start::Text if names_something(text) => Start::Label,
        start => start,
    }
}

/// What only a docstring has: a term, a directive, the title of a section or an example.
pub fn has_own_mark(text: &str) -> bool {
    let is_term = text.split_whitespace().nth(1).is_some_and(|word| TERM_MARKS.contains(&word));
    is_term || is_directive(text) || google_section(text).is_some()
}

/// `` `name`: text ``, often one for each line.
fn names_something(text: &str) -> bool {
    text.starts_with('`') && text.split_whitespace().next().is_some_and(|word| word.ends_with("`:"))
}

/// The line after a paragraph can say that it was not one: `next` is deeper, or has the same
/// indentation.
pub fn is_part_of_something_else(first: Start, next: &str, is_deeper: bool, is_same_indent: bool) -> bool {
    match first {
        // A term and its definition.
        Start::Text => is_deeper,
        // Its text goes on without indentation.
        Start::Item(_) | Start::Field(_) => is_same_indent && !starts_by_itself(next),
        _ => false,
    }
}

fn starts_by_itself(text: &str) -> bool {
    let is_field = text.starts_with(':') && !shape::is_role(text) || field_description(text, true).is_some();
    is_field || !matches!(start(text, true), Start::Text | Start::Fixed)
}

/// Programs such as pydoc and unittest read only the first line, so that one is not cut.
fn end_of_summary(reader: &Reader) -> usize {
    let is_blank = |line: &&str| line.trim().is_empty();
    let Some(first) = reader.lines.iter().position(|line| !is_blank(line)) else { return reader.lines.len() };
    let is_alone = reader.lines.get(first + 1).is_none_or(is_blank);
    let is_sentence = reader.lines[first].trim_end().ends_with(['.', '!', '?', ':']);
    if is_alone || is_sentence {
        first + 1
    } else {
        first
    }
}

/// `false` for a blank line.
fn has_indent(reader: &Reader, indent: &str) -> bool {
    !reader.lines[reader.at].trim().is_empty() && reader.indent_at(reader.at) == indent
}

/// The indentation of the text under a title, or the margin if there is none.
fn deeper_margin<'a>(reader: &Reader<'a>, margin: &'a str) -> &'a str {
    let rest = reader.at..reader.lines.len();
    let next = rest.into_iter().find(|&line| !reader.lines[line].trim().is_empty());
    next.map(|line| reader.indent_at(line)).filter(|indent| indent.len() > margin.len()).unwrap_or(margin)
}

/// The line after a part that depends on its indentation or that is not text.
fn end_of_fixed_part(reader: &Reader) -> Option<usize> {
    let text = reader.lines[reader.at].trim();
    if text.is_empty() {
        return Some(reader.at + 1);
    }
    if let Some(owner) = line_with_code_below(reader) {
        return Some(end_of_deeper(reader, owner));
    }
    if text.starts_with(">>>") || text == CLICK_FIXED_MARK {
        return Some(end_at_blank(reader));
    }
    if is_directive(text) || google_section(text) == Some(Section::Code) {
        return Some(end_of_deeper(reader, reader.at));
    }
    if is_table_border(text) {
        let last_border = reader.lines.iter().rposition(|line| is_table_border(line.trim()));
        return last_border.map(|border| border + 1);
    }
    None
}

/// The line before this one, if it ends in `::` and this one is deeper.
fn line_with_code_below(reader: &Reader) -> Option<usize> {
    let before = reader.lines[..reader.at].iter().rposition(|line| !line.trim().is_empty())?;
    let is_deeper = reader.indent_at(reader.at).len() > reader.indent_at(before).len();
    (is_deeper && reader.lines[before].trim_end().ends_with("::")).then_some(before)
}

fn end_of_deeper(reader: &Reader, owner: usize) -> usize {
    let indent = reader.indent_at(owner).len();
    let is_outside = |line: &usize| !reader.lines[*line].trim().is_empty() && reader.indent_at(*line).len() <= indent;
    (owner + 1..reader.lines.len()).find(is_outside).unwrap_or(reader.lines.len())
}

fn end_at_blank(reader: &Reader) -> usize {
    let rest = reader.lines[reader.at..].iter();
    rest.clone().position(|line| line.trim().is_empty()).map_or(reader.lines.len(), |length| reader.at + length)
}

/// `Parameters` and then `----------`
fn is_numpy_title(reader: &Reader) -> bool {
    let below = reader.lines.get(reader.at + 1).map_or("", |line| line.trim());
    below.len() >= "---".len() && below.bytes().all(|byte| byte == b'-')
}

fn google_section(text: &str) -> Option<Section> {
    GOOGLE_SECTIONS.iter().find(|(title, _)| *title == text).map(|(_, section)| *section)
}

/// `.. note::`, `.. [1] text` and `__ address`
fn is_directive(text: &str) -> bool {
    text == ".." || text.starts_with(".. ") || text.starts_with("__ ")
}

/// `=====  =====`
fn is_table_border(text: &str) -> bool {
    text.contains("= =") || text.contains("=  ") && text.bytes().all(|byte| matches!(byte, b'=' | b' '))
}

fn field_description(text: &str, has_entries: bool) -> Option<&str> {
    field_text(text).or_else(|| entry_text(text).filter(|_| has_entries))
}

/// The text after `(optional)`.
fn without_note(description: &str) -> &str {
    let note_end = description.strip_prefix('(').and_then(|note| note.find(") "));
    note_end.map_or(description, |end| description[end + "() ".len()..].trim_start())
}

/// The text of `:param name: text`.
fn field_text(text: &str) -> Option<&str> {
    let (name, description) = text.strip_prefix(':')?.split_once(": ")?;
    let kind = name.split_whitespace().next()?;
    TEXT_FIELDS.contains(&kind).then_some(description.trim_start())
}

/// The text of `name: text`, `name (type): text` or `one, two: text`.
fn entry_text(text: &str) -> Option<&str> {
    let names_end = text.find([':', '('])?;
    let (names, rest) = text.split_at(names_end);
    let is_name = |name: &str| {
        let name = name.trim();
        !name.is_empty() && name.chars().all(|character| character.is_alphanumeric() || "_*.`".contains(character))
    };
    let mark = if rest.starts_with('(') { "): " } else { ": " };
    let (_, description) = rest.split_once(mark)?;
    names.split(',').all(is_name).then_some(description.trim_start())
}

/// The indentation that the author gives to the second line of an argument, seen in the first one
/// that has two.
fn usual_field_indent(reader: &Reader) -> FieldIndent {
    let indent_of_second_line = |line: usize| {
        let Start::Field(name_length) = start(reader.lines[line].trim(), true) else { return None };
        let is_followed = !reader.lines[line + 1].trim().is_empty();
        let spaces = reader.indent_at(line + 1).len().checked_sub(reader.indent_at(line).len())?;
        let indent = if spaces == name_length { FieldIndent::UnderText } else { FieldIndent::Spaces(spaces) };
        (is_followed && spaces > 0).then_some(indent)
    };
    let last_line = reader.lines.len().saturating_sub(1);
    (0..last_line).find_map(indent_of_second_line).unwrap_or(DEFAULT_FIELD_INDENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_seen_in_the_three_styles() {
        assert_eq!(start(":param int a: the first one", false), Start::Field(14));
        assert_eq!(start(":raises ValueError: if there is none", false), Start::Field(20));
        assert_eq!(start("a (int, optional): The first one.", true), Start::Field(19));
        assert_eq!(start("*args: The other ones.", true), Start::Field(7));
        assert_eq!(start("a, b: The first ones.", true), Start::Field(6));
        assert_eq!(start("a : int", false), Start::Fixed);
    }

    #[test]
    fn what_other_programs_read_is_fixed() {
        for line in [":type a: dict of str", ":meta private:", ".. note:: a text", "Returns:", ">>> a()"] {
            assert_eq!(start(line, false), Start::Fixed, "{line}");
        }
    }
}
