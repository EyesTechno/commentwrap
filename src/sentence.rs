//! Tells from the words if a line goes on with the sentence of the one before.

/// Words that have a capital letter only because a sentence starts with them. Others, such as
/// `React` or `I`, can have it in the middle.
#[rustfmt::skip]
const FIRST_WORDS: &[&str] = &[
    "A", "Add", "Adds", "After", "All", "Allow", "Allows", "Also", "Always", "An", "And", "Any", "Are", "As", "At",
    "Avoid", "Because", "Before", "Both", "But", "By", "Can", "Cannot", "Check", "Checks", "Create", "Creates",
    "Do", "Does", "Don't", "E.g.", "Each", "Either", "Ensure", "Ensures", "Even", "Every", "Finally", "First", "For",
    "From", "Get", "Gets", "Have", "Here", "How", "However", "I.e.", "If", "In", "Instead", "Is", "It", "It's", "Its",
    "Just", "Keep",
    "Let", "Let's", "Make", "Makes", "Maybe", "Might", "Most", "Must", "Need", "Needs", "Never", "No", "Not", "Note",
    "NOTE", "Now", "On", "Once", "One", "Only", "Or", "Otherwise", "Our", "Perhaps", "Please", "Remove", "Removes", "Return",
    "Returns", "Same", "See", "Set", "Sets", "She", "Should", "Similar", "Since", "Skip", "So", "Some", "Such",
    "Tell", "Than", "That", "That's", "The", "Their", "Then", "There", "Therefore", "These", "They", "This", "Those",
    "Thus", "To", "Try", "Unless", "Until", "Use", "Used", "Uses", "Using", "Was", "We", "We're", "What", "When",
    "Whether", "Which", "While", "Who", "Why", "With", "Without", "Would", "You", "Your",
];
/// Words that no sentence ends with.
#[rustfmt::skip]
const JOINING_WORDS: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "because", "between", "but", "by", "can", "e.g.", "from", "has", "have",
    "i.e.", "if", "into", "is", "its", "may", "must", "no", "of", "or", "our", "should", "than", "that", "the",
    "their", "these", "this", "to", "using", "via", "was", "we", "were", "when", "where", "whether", "which", "will",
    "with", "without", "would", "your",
];

/// `...remove the record set` and then `Maybe it can be removed`, without a full stop.
pub fn starts_in(next: &str, before: &str) -> bool {
    let first_word = next.split_whitespace().next().unwrap_or("");
    let is_adverb = first_word.ends_with("ly,") && first_word.starts_with(char::is_uppercase);
    let is_first_word = is_adverb || FIRST_WORDS.contains(&first_word.trim_end_matches([',', ':']));
    let ends_in_word = before.ends_with(|character: char| character.is_alphanumeric() || ")`\"'".contains(character));
    is_first_word && ends_in_word && !ends_in_joining_word(before)
}

/// `...by checking the` and then `memory footprint`.
pub fn goes_on_in(next: &str, before: &str) -> bool {
    let is_middle = next.starts_with(char::is_lowercase) && !before.ends_with(['.', '!', '?', ':', ';']);
    let is_after_comma = before.ends_with(',') && !next.starts_with(char::is_uppercase);
    is_middle || is_after_comma || ends_in_joining_word(before)
}

pub fn ends_in_joining_word(text: &str) -> bool {
    text.split_whitespace().last().is_some_and(|word| JOINING_WORDS.contains(&word.trim_start_matches('(')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_common_word_with_a_capital_letter_starts_a_sentence() {
        assert!(starts_in("Maybe it can be removed", "remove the record set"));
        assert!(starts_in("Unfortunately, it cannot", "of `a`") && starts_in("NOTE 1: this", "as it does"));
        assert!(!starts_in("React and others", "the same as in"));
        assert!(!starts_in("Set of names", "it gives a"));
        assert!(!starts_in("The next one", "this one ends."));
    }

    #[test]
    fn a_line_cannot_end_with_an_article() {
        assert!(goes_on_in("memory footprint", "by checking on the"));
        assert!(goes_on_in("`memory`", "by checking on the"));
    }

    #[test]
    fn a_small_letter_goes_on_with_the_sentence() {
        assert!(goes_on_in("memory footprint", "by checking"));
        assert!(!goes_on_in("Memory footprint", "by checking"));
        assert!(!goes_on_in("memory footprint", "what it checks:"));
    }
}
