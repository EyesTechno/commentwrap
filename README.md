# commentwrap

Wraps the code comments that are too long, in eleven languages, **without touching the code**.

```diff
-/** Reads the settings of the user and joins them with the default ones, so that the caller always gets a complete object. */
+/**
+ * Reads the settings of the user and joins them with the default ones, so that
+ * the caller always gets a complete object.
+ */
 export function settings(path: string) {
   // eslint-disable-next-line security/detect-non-literal-fs-filename -- the path comes from the command line
   const text = readFileSync(path, "utf8");
-  // - a missing key takes the default value, and a key that does not exist any more is kept, because an older version may need it
+  // - a missing key takes the default value, and a key that does not exist any
+  //   more is kept, because an older version may need it
   // - `null` is a value
```

Prettier, Black, Ruff, gofmt and stable rustfmt leave long comments as they are. `commentwrap` does that part, from the terminal, an editor or CI.

**[Try it in your browser](https://eyestechno.github.io/commentwrap/)**: paste your code and copy it back. It does not leave your computer.

## Install

[Download the program](https://github.com/EyesTechno/commentwrap/releases/latest) for Linux, macOS or Windows and put it in a folder of your `PATH`. On Linux and macOS, this gets the right one:

```bash
case $(uname -sm) in
  'Darwin arm64') target=aarch64-apple-darwin ;;
  'Darwin x86_64') target=x86_64-apple-darwin ;;
  'Linux aarch64') target=aarch64-unknown-linux-musl ;;
  *) target=x86_64-unknown-linux-musl ;;
esac
curl -fsSL "https://github.com/EyesTechno/commentwrap/releases/latest/download/commentwrap-$target.tar.gz" | tar -xz
sudo mkdir -p /usr/local/bin && sudo install "commentwrap-$target/commentwrap" /usr/local/bin/
```

Or build it with [Rust](https://rustup.rs) 1.82 or later:

```bash
cargo install --git https://github.com/EyesTechno/commentwrap
```

It is one program with no dependencies. It does not use the network.

## Use

```bash
commentwrap src/                    # rewrite the files of a folder
commentwrap --check src/            # change nothing, and fail if a file would change: for CI
commentwrap -w 100 main.go          # another width
commentwrap --fill notes.py         # also join the lines that are too short
commentwrap --lang rust < main.rs   # from a pipe or an editor
```

The width is `max_line_length` of your `.editorconfig`, or 80, and the columns of a tab are its `tab_width` or `indent_size`, or 4. The options `--width` and `--tab-width` win. The standard input has no name, so it only takes the options.

In a folder it skips what `.gitignore` says, hidden files, `node_modules`, `vendor`, `third_party`, `target`, `dist`, `build` and generated files.

With [pre-commit](https://pre-commit.com), which installs Rust if you do not have it:

```yaml
repos:
  - repo: https://github.com/EyesTechno/commentwrap
    rev: v1.0.0
    hooks:
      - id: commentwrap
```

pre-commit gives the name of each file, so the generated ones are not skipped: use its `exclude`.

## In VS Code

The extension in [`vscode/`](vscode) wraps the comment at the cursor (`Alt+Q`), those in the selection or the whole file, and also when saving if you want. It has the program inside, compiled to WebAssembly, so it needs nothing else. It is not in the store yet. Download [`commentwrap-vscode.vsix`](https://github.com/EyesTechno/commentwrap/releases/latest/download/commentwrap-vscode.vsix) and install it:

```bash
code --install-extension commentwrap-vscode.vsix
```

## What it wraps

In Python it also wraps the docstrings: text, lists and the arguments in the styles of Google, NumPy and Sphinx. Only white space changes.

```diff
     Args:
-        path (str): The file with the settings. If it does not exist, the default ones are used.
+        path (str): The file with the settings. If it does not exist, the
+            default ones are used.
```

The text of a tag that is in a column goes on in that column:

```diff
- * @param size    The size of the page in bytes, which has to be a power of two and not zero.
+ * @param size    The size of the page in bytes, which has to be a power of two
+ *                and not zero.
```

Languages: C, C++, Go, Java, JavaScript, TypeScript, Rust, Python, shell, TOML and YAML.

## What it leaves alone

- The code, and any `#` or `//` inside a string, a template, a here-document or the text under `run: |` in YAML.
- Comments for other programs: `eslint-disable`, `@ts-expect-error`, `noqa`, `//go:generate`, `shellcheck`, licences...
- Code blocks, `@example`, tables, titles, drawings and code that somebody commented out.
- Line breaks that you wanted. If the next word had room in the line and you did not put it there, the break stays, unless the line has to be cut and the sentence goes on.
- The first line of a Python docstring, because unittest, pydoc and others read it alone, and its examples, tables, blocks with their own indentation and lines such as `name : type`.
- `` `code with spaces` `` and `{@link Some thing}`, which are never cut in two.

After it wraps a comment it reads the result again. If the words are not the same, that comment stays as it was, and so does each paragraph that a second run would change again. If a string in the file never ends, the whole file stays as it was.

## How well it works

Measured in December 2026 with 20 public projects that the program had never read, two for each language except TOML, whose files were in the others. A rule chose them before seeing any result: the 5th and the 35th with the most stars, of those with 2,000 to 3,000, less than 30 MB and changes since June 2026. For YAML they were charts of Helm with 100 to 500 stars. With 80 columns it changed 694 of their 4,384 files.

| | |
| --- | --- |
| Files where the code changed, according to other parsers | 0 of 694 |
| Files where the words of the comments changed | 0 of 694 |
| Files that a second run changes | 0 |
| Long lines of text that now fit | 5,635 of 6,462 (87 %) |
| Changes that a person would not want, in a sample read by hand | 1 of 70 |

A long line of text is in a comment or a docstring, with nothing else in the line, and has more than 80 columns, five words or more and a space where it can be cut. Those that stay are what the next two parts say: licences, tables, first lines of docstrings, texts in Chinese... In 48 of the files the other parser did not understand some part, also before the change, so there the comparison is weaker.

The change that a person would not want was a command after a `TODO:`, taken for its text.

The 97 projects that were used to improve the program give the same: the code and the words of their 24,685 files do not change, and 87 % of the 52,782 long lines fit.

## What it does not do yet

- Comments after code in the same line, `x = 1; // like this`. There are two ways to do it, and both were tried:
  - To go on in the next line, under the start of the comment. Black, Ruff, gofmt and Prettier, and rustfmt in a `struct`, then move that line to the indentation of the code, and the end of the sentence seems to be about what comes after it.
  - To move the comment to a line above. In a list it then seems to be about all that comes after it, and before an `else` it is in the wrong block. In 1,023 of these lines, from 20 public projects, only 208 were alone enough to move them. Of 70 of those, read by hand, 4 were worse than the long line. One was the version after an action of GitHub, `uses: actions/checkout@3d3c42e # v7.0.1`, which Dependabot and Renovate read in that line. So an option would leave four of each five lines as they are, and could stop other programs without saying it.
- Texts in Chinese, Japanese or Korean, which stay as they are.
- `//text` without a space after the mark, which is taken for code that somebody commented out.
- Two sentences without a full stop between them, in two lines, can be joined if the first one is too long and the second does not start with a common word.
- Commented code with a sentence inside can be taken for text. To see how often, the 700,000 lines of code of the 20 projects were commented out: 230 changed, and most of those were the text of a string or of another comment.

## Licence

[MIT](LICENSE)
