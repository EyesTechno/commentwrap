// Runs suite.js in the browser version of VS Code, with the files of the .vsix.
// Run page/build.sh and vscode/pack.py first.
"use strict";
const { mkdtempSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const { runTests } = require("@vscode/test-web");
const { COMMIT } = require("./version.js");

async function main() {
  const folderPath = mkdtempSync(join(tmpdir(), "commentwrap-"));
  try {
    await runTests({
      browserType: "chromium",
      quality: "stable",
      commit: COMMIT,
      extensionPaths: [join(__dirname, "../../build")],
      extensionDevelopmentPath: __dirname,
      extensionTestsPath: join(__dirname, "suite.js"),
      folderPath,
    });
  } finally {
    rmSync(folderPath, { recursive: true, force: true });
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
