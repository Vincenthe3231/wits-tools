/** Renders heading hierarchy and folds in the editor without changing saved content. */
import { Extension } from "@tiptap/core";
import type { Node } from "@tiptap/pm/model";
import { Plugin, PluginKey, Selection, TextSelection } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import { h, render } from "vue";
import WorkspaceIcon from "../../components/ui/WorkspaceIcon.vue";

// Heading levels define a section only among siblings in the same container.
export function headingSection(parent: Node, index: number, start: number) {
  const heading = parent.child(index);
  let endIndex = index + 1;
  let end = start + heading.nodeSize;
  if (heading.type.name === "heading") {
    for (; endIndex < parent.childCount; endIndex += 1) {
      const child = parent.child(endIndex);
      if (child.type.name === "heading" && child.attrs.level <= heading.attrs.level) break;
      end += child.nodeSize;
    }
  }
  return { end, endIndex };
}

type Fold = { from: number; to: number };
type SectionMove = { from: number; to: number; inserted: number };
type HeadingState = {
  folded: ReadonlySet<number>;
  hidden: readonly Fold[];
  decorations: DecorationSet;
};

export const headingFoldsKey = new PluginKey<HeadingState>("headingSections");

// Rebuild decorations only after a document change or an explicit fold toggle.
function headingState(doc: Node, folded: Set<number>): HeadingState {
  const decorations: Decoration[] = [];
  const hidden: Fold[] = [];
  const valid = new Set<number>();
  const levelsByParent = new WeakMap<Node, number[]>();

  doc.descendants((node, pos, parent, index) => {
    if (!node.isBlock || !parent) return;
    const isHeading = node.type.name === "heading";

    // Equal or shallower headings close earlier sections in the same container.
    // Count actual ancestors so an imported heading that skips a level still indents one step.
    let levels = index === 0 ? undefined : levelsByParent.get(parent);
    if (!levels) {
      levels = [];
      levelsByParent.set(parent, levels);
    }
    if (isHeading) {
      const level = node.attrs.level as number;
      while (levels.length && levels[levels.length - 1]! >= level) levels.pop();
    }
    if (levels.length) {
      decorations.push(Decoration.node(pos, pos + node.nodeSize, {
        class: "editor-section-child",
        style: `--editor-section-depth: ${levels.length}`,
      }));
    }
    if (!isHeading) return;
    levels.push(node.attrs.level);

    // Fold the full range of sibling blocks, including every deeper heading and its content.
    const { end } = headingSection(parent, index, pos);
    const firstChild = pos + node.nodeSize;
    if (firstChild === end) return;
    const closed = folded.has(pos);
    const title = node.textContent.trim();
    if (!title && !closed) return;
    const label = title || "Untitled heading";
    if (closed) {
      valid.add(pos);
      hidden.push({ from: firstChild, to: end });
      for (let i = index + 1, childPos = firstChild; childPos < end; i += 1) {
        const after = childPos + parent.child(i).nodeSize;
        decorations.push(Decoration.node(childPos, after, { class: "editor-folded-block" }));
        childPos = after;
      }
    }
    decorations.push(Decoration.node(pos, firstChild, { class: "editor-heading-with-toggle" }));
    // Keep ProseMirror's trailing break and caret geometry driven by the heading text.
    decorations.push(Decoration.widget(pos + 1, (view, getPos) => {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "editor-heading-toggle";
      button.setAttribute("aria-expanded", String(!closed));
      button.setAttribute("aria-label", `${closed ? "Expand" : "Collapse"} ${label}`);
      button.title = closed ? "Expand section" : "Collapse section";
      render(h(WorkspaceIcon, { name: "chevron" }), button);
      button.addEventListener("click", () => {
        const anchor = getPos();
        if (anchor === undefined) return;
        const start = view.state.doc.resolve(anchor).start();
        const current = view.state.doc.resolve(start - 1);
        const headingEnd = headingSection(current.parent, current.index(), current.pos).end;
        const contentStart = start - 1 + current.nodeAfter!.nodeSize;
        const { from, to } = view.state.selection;
        const tr = view.state.tr.setMeta(headingFoldsKey, current.pos).setMeta("addToHistory", false);
        if (!closed && to >= contentStart && from < headingEnd) {
          tr.setSelection(TextSelection.create(tr.doc, start));
        }
        const keepFocus = document.activeElement === button;
        view.dispatch(tr);
        if (keepFocus) {
          (view.nodeDOM(current.pos) as HTMLElement | null)
            ?.querySelector<HTMLButtonElement>(".editor-heading-toggle")?.focus({ preventScroll: true });
        }
      });
      return button;
    }, {
      side: -1,
      stopEvent: () => true,
      ignoreSelection: true,
      destroy: (button) => {
        if (button instanceof HTMLButtonElement) render(null, button);
      },
      key: JSON.stringify([pos, closed, label]),
    }));
  });

  return { folded: valid, hidden, decorations: DecorationSet.create(doc, decorations) };
}

// Map collapsed headings through edits, including a grouped move implemented as insert and delete.
export const HeadingSections = Extension.create({
  name: "headingSections",
  addProseMirrorPlugins: () => [new Plugin<HeadingState>({
    key: headingFoldsKey,
    state: {
      init: (_config, state) => headingState(state.doc, new Set()),
      apply: (tr, previous) => {
        const toggle = tr.getMeta(headingFoldsKey) as number | undefined;
        if (!tr.docChanged && toggle === undefined) return previous;
        const moved = tr.getMeta("headingSectionMove") as SectionMove | undefined;
        const folded = new Set<number>();
        for (const pos of previous.folded) {
          if (moved && pos >= moved.from && pos < moved.to) {
            folded.add(moved.inserted + pos - moved.from);
          } else {
            const mapped = tr.mapping.mapResult(pos, 1);
            if (!mapped.deleted) folded.add(mapped.pos);
          }
        }
        if (toggle !== undefined && !folded.delete(toggle)) folded.add(toggle);
        return headingState(tr.doc, folded);
      },
    },
    props: { decorations: (state) => headingFoldsKey.getState(state)?.decorations },
    // Arrow keys can traverse hidden document positions. Keep a collapsed caret on visible text.
    appendTransaction: (_transactions, before, state) => {
      if (!state.selection.empty) return null;
      const pos = state.selection.head;
      const fold = headingFoldsKey.getState(state)?.hidden.find(({ from, to }) => pos >= from && pos < to);
      if (!fold) return null;
      const forward = pos >= before.selection.head;
      const after = forward ? Selection.findFrom(state.doc.resolve(fold.to), 1) : null;
      const selection = after ?? Selection.findFrom(state.doc.resolve(fold.from), -1);
      return selection ? state.tr.setSelection(selection).setMeta("addToHistory", false) : null;
    },
  })],
});
