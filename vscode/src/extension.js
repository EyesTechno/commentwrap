import * as vscode from "vscode";
import { wrap } from "../../page/commentwrap.js";
import { LANGUAGES } from "./languages.js";
import { limitsOf } from "./limits.js";
import { changesIn, movedOffset } from "./places.js";

const MESSAGE_TIME = 5000;
// VS Code waits 1.5 seconds for an extension. After that it saves the file without its changes, or worse,
// makes them once the file is saved, and after a few times it does not call the extension again.
const LONGEST_SAVE = 1000;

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

/** All in one step to undo. */
async function applyChanges(editor, newText, changes) {
  const { document } = editor;
  const cursors = cursorsAfter(editor, changes);
  const isDone = await editor.edit((builder) => {
    for (const change of changes) {
      builder.replace(rangeOf(document, change), textOf(newText, change));
    }
  });
  if (!isDone) {
    throw new Error("the editor did not take the change");
  }
  putCursors(editor, cursors);
}

/** VS Code can move a cursor that is next to a change, so they are put back with `putCursors`. */
function cursorsAfter({ document, selections }, changes) {
  const offsetAfter = (position) => movedOffset(document.offsetAt(position), changes);
  return selections.map(({ anchor, active }) => ({ anchor: offsetAfter(anchor), active: offsetAfter(active) }));
}

function putCursors(editor, cursors) {
  const { document } = editor;
  editor.selections = cursors.map(
    ({ anchor, active }) => new vscode.Selection(document.positionAt(anchor), document.positionAt(active)),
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
    const { newText, changes } = await inTimeToSave(findChanges(document));
    if (changes.length > 0) {
      putCursorsOnceChanged(document, newText, changes);
    }
    return changes.map((change) => vscode.TextEdit.replace(rangeOf(document, change), textOf(newText, change)));
  } catch (error) {
    say(error.message);
    return [];
  }
}

async function inTimeToSave(work) {
  const start = performance.now();
  let timer;
  const alarm = new Promise((resolve) => {
    timer = setTimeout(resolve, LONGEST_SAVE);
  });
  const result = await Promise.race([work, alarm]);
  clearTimeout(timer);
  // While the program works nothing else can, not even the alarm.
  if (result === undefined || performance.now() - start > LONGEST_SAVE) {
    throw new Error('saved without wrapping, because it takes too long: use "Wrap All Comments in File"');
  }
  return result;
}

/** VS Code makes the changes of a save by itself, so the cursors wait until it does. */
function putCursorsOnceChanged(document, newText, changes) {
  const editors = vscode.window.visibleTextEditors.filter((editor) => editor.document === document);
  const cursorsOfEditors = editors.map((editor) => cursorsAfter(editor, changes));
  const listener = vscode.workspace.onDidChangeTextDocument((event) => {
    if (event.document !== document || event.contentChanges.length === 0) {
      return;
    }
    listener.dispose();
    // If not, the person was writing, or another extension changed the file too.
    if (document.getText() === newText) {
      editors.forEach((editor, index) => putCursors(editor, cursorsOfEditors[index]));
    }
  });
}

function say(message) {
  vscode.window.setStatusBarMessage(`commentwrap: ${message}`, MESSAGE_TIME);
}
