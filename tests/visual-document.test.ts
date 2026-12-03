/** Verifies the native Visual schema's portability and rejection paths. */
import { expect, test } from "bun:test";
import { getSchema } from "@tiptap/core";
import { TableMap } from "@tiptap/pm/tables";

import { copyVisualBlock, starterTable, validateVisualDocument, visualExtensions } from "../src/utils/visual-editor/visual-document";

const schema = getSchema(visualExtensions());

// Native files with or without a code caption must use the same code block schema.
test("opens legacy Visual code blocks and preserves a new caption and language", () => {
  const content = {
    type: "doc",
    content: [
      { type: "codeBlock", attrs: { language: "js" }, content: [{ type: "text", text: "const n = 1;" }] },
      { type: "codeBlock", attrs: { language: "yaml", title: "Settings" }, content: [{ type: "text", text: "port: 3000" }] },
    ],
  };
  expect(() => validateVisualDocument({ version: 1, content }, schema)).not.toThrow();
  const nodes = schema.nodeFromJSON(content).toJSON().content;
  expect(nodes[0].attrs).toMatchObject({ language: "js", title: "" });
  expect(nodes[1]).toEqual(content.content[1]);
});

// Duplicating a container must renew nested Board IDs while preserving the diagrams.
test("duplicates a nested Board into an independently editable block", () => {
  const objects = [{ id: "idea", kind: "topic", x: 0, y: 0, fill: "sage", text: "Release" }];
  const board = schema.nodes.board.create({ id: "release", objects });
  const quote = schema.nodes.blockquote.create(null, board);
  const copy = copyVisualBlock(quote);
  const root = schema.topNodeType.create(null, [quote, copy]);

  expect(copy.firstChild?.attrs.id).not.toBe(board.attrs.id);
  expect(copy.firstChild?.attrs.objects).toEqual(objects);
  expect(() => validateVisualDocument({ version: 1, content: root.toJSON() }, schema)).not.toThrow();
});

// The installed table commands expect structural roles as well as valid cell content.
test("validates a native document with editable table cells, an image, and a stable Board", () => {
  const document = {
    version: 1 as const,
    content: {
      type: "doc",
      content: [
        starterTable(),
        { type: "documentImage", attrs: { src: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVQIHWP4z8DwHwAFgAI/ScL2WQAAAABJRU5ErkJggg==", alt: "Screenshot" } },
        { type: "board", attrs: { id: "release", objects: [] } },
      ],
    },
  };
  expect(() => validateVisualDocument(document, schema)).not.toThrow();
  const table = schema.nodeFromJSON(document.content).firstChild!;
  expect(TableMap.get(table).width).toBe(2);
  expect(TableMap.get(table).height).toBe(2);
});

// Imported files cannot fetch remote or script-backed image URLs.
test("rejects an image reference that cannot travel with the Visual file", () => {
  expect(() => validateVisualDocument({
    version: 1,
    content: {
      type: "doc",
      content: [{ type: "documentImage", attrs: { src: "https://example.com/image.png", alt: "Remote" } }],
    },
  }, schema)).toThrow();
});
