export const EXAMPLE = `/** Reads the settings of the user and joins them with the default ones, so that the caller always gets a complete object. */
export function settings(path) {
  // eslint-disable-next-line security/detect-non-literal-fs-filename -- the path comes from the command line
  const text = readFileSync(path, "utf8");
  // - a missing key takes the default value, and a key that does not exist any more is kept, because an older version may need it
  // - \`null\` is a value
  return { ...DEFAULTS, ...JSON.parse(text) };
}
`;
