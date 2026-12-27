import { EXAMPLE } from "./example.js";
import { stretches } from "./stretches.js";

const COPIED_TIME = 2000;

const byId = (id) => document.getElementById(id);
const source = byId("source");
const result = byId("result");
const status = byId("status");
const copyButton = byId("copy");
const settings = byId("settings");

const worker = new Worker("worker.js", { type: "module" });
let isWorking = false;
let isOutdated = false;
let newText = "";

/** Asks for the result. While the worker has a text, only the last version of the next one waits. */
function update() {
  if (!settings.checkValidity()) {
    showProblem("The width and the columns of a tab are numbers from 1 to 1000.");
    return;
  }
  if (isWorking) {
    isOutdated = true;
    return;
  }
  isWorking = true;
  const options = readOptions();
  showLimit(options);
  worker.postMessage({ source: source.value, options });
}

function readOptions() {
  return {
    language: byId("language").value,
    width: byId("width").valueAsNumber,
    tabWidth: byId("tab-width").valueAsNumber,
    fill: byId("fill").checked,
  };
}

/** The style of the page draws a line where the width ends. */
function showLimit({ width, tabWidth }) {
  document.body.style.setProperty("--width", width);
  document.body.style.setProperty("--tab-width", tabWidth);
}

worker.onmessage = ({ data }) => {
  isWorking = false;
  if (isOutdated) {
    isOutdated = false;
    update();
  } else if (data.error) {
    showProblem(sentence(data.error));
  } else {
    showResult(data);
  }
};

worker.onerror = () => showProblem("The program could not start. This page needs a recent browser.");

function sentence(text) {
  return `${text[0].toUpperCase()}${text.slice(1)}.`;
}

function showProblem(message) {
  newText = "";
  result.replaceChildren();
  copyButton.disabled = true;
  status.textContent = message;
}

function showResult({ text, changes }) {
  const parts = stretches(text, changes);
  newText = text;
  result.replaceChildren(...parts.map(elementOf));
  copyButton.disabled = text === "";
  status.textContent = summary(text, parts);
}

function elementOf({ text, isChanged }) {
  const element = document.createElement(isChanged ? "mark" : "span");
  element.textContent = text;
  return element;
}

function summary(text, parts) {
  if (text === "") {
    return "The result will be here.";
  }
  const changed = parts.filter((part) => part.isChanged);
  if (changed.length === 0) {
    return "Nothing to change.";
  }
  const lines = changed.reduce((count, part) => count + part.text.trimEnd().split("\n").length, 0);
  return lines === 1 ? "1 line changed, marked here." : `${lines} lines changed, marked here.`;
}

async function copy() {
  try {
    await navigator.clipboard.writeText(newText);
    copyButton.textContent = "Copied";
  } catch {
    getSelection().selectAllChildren(result);
    copyButton.textContent = "Selected: copy it";
  }
  setTimeout(() => {
    copyButton.textContent = "Copy";
  }, COPIED_TIME);
}

function clear() {
  source.value = "";
  source.focus();
  update();
}

/** What a person pastes takes the place of the example. */
function selectExample() {
  if (source.value === EXAMPLE) {
    source.select();
  }
}

source.value = EXAMPLE;
source.addEventListener("input", update);
source.addEventListener("focus", selectExample);
settings.addEventListener("input", update);
settings.addEventListener("submit", (event) => event.preventDefault());
copyButton.addEventListener("click", copy);
byId("clear").addEventListener("click", clear);
update();
