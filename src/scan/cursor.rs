//! A position in the text of a file. It looks at bytes, because all the marks are ASCII.

use super::{Comment, Kind, Unfinished};

pub struct Cursor<'a> {
    text: &'a str,
    pub at: usize,
}

impl<'a> Cursor<'a> {
    pub fn new(text: &'a str) -> Self {
        Cursor { text, at: 0 }
    }

    pub fn is_at_end(&self) -> bool {
        self.at >= self.text.len()
    }

    pub fn rest(&self) -> &'a [u8] {
        &self.text.as_bytes()[self.at.min(self.text.len())..]
    }

    pub fn before(&self) -> &'a [u8] {
        &self.text.as_bytes()[..self.at]
    }

    pub fn peek(&self) -> Option<u8> {
        self.rest().first().copied()
    }

    pub fn previous(&self) -> Option<u8> {
        self.before().last().copied()
    }

    pub fn starts_with(&self, mark: &str) -> bool {
        self.rest().starts_with(mark.as_bytes())
    }

    pub fn advance(&mut self, bytes: usize) {
        self.at = (self.at + bytes).min(self.text.len());
    }

    /// Goes past the next `mark`, or says where the thing that needed it started.
    pub fn skip_past(&mut self, mark: &str, start: usize) -> Result<(), Unfinished> {
        let position = self.rest().windows(mark.len()).position(|bytes| bytes == mark.as_bytes());
        self.at += position.ok_or(Unfinished { start })? + mark.len();
        Ok(())
    }

    /// Goes past the next `mark` that has no `\` before it.
    pub fn skip_past_unescaped(&mut self, mark: &str, start: usize) -> Result<(), Unfinished> {
        while !self.starts_with(mark) {
            match self.peek() {
                None => return Err(Unfinished { start }),
                Some(b'\\') => self.advance(2),
                Some(_) => self.advance(1),
            }
        }
        self.advance(mark.len());
        Ok(())
    }

    /// Goes past a string that cannot have more than one line. A lone quote, as in `#error don't`,
    /// ends with its line.
    pub fn skip_one_line_string(&mut self, quote: u8) {
        self.advance(1);
        while let Some(byte) = self.peek() {
            match byte {
                b'\n' => return,
                b'\\' if self.starts_with("\\\r\n") => self.advance(3),
                b'\\' => self.advance(2),
                _ => self.advance(1),
            }
            if byte == quote {
                return;
            }
        }
    }

    pub fn take_line_comment(&mut self) -> Comment {
        let start = self.at;
        let length = self.rest().iter().position(|&byte| byte == b'\n').unwrap_or(self.rest().len());
        self.advance(length);
        let end = if self.previous() == Some(b'\r') { self.at - 1 } else { self.at };
        Comment { start, end, kind: Kind::Line }
    }

    pub fn take_block_comment(&mut self, can_nest: bool) -> Result<Comment, Unfinished> {
        let start = self.at;
        let mut depth = 1;
        self.advance(2);
        while depth > 0 {
            if self.is_at_end() {
                return Err(Unfinished { start });
            }
            if self.starts_with("*/") {
                depth -= 1;
                self.advance(2);
            } else if can_nest && self.starts_with("/*") {
                depth += 1;
                self.advance(2);
            } else {
                self.advance(1);
            }
        }
        Ok(Comment { start, end: self.at, kind: Kind::Block })
    }
}
