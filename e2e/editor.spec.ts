/** Covers the browser steps of the two editor pilot cases. */
import { expect, test } from "@playwright/test";

test("VE-045 inserts a heading with slash and a quote with the gutter", async ({ page }) => {
  await page.goto("/#/tools/visual");
  const editor = page.getByRole("textbox", { name: "Visual document content" });
  // Create a blank insertion point between two existing paragraphs.
  await editor.click();
  await page.keyboard.insertText("Intro");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await page.keyboard.insertText("End");
  const paragraphs = editor.locator(":scope > p");
  await expect(paragraphs).toHaveText(["Intro", "", "End"]);
  await paragraphs.nth(1).click({ position: { x: 2, y: 8 } });
  await page.keyboard.insertText("/");
  await expect(page.getByRole("listbox", { name: "Insert block" })).toBeVisible();
  await page.keyboard.type("hea");

  const headingOption = page.getByRole("option", { name: "Heading 2", exact: true });
  await expect(headingOption).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await expect(headingOption).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Enter");
  await page.keyboard.insertText("Topic");

  const heading = editor.getByRole("heading", { level: 2, name: "Topic" });
  // Hover the heading to expose its own gutter controls.
  await heading.hover();
  await page.getByRole("button", { name: "Insert block", exact: true }).click();
  const search = page.getByRole("combobox", { name: "Find a block" });
  await search.fill("Quote");
  await expect(page.getByRole("option", { name: "Quote", exact: true })).toBeVisible();
  await search.press("Enter");
  await page.keyboard.insertText("Details");

  await expect(editor.locator(":scope > :not(.ProseMirror-gapcursor)")).toHaveText([
    "Intro",
    "Topic",
    "Details",
    "End",
  ]);
  await expect(heading).toBeVisible();
  await expect(editor.locator("blockquote")).toHaveText("Details");
});

test("MD-069 round-trips task checkbox changes into Markdown source", async ({ page }) => {
  await page.goto("/#/tools/markdown");
  await page.getByRole("button", { name: "Source", exact: true }).click();
  const source = page.getByRole("textbox", { name: "Markdown source" });
  await source.fill("- [ ] Draft\n- [x] Done");
  await page.getByRole("button", { name: "Formatted", exact: true }).click();

  const editor = page.getByRole("textbox", { name: "Visual Markdown editor" });
  const [draft, done] = [editor.getByRole("checkbox").nth(0), editor.getByRole("checkbox").nth(1)];
  await expect(draft).not.toBeChecked();
  await expect(done).toBeChecked();
  await draft.check();
  await done.uncheck();
  await page.getByRole("button", { name: "Source", exact: true }).click();

  await expect(source.locator(".cm-line")).toHaveText(["- [x] Draft", "- [ ] Done"]);

  // Parse the updated source again to verify both states survive the mode switch.
  await page.getByRole("button", { name: "Formatted", exact: true }).click();
  await expect(draft).toBeChecked();
  await expect(done).not.toBeChecked();
});
