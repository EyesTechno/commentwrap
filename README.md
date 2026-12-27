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
    rev: v0.2.0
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

Languages: C, C++, Go, Java, JavaScript, TypeScript, Rust, Python, shell, TOML and YAML.

## What it leaves alone

- The code, and any `#` or `//` inside a string, a template, a here-document or the text under `run: |` in YAML.
- Comments for other programs: `eslint-disable`, `@ts-expect-error`, `noqa`, `//go:generate`, `shellcheck`, licences...
- Code blocks, `@example`, tables, titles, drawings and code that somebody commented out.
- Line breaks that you wanted. If the next word had room in the line and you did not put it there, the break stays, unless the line has to be cut and the sentence goes on.
- The first line of a Python docstring, because unittest, pydoc and others read it alone, and its examples, tables, blocks with their own indentation and lines such as `name : type`.
- `` `code with spaces` `` and `{@link Some thing}`, which are never cut in two.

After it wraps a comment it reads the result again. If the words or the paragraphs are not the same, or a second run would change it again, that comment stays as it was. If a string in the file never ends, the whole file stays as it was.

## How well it works

Measured with eleven projects that were not looked at while writing it: the Argo charts, bbolt, Celery, Gin, hyper, Jinja, JUnit, libuv, Oh My Zsh, scikit-image and Svelte. With 80 columns it changed 1,578 files.

| | |
| --- | --- |
| Files where the code changed, according to other parsers | 0 of 1,575 |
| Files where the words of the comments changed | 0 of 1,575 |
| Documentation comments that Markdown shows in another way | 0 of 2,067 |
| Docstrings that changed in something more than white space | 0 of 166 |
| Files that a second run changes | 0 |
| Long lines of text in comments that now fit | 7,102 of 7,901 (90 %) |
| Long lines in docstrings that now fit, without counting the first line | 283 of 498 (57 %) |
| Changes that a person would not want, in a sample read by hand | 4 of 150 |

The other three files are templates that the YAML parser cannot read. In two files of Java the parser took part of the comments for code, so their changes were checked line by line: only comments changed.

The four changes were two lines that end too soon, a setting of YAML that somebody commented out with its own comment, and a legend that looks like a list. Two sentences without a full stop between them can also be joined by mistake, if the second does not start with a common word.

## What it does not do yet

- Comments after code in the same line, `x = 1; // like this`. There are two ways to do it, and both were tried:
  - To go on in the next line, under the start of the comment. Black, Ruff, gofmt and Prettier, and rustfmt in a `struct`, then move that line to the indentation of the code, and the end of the sentence seems to be about what comes after it.
  - To move the comment to a line above. In a list it then seems to be about all that comes after it, and before an `else` it is in the wrong block. In 1,023 of these lines, from 20 public projects, only 208 were alone enough to move them. Of 70 of those, read by hand, 4 were worse than the long line. One was the version after an action of GitHub, `uses: actions/checkout@3d3c42e # v7.0.1`, which Dependabot and Renovate read in that line. So an option would leave four of each five lines as they are, and could stop other programs without saying it.
- Texts in Chinese, Japanese or Korean, which stay as they are.

## Licence

[MIT](LICENSE)
