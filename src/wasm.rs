//! What JavaScript calls: numbers go in and out, and the texts go through the memory, in UTF-8.
//!
//! 1. `input(length)` gives the address where to write `language\nsource`.
//! 2. `wrap_comments(...)` does the work, and says if it could.
//! 3. `text()` and `text_length()` say where the new source is, or the reason if it could not.
//! 4. `numbers()` and `numbers_length()` say where the six numbers of each change are.
//!
//! With the texts of `.editorconfig` in the input, `read_editorconfig()` leaves two numbers.

use crate::editorconfig::{self, MaxLength};
use crate::language::Language;
use crate::rewrite::{self, Change};
use crate::wrap::Limits;
use std::cell::RefCell;

const NOT_SAID: u32 = 0;
const NO_LIMIT: u32 = u32::MAX;

#[derive(Default)]
struct Memory {
    input: Vec<u8>,
    text: String,
    numbers: Vec<u32>,
}

thread_local! {
    static MEMORY: RefCell<Memory> = RefCell::default();
}

#[no_mangle]
pub extern "C" fn input(length: usize) -> *mut u8 {
    MEMORY.with_borrow_mut(|memory| {
        memory.input = vec![0; length];
        memory.input.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn wrap_comments(width: usize, tab_width: usize, fill: bool) -> bool {
    MEMORY.with_borrow_mut(|memory| {
        let result = wrap_input(&memory.input, &Limits { width, tab_width, fill });
        let is_done = result.is_ok();
        (memory.text, memory.numbers) = result.unwrap_or_else(|reason| (reason, Vec::new()));
        is_done
    })
}

/// The input is `path\0text\0` for each `.editorconfig`, the closest first, with the path of the
/// file with the code from its folder. The numbers are the width and the columns of a tab.
#[no_mangle]
pub extern "C" fn read_editorconfig() {
    MEMORY.with_borrow_mut(|memory| {
        let input = String::from_utf8_lossy(&memory.input);
        let parts: Vec<&str> = input.split('\0').collect();
        let texts = parts.chunks_exact(2).map(|pair| (pair[0], pair[1]));
        let settings = editorconfig::settings_of_texts(texts);
        let width = match settings.max_length {
            Some(MaxLength::Columns(width)) => width as u32,
            Some(MaxLength::Off) => NO_LIMIT,
            None => NOT_SAID,
        };
        let tab_width = settings.tab_width.map_or(NOT_SAID, |tab_width| tab_width as u32);
        memory.numbers = vec![width, tab_width];
    });
}

#[no_mangle]
pub extern "C" fn text() -> *const u8 {
    MEMORY.with_borrow(|memory| memory.text.as_ptr())
}

#[no_mangle]
pub extern "C" fn text_length() -> usize {
    MEMORY.with_borrow(|memory| memory.text.len())
}

#[no_mangle]
pub extern "C" fn numbers() -> *const u32 {
    MEMORY.with_borrow(|memory| memory.numbers.as_ptr())
}

#[no_mangle]
pub extern "C" fn numbers_length() -> usize {
    MEMORY.with_borrow(|memory| memory.numbers.len())
}

fn wrap_input(input: &[u8], limits: &Limits) -> Result<(String, Vec<u32>), String> {
    let input = std::str::from_utf8(input).map_err(|error| error.to_string())?;
    let (name, source) = input.split_once('\n').unwrap_or((input, ""));
    let language = Language::named(name).ok_or("its language is not known")?;
    let changes = rewrite::changes(source, language, limits)?;
    Ok((rewrite::apply(source, &changes), places_in_utf16(source, &changes)))
}

/// For each change, its start and its end in the old text, and then in the new one, and the start
/// and the end of its comment in the old text, as JavaScript counts them.
fn places_in_utf16(source: &str, changes: &[Change]) -> Vec<u32> {
    let mut places = Vec::with_capacity(changes.len() * 6);
    let mut of_changes = Utf16Counter::new(source);
    let mut of_comment_starts = Utf16Counter::new(source);
    let mut of_comment_ends = Utf16Counter::new(source);
    let (mut old_end, mut new_end) = (0, 0);
    for change in changes {
        let old_start = of_changes.count_to(change.start);
        let new_start = new_end + (old_start - old_end);
        old_end = of_changes.count_to(change.end);
        new_end = new_start + utf16_length(&change.text);
        let comment_start = of_comment_starts.count_to(change.comment.start);
        let comment_end = of_comment_ends.count_to(change.comment.end);
        places.extend([old_start, old_end, new_start, new_end, comment_start, comment_end]);
    }
    places
}

/// Counts from the last position that it was asked for, so the next one cannot be before it.
struct Utf16Counter<'a> {
    source: &'a str,
    counted: usize,
    length: u32,
}

impl<'a> Utf16Counter<'a> {
    fn new(source: &'a str) -> Self {
        Utf16Counter { source, counted: 0, length: 0 }
    }

    fn count_to(&mut self, position: usize) -> u32 {
        self.length += utf16_length(&self.source[self.counted..position]);
        self.counted = position;
        self.length
    }
}

fn utf16_length(text: &str) -> u32 {
    text.chars().map(|character| character.len_utf16() as u32).sum()
}
