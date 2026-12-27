// Does the work outside the page, so that a large file does not stop it.

import { wrap } from "./commentwrap.js";

const program = WebAssembly.compileStreaming(fetch("commentwrap.wasm"));

onmessage = async ({ data: { source, options } }) => {
  try {
    postMessage(await wrap(await program, source, options));
  } catch (error) {
    postMessage({ error: error.message });
  }
};
