// The window of VS Code from the outside, as a person has it: the keys and what the status bar says.
// An extension cannot press a key nor read the status bar, so this uses the debugging port of the window:
// https://chromedevtools.github.io/devtools-protocol/
"use strict";

const ALT = 1;
const TIME_BETWEEN_LOOKS = 50;
const STATUS_BAR_TEXT = `document.querySelector(".part.statusbar").textContent`;

exports.openWindow = async function openWindow(port) {
  const socket = await connect(port);
  return {
    async pressAltQ() {
      const key = { key: "q", code: "KeyQ", windowsVirtualKeyCode: "Q".charCodeAt(0), modifiers: ALT };
      await ask(socket, "Input.dispatchKeyEvent", { type: "rawKeyDown", ...key });
      await ask(socket, "Input.dispatchKeyEvent", { type: "keyUp", ...key });
    },

    async waitForStatus(text) {
      while (!(await readStatusBar(socket)).includes(text)) {
        await new Promise((resolve) => setTimeout(resolve, TIME_BETWEEN_LOOKS));
      }
    },

    close: () => socket.close(),
  };
};

async function connect(port) {
  const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
  const { webSocketDebuggerUrl } = targets.find(({ type, url }) => type === "page" && url.includes("workbench"));
  const socket = new WebSocket(webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = reject;
  });
  return socket;
}

/** Sends one order and waits for its answer, before sending another one. */
async function ask(socket, method, params) {
  const answer = new Promise((resolve) => {
    socket.onmessage = ({ data }) => resolve(JSON.parse(data));
  });
  socket.send(JSON.stringify({ id: 1, method, params }));
  const { result, error } = await answer;
  if (error !== undefined) {
    throw new Error(`${method}: ${error.message}`);
  }
  return result;
}

async function readStatusBar(socket) {
  const { result } = await ask(socket, "Runtime.evaluate", { expression: STATUS_BAR_TEXT });
  return result.value;
}
