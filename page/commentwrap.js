// Calls the program, compiled to WebAssembly. src/wasm.rs explains the steps.

const NUMBERS_IN_A_CHANGE = 4;

/**
 * Wraps the comments of `source`. `program` is the compiled `commentwrap.wasm`.
 *
 * Gives the new text and what changed: each change replaces what is between `start` and `end` in
 * `source` with what is between `newStart` and `newEnd` in the new text. It throws an error if the
 * source cannot be read.
 */
export async function wrap(program, source, { language, width, tabWidth, fill }) {
  // The memory only grows, so each file gets its own and the browser frees it afterwards.
  const { exports } = await WebAssembly.instantiate(program);
  write(exports, `${language}\n${source}`);
  const isDone = run(exports, { width, tabWidth, fill });
  const text = readText(exports);
  if (!isDone) {
    throw new Error(text);
  }
  return { text, changes: readChanges(exports) };
}

function write(exports, text) {
  const bytes = new TextEncoder().encode(text);
  const address = exports.input(bytes.length);
  new Uint8Array(exports.memory.buffer, address, bytes.length).set(bytes);
}

function run(exports, { width, tabWidth, fill }) {
  try {
    return exports.wrap_comments(width, tabWidth, fill);
  } catch {
    // The memory ended, or there is a fault in the program.
    throw new Error("not changed, because the program stopped while it was reading");
  }
}

function readText(exports) {
  const bytes = new Uint8Array(exports.memory.buffer, exports.text(), exports.text_length());
  // Without `ignoreBOM`, the mark at the start of some files would be lost.
  return new TextDecoder("utf-8", { ignoreBOM: true }).decode(bytes);
}

function readChanges(exports) {
  const numbers = new Uint32Array(exports.memory.buffer, exports.places(), exports.places_length());
  const changes = [];
  for (let at = 0; at < numbers.length; at += NUMBERS_IN_A_CHANGE) {
    const [start, end, newStart, newEnd] = numbers.subarray(at, at + NUMBERS_IN_A_CHANGE);
    changes.push({ start, end, newStart, newEnd });
  }
  return changes;
}
