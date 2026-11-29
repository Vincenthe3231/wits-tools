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

// Leaving the command's paragraph invalidates the suspended range even if the caret comes back.
test("discards the old menu after moving to another paragraph", () => {
  const { menu, state } = commandFixture();
  menu.suspend();
  const moved = state.tr.setSelection(TextSelection.create(state.doc, 8));
  menu.update(moved);
  menu.update(state.apply(moved).tr.setSelection(state.selection));
  expect(menu.slash.value).toBeUndefined();
  expect(menu.choices.value).toHaveLength(3);
});
