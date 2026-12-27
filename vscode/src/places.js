// Which changes to make for a selection, and where the cursor is after them.

/** The changes of the comments that have a line in one of the selections. */
export function changesIn(selections, document, changes) {
  return changes.filter((change) => {
    const firstLine = document.positionAt(change.commentStart).line;
    const lastLine = document.positionAt(change.commentEnd).line;
    return selections.some(({ start, end }) => start.line <= lastLine && lastLineOf(start, end) >= firstLine);
  });
}

/** Whole lines are selected up to the start of the next one, which is not a part of them. */
function lastLineOf(start, end) {
  const isOnlyItsStart = end.character === 0 && end.line > start.line;
  return isOnlyItsStart ? end.line - 1 : end.line;
}

/** The same place in the text after the changes: the same letter of the same word. */
export function movedOffset(offset, changes) {
  let moved = offset;
  for (const { start, end, newStart, newEnd } of changes) {
    if (offset <= start) {
      break;
    }
    const newLength = newEnd - newStart;
    // Between two words, it stays as far from the first one as it can.
    moved += offset >= end ? newLength - (end - start) : Math.min(offset - start, newLength) - (offset - start);
  }
  return moved;
}
