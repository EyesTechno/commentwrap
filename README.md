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

## Install

With [Rust](https://rustup.rs) 1.82 or later:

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
    rev: main
    hooks:
      - id: commentwrap
```

`pre-commit autoupdate --bleeding-edge` puts the last commit in `rev`. pre-commit gives the name of each file, so the generated ones are not skipped: use its `exclude`.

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
- Line breaks that you wanted. If the next word had room in the line and you did not put it there, the break stays.
- The first line of a Python docstring, because unittest, pydoc and others read it alone, and its examples, tables, blocks with their own indentation and lines such as `name : type`.
- `` `code with spaces` `` and `{@link Some thing}`, which are never cut in two.

After it wraps a comment it reads the result again. If the words or the paragraphs are not the same, or a second run would change it again, that comment stays as it was. If a string in the file never ends, the whole file stays as it was.

## How well it works

Measured with twelve projects that were not looked at while writing it: acme.sh, Caddy, curl, Dokku, ESLint, the Grafana charts, LevelDB, Retrofit, Scrapy, tmux, Tokio and Vite. It changed 1,764 files.

| | |
| --- | --- |
| Files where the code changed, according to other parsers | 0 of 1,749 |
| Files where the words of the comments changed | 0 of 1,749 |
| Documentation comments that Markdown shows in another way | 0 of 2,590 |
| Files that a second run changes | 0 |
| Long lines of text that now fit | 11,333 of 12,604 (90 %) |
| Changes with two sentences joined by mistake, in a sample read by hand | 3 of 143 |

The other 15 files are templates that the YAML parser cannot read. The three mistakes were lines without a full stop, such as `...remove the record set` and, below, `Maybe can be removed...`: the first was too long, and the second now follows it in the same line.

## What it does not do yet

- Comments after code in the same line.
- Texts in Chinese, Japanese or Korean, which stay as they are.

## Licence

[MIT](LICENSE)
