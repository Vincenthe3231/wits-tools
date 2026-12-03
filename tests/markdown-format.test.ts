import { describe, expect, test } from "bun:test";
import { Editor } from "@tiptap/core";
import type { Transaction } from "@tiptap/pm/state";

import {
  checkedVisualContent,
  formatVisualMarkdown,
  markdownExtensions,
  serializeVisualMarkdown,
} from "../src/utils/markdown-editor/markdown-format";

import { activeBlock, moveBlock } from "../src/utils/markdown-editor/visual-blocks";
import { moveAdjacent } from "../src/utils/markdown-editor/editor-block-actions";

function check(markdown: string) {
  const editor = new Editor({
    element: null,
    content: { type: "doc", content: [{ type: "paragraph" }] },
    extensions: markdownExtensions(),
  });
  try {
    return checkedVisualContent(editor, markdown);
  } finally {
    editor.destroy();
  }
}

describe("Visual Markdown compatibility", () => {
  test.each([
    "\n\n", "\n\nHello", "Hello\n\n", "Hello\n\nWorld", "Hello\n\n\n\nWorld",
    "Hello\n  \nWorld", "```js\nfirst\n\nlast\n```\n\n", "&nbsp;\n\nHello",
  ])(
    "opens Markdown with blank lines or a legacy empty paragraph: %j",
    (markdown) => expect(check(markdown)).toHaveProperty("content"),
  );

  test("saves empty paragraphs as blank lines around edited text", () => {
    const original = "\n\nHello\n\n\n\nWorld\n\n";
    const parsed = check(original);
    if (!("content" in parsed)) throw new Error(parsed.reason);
    const editor = new Editor({ element: null, extensions: markdownExtensions(), content: parsed.content });
    try {
      expect(serializeVisualMarkdown(editor)).toBe(original);
    } finally {
      editor.destroy();
    }
  });

  test("keeps text on the eighth logical row after seven leading line breaks", () => {
    const source = "\n".repeat(7) + "Text on line eight";
    const parsed = check(source);
    if (!("content" in parsed)) throw new Error(parsed.reason);
    expect(parsed.content.content?.slice(0, 7)).toEqual(
      Array.from({ length: 7 }, () => ({ type: "paragraph" })),
    );
    expect(parsed.content.content?.[7]?.content?.[0]?.text).toBe("Text on line eight");
    const editor = new Editor({ element: null, extensions: markdownExtensions(), content: parsed.content });
    try {
      expect(serializeVisualMarkdown(editor)).toBe(source);
    } finally {
      editor.destroy();
    }
  });

  test("preserves paragraph indentation below a code block when saving and reopening", () => {
    const text = "\u00a0\u00a0Indented";
    const markdown = "```plaintext\nexample\n```\n\n" + text;
    const editor = new Editor({ element: null, extensions: markdownExtensions(), content: { type: "doc", content: [{ type: "paragraph" }] } });
    try {
      const parsed = editor.markdown!.parse(markdown);
      const saved = editor.markdown!.serialize(parsed);
      const reopened = editor.markdown!.parse(saved);
      expect(reopened.content?.[1]?.content?.[0]?.text).toBe(text);
    } finally {
      editor.destroy();
    }
  });

  test.each([
    "",
    // Exercise standalone, inline, and reference images through the round-trip guard.
    "![Screenshot](./screenshots/example.png)",
    "Before ![Screenshot](<shots/example one.png> \"Title\") after",
    "![Preview][shot]\n\n[shot]: ./preview.png",
    "# Example\n\nA **bold** and *italic* paragraph with `code`.\n",
    "[example](https://example.com) and [local](./other.md)",
    "- [ ] Draft\n- [x] Done\n",
    "> A quote\n\n2. Second\n3. Third\n",
    "```js\nconst sample = '<strong>';\n```\n",
    "```.env\nPORT=3000\n```\n",
    "```yaml\nname: Example\n```\n",
    "```plaintext\n\n```\n",
    "~~~markdown\n```js\nconsole.log(1);\n```\n~~~\n",
    "**Bold**, *italic*, and `**literal**` stay distinct.\n",
    "__Bold__ and _italic_ use the same Markdown formatting.\n",
    "**Bold with `code`** and *italic with `code`*.\n",
    "  ```yaml\n  key: value\n  ```\n",
    "\uFEFF# Windows\r\n\r\nFirst paragraph.\r\n",
    "---",
    "---\n",
    "***\n",
    "\uFEFF---\r\n\r\n# Body\r\n",
    "Before\n\n---\n\nAfter\n",
    "Before\n\n***\n\nAfter\n",
    "---\n\nBody\n\n---\n\nNext section\n",
    "Setext title\n---\n",
    "## Release\n\n- Build\n  1. Compile\n  2. Package\n- Test\n\n1. Ship\n   - Notify team\n",
  ])("opens supported source: %j", (markdown) => {
    expect(check(markdown)).toHaveProperty("content");
  });

  test.each([
    ["---\ntitle: Note\n---\n# Note", "front matter"],
    ["\uFEFF---\r\n# metadata\r\ntitle: Note\r\n...\r\n# Note", "front matter"],
    ["+++\ntitle = 'Note'\n+++\n# Note", "front matter"],
    ["<!-- comment -->\n\n# Note", "raw HTML"],
    ["| A | B |\n| --- | --- |\n| a | b |", "tables"],
  ])("keeps %j in Source", (markdown, reason) => {
    expect(check(markdown)).toHaveProperty("reason", expect.stringContaining(reason));
  });

  test("preserves BOM and CRLF after a Visual edit", () => {
    expect(formatVisualMarkdown("# Changed\n\nBody", "\uFEFF# Original\r\n")).toBe(
      "\uFEFF# Changed\r\n\r\nBody",
    );
  });

  test("round-trips code block captions without changing code text or foreign metadata", () => {
    const source = '```yaml linenos title="Example \\"one\\""\nname: value\n```';
    const result = check(source);
    expect(result).toHaveProperty("content");
    if ("content" in result) {
      expect(result.content.content?.[0]).toMatchObject({
        type: "codeBlock",
        attrs: { language: "yaml linenos", title: 'Example "one"' },
        content: [{ type: "text", text: "name: value" }],
      });
    }
  });

  test("omits the unused continuation after a final code block when saving", () => {
    const editor = new Editor({
      element: null,
      extensions: markdownExtensions(),
      content: { type: "doc", content: [
        { type: "codeBlock", attrs: { language: "yaml" }, content: [{ type: "text", text: "key: value" }] },
        { type: "paragraph", attrs: { codeContinuation: true } },
      ] },
    });
    try {
      expect(serializeVisualMarkdown(editor)).toBe("```yaml\nkey: value\n```");
    } finally {
      editor.destroy();
    }
  });

  test.each([1, 2, 3, 4])("keeps %i explicit empty rows after a closing code fence", (rows) => {
    const source = "```.env\nVALUE=1\nSECOND=2\n\n```" + "\n".repeat(rows);
    const parsed = check(source);
    if (!("content" in parsed)) throw new Error(parsed.reason);
    expect(parsed.content.content?.[0]?.content?.[0]?.text).toBe("VALUE=1\nSECOND=2\n");
    expect(parsed.content.content?.slice(1)).toEqual(
      Array.from({ length: rows }, () => ({ type: "paragraph" })),
    );
    const editor = new Editor({ element: null, extensions: markdownExtensions(), content: parsed.content });
    try {
      expect(serializeVisualMarkdown(editor)).toBe(source);
    } finally {
      editor.destroy();
    }
  });
});

// Moving a peer heading carries all its nested content through the Markdown round trip.
test("moves an entire heading section past a peer heading", () => {
  const testing = "## Testing\n\n### Browser\n\n- Run checks\n  1. Edge\n  2. Firefox";
  const build = "## Build\n\nPackage the app.";
  const editor = new Editor({
    element: null,
    extensions: markdownExtensions(),
    content: `${testing}\n\n${build}`,
    contentType: "markdown",
  });
  let applied: Transaction | undefined;
  Object.defineProperty(editor, "view", {
    value: {
      dispatch: (transaction: Transaction) => { applied = transaction; },
      focus: () => {},
    },
  });
  try {
    const section = activeBlock(editor.state.doc.resolve(1))!;
    expect(moveBlock(editor, section, editor.state.doc.firstChild!.nodeSize)).toBe("Choose a different destination.");
    expect(moveAdjacent(editor, section, 1)).toBeUndefined();
    const doc = applied!.doc;
    expect(doc.firstChild?.textContent).toBe("Build");
    expect(doc.child(2).textContent).toBe("Testing");
    expect(doc.child(3).textContent).toBe("Browser");
    expect(doc.child(4).firstChild?.lastChild?.type.name).toBe("orderedList");
    const reopened = check(editor.markdown!.serialize(doc.toJSON()));
    expect("content" in reopened && editor.schema.nodeFromJSON(reopened.content).eq(doc)).toBe(true);
  } finally {
    editor.destroy();
  }
});

// A block drag uses the same move transaction as keyboard block actions.
test("moves an image paragraph without losing its Markdown representation", () => {
  const editor = new Editor({
    element: null,
    extensions: markdownExtensions(),
    content: "First paragraph\n\n![Screenshot](./shot.png)",
    contentType: "markdown",
  });

  // Supply the two view methods used at commit time without mounting a browser editor.
  let applied: Transaction | undefined;
  Object.defineProperty(editor, "view", {
    value: {
      dispatch: (transaction: Transaction) => { applied = transaction; },
      focus: () => {},
    },
  });

  try {
    const imageBlock = activeBlock(editor.state.doc.resolve(editor.state.doc.firstChild!.nodeSize));
    expect(imageBlock).toBeDefined();
    expect(moveBlock(editor, imageBlock!, 0)).toBeUndefined();
    expect(editor.markdown?.serialize(applied!.doc.toJSON())).toBe(
      "![Screenshot](./shot.png)\n\nFirst paragraph",
    );
  } finally {
    editor.destroy();
  }
});
