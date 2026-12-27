import { AxeBuilder } from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

const LONG = "// Gives the first value that the caller wants.\nint a;\n";
const WRAPPED_AT_40 = "// Gives the first value that the caller\n// wants.\nint a;\n";

const source = (page) => page.getByLabel("Your code");
const result = (page) => page.getByRole("region", { name: "Result" });
const status = (page) => page.getByRole("status");

async function open(page, { language, width, code }) {
  await page.goto("");
  await page.getByLabel("Language").selectOption(language);
  await page.getByLabel("Width").fill(String(width));
  await source(page).fill(code);
}

test("shows an example with the changed lines marked", async ({ page }) => {
  await page.goto("");
  await expect(status(page)).toHaveText("6 lines changed, marked here.");
  await expect(result(page).locator("mark")).toHaveCount(2);
  await expect(result(page).locator("mark").first()).toContainText("/**\n * Reads the settings");
});

test("wraps what a person writes, with the language and the width", async ({ page }) => {
  await open(page, { language: "C", width: 40, code: LONG });
  await expect(status(page)).toHaveText("2 lines changed, marked here.");
  expect(await result(page).evaluate((element) => element.textContent)).toBe(WRAPPED_AT_40);
  await page.getByLabel("Width").fill("60");
  await expect(status(page)).toHaveText("Nothing to change.");
});

test("joins short lines only if the person asks for it", async ({ page }) => {
  await open(page, { language: "Go", width: 60, code: "// One line that is\n// short, and\n// another.\n" });
  await expect(status(page)).toHaveText("Nothing to change.");
  await page.getByLabel("Also join short lines").check();
  await expect(status(page)).toHaveText("1 line changed, marked here.");
  await expect(result(page)).toHaveText("// One line that is short, and another.");
});

test("copies the result", async ({ page, context, browserName }) => {
  test.skip(browserName !== "chromium", "only Chromium lets a test read the clipboard");
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await open(page, { language: "C", width: 40, code: LONG });
  await expect(status(page)).toHaveText("2 lines changed, marked here.");
  await page.getByRole("button", { name: "Copy" }).click();
  await expect(page.getByRole("button", { name: "Copied" })).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(WRAPPED_AT_40);
});

test("a person can also select the result and copy it", async ({ page }) => {
  await open(page, { language: "C", width: 40, code: `int b;\n${LONG}` });
  await expect(status(page)).toHaveText("2 lines changed, marked here.");
  const selected = await result(page).evaluate((element) => {
    getSelection().selectAllChildren(element);
    return getSelection().toString();
  });
  expect(selected.trimEnd()).toBe(`int b;\n${WRAPPED_AT_40}`.trimEnd());
});

test("says why it does not change a text", async ({ page }) => {
  await open(page, { language: "Go", width: 40, code: "a := `text\n" });
  await expect(status(page)).toHaveText("Not changed, because what starts in line 1 has no end.");
  await expect(page.getByRole("button", { name: "Copy" })).toBeDisabled();
  await page.getByLabel("Width").fill("0");
  await expect(status(page)).toHaveText("The width and the columns of a tab are numbers from 1 to 1000.");
});

test("a paste takes the place of the example, but not of the text of the person", async ({ page }) => {
  await page.goto("");
  await source(page).focus();
  await page.keyboard.insertText("// One.\n");
  await expect(source(page)).toHaveValue("// One.\n");
  await page.getByRole("button", { name: "Clear" }).focus();
  await source(page).focus();
  await page.keyboard.insertText("// Two.\n");
  await expect(source(page)).toHaveValue("// One.\n// Two.\n");
});

test("a large file does not lose what the person writes later", async ({ page }) => {
  await open(page, { language: "C", width: 40, code: "" });
  // Chromium can take half a minute to type so many lines, so they are put there at once.
  await source(page).evaluate((element, code) => {
    element.value = code;
    element.dispatchEvent(new Event("input"));
  }, LONG.repeat(1000));
  await source(page).fill(LONG);
  await expect(status(page)).toHaveText("2 lines changed, marked here.");
});

test("asks nothing of other computers", async ({ page, baseURL }) => {
  const addresses = [];
  page.on("request", (request) => addresses.push(request.url()));
  await page.goto("");
  await expect(status(page)).toHaveText("6 lines changed, marked here.");
  expect(addresses.filter((address) => !address.startsWith(baseURL) && !address.startsWith("data:"))).toEqual([]);
});

for (const colorScheme of ["light", "dark"]) {
  test(`has no accessibility problems in ${colorScheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme });
    await page.goto("");
    await expect(status(page)).toHaveText("6 lines changed, marked here.");
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  });
}

test("the page is not wider than the screen", async ({ page }) => {
  await page.goto("");
  await expect(status(page)).toHaveText("6 lines changed, marked here.");
  const extra = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(extra).toBeLessThanOrEqual(0);
});
