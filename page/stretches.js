/**
 * Cuts the new text into stretches of whole lines, `{ text, isChanged }`, from the changes that
 * `wrap` gives.
 */
export function stretches(text, changes) {
  const found = [];
  let end = 0;
  for (const { newStart, newEnd } of changes) {
    const firstLine = startOfLine(text, newStart);
    const nextLine = startOfNextLine(text, newEnd);
    if (firstLine > end || found.length === 0) {
      found.push({ start: end, end: firstLine, isChanged: false });
      found.push({ start: firstLine, end: nextLine, isChanged: true });
    } else {
      found.at(-1).end = nextLine;
    }
    end = nextLine;
  }
  found.push({ start: end, end: text.length, isChanged: false });
  return found
    .filter((stretch) => stretch.end > stretch.start)
    .map(({ start, end, isChanged }) => ({ text: text.slice(start, end), isChanged }));
}

function startOfLine(text, position) {
  // A negative position would be taken for 0, and the first character can be a line end.
  return position === 0 ? 0 : text.lastIndexOf("\n", position - 1) + 1;
}

function startOfNextLine(text, position) {
  const lineEnd = text.indexOf("\n", position);
  return lineEnd === -1 ? text.length : lineEnd + 1;
}
