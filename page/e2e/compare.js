// node compare.js PROGRAM FOLDER...: checks that the page gives the same as the program, for each
// file of the folders.
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { extname, join } from "node:path";
import { wrap } from "../commentwrap.js";

const SKIPPED_FOLDERS = new Set([".git", "node_modules", "target"]);
const EXTENSIONS =
  "c h cc cpp cxx hh hpp hxx go java js jsx mjs cjs ts tsx mts cts rs py pyi sh bash toml yaml yml".split(" ");
const OPTIONS = [
  { width: 80, tabWidth: 4, fill: false },
  { width: 40, tabWidth: 8, fill: false },
  { width: 100, tabWidth: 2, fill: true },
];
const LARGEST_OUTPUT = 2 ** 28;

const [program, ...folders] = process.argv.slice(2);
const wasm = await WebAssembly.compile(readFileSync(new URL("../commentwrap.wasm", import.meta.url)));

function filesIn(folder) {
  const entries = readdirSync(folder, { withFileTypes: true, recursive: true });
  return entries
    .filter((entry) => entry.isFile() && EXTENSIONS.includes(extname(entry.name).slice(1)))
    .map((entry) => join(entry.parentPath, entry.name))
    .filter((path) => !path.split(/[\\/]/).some((name) => SKIPPED_FOLDERS.has(name)));
}

function runProgram(source, { language, width, tabWidth, fill }) {
  const options = ["--lang", language, "--width", width, "--tab-width", tabWidth, ...(fill ? ["--fill"] : [])];
  const { stdout, stderr, status } = spawnSync(program, options, { input: source, maxBuffer: LARGEST_OUTPUT });
  return status === 0 ? stdout.toString() : stderr.toString().replace(/^commentwrap: (.*)\n$/, "$1");
}

/** The new text, made with the changes too, or the reason if there is none. */
async function runWasm(source, options) {
  try {
    const { text, changes } = await wrap(wasm, source, options);
    return applyChanges(source, text, changes) === text ? text : "the changes do not give the new text";
  } catch (error) {
    return error.message;
  }
}

function applyChanges(source, text, changes) {
  let result = "";
  let copied = 0;
  for (const { start, end, newStart, newEnd } of changes) {
    result += source.slice(copied, start) + text.slice(newStart, newEnd);
    copied = end;
  }
  return result + source.slice(copied);
}

let compared = 0;
let changed = 0;
const different = [];
for (const file of folders.flatMap(filesIn)) {
  // What is not UTF-8 would not be the same text for the two.
  const source = readFileSync(file).toString();
  for (const options of OPTIONS) {
    const allOptions = { language: extname(file).slice(1), ...options };
    const expected = runProgram(source, allOptions);
    compared += 1;
    changed += Number(expected !== source);
    if (expected !== (await runWasm(source, allOptions))) {
      different.push(`${file} ${JSON.stringify(options)}`);
    }
  }
}
console.log(`${compared} results compared, ${changed} of them not equal to the source`);
if (different.length > 0 || compared === 0) {
  console.error(`${different.length} different:\n${different.join("\n")}`);
  process.exitCode = 1;
}
