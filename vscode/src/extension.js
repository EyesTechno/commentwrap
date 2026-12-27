import * as vscode from "vscode";
import { wrap } from "../../page/commentwrap.js";
import { LANGUAGES } from "./languages.js";
import { limitsOf } from "./limits.js";
import { changesIn, movedOffset } from "./places.js";

const MESSAGE_TIME = 5000;

let extensionUri;
let program;

export function activate(context) {
  extensionUri = context.extensionUri;
  context.subscriptions.push(
    vscode.commands.registerCommand("commentwrap.wrapComment", wrapSelections),
    vscode.commands.registerCommand("commentwrap.wrapFile", wrapFile),
    vscode.workspace.onWillSaveTextDocument(wrapBeforeSaving),
  );
}

/** It is read the first time that it is needed, and only once. */
function loadProgram() {
  program ??= vscode.workspace.fs
    .readFile(vscode.Uri.joinPath(extensionUri, "commentwrap.wasm"))
    .then((bytes) => WebAssembly.compile(bytes));
  return program;
}

async function wrapSelections() {
  await wrapInEditor("nothing to wrap here", (changes, { selections, document }) =>
    changesIn(selections, document, changes),
  );
}

async function wrapFile() {
  await wrapInEditor("nothing to wrap in this file", (changes) => changes);
}

async function wrapInEditor(nothingToDo, choose) {
  const editor = vscode.window.activeTextEditor;
  if (editor === undefined) {
    say("open a file to wrap its comments");
    return;
  }
  const { document } = editor;
  const { version } = document;
  try {
    const { newText, changes } = await findChanges(document);
    if (document.version !== version) {
      say("not changed, because you were writing");
      return;
    }
    const chosen = choose(changes, editor);
    if (chosen.length === 0) {
      say(nothingToDo);
      return;
    }
    await applyChanges(editor, newText, chosen);
  } catch (error) {
    say(error.message);
  }
}

/** What to change in the whole file. */
async function findChanges(document) {
  const language = LANGUAGES[document.languageId];
  if (language === undefined) {
    throw new Error(`this language (${document.languageId}) is not known`);
  }
  const program = await loadProgram();
  const limits = await limitsOf(document, program);
  if (limits.width === Infinity) {
    throw new Error("in .editorconfig, max_line_length is off");
  }
  const fill = vscode.workspace.getConfiguration("commentwrap", document).get("joinShortLines") === true;
  const { text, changes } = await wrap(program, document.getText(), { language, ...limits, fill });
  return { newText: text, changes };
}

/** All in one step to undo. VS Code can move a cursor that is next to a change, so it is put back. */
async function applyChanges(editor, newText, changes) {
  const { document } = editor;
  const cursors = editor.selections.map(({ anchor, active }) =>
    [anchor, active].map((position) => movedOffset(document.offsetAt(position), changes)),
  );
  const isDone = await editor.edit((builder) => {
    for (const change of changes) {
      builder.replace(rangeOf(document, change), textOf(newText, change));
    }
  });
  if (!isDone) {
    throw new Error("the editor did not take the change");
  }
  editor.selections = cursors.map(
    ([anchor, active]) => new vscode.Selection(document.positionAt(anchor), document.positionAt(active)),
  );
}

function rangeOf(document, { start, end }) {
  return new vscode.Range(document.positionAt(start), document.positionAt(end));
}

function textOf(newText, { newStart, newEnd }) {
  return newText.slice(newStart, newEnd);
}

function wrapBeforeSaving(event) {
  const { document, reason } = event;
  const isWanted = vscode.workspace.getConfiguration("commentwrap", document).get("wrapOnSave") === true;
  // The person can be in the middle of a word.
  const isAfterDelay = reason === vscode.TextDocumentSaveReason.AfterDelay;
  if (isWanted && !isAfterDelay && document.languageId in LANGUAGES) {
    event.waitUntil(editsBeforeSaving(document));
  }
}

/** A failure here must not stop the file from being saved. */
async function editsBeforeSaving(document) {
  try {
    const { newText, changes } = await findChanges(document);
    return changes.map((change) => vscode.TextEdit.replace(rangeOf(document, change), textOf(newText, change)));
  } catch (error) {
    say(error.message);
    return [];
  }
}

function say(message) {
  vscode.window.setStatusBarMessage(`commentwrap: ${message}`, MESSAGE_TIME);
}
