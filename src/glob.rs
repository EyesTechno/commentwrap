//! The patterns of `.gitignore` and `.editorconfig`, such as `src/**/*.py`.

#[derive(Debug, PartialEq)]
enum Token {
    Character(char),
    /// `?`
    AnyCharacter,
    /// `[a-z]` or `[!a-z]`
    Class {
        ranges: Vec<(char, char)>,
        is_negated: bool,
    },
    /// `*`, which does not go into other folders.
    AnyName,
    /// `**`
    Anything,
    /// `**/`, at the start of the name of a folder, which can be missing. `FolderName` comes after
    /// it.
    AnyFolders,
    FolderName,
}

#[derive(Debug)]
pub struct Glob {
    tokens: Vec<Token>,
}

impl Glob {
    pub fn new(pattern: &str) -> Self {
        let mut tokens = Vec::new();
        let mut rest = pattern;
        while let Some(first) = rest.chars().next() {
            let is_name_start = matches!(tokens.last(), None | Some(Token::Character('/') | Token::FolderName));
            let (token, length) = match first {
                '*' if rest.starts_with("**/") && is_name_start => (Token::AnyFolders, "**/".len()),
                '*' if rest.starts_with("**") => (Token::Anything, "**".len()),
                '*' => (Token::AnyName, 1),
                '?' => (Token::AnyCharacter, 1),
                '[' => class(rest).unwrap_or((Token::Character('['), 1)),
                '\\' => escaped(rest),
                _ => (Token::Character(first), first.len_utf8()),
            };
            tokens.push(token);
            if tokens.last() == Some(&Token::AnyFolders) {
                tokens.push(Token::FolderName);
            }
            rest = &rest[length..];
        }
        Glob { tokens }
    }

    /// Follows all the ways to match at once, so that a pattern with many `*` is not slow.
    pub fn matches(&self, path: &str) -> bool {
        let mut positions = vec![false; self.tokens.len() + 1];
        let mut next = positions.clone();
        positions[0] = true;
        self.skip_optional(&mut positions);
        for character in path.chars() {
            next.fill(false);
            for (position, token) in self.tokens.iter().enumerate().filter(|(position, _)| positions[*position]) {
                match token {
                    Token::AnyName => next[position] |= character != '/',
                    Token::Anything => next[position] = true,
                    Token::AnyFolders => next[position + 1] |= character != '/',
                    Token::FolderName if character == '/' => next[position - 1] = true,
                    Token::FolderName => next[position] = true,
                    _ => next[position + 1] |= token.is(character),
                }
            }
            if !next.contains(&true) {
                return false;
            }
            self.skip_optional(&mut next);
            std::mem::swap(&mut positions, &mut next);
        }
        positions[self.tokens.len()]
    }

    /// `*` and `**/` can also match nothing.
    fn skip_optional(&self, positions: &mut [bool]) {
        for (position, token) in self.tokens.iter().enumerate() {
            let skipped = match token {
                Token::AnyName | Token::Anything => 1,
                Token::AnyFolders => 2,
                _ => continue,
            };
            positions[position + skipped] |= positions[position];
        }
    }
}

impl Token {
    fn is(&self, character: char) -> bool {
        match self {
            Token::Character(expected) => *expected == character,
            Token::AnyCharacter => character != '/',
            Token::Class { ranges, is_negated } => {
                let is_inside = ranges.iter().any(|(first, last)| (*first..=*last).contains(&character));
                character != '/' && is_inside != *is_negated
            }
            _ => false,
        }
    }
}

/// `\*` is only the character.
fn escaped(pattern: &str) -> (Token, usize) {
    match pattern.chars().nth(1) {
        Some(character) => (Token::Character(character), 1 + character.len_utf8()),
        None => (Token::Character('\\'), 1),
    }
}

/// `[abc]`, `[a-z]`, `[!a]` or `[^a]`, with its length. `None` if it does not end.
fn class(pattern: &str) -> Option<(Token, usize)> {
    let inside = &pattern[1..];
    let is_negated = inside.starts_with(['!', '^']);
    let inside = &inside[usize::from(is_negated)..];
    // A `]` at the start is one of the characters.
    let end = inside.char_indices().skip(1).find(|(_, character)| *character == ']')?.0;
    let characters: Vec<char> = inside[..end].chars().collect();
    let mut ranges = Vec::new();
    let mut rest = characters.as_slice();
    while let [first, others @ ..] = rest {
        let (last, others) = match others {
            ['-', last, others @ ..] => (last, others),
            _ => (first, others),
        };
        ranges.push((*first, *last));
        rest = others;
    }
    let length = pattern.len() - inside.len() + end + 1;
    Some((Token::Class { ranges, is_negated }, length))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(pattern: &str, path: &str) -> bool {
        Glob::new(pattern).matches(path)
    }

    #[test]
    fn a_star_stays_in_its_folder() {
        assert!(matches("src/*.py", "src/a.py"));
        assert!(!matches("src/*.py", "src/a/b.py"));
        assert!(matches("src/a*", "src/a"));
    }

    #[test]
    fn two_stars_go_into_all_the_folders() {
        for path in ["a.py", "src/a.py", "src/b/a.py"] {
            assert!(matches("**/a.py", path), "{path}");
        }
        assert!(!matches("**/a.py", "src/ba.py"));
        assert!(matches("a/**/b", "a/b") && matches("a/**/b", "a/x/y/b"));
        assert!(matches("a/**", "a/x/y") && !matches("a/**", "b/x"));
    }

    #[test]
    fn classes_and_escaped_characters() {
        assert!(matches("[a-c0]?", "b1") && !matches("[a-c0]?", "d1"));
        assert!(matches("[!a]", "b") && !matches("[!a]", "a"));
        assert!(matches("[]a]", "]") && matches("[a", "[a"));
        assert!(matches("\\*", "*") && !matches("\\*", "a"));
    }

    #[test]
    fn many_stars_are_not_slow() {
        assert!(!matches(&"a*".repeat(50), &format!("{}/", "a".repeat(5000))));
    }
}
