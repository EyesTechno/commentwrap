// Run page/build.sh and vscode/pack.py first: this tests the files that go in the .vsix.
"use strict";
const assert = require("node:assert/strict");
const { describe, test } = require("node:test");
const { Position, Selection, startVsCode } = require("./stand-in.js");

/** 47 columns. */
const LONG = "// Gives the first value that the caller wants.\n";
const WRAPPED_AT_40 = "// Gives the first value that the caller\n// wants.\n";
const AT_40 = { "commentwrap.width": 40 };

const wrapComment = (vscode) => vscode.run("commentwrap.wrapComment");
const wrapFile = (vscode) => vscode.run("commentwrap.wrapFile");

/** Selects from the first `|` of the text to the second one, or puts the cursor in the only one. */
function openWithCursor(vscode, marked, options) {
  const [before, ...others] = marked.split("|");
  const editor = vscode.open([before, ...others].join(""), options);
  const anchor = editor.document.positionAt(before.length);
  const active = editor.document.positionAt(before.length + (others.length > 1 ? others[0].length : 0));
  editor.selections = [new Selection(anchor, active)];
  return editor;
}

function withCursors({ document, selections }) {
  const offsets = selections.flatMap(({ anchor, active }) => [document.offsetAt(anchor), document.offsetAt(active)]);
  const marks = [...new Set(offsets)].sort((first, second) => second - first);
  return marks.reduce((text, offset) => `${text.slice(0, offset)}|${text.slice(offset)}`, document.text);
}

describe("Wrap Comment", () => {
  test("wraps only the comment at the cursor, and the cursor stays in its word", async () => {
    const vscode = startVsCode({ settings: AT_40 });
    const editor = openWithCursor(vscode, `${LONG}int a;\n${LONG.replace("wants", "wa|nts")}`, { languageId: "c" });
    await wrapComment(vscode);
    assert.equal(withCursors(editor), `${LONG}int a;\n${WRAPPED_AT_40.replace("wants", "wa|nts")}`);
    assert.deepEqual(vscode.messages, []);
  });

  test("the cursor stays at the end of the word before a new line, and at the start of the next one", async () => {
    for (const [before, after] of [
      ["caller| wants", "caller|\n// wants"],
      ["caller |wants", "caller\n// |wants"],
    ]) {
      const vscode = startVsCode({ settings: AT_40 });
      const editor = openWithCursor(vscode, LONG.replace("caller wants", before), { languageId: "c" });
      await wrapComment(vscode);
      assert.equal(withCursors(editor), LONG.replace("caller wants", after));
    }
  });

  test("wraps the comments of the selection, and not the one after its last line", async () => {
    const vscode = startVsCode({ settings: AT_40 });
    const editor = openWithCursor(vscode, `|${LONG}a();\n${LONG}b();\n|${LONG}`, { languageId: "go" });
    await wrapComment(vscode);
    assert.equal(withCursors(editor), `|${WRAPPED_AT_40}a();\n${WRAPPED_AT_40}b();\n|${LONG}`);
  });

  test("works with several cursors", async () => {
    const vscode = startVsCode({ settings: AT_40 });
    const editor = vscode.open(`${LONG}a();\n${LONG}b();\n${LONG}`, { languageId: "go" });
    editor.selections = [0, 4].map((line) => new Selection(new Position(line, 3), new Position(line, 3)));
    await wrapComment(vscode);
    assert.equal(withCursors(editor), `// |${WRAPPED_AT_40.slice(3)}a();\n${LONG}b();\n// |${WRAPPED_AT_40.slice(3)}`);
  });

  test("changes nothing if the cursor is in the code, and says it", async () => {
    const vscode = startVsCode({ settings: AT_40 });
    const editor = openWithCursor(vscode, `${LONG}int |a;\n`, { languageId: "c" });
    await wrapComment(vscode);
    assert.equal(withCursors(editor), `${LONG}int |a;\n`);
    assert.deepEqual(editor.textsToUndo, []);
    assert.deepEqual(vscode.messages, ["commentwrap: nothing to wrap here"]);
  });
});

describe("Wrap All Comments in File", () => {
  test("is one step to undo", async () => {
    const vscode = startVsCode({ settings: AT_40 });
    const source = `/** Gives the first value that the caller wants. */\n${LONG}`;
    const editor = vscode.open(source, { languageId: "typescriptreact" });
    await wrapFile(vscode);
    assert.equal(editor.document.text, `/**\n * Gives the first value that the caller\n * wants.\n */\n${WRAPPED_AT_40}`);
    assert.deepEqual(editor.textsToUndo, [source]);
  });

  test("keeps the ends of line of Windows, and counts letters as VS Code does", async () => {
    const vscode = startVsCode({ settings: AT_40 });
    const source = `// 😀 é\r\n\r\n${LONG}int a;\n`.replace(/\r?\n/g, "\r\n");
    const editor = openWithCursor(vscode, source.replace("wants", "|wants"), { languageId: "c" });
    await wrapFile(vscode);
    const expected = `// 😀 é\n\n${WRAPPED_AT_40}int a;\n`.replaceAll("\n", "\r\n");
    assert.equal(withCursors(editor), expected.replace("wants", "|wants"));
  });

  test("says why it changes nothing", async () => {
    const texts = [
      ["// A comment.\n", "c", "commentwrap: nothing to wrap in this file"],
      ["a := `b\n", "go", "commentwrap: not changed, because what starts in line 1 has no end"],
      ["# A title\n", "markdown", "commentwrap: this language (markdown) is not known"],
    ];
    for (const [text, languageId, message] of texts) {
      const vscode = startVsCode();
      const editor = vscode.open(text, { languageId });
      await wrapFile(vscode);
      assert.equal(editor.document.text, text);
      assert.deepEqual(vscode.messages, [message]);
    }
  });

  test("says it when there is no file, when it is read-only and when it changes in the meantime", async () => {
    const vscode = startVsCode({ settings: AT_40 });
    await wrapFile(vscode);
    const editor = vscode.open(LONG, { languageId: "c" });
    editor.canEdit = false;
    await wrapFile(vscode);
    editor.canEdit = true;
    const isWrapped = wrapFile(vscode);
    editor.document.version += 1;
    await isWrapped;
    assert.equal(editor.document.text, LONG);
    assert.deepEqual(vscode.messages, [
      "commentwrap: open a file to wrap its comments",
      "commentwrap: the editor did not take the change",
      "commentwrap: not changed, because you were writing",
    ]);
  });

  test("joins short lines only with the setting", async () => {
    const source = "// One line that is\n// short, and\n// another.\n";
    for (const [isWanted, expected] of [
      [false, source],
      [true, "// One line that is short, and another.\n"],
    ]) {
      const vscode = startVsCode({ settings: { "commentwrap.joinShortLines": isWanted } });
      const editor = vscode.open(source, { languageId: "go" });
      await wrapFile(vscode);
      assert.equal(editor.document.text, expected);
    }
  });
});

describe("The width", () => {
  /** The longest line of a long comment after wrapping it. */
  async function widthWith({ files, settings, ...options }) {
    const vscode = startVsCode({ files, settings });
    const editor = vscode.open(`// ${"a ".repeat(200)}\n`, { languageId: "c", path: "/project/src/a.c", ...options });
    await wrapFile(vscode);
    return Math.max(...editor.document.text.split("\n").map((line) => line.length));
  }
  const config = (width) => `[*]\nmax_line_length = ${width}\n`;

  // `// a a a` always has an even length, so with an odd width the longest line has one column less.
  test("is the one of .editorconfig, of the setting, of the first ruler, or 80", async () => {
    const files = { "/project/.editorconfig": config(51) };
    const rulers = { "editor.rulers": [{ column: 71, color: "red" }, 100] };
    const own = { ...rulers, "commentwrap.width": 61 };
    assert.equal(await widthWith({ files, settings: own }), 50);
    assert.equal(await widthWith({ settings: own }), 60);
    assert.equal(await widthWith({ settings: rulers }), 70);
    assert.equal(await widthWith({ settings: { "editor.rulers": [91] } }), 90);
    assert.equal(await widthWith({ settings: { "editor.rulers": [], "commentwrap.width": null } }), 80);
  });

  test("is the one of the closest .editorconfig, and none counts above the root", async () => {
    const files = { "/.editorconfig": config(31), "/project/.editorconfig": `root = true\n${config(51)}` };
    assert.equal(await widthWith({ files }), 50);
    assert.equal(await widthWith({ files: { ...files, "/project/src/.editorconfig": config(61) } }), 60);
    assert.equal(await widthWith({ files: { "/project/.editorconfig": "root = true\n", ...files } }), 50);
    assert.equal(await widthWith({ files: { "/project/.editorconfig": "[src/*.c]\nmax_line_length = 41\n" } }), 40);
  });

  test("can be different for a language", async () => {
    assert.equal(await widthWith({ settings: { ...AT_40, "[c]": { "commentwrap.width": 60 } } }), 60);
  });

  test("a file that is not saved has no .editorconfig", async () => {
    const files = { "/.editorconfig": config(31) };
    assert.equal(await widthWith({ files, scheme: "untitled", path: "/Untitled-1" }), 80);
  });

  test("with max_line_length = off nothing changes", async () => {
    const vscode = startVsCode({ files: { "/project/.editorconfig": config("off") }, settings: AT_40 });
    const editor = vscode.open(LONG, { languageId: "c" });
    await wrapFile(vscode);
    assert.equal(editor.document.text, LONG);
    assert.deepEqual(vscode.messages, ["commentwrap: in .editorconfig, max_line_length is off"]);
  });

  test("counts a tab as .editorconfig or the editor do", async () => {
    const source = "\t// Gives the first value that it wants.\n";
    const isWrapped = async (files, tabSize) => {
      const vscode = startVsCode({ files, settings: { "commentwrap.width": 44 } });
      const editor = vscode.open(source, { languageId: "c", tabSize });
      await wrapFile(vscode);
      return editor.document.text !== source;
    };
    assert.equal(await isWrapped({}, 4), false);
    assert.equal(await isWrapped({}, 8), true);
    assert.equal(await isWrapped({ "/project/.editorconfig": "[*]\nindent_size = 4\n" }, 8), false);
  });
});

describe("When saving", () => {
  const settings = { ...AT_40, "commentwrap.wrapOnSave": true };

  async function saved(settings, { reason, text = LONG, languageId = "c" } = {}) {
    const vscode = startVsCode({ settings });
    const { document } = vscode.open(text, { languageId });
    await vscode.save(document, reason);
    return document.text;
  }

  test("wraps the whole file, only with the setting", async () => {
    assert.equal(await saved(AT_40), LONG);
    assert.equal(await saved(settings), WRAPPED_AT_40);
    assert.equal(await saved({ ...settings, "[c]": { "commentwrap.wrapOnSave": false } }), LONG);
  });

  test("does nothing after a delay, because the person can be writing", async () => {
    assert.equal(await saved(settings, { reason: 2 }), LONG);
    assert.equal(await saved(settings, { reason: 3 }), WRAPPED_AT_40);
  });

  test("a file that cannot be read, or of another language, is saved as it is", async () => {
    assert.equal(await saved(settings, { text: "a := `b\n", languageId: "go" }), "a := `b\n");
    assert.equal(await saved(settings, { languageId: "markdown" }), LONG);
  });

  describe("when it takes longer than VS Code waits", () => {
    const TOO_LONG = [
      'commentwrap: saved without wrapping, because it takes too long: use "Wrap All Comments in File"',
    ];

    async function savedWithConfig(readConfig) {
      const files = { "/project/.editorconfig": () => readConfig(vscode) };
      const vscode = startVsCode({ settings, files });
      const { document } = vscode.open(LONG, { languageId: "c", path: "/project/a.c" });
      await vscode.save(document);
      return { text: document.text, messages: vscode.messages };
    }

    test("the file is saved as it is, and the status bar says it", async () => {
      const neverEnds = (vscode) => {
        setImmediate(() => vscode.wait(1100));
        return new Promise(() => {});
      };
      assert.deepEqual(await savedWithConfig(neverEnds), { text: LONG, messages: TOO_LONG });
    });

    test("nothing changes after the file is saved, if the work did not let the alarm ring", async () => {
      const worksFor = (milliseconds) => (vscode) => {
        vscode.work(milliseconds);
        return "";
      };
      assert.deepEqual(await savedWithConfig(worksFor(1100)), { text: LONG, messages: TOO_LONG });
      assert.deepEqual(await savedWithConfig(worksFor(900)), { text: WRAPPED_AT_40, messages: [] });
    });
  });
});
