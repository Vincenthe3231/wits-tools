/** Builds and validates structural edits before applying them to the Visual editor. */
import type { Editor } from "@tiptap/core";
import { closeHistory } from "@tiptap/pm/history";
import { Fragment, Slice, type Node, type ResolvedPos } from "@tiptap/pm/model";
import { Selection, type Transaction } from "@tiptap/pm/state";
import { ReplaceStep, Transform } from "@tiptap/pm/transform";

import { headingFoldsKey, headingSection } from "./heading-sections";
import { parseVisualMarkdown } from "./markdown-format";

// Use a common catalog so slash insertion and block conversion offer the same types.
export const blockActions = [
  { label: "Paragraph", type: "paragraph" },
  { label: "Heading 1", type: "heading", level: 1 },
  { label: "Heading 2", type: "heading", level: 2 },
  { label: "Heading 3", type: "heading", level: 3 },
  { label: "Bullet list", type: "bulletList" },
  { label: "Numbered list", type: "orderedList" },
  { label: "Task list", type: "taskList" },
  { label: "Quote", type: "blockquote" },
  { label: "Code block", type: "codeBlock" },
] as const;

export type BlockAction = (typeof blockActions)[number];
export type Block = { pos: number; node: Node; parent: Node; index: number };
export type BlockValidator = (editor: Editor, doc: Node) => string | undefined;

const UNSAFE_EDIT = "This change would lose structure when saved as Markdown.";

// Find the nearest meaningful block. A list item's first text block represents the item.
export function activeBlock($pos: ResolvedPos): Block | undefined {
  let depth = $pos.depth;
  // Treat a table as one block so the gutter cannot move individual cells.
  for (let level = 1; level <= depth; level += 1) {
    if ($pos.node(level).type.spec.tableRole === "table") {
      depth = level;
      break;
    }
  }
  if (
    depth > 1 &&
    $pos.index(depth - 1) === 0 &&
    ["listItem", "taskItem"].includes($pos.node(depth - 1).type.name)
  ) {
    depth -= 1;
  }
  if (depth === 0) {
    const node = $pos.nodeAfter ?? $pos.nodeBefore;
    return node?.isBlock
      ? {
          pos: $pos.nodeAfter ? $pos.pos : $pos.pos - node.nodeSize,
          node,
          parent: $pos.parent,
          index: $pos.index() - ($pos.nodeAfter ? 0 : 1),
        }
      : undefined;
  }

  return {
    pos: $pos.before(depth),
    node: $pos.node(depth),
    parent: $pos.node(depth - 1),
    index: $pos.index(depth - 1),
  };
}

// Build a schema-valid node and keep inline marks when the destination accepts them.
export function makeBlock(
  editor: Editor,
  action: BlockAction,
  content = Fragment.empty,
): Node | null {
  const { nodes } = editor.schema;
  const paragraph = nodes.paragraph.create(null, content);
  if (action.type === "blockquote") {
    return nodes.blockquote.create(null, paragraph);
  }
  if (action.type === "bulletList" || action.type === "orderedList" || action.type === "taskList") {
    const item = action.type === "taskList" ? nodes.taskItem : nodes.listItem;
    return nodes[action.type].create(null, item.create(null, paragraph));
  }
  return nodes[action.type].createAndFill(
    "level" in action ? { level: action.level } : null,
    content,
  );
}

// Use an exact replacement so the fitter cannot silently reshape the requested edit.
export function replaceBlocks(tr: Transaction, from: number, to: number, node?: Node | Fragment) {
  return !tr.maybeStep(
    new ReplaceStep(from, to, node ? new Slice(Fragment.from(node), 0, 0) : Slice.empty),
  ).failed;
}

// Keep Markdown's round-trip guard even when the same controls edit a native document.
function validateMarkdownBlocks(editor: Editor, doc: Node): string | undefined {
  try {
    const markdown = editor.markdown;
    if (!markdown) {
      return UNSAFE_EDIT;
    }
    const exported = markdown.serialize(doc.toJSON());
    const parsed = editor.schema.nodeFromJSON(parseVisualMarkdown(markdown, exported));
    const reopened = parsed.childCount ? parsed : editor.schema.topNodeType.createAndFill();
    // The continuation flag only controls whether an unused caret row is saved.
    const comparable = new Transform(doc);
    doc.descendants((node, pos) => {
      if (node.attrs.codeContinuation) comparable.setNodeAttribute(pos, "codeContinuation", false);
    });
    if (!reopened?.eq(comparable.doc)) {
      return UNSAFE_EDIT;
    }
  } catch {
    return UNSAFE_EDIT;
  }
}

// Validate before dispatch so a failed block operation leaves the document and history intact.
export function commitBlocks(
  editor: Editor,
  tr: Transaction,
  focus: number,
  validate: BlockValidator = validateMarkdownBlocks,
): string | undefined {
  try {
    tr.doc.check();
    const error = validate(editor, tr.doc);
    if (error) return error;
    tr.setSelection(Selection.near(tr.doc.resolve(Math.min(focus, tr.doc.content.size))));
    editor.view.dispatch(closeHistory(tr).scrollIntoView());
    editor.view.focus();
  } catch {
    return validate === validateMarkdownBlocks ? UNSAFE_EDIT : "This change would make the document invalid.";
  }
}

// Move a heading and its sibling range without absorbing content at the destination.
export function blockMoveRange(block: Block) {
  const { end, endIndex } = headingSection(block.parent, block.index, block.pos);
  const children = Array.from({ length: endIndex - block.index }, (_, index) => block.parent.child(block.index + index));
  return { end, content: Fragment.fromArray(children) };
}

export function acceptsBlockMove(editor: Editor, block: Block, target: ResolvedPos, content: Fragment) {
  if (headingFoldsKey.getState(editor.state)?.hidden.some(({ from, to }) => target.pos >= from && target.pos < to)) {
    return false;
  }
  const next = target.nodeAfter;
  if (block.node.type.name === "heading" && next &&
      (next.type.name !== "heading" || next.attrs.level > block.node.attrs.level)) return false;
  return target.parent.canReplace(target.index(), target.index(), content);
}

// Move a subtree as a unit. Remove empty list or quote wrappers when moving their only child.
export function moveBlock(editor: Editor, source: Block, destination: number, validate?: BlockValidator): string | undefined {
  const { doc, tr } = editor.state;
  const { end, content } = blockMoveRange(source);
  if (destination >= source.pos && destination <= end) {
    return "Choose a different destination.";
  }

  const $destination = doc.resolve(destination);
  if (!acceptsBlockMove(editor, source, $destination, content)) {
    return "This container cannot hold that block.";
  }

  // Insert first so the source container can retain required children during a sibling move.
  if (!replaceBlocks(tr, destination, destination, content)) {
    return "This container cannot hold that block.";
  }
  let from = tr.mapping.map(source.pos, 1);
  let to = tr.mapping.map(end, -1);
  let $from = tr.doc.resolve(from);
  while (
    $from.depth > 0 &&
    $from.parent.childCount === 1 &&
    ["bulletList", "orderedList", "taskList", "blockquote"].includes($from.parent.type.name)
  ) {
    from = $from.before();
    to = $from.after();
    $from = tr.doc.resolve(from);
  }
  const inserted = tr.mapping.map(destination, -1);
  if (!replaceBlocks(tr, from, to)) {
    return "Moving this block would leave its original container invalid.";
  }
  const movedStart = tr.mapping.slice(1).map(inserted, -1);
  tr.setMeta("headingSectionMove", { from: source.pos, to: end, inserted: movedStart });
  return commitBlocks(editor, tr, movedStart + 1, validate);
}
