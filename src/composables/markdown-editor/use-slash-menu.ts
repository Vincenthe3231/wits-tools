/** Shares slash-command tracking across editors and preserves surrounding Markdown content. */
import { computed, ref, type ShallowRef } from "vue";
import type { Editor } from "@tiptap/vue-3";
import type { Transaction } from "@tiptap/pm/state";

import {
  blockActions,
  commitBlocks,
  makeBlock,
  replaceBlocks,
  type BlockAction,
} from "../../utils/markdown-editor/visual-blocks";

export function useSlashTrigger<T extends { label: string }>(actions: () => readonly T[]) {
  const slash = ref<{ from: number; to: number; query: string; literal: boolean }>();
  const activeOption = ref(0);
  const choices = computed(() =>
    actions().filter((item) =>
      item.label.toLowerCase().replace(/\s/g, "").includes(slash.value?.query.toLowerCase() ?? ""),
    ),
  );

  // A typed slash has a document range. The gutter button starts with an empty range.
  function start(from: number, literal = true) {
    slash.value = { from, to: from + Number(literal), query: "", literal };
    activeOption.value = 0;
  }

  // Follow the live trigger through edits and dismiss it when Space is inserted or the caret leaves.
  function update(transaction: Transaction) {
    const range = slash.value;
    if (!range) {
      return;
    }
    const mapped = transaction.mapping.mapResult(range.from, range.literal ? 1 : -1);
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
      $head.pos < mapped.pos + Number(range.literal) ||
      mapped.pos < $head.start() ||
      (range.literal && !text.startsWith("/")) ||
      /[ \n]/.test(text)
    ) {
      dismiss();
      return;
    }
    const query = range.literal ? text.slice(1) : text;
    if (query !== range.query) {
      activeOption.value = 0;
    }
    slash.value = { from: mapped.pos, to: $head.pos, query, literal: range.literal };
  }

  // Keep the literal input when the user cancels or leaves the editor.
  function dismiss() {
    slash.value = undefined;
  }

  return { slash, activeOption, choices, start, update, dismiss };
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
