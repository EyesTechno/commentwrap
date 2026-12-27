// Installs the .vsix in VS Code and runs suite.js there. Run page/build.sh and vscode/pack.py first.
"use strict";
const { execFileSync } = require("node:child_process");
const { mkdtempSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const { downloadAndUnzipVSCode, resolveCliArgsFromVSCodeExecutablePath, runTests } = require("@vscode/test-electron");
const { VERSION } = require("./version.js");

const VSIX = join(__dirname, "../../commentwrap-vscode.vsix");
const DEBUGGING_PORT = "9333";

async function main() {
  const vscodeExecutablePath = await downloadAndUnzipVSCode({ version: VERSION });
  const folder = mkdtempSync(join(tmpdir(), "commentwrap-"));
  const ownFolders = [`--user-data-dir=${join(folder, "user")}`, `--extensions-dir=${join(folder, "extensions")}`];
  try {
    const [program] = resolveCliArgsFromVSCodeExecutablePath(vscodeExecutablePath);
    execFileSync(program, [...ownFolders, "--install-extension", VSIX], { stdio: "inherit" });
    await runTests({
      vscodeExecutablePath,
      extensionDevelopmentPath: __dirname,
      extensionTestsPath: join(__dirname, "suite.js"),
      extensionTestsEnv: { DEBUGGING_PORT },
      launchArgs: [mkdtempSync(join(folder, "project-")), ...ownFolders, `--remote-debugging-port=${DEBUGGING_PORT}`],
    });
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
