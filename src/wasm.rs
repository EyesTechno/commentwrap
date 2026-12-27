//! What JavaScript calls: numbers go in and out, and the texts go through the memory, in UTF-8.
//!
//! 1. `input(length)` gives the address where to write `language\nsource`.
//! 2. `wrap_comments(...)` does the work, and says if it could.
//! 3. `text()` and `text_length()` say where the new source is, or the reason if it could not.
//! 4. `places()` and `places_length()` say where the four numbers of each change are.

use crate::language::Language;
use crate::rewrite::{self, Change};
use crate::wrap::Limits;
use std::cell::RefCell;

#[derive(Default)]
struct Memory {
    input: Vec<u8>,
    text: String,
    places: Vec<u32>,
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
        (memory.text, memory.places) = result.unwrap_or_else(|reason| (reason, Vec::new()));
        is_done
    })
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
pub extern "C" fn places() -> *const u32 {
    MEMORY.with_borrow(|memory| memory.places.as_ptr())
}

#[no_mangle]
pub extern "C" fn places_length() -> usize {
    MEMORY.with_borrow(|memory| memory.places.len())
}

fn wrap_input(input: &[u8], limits: &Limits) -> Result<(String, Vec<u32>), String> {
    let input = std::str::from_utf8(input).map_err(|error| error.to_string())?;
    let (name, source) = input.split_once('\n').unwrap_or((input, ""));
    let language = Language::named(name).ok_or("its language is not known")?;
    let changes = rewrite::changes(source, language, limits)?;
    Ok((rewrite::apply(source, &changes), places_in_utf16(source, &changes)))
}

/// For each change, its start and its end in the old text, and then in the new one, as JavaScript
/// counts them.
fn places_in_utf16(source: &str, changes: &[Change]) -> Vec<u32> {
    let mut places = Vec::with_capacity(changes.len() * 4);
    let (mut counted, mut old, mut new) = (0, 0, 0);
    for change in changes {
        let same = utf16_length(&source[counted..change.start]);
        let (old_start, new_start) = (old + same, new + same);
        old = old_start + utf16_length(&source[change.start..change.end]);
        new = new_start + utf16_length(&change.text);
        places.extend([old_start, old, new_start, new]);
        counted = change.end;
    }
    places
}

fn utf16_length(text: &str) -> u32 {
    text.chars().map(|character| character.len_utf16() as u32).sum()
}
