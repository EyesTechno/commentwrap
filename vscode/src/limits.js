import * as vscode from "vscode";
import { readEditorConfig } from "../../page/commentwrap.js";

const DEFAULT_WIDTH = 80;
const DEFAULT_TAB_WIDTH = 4;

/**
 * The width of a line and of a tab. What the project says in `.editorconfig` wins over the settings
 * of the person. The width is `Infinity` if the project says that a line can have any length.
 */
export async function limitsOf(document, program) {
  const project = await readEditorConfig(program, await editorConfigsAbove(document.uri));
  const editorSettings = vscode.workspace.getConfiguration("editor", document);
  const ownWidth = vscode.workspace.getConfiguration("commentwrap", document).get("width");
  const widths = [project.width, ownWidth, firstRuler(editorSettings.get("rulers"))];
  const tabWidths = [project.tabWidth, tabSizeIn(document), editorSettings.get("tabSize")];
  return {
    width: widths.find(isLength) ?? DEFAULT_WIDTH,
    tabWidth: tabWidths.find(isLength) ?? DEFAULT_TAB_WIDTH,
  };
}

function isLength(value) {
  return value === Infinity || (Number.isInteger(value) && value > 0);
}

/** A ruler is a column, or `{ column, color }`. */
function firstRuler(rulers) {
  const first = rulers?.[0];
  return first?.column ?? first;
}

/** VS Code can find it out from the text of the file, so it is not always the one of the settings. */
function tabSizeIn(document) {
  const editor = vscode.window.visibleTextEditors.find((editor) => editor.document === document);
  return editor?.options.tabSize;
}

/** The `.editorconfig` of the folder of the file and of all those above it, the closest first. */
async function editorConfigsAbove(uri) {
  if (uri.scheme === "untitled") {
    return [];
  }
  const names = uri.path.split("/").slice(1);
  const paths = names.map((_, position) => names.slice(names.length - 1 - position).join("/"));
  const configs = await Promise.all(paths.map((path) => readConfig(uri, path)));
  return configs.filter((config) => config !== undefined);
}

/** `path` is the one of the file from the folder of the `.editorconfig`. */
async function readConfig(uri, path) {
  const folder = uri.path.slice(0, uri.path.length - path.length);
  try {
    const bytes = await vscode.workspace.fs.readFile(uri.with({ path: `${folder}.editorconfig` }));
    return { path, text: new TextDecoder().decode(bytes) };
  } catch {
    // Most folders have none.
    return undefined;
  }
}
