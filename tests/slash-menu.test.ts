/** Verifies command ranges and focus transitions shared by both rich-text editors. */
import { expect, test } from "bun:test";
import { Schema } from "@tiptap/pm/model";
import { EditorState, TextSelection } from "@tiptap/pm/state";
import type { EditorView } from "@tiptap/pm/view";

import { useSlashTrigger } from "../src/composables/markdown-editor/use-slash-menu";

const schema = new Schema({
  nodes: {
    doc: { content: "paragraph+" },
    paragraph: { content: "text*" },
    text: {},
  },
});

// Model a typed query followed by an unrelated paragraph.
function commandFixture() {
  const menu = useSlashTrigger(() => [{ label: "Heading 1" }, { label: "Heading 2" }, { label: "Quote" }]);
  const doc = schema.node("doc", null, [
    schema.node("paragraph", null, schema.text("/")),
    schema.node("paragraph", null, schema.text("Other")),
  ]);
  const initial = EditorState.create({ doc, selection: TextSelection.create(doc, 2) });
  menu.start(1);
  const typed = initial.tr.insertText("head");
  menu.update(typed);
  menu.activeOption.value = 1;
  return { menu, state: initial.apply(typed) };
}

// Focus restoration through the browser frame leaves the highlighted command intact.
test("resumes the same slash range with its query and highlighted result", () => {
  const { menu, state } = commandFixture();
  const originalFrame = globalThis.requestAnimationFrame;
  globalThis.requestAnimationFrame = (callback) => {
    callback(0);
    return 0;
  };
  try {
    menu.suspend();
    expect(menu.slash.value).toBeUndefined();
    expect(menu.choices.value).toHaveLength(2);
    menu.restoreOnFocus({ state, hasFocus: () => true, isDestroyed: false } as EditorView);
    expect(menu.slash.value?.query).toBe("head");
    expect(menu.activeOption.value).toBe(1);
  } finally {
    globalThis.requestAnimationFrame = originalFrame;
  }
});

// Moving away closes the menu. Returning to the slash restores it with its query.
test("reopens an existing slash query after returning from another paragraph", () => {
  const { menu, state } = commandFixture();
  menu.suspend();
  const moved = state.tr.setSelection(TextSelection.create(state.doc, 8));
  menu.update(moved);
  expect(menu.slash.value).toBeUndefined();
  menu.update(state.apply(moved).tr.setSelection(state.selection));
  expect(menu.slash.value?.query).toBe("head");
  expect(menu.choices.value).toHaveLength(2);
  expect(menu.activeOption.value).toBe(0);
});

// Each line uses its own insertion range when the caret moves between existing slashes.
test("switches between two existing slash lines", () => {
  const menu = useSlashTrigger(() => [{ label: "Quote" }]);
  const doc = schema.node("doc", null, ["/", "/"].map((text) => schema.node("paragraph", null, schema.text(text))));
  const state = EditorState.create({ doc, selection: TextSelection.create(doc, 2) });
  menu.start(1);
  const moved = state.tr.setSelection(TextSelection.create(doc, 5));
  menu.update(moved);
  expect(menu.slash.value?.from).toBe(4);
  menu.update(state.apply(moved).tr.setSelection(state.selection));
  expect(menu.slash.value?.from).toBe(1);
});

// Joining the blank line with Backspace returns the caret to the original slash.
test("reopens after joining the next line and closes when the slash is deleted", () => {
  const menu = useSlashTrigger(() => [{ label: "Quote" }]);
  const doc = schema.node("doc", null, [
    schema.node("paragraph", null, schema.text("/")),
    schema.node("paragraph"),
  ]);
  const state = EditorState.create({ doc, selection: TextSelection.create(doc, 4) });
  const joined = state.tr.join(3);
  menu.update(joined);
  expect(menu.slash.value).toEqual({ from: 1, to: 2, query: "" });
  menu.update(state.apply(joined).tr.delete(1, 2));
  expect(menu.slash.value).toBeUndefined();
});
