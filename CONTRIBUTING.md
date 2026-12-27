# Contributing

The most useful thing is a comment that was wrapped badly: open an issue with the comment, the language and the width.

A changed line of code is the worst fault, and a changed comment that somebody wanted as it was comes next. A line that stays too long is the smallest. When in doubt, the program leaves the comment alone.

## Tests

The program needs only [Rust](https://rustup.rs) 1.82 or later:

```bash
cargo test
cargo fmt --check
cargo clippy --all-targets -- --deny warnings
```

The page and the extension use the program compiled to WebAssembly, so build that first. They need Node 24 and Python 3:

```bash
rustup target add wasm32-unknown-unknown
page/build.sh

cargo build --release
node page/e2e/compare.js target/release/commentwrap .    # the page gives the same as the program
cd page && npm ci && npx playwright install && npx playwright test && cd ..

vscode/pack.py
python3 vscode/test/test_vsix.py
node --test vscode/test/*.test.js
```

`vscode/test/editor` tries the extension in a real VS Code, which it downloads. GitHub runs all of this for each pull request, in the way that [`test.yml`](.github/workflows/test.yml) says.

## Where each thing is

A file goes through these steps, all in `src/`:

| Step | Files |
| --- | --- |
| Find the comments, without the `#` or `//` inside strings | `scan/`, `language.rs` |
| Join the lines that are one text | `block.rs` |
| Tell the paragraphs from what stays: code, tables, lists, tags | `prose.rs`, `shape.rs`, `code.rs`, `commented.rs`, `directive.rs`, and `docstring.rs` for Python |
| Put the line breaks | `wrap.rs`, `words.rs`, `sentence.rs` |
| Check that the words are the same and that a second run changes nothing | `rewrite.rs`, `stable.rs` |

`main.rs`, `options.rs`, `files.rs`, `gitignore.rs`, `glob.rs` and `editorconfig.rs` are the command line. `wasm.rs` is what JavaScript calls, from the page in `page/` and the extension in `vscode/`.

## Change a rule

1. Write the comment and what you expect in `tests/commands.rs`, or in `tests/docstrings.rs` for Python. Those tests wrap at 40 columns, to keep them short.
2. Change the rule. The comment for another linter that has to stay is only one more line in `directive.rs`.
3. Run the program on some big projects that you know, look at `git diff`, and run it again: the second time it must change nothing.

## Add a language

1. Add it to `LANGUAGES` in `src/language.rs`, with its extensions.
2. If its strings are not like those of another language, add a `Syntax` and teach `src/scan/strings.rs` to go past them. If its comments are not `//`, `/* */` or `#`, it needs its own file in `src/scan/`.
3. Add tests with a comment, and with a mark of comment inside each kind of string.
4. Add it to the page (`page/index.html`, and `EXTENSIONS` in `page/e2e/compare.js`), to the extension (`vscode/src/languages.js` and `activationEvents` in `vscode/package.json`), to `.pre-commit-hooks.yaml` and to the README.
