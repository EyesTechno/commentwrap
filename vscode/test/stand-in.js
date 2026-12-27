// A small VS Code with only what the extension uses, as its documentation says:
// https://code.visualstudio.com/api/references/vscode-api
"use strict";
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const vm = require("node:vm");

const EXTENSION = join(__dirname, "../build/extension");
const EXTENSION_PATH = "/extension";

class Position {
  constructor(line, character) {
    this.line = line;
    this.character = character;
  }

  isBefore(other) {
    return this.line < other.line || (this.line === other.line && this.character < other.character);
  }
}

class Range {
  constructor(first, second) {
    [this.start, this.end] = second.isBefore(first) ? [second, first] : [first, second];
  }
}

class Selection extends Range {
  constructor(anchor, active) {
    super(anchor, active);
    this.anchor = anchor;
    this.active = active;
  }
}

class Uri {
  constructor(scheme, path) {
    this.scheme = scheme;
    this.path = path;
  }

  with({ path }) {
    return new Uri(this.scheme, path);
  }

  static joinPath(uri, ...names) {
    return uri.with({ path: [uri.path, ...names].join("/") });
  }
}

class TextDocument {
  constructor(uri, languageId, text) {
    Object.assign(this, { uri, languageId, version: 1, text });
  }

  getText() {
    return this.text;
  }

  positionAt(offset) {
    const before = this.text.slice(0, offset).split("\n");
    return new Position(before.length - 1, before.at(-1).length);
  }

  offsetAt({ line, character }) {
    const linesBefore = this.text.split("\n").slice(0, line);
    return linesBefore.reduce((length, text) => length + text.length + 1, 0) + character;
  }

  /** All the ranges are those of the text before the edits, which cannot overlap. */
  apply(edits) {
    const inOrder = edits
      .map(({ range, newText }) => ({
        start: this.offsetAt(range.start),
        end: this.offsetAt(range.end),
        newText,
      }))
      .sort((first, second) => first.start - second.start);
    let result = "";
    let copied = 0;
    for (const { start, end, newText } of inOrder) {
      if (start < copied) {
        throw new Error("Overlapping ranges are not allowed!");
      }
      result += this.text.slice(copied, start) + newText;
      copied = end;
    }
    this.text = result + this.text.slice(copied);
    this.version += 1;
  }
}

class TextEditor {
  constructor(document, selections, tabSize) {
    Object.assign(this, { document, selections, options: { tabSize }, textsToUndo: [], canEdit: true });
  }

  async edit(callback) {
    if (!this.canEdit) {
      return false;
    }
    const edits = [];
    callback({ replace: (range, newText) => edits.push({ range, newText }) });
    this.textsToUndo.push(this.document.text);
    this.document.apply(edits);
    // Where VS Code leaves the cursor is not in its documentation.
    const start = new Position(0, 0);
    this.selections = [new Selection(start, start)];
    return true;
  }
}

/**
 * Starts the extension as the browser version does, where there is nothing of Node.js.
 *
 * `files` has the texts of the other files by their paths, and `settings` the values by their
 * complete names. A setting for one language is in `"[python]"`. A text can be a function that gives
 * it. Time only passes with `wait` and `work`.
 */
function startVsCode({ files = {}, settings = {} } = {}) {
  const commands = {};
  const clock = { now: 0, alarms: [] };
  const saveListeners = [];
  const messages = [];

  async function readFile({ path }) {
    if (path === `${EXTENSION_PATH}/commentwrap.wasm`) {
      return new Uint8Array(readFileSync(join(EXTENSION, "commentwrap.wasm")));
    }
    if (!(path in files)) {
      throw new Error(`FileNotFound: ${path}`);
    }
    const text = typeof files[path] === "function" ? await files[path]() : files[path];
    return new TextEncoder().encode(text);
  }

  function getConfiguration(section, { languageId }) {
    return { get: (name) => settings[`[${languageId}]`]?.[`${section}.${name}`] ?? settings[`${section}.${name}`] };
  }

  const window = {
    activeTextEditor: undefined,
    visibleTextEditors: [],
    setStatusBarMessage: (message) => messages.push(message),
  };
  const vscode = {
    Position,
    Range,
    Selection,
    Uri,
    TextEdit: { replace: (range, newText) => ({ range, newText }) },
    TextDocumentSaveReason: { Manual: 1, AfterDelay: 2, FocusOut: 3 },
    commands: { registerCommand: (name, run) => (commands[name] = run) },
    workspace: {
      fs: { readFile },
      getConfiguration,
      onWillSaveTextDocument: (listener) => saveListeners.push(listener),
      // It tells nothing: what comes after a save is tried in the real VS Code.
      onDidChangeTextDocument: () => ({ dispose() {} }),
    },
    window,
  };

  function open(text, { languageId, path = "/project/file", scheme = "file", tabSize = 4 }) {
    const document = new TextDocument(new Uri(scheme, path), languageId, text);
    const start = new Position(0, 0);
    window.activeTextEditor = new TextEditor(document, [new Selection(start, start)], tabSize);
    window.visibleTextEditors = [window.activeTextEditor];
    return window.activeTextEditor;
  }

  async function save(document, reason = vscode.TextDocumentSaveReason.Manual) {
    const waiting = [];
    for (const listener of saveListeners) {
      listener({ document, reason, waitUntil: (edits) => waiting.push(edits) });
    }
    const edits = (await Promise.all(waiting)).flat();
    if (edits.length > 0) {
      document.apply(edits);
    }
  }

  /** Time passes while something works, and no alarm can ring until it ends. */
  function work(milliseconds) {
    clock.now += milliseconds;
  }

  function wait(milliseconds) {
    clock.now += milliseconds;
    const due = clock.alarms.filter(({ time }) => time <= clock.now);
    clock.alarms = clock.alarms.filter(({ time }) => time > clock.now);
    due.forEach(({ ring }) => ring());
  }

  const extension = load(vscode, clock);
  extension.activate({ extensionUri: new Uri("file", EXTENSION_PATH), subscriptions: [] });
  return { open, save, wait, work, messages, run: (name) => commands[name]() };
}

function load(vscode, clock) {
  const code = readFileSync(join(EXTENSION, "extension.js"), "utf8");
  const browser = vm.createContext({
    TextEncoder,
    TextDecoder,
    performance: { now: () => clock.now },
    setTimeout: (ring, milliseconds) => clock.alarms.push({ ring, time: clock.now + milliseconds }),
    clearTimeout: () => {},
  });
  const start = vm.runInContext(`(function (module, exports, require) {${code}\n})`, browser);
  const module = { exports: {} };
  start(module, module.exports, (name) => {
    if (name !== "vscode") {
      throw new Error(`Cannot load module '${name}'`);
    }
    return vscode;
  });
  return module.exports;
}

module.exports = { startVsCode, Position, Selection };
