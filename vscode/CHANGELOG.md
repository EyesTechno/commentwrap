# Changes

The extension has the same version as the [program](https://github.com/EyesTechno/commentwrap/releases) that it has inside.

## 1.0.0

- It leaves alone more code that somebody commented out, also when it has a sentence inside, and the markers of Kubernetes.
- It wraps more comments: the descriptions of Helm charts, comments that end with `**/`, text with one space more than the margin, and the text around a link that does not fit.
- The text of a tag that is in a column goes on in that column.
- If wrapping again would change a paragraph, only that paragraph stays as it was, and not the whole comment.

## 0.3.0

- It wraps more comments: documentation in XML, text with roles of Sphinx, blocks with their stars below the slash, and the last paragraph of a block.
- It leaves alone more comments that tools read, such as those of Go, licences, tables without bars at their sides, and the formulas and drawings of Doxygen.
- It no longer cuts a tag such as `{@code if (a) { b }}`, or a line at a no-break space.
- It no longer takes for a comment some text of YAML with a name, of C++ raw strings, and of commands inside quotes in the shell.

## 0.2.0

The first version of the extension: wrap the comment at the cursor, those of the selection or the whole file, and also when saving if you want.
