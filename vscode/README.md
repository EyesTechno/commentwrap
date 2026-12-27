# commentwrap

Wraps the code comments that are too long, **without touching the code**. C, C++, Go, Java, JavaScript, TypeScript, Rust, Python with its docstrings, shell, TOML and YAML.

![Two long comments wrapped with Alt+Q in the editor](https://raw.githubusercontent.com/EyesTechno/commentwrap/main/vscode/demo.gif)

| Command | |
| --- | --- |
| **Wrap Comment**, `Alt+Q` | the comment at the cursor, or all those in the selection |
| **Wrap All Comments in File** | the whole file |

It leaves alone tables, lists, code blocks, licences, comments for other programs such as `eslint-disable`, and the line breaks that you wanted. It is one step to undo, and the cursor stays in its word. If there is nothing to do, it says so in the status bar.

It needs no other program and no network, and it also works in [vscode.dev](https://vscode.dev).

## If you also have Rewrap

[Rewrap](https://marketplace.visualstudio.com/items?itemName=stkb.rewrap) uses `Alt+Q` too. With both, the key only runs Rewrap. To give it to this extension, run **Preferences: Open Keyboard Shortcuts (JSON)** and add:

```json
{ "key": "alt+q", "command": "commentwrap.wrapComment", "when": "editorTextFocus && !editorReadonly" }
```

## The width

It takes the first of these that it finds:

1. `max_line_length` in the `.editorconfig` of the project. With `off`, nothing is wrapped.
2. The setting `commentwrap.width`, which can be different for each language.
3. The first of `editor.rulers`.
4. 80.

The columns of a tab are those of `.editorconfig`, or those that the editor shows.

## Settings

| Setting | |
| --- | --- |
| `commentwrap.width` | the longest line, with its indentation |
| `commentwrap.joinShortLines` | also join the lines that are too short. Off by default |
| `commentwrap.wrapOnSave` | wrap the whole file when you save it. Off by default |

For a setting in only one language:

```json
"[python]": { "commentwrap.width": 72 }
```

VS Code gives an extension little time when it saves a file. One with 40,000 lines of comments can need more: then it is saved without wrapping and the status bar says so, but **Wrap All Comments in File** still works.

If another formatter also works when saving, VS Code can call it after this extension. If it moves a comment to the right, and then the line is too long, the next save wraps it.

The same program works [in the terminal and in CI](https://github.com/EyesTechno/commentwrap), and [in a web page](https://eyestechno.github.io/commentwrap/).
