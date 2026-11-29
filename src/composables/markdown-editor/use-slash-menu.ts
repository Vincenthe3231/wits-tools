/** Shares slash-command tracking across editors and preserves surrounding Markdown content. */
import { computed, ref, type ShallowRef } from "vue";
import type { Editor } from "@tiptap/vue-3";
import type { EditorState, Transaction } from "@tiptap/pm/state";
import type { EditorView } from "@tiptap/pm/view";

import {
  blockActions,
  commitBlocks,
  makeBlock,
  replaceBlocks,
  type BlockAction,
} from "../../utils/markdown-editor/visual-blocks";

export function useSlashTrigger<T extends { label: string }>(actions: () => readonly T[]) {
  const trigger = ref<{ from: number; to: number; query: string }>();
  const suspended = ref(false);
  const slash = computed(() => suspended.value ? undefined : trigger.value);
  const activeOption = ref(0);
  const choices = computed(() =>
    actions().filter((item) =>
      item.label.toLowerCase().replace(/\s/g, "").includes(trigger.value?.query.toLowerCase() ?? ""),
    ),
  );

  // Start a fresh command only for a slash typed directly in the document.
  function start(from: number) {
    trigger.value = { from, to: from + 1, query: "" };
    suspended.value = false;
    activeOption.value = 0;
  }

  // Recognize a command when the caret returns to an existing slash line.
  function reopen(transaction: Transaction, focused: boolean) {
    const { $head, empty } = transaction.selection;
    // Backspace can return to the slash by joining an empty line into its paragraph.
    const removedContent = transaction.doc.content.size < transaction.before.content.size;
    if ((transaction.docChanged ? !removedContent : !transaction.selectionSet) || !empty ||
        !$head.parent.isTextblock || $head.parent.type.spec.code) return;
    for (let depth = 1; depth <= $head.depth; depth += 1) {
      if ($head.node(depth).type.spec.tableRole === "table") return;
    }
    const text = $head.parent.textContent;
    if (!/^\/[\p{L}\p{N}-]*$/u.test(text) || $head.parentOffset !== $head.parent.content.size) return;
    start($head.start());
    trigger.value = { from: $head.start(), to: $head.pos, query: text.slice(1) };
    suspended.value = !focused;
  }

  // Follow edits and switch commands when the caret moves to another slash line.
  function update(transaction: Transaction, focused = true) {
    const range = trigger.value;
    if (!range) {
      reopen(transaction, focused);
      return;
    }
    const mapped = transaction.mapping.mapResult(range.from, 1);
    if (suspended.value) {
      const to = transaction.mapping.map(range.to, -1);
      if (mapped.deleted || !matches(transaction, mapped.pos, to, range.query)) {
        dismiss();
        reopen(transaction, focused);
      }
      else trigger.value = { ...range, from: mapped.pos, to };
      return;
    }
    const { $head, empty } = transaction.selection;
    const text = transaction.doc.textBetween(
      mapped.pos,
      Math.max(mapped.pos, $head.pos),
      "\n",
      "\n",
    );
    if (
      mapped.deleted ||
      !empty ||
      $head.pos < mapped.pos + 1 ||
      mapped.pos < $head.start() ||
      !text.startsWith("/") ||
      /[ \n]/.test(text)
    ) {
      dismiss();
      reopen(transaction, focused);
      return;
    }
    const query = text.slice(1);
    if (query !== range.query) {
      activeOption.value = 0;
    }
    trigger.value = { from: mapped.pos, to: $head.pos, query };
  }

  // A suspended command stays valid only at its original caret and with the same query.
  function matches(state: Pick<EditorState, "doc" | "selection">, from: number, to: number, query: string) {
    const { $head, empty } = state.selection;
    return empty && $head.pos === to && from >= $head.start() && from < to &&
      state.doc.textBetween(from, to, "\n", "\n") === "/" + query;
  }

  function suspend() {
    if (trigger.value) suspended.value = true;
  }

  // Wait for the browser to place the caret when focus returns by clicking in the editor.
  function restoreOnFocus(view: EditorView) {
    const range = trigger.value;
    if (!suspended.value || !range) return;
    requestAnimationFrame(() => {
      const current = trigger.value;
      if (!suspended.value || !current || view.isDestroyed || !view.hasFocus()) return;
      if (matches(view.state, current.from, current.to, current.query)) suspended.value = false;
      else dismiss();
    });
  }

  // Keep the literal input when the user cancels or the command target changes.
  function dismiss() {
    trigger.value = undefined;
    suspended.value = false;
  }

  return { slash, activeOption, choices, start, update, dismiss, suspend, restoreOnFocus };
}

export function useSlashMenu(editor: ShallowRef<Editor | undefined>) {
  const trigger = useSlashTrigger(() => blockActions);
  const { slash, dismiss } = trigger;

  // Replace an empty text block in place or insert at the nearest legal ancestor boundary.
  function run(item: BlockAction): string | undefined {
    const current = editor.value;
    const range = slash.value;
    if (!current?.isEditable || !range) {
      return;
    }
    const { tr } = current.state;
    tr.delete(range.from, range.to);
    const $head = tr.doc.resolve(range.from);
    const block = makeBlock(current, item);
    if (!block) {
      return "This block is unavailable here.";
    }
    for (let depth = $head.depth; depth > 0; depth -= 1) {
      const to = $head.after(depth);
      const from =
        depth === $head.depth &&
        !$head.parent.content.size &&
        $head.parent.type.name !== "codeBlock"
          ? $head.before(depth)
          : to;
      if (replaceBlocks(tr, from, to, block) || (from !== to && replaceBlocks(tr, to, to, block))) {
        dismiss();
        return commitBlocks(current, tr, (tr.doc.nodeAt(from) === block ? from : to) + 1);
      }
    }
    return "This block cannot be inserted here.";
  }

  return { ...trigger, run };
}
