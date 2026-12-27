// Runs inside VS Code, and inside its browser version, where there is nothing of Node.js.
// desktop.js and web.js start it.
"use strict";
const vscode = require("vscode");

/** 47 columns. */
const LONG = "// Gives the first value that the caller wants.\n";
const WRAPPED_AT_40 = "// Gives the first value that the caller\n// wants.\n";
const WRAPPED_AT_30 = "// Gives the first value that\n// the caller wants.\n";

const wrapComment = () => vscode.commands.executeCommand("commentwrap.wrapComment");
const wrapFile = () => vscode.commands.executeCommand("commentwrap.wrapFile");
const undo = () => vscode.commands.executeCommand("undo");
const save = () => vscode.commands.executeCommand("workbench.action.files.save");

const projectFolder = vscode.workspace.workspaceFolders[0].uri;

/** Only for a test that waits for something that never comes. */
const LONGEST_WAIT = 60_000;

let filesMade = 0;
let settingsToRemove = [];

const tests = {
  async "wraps the comments of a selection, and the undo takes one step"() {
    const editor = await open(`${LONG}a();\n${LONG}b();\n${LONG}`);
    editor.selection = new vscode.Selection(3, 0, 0, 5);
    await wrapComment();
    equal(editor.document.getText(), `${WRAPPED_AT_40}a();\n${WRAPPED_AT_40}b();\n${LONG}`);
    equal(placesOf(editor), ["5:0 to 0:5"]);
    await undo();
    equal(editor.document.getText(), `${LONG}a();\n${LONG}b();\n${LONG}`);
  },

  async "wraps the comments at several cursors, and each one stays in its word"() {
    const editor = await open(`${LONG}a();\n${LONG}b();\n${LONG}`);
    putCursors(editor, [0, 42], [4, 40]);
    await wrapComment();
    equal(editor.document.getText(), `${WRAPPED_AT_40}a();\n${LONG}b();\n${WRAPPED_AT_40}`);
    equal(placesOf(editor), ["1:4", "5:40"]);
  },

  async "keeps the ends of line of Windows"() {
    const editor = await open(`${LONG}int a;\n`.replaceAll("\n", "\r\n"));
    await wrapFile();
    equal(editor.document.getText(), `${WRAPPED_AT_40}int a;\n`.replaceAll("\n", "\r\n"));
  },

  async "counts a tab as the editor shows it"() {
    const line = "\t// Gives the first value it wants.\n";
    const editor = await open(line);
    editor.options = { tabSize: 4 };
    await wrapFile();
    equal(editor.document.getText(), line);
    editor.options = { tabSize: 8 };
    await wrapFile();
    equal(editor.document.getText(), "\t// Gives the first value it\n\t// wants.\n");
  },

  async "wraps a file that was never saved"() {
    const document = await vscode.workspace.openTextDocument({ language: "c", content: LONG });
    await vscode.window.showTextDocument(document);
    await wrapFile();
    equal(document.getText(), WRAPPED_AT_40);
  },

  async "does not change a read-only file nor one of another language"() {
    await changeSetting("files.readonlyInclude", { "**/*.go": true });
    const readOnly = await open(LONG, "go");
    await wrapFile();
    equal(readOnly.document.getText(), LONG);
    const unknown = await open(LONG, "txt");
    await wrapFile();
    equal(unknown.document.getText(), LONG);
  },

  async "takes the width of the rulers, of the language and of .editorconfig"() {
    await changeSetting("commentwrap.width", undefined);
    await changeSetting("editor.rulers", [{ column: 30, color: "#ff0000" }, 100]);
    equal(await wrapped(LONG), WRAPPED_AT_30);
    await changeSetting("commentwrap.width", 40, { languageId: "c" });
    equal(await wrapped(LONG), WRAPPED_AT_40);
    const config = vscode.Uri.joinPath(projectFolder, ".editorconfig");
    await write(config, "[*.c]\nmax_line_length = 30\n");
    equal(await wrapped(LONG), WRAPPED_AT_30);
    await vscode.workspace.fs.delete(config);
  },

  async "wraps when saving"() {
    const editor = await openToSave(LONG);
    await save();
    equal(editor.document.getText(), `${WRAPPED_AT_40}int a;\n`);
    equal(await read(editor.document.uri), `${WRAPPED_AT_40}int a;\n`);
    equal(editor.document.isDirty, false);
  },

  async "a cursor at the end of a word stays there when saving"() {
    const editor = await openToSave(LONG);
    putCursors(editor, [0, 40], [0, 41]);
    const areCursorsBack = nextCursors(editor, ["0:40", "1:3"]);
    await save();
    await areCursorsBack;
  },

  // VS Code calls this extension before the formatter, so the first time it does not know the new indentation.
  async "agrees with a formatter that also works when saving, at the latest the second time"() {
    const formatter = vscode.languages.registerDocumentFormattingEditProvider("c", { provideDocumentFormattingEdits });
    await changeSetting("editor.formatOnSave", true);
    const editor = await openToSave(LONG);
    await save();
    await save();
    formatter.dispose();
    equal(editor.document.getText(), "    // Gives the first value that the\n    // caller wants.\n    int a;\n");
    equal(editor.document.isDirty, false);
  },
};

/** Only the desktop version gives the port. */
const testsWithKeys = {
  async "Alt+Q wraps the comment at the cursor"(window) {
    const editor = await open(`${LONG}int a;\n${LONG}`);
    putCursors(editor, [2, 42]);
    const isChanged = nextChange(editor.document);
    await window.pressAltQ();
    await isChanged;
    equal(editor.document.getText(), `${LONG}int a;\n${WRAPPED_AT_40}`);
  },

  async "the status bar says why nothing changes"(window) {
    await open("int a;\n");
    await window.pressAltQ();
    await window.waitForStatus("commentwrap: nothing to wrap here");
    await open("# A title\n", "rb");
    await window.pressAltQ();
    await window.waitForStatus("commentwrap: this language (ruby) is not known");
  },
};

async function open(text, extension = "c") {
  filesMade += 1;
  const uri = vscode.Uri.joinPath(projectFolder, `file${filesMade}.${extension}`);
  await write(uri, text);
  return vscode.window.showTextDocument(uri, { preview: false });
}

/** VS Code does not wait long for an extension when saving, so the program is loaded before. */
async function openToSave(text) {
  await wrapped(LONG);
  await changeSetting("commentwrap.wrapOnSave", true);
  const editor = await open(text);
  const { end } = editor.document.lineAt(editor.document.lineCount - 1).range;
  await editor.edit((builder) => builder.insert(end, "int a;\n"));
  return editor;
}

/** Four spaces before each line with text. */
function provideDocumentFormattingEdits(document) {
  const lines = document.getText().split("\n");
  return lines.map((line, number) => {
    const indentation = new vscode.Range(number, 0, number, line.length - line.trimStart().length);
    return vscode.TextEdit.replace(indentation, line === "" ? "" : "    ");
  });
}

async function wrapped(text) {
  const editor = await open(text);
  await wrapFile();
  return editor.document.getText();
}

const write = (uri, text) => vscode.workspace.fs.writeFile(uri, new TextEncoder().encode(text));

const read = async (uri) => new TextDecoder().decode(await vscode.workspace.fs.readFile(uri));

async function changeSetting(name, value, scope) {
  const settings = vscode.workspace.getConfiguration(undefined, scope);
  const isForLanguage = scope !== undefined;
  await settings.update(name, value, vscode.ConfigurationTarget.Global, isForLanguage);
  settingsToRemove.push(() => settings.update(name, undefined, vscode.ConfigurationTarget.Global, isForLanguage));
}

function putCursors(editor, ...places) {
  editor.selections = places.map(([line, character]) => new vscode.Selection(line, character, line, character));
}

function placesOf(editor) {
  const nameOf = ({ line, character }) => `${line}:${character}`;
  return editor.selections.map(({ anchor, active, isEmpty }) =>
    isEmpty ? nameOf(active) : `${nameOf(anchor)} to ${nameOf(active)}`,
  );
}

function nextChange(document) {
  return new Promise((resolve) => {
    const listener = vscode.workspace.onDidChangeTextDocument((event) => {
      if (event.document === document) {
        listener.dispose();
        resolve();
      }
    });
  });
}

/** After a save, VS Code moves the cursors first, and the extension puts them back later. */
function nextCursors(editor, places) {
  return new Promise((resolve) => {
    const listener = vscode.window.onDidChangeTextEditorSelection((event) => {
      if (event.textEditor === editor && String(placesOf(editor)) === String(places)) {
        listener.dispose();
        resolve();
      }
    });
  });
}

function equal(actual, expected) {
  if (JSON.stringify(actual) !== JSON.stringify(expected)) {
    throw new Error(`expected ${JSON.stringify(expected)}, and it is ${JSON.stringify(actual)}`);
  }
}

function failAfter(milliseconds) {
  return new Promise((_, reject) => {
    setTimeout(() => reject(new Error("it did not end")), milliseconds);
  });
}

async function runTest(name, test, window) {
  await changeSetting("commentwrap.width", 40);
  try {
    await Promise.race([test(window), failAfter(LONGEST_WAIT)]);
    console.log(`ok: ${name}`);
    return true;
  } catch (error) {
    console.error(`FAILED: ${name}: ${error.message}`);
    return false;
  } finally {
    for (const remove of settingsToRemove) {
      await remove();
    }
    settingsToRemove = [];
  }
}

exports.run = async function run() {
  const port = globalThis.process?.env?.DEBUGGING_PORT;
  const window = port && (await require("./window.js").openWindow(port));
  const chosen = Object.entries({ ...tests, ...(window && testsWithKeys) });
  let failures = 0;
  for (const [name, test] of chosen) {
    const isDone = await runTest(name, test, window);
    failures += isDone ? 0 : 1;
  }
  window?.close();
  if (failures > 0) {
    throw new Error(`${failures} of ${chosen.length} tests failed`);
  }
};
