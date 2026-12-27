//! Keeps only what a second run would not change again. If a paragraph is read in another way after it
//! is wrapped, that paragraph stays as it was, and the others of its comment do not have to.

use crate::block::Block;
use crate::rewrite::{only_block, rewrite_block, Rewritten, Style};

/// Each paragraph is tried alone, so a comment with more would take too long.
const MAX_PARAGRAPHS: usize = 200;

/// The new text of a comment, or `None` if there is nothing to change.
pub fn rewrite(block: &Block, old: &str, style: &Style) -> Option<String> {
    let new = rewrite_block(block, old, style, &[]);
    if is_same_text(&new.text, old) {
        return None;
    }
    if again(&new.text, style).as_ref() == Some(&new) {
        return Some(new.text);
    }
    let new = without_unstable(block, old, style, &new);
    let block = only_block(&new.text, style.language)?;
    let next = rewrite_block(&block, &new.text, style, &[]);
    let is_stable = without_unstable(&block, &new.text, style, &next) == new;
    (is_stable && !is_same_text(&new.text, old)).then_some(new.text)
}

fn is_same_text(new: &str, old: &str) -> bool {
    new.lines().eq(old.lines())
}

/// What a second run would give.
fn again(text: &str, style: &Style) -> Option<Rewritten> {
    let block = only_block(text, style.language)?;
    Some(rewrite_block(&block, text, style, &[]))
}

/// `whole` is the comment with all its paragraphs wrapped. One of them is stable if the comment with
/// only that one wrapped ends in the same.
fn without_unstable(block: &Block, old: &str, style: &Style, whole: &Rewritten) -> Rewritten {
    let all: Vec<usize> = (0..whole.paragraphs).collect();
    if all.len() > MAX_PARAGRAPHS {
        return rewrite_block(block, old, style, &all);
    }
    let is_unstable = |paragraph: &usize| {
        let others: Vec<usize> = all.iter().copied().filter(|other| other != paragraph).collect();
        let alone = rewrite_block(block, old, style, &others);
        again(&alone.text, style).as_ref() != Some(whole)
    };
    let unstable: Vec<usize> = all.iter().copied().filter(is_unstable).collect();
    rewrite_block(block, old, style, &unstable)
}
