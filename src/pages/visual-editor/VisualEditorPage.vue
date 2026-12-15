<!-- Provides the retained rich-text Visual document and its native file actions. -->
<script setup lang="ts">
import { computed, nextTick, onMounted, onScopeDispose, ref, shallowRef, watch } from "vue";
import { Editor, EditorContent, VueNodeViewRenderer } from "@tiptap/vue-3";
import type { ChainedCommands, JSONContent } from "@tiptap/core";
import { TextSelection } from "@tiptap/pm/state";
import { addColumnAfter, addRowAfter, deleteColumn, deleteRow, isInTable } from "@tiptap/pm/tables";
import { DropdownMenuContent, DropdownMenuItem, DropdownMenuPortal, DropdownMenuRoot, DropdownMenuTrigger } from "reka-ui";

import { visualEditor } from "../../api/visual-editor";
import CodeBlockView from "../../components/editor/CodeBlockView.vue";
import { clipboardImages } from "../../utils/markdown-editor/image-attachments";
import {
  copyVisualBlock, embeddedImage, emptyVisualContent, starterTable, validateVisualBlocks, visualExtensions,
} from "../../utils/visual-editor/visual-document";
import { useVisualSession, type VisualCloseChoice } from "../../composables/visual-editor/use-visual-session";
import { visualNotice } from "../../const/visual-editor/errors";
import { notify } from "../../composables/use-notifications";
import AppScrollArea from "../../components/ui/AppScrollArea.vue";
import BoardPreview from "../../components/visual-editor/BoardPreview.vue";
import type { BoardHistory } from "../../composables/visual-editor/use-board-canvas";
import { boardId, boardStarter, type BoardObject, type BoardStarter } from "../../utils/visual-editor/board";
import { useSlashTrigger } from "../../composables/markdown-editor/use-slash-menu";
import { useAnimatedCaret } from "../../composables/markdown-editor/use-animated-caret";
import EditorCaret from "../../components/markdown-editor/EditorCaret.vue";
import VisualBlockControls from "../../components/markdown-editor/VisualBlockControls.vue";
import { activeBlock, type Block } from "../../utils/markdown-editor/visual-blocks";
import { editBlock } from "../../utils/markdown-editor/editor-block-actions";
import "../../styles/editor/board.css";

const props = defineProps<{ active: boolean; decide: (name: string) => Promise<VisualCloseChoice> }>();
const emit = defineEmits<{ file: [path: string, excerpt: string]; missing: [path: string] }>();
const editor = shallowRef<Editor>();
const imagePicker = ref<HTMLInputElement>();
const imageBusy = ref(false);
const picking = ref(false);
const printing = ref(false);
const linkDialog = ref<HTMLDialogElement>();
const linkTarget = ref("");
const linkError = ref("");
const transaction = ref(0);
// Use the actual viewport for Board scroll restoration and editor overlays.
const documentScroll = ref<InstanceType<typeof AppScrollArea>>();
const documentPane = computed(() => documentScroll.value?.viewportElement);
const writingPane = ref<HTMLElement>();
const blockError = ref("");
const composing = ref(false);
// Keep the inline Board styles with the document and load the interactive canvas on first open.
const BoardCanvas = shallowRef<typeof import("../../components/visual-editor/BoardCanvas.vue").default>();
const canvasComponent = ref<InstanceType<NonNullable<typeof BoardCanvas.value>>>();
const activeBoardId = ref<string>();
const starterObjectId = ref<string>();
const boardHistories = new Map<string, BoardHistory>();
let boardScroll = 0;
const session = useVisualSession(
  () => editor.value, replaceContent, props.decide,
  (path, excerpt) => emit("file", path, excerpt),
  (path) => emit("missing", path),
);
const { pendingDraft, dirty, busy, name, externalChange, recoveryError, native } = session;
const working = computed(() => busy.value || imageBusy.value || picking.value || printing.value || Boolean(canvasComponent.value?.exporting));
const locked = computed(() => working.value || Boolean(pendingDraft.value));

// Print an independent snapshot so document content and undo keep their current state.
async function exportPdf() {
  const content = editor.value?.view.dom;
  if (!content || locked.value || activeBoardId.value) return;
  printing.value = true;
  commands.dismiss();
  try {
    // Load print snapshot code only when the user requests a PDF.
    const { printVisualDocument } = await import("../../utils/visual-editor/visual-print");
    await printVisualDocument(content, name.value);
  } catch {
    notify({ severity: "error", title: "Could not open the PDF print dialog" });
  } finally {
    printing.value = false;
  }
}

// Animate only a collapsed text selection and let the native caret handle IME composition.
const { caret, trail, refresh: refreshCaret, hide: hideCaret } = useAnimatedCaret(writingPane, () => {
  const current = editor.value;
  if (!props.active || activeBoardId.value || locked.value || !current?.view.hasFocus() ||
      composing.value || current.view.composing) return null;
  const selection = current.view.state.selection;
  return selection instanceof TextSelection && selection.empty
    ? current.view.coordsAtPos(selection.head)
    : null;
});

// Board contents live on the native Tiptap node, so all file actions see committed canvas edits.
function findBoard(id: string) {
  let result: { pos: number; objects: BoardObject[] } | undefined;
  editor.value?.view.state.doc.descendants((node, pos) => {
    if (node.type.name !== "board" || node.attrs.id !== id) return !result;
    result = { pos, objects: node.attrs.objects };
    return false;
  });
  return result;
}

const activeBoard = computed(() => {
  void transaction.value;
  return activeBoardId.value ? findBoard(activeBoardId.value) : undefined;
});
const activeHistory = computed(() => activeBoardId.value ? boardHistories.get(activeBoardId.value) : undefined);

// Keep the document visible until the canvas is ready and verify the request still applies.
async function openBoard(id: string, starterId?: string) {
  if (locked.value || activeBoardId.value || !findBoard(id)) return;
  const current = editor.value;
  if (!BoardCanvas.value) {
    try {
      BoardCanvas.value = (await import("../../components/visual-editor/BoardCanvas.vue")).default;
    } catch {
      if (props.active && editor.value === current) {
        notify({ severity: "error", title: "Could not open the Board" });
      }
      return;
    }
    if (!props.active || editor.value !== current || locked.value || activeBoardId.value || !findBoard(id)) return;
  }
  commands.dismiss();
  boardScroll = documentPane.value?.scrollTop ?? 0;
  if (!boardHistories.has(id)) boardHistories.set(id, { past: [], future: [] });
  starterObjectId.value = starterId;
  activeBoardId.value = id;
}

function insertBoard(kind: BoardStarter, chain: ChainedCommands) {
  const id = boardId();
  const objects = boardStarter(kind);
  if (chain.insertContent([{ type: "board", attrs: { id, objects } }, { type: "paragraph" }]).run()) {
    // Set the starter selection only if this Board finishes opening.
    void nextTick(() => openBoard(id, objects[0]?.id));
  }
}

function updateBoard(objects: BoardObject[]) {
  const board = activeBoard.value;
  const current = editor.value;
  if (!board || !current || working.value) return;
  // A node attribute step preserves the Board in prose undo without recording canvas edits there.
  current.view.dispatch(current.state.tr.setNodeAttribute(board.pos, "objects", objects).setMeta("addToHistory", false));
}

async function closeBoard() {
  const id = activeBoardId.value;
  activeBoardId.value = undefined;
  starterObjectId.value = undefined;
  await nextTick();
  if (documentPane.value) documentPane.value.scrollTop = boardScroll;
  const preview = [...(documentPane.value?.querySelectorAll<HTMLElement>("[data-board-preview]") ?? [])]
    .find((element) => element.dataset.boardPreview === id);
  const paneBounds = documentPane.value?.getBoundingClientRect();
  const previewBounds = preview?.getBoundingClientRect();
  if (paneBounds && previewBounds && (previewBounds.top < paneBounds.top || previewBounds.bottom > paneBounds.bottom)) {
    preview?.scrollIntoView({ block: "nearest" });
  }
  preview?.querySelector<HTMLButtonElement>(".board-edit-button")?.focus({ preventScroll: true });
}

// Replace the instance on open so a document can never undo into a different file.
function replaceContent(content: JSONContent) {
  const next = new Editor({
    content,
    extensions: visualExtensions(
      openBoard,
      VueNodeViewRenderer(BoardPreview),
      VueNodeViewRenderer(CodeBlockView),
      () => locked.value,
    ),
    editable: !locked.value,
    enableContentCheck: true,
    editorProps: {
      attributes: { "aria-label": "Visual document content", role: "textbox", "aria-multiline": "true" },
      handleTextInput: (view, from, to, text) => {
        if (text !== "/" || locked.value || view.composing) return false;
        // Chromium can deliver the input range before ProseMirror updates the selection.
        const $from = view.state.doc.resolve(from);
        if ($from.parent.type.spec.code) return false;
        for (let depth = $from.depth; depth > 0; depth -= 1) {
          if ($from.node(depth).type.spec.tableRole === "table") return false;
        }
        const before = $from.parent.textBetween(0, $from.parentOffset);
        if (before && !/\s$/.test(before)) return false;
        const transaction = view.state.tr.insertText("/", from, to);
        view.dispatch(transaction.setSelection(TextSelection.create(transaction.doc, from + 1)));
        commands.start(from);
        return true;
      },
      handleKeyDown: (_view, event) => slashKey(event),
      handleDOMEvents: {
        compositionstart: () => {
          composing.value = true;
          hideCaret();
          return false;
        },
        compositionend: () => {
          composing.value = false;
          refreshCaret();
          return false;
        },
      },
      handlePaste: (_view, event) => {
        const images = clipboardImages(event.clipboardData);
        if (!images.length || locked.value) return false;
        void insertImages(images, "pasteImage");
        return true;
      },
    },
    onUpdate: session.edited,
    onTransaction: ({ editor: current, transaction: update }) => {
      if (current !== editor.value) return;
      transaction.value += 1;
      if (!locked.value && !composing.value) commands.update(update, current.view.hasFocus());
      if (update.docChanged) gutterTarget.value = undefined;
      refreshCaret();
    },
    onFocus: ({ editor: current }) => {
      commands.restoreOnFocus(current.view);
      transaction.value += 1;
      refreshCaret();
    },
    onBlur: () => {
      commands.suspend();
      transaction.value += 1;
      hideCaret();
    },
  });
  commands.dismiss();
  hideCaret();
  composing.value = false;
  blockError.value = "";
  editor.value?.destroy();
  activeBoardId.value = undefined;
  boardHistories.clear();
  editor.value = next;
}

// Import the whole selection before editing so a rejected image never leaves a partial paste.
async function insertImages(files: File[], operation: "pasteImage" | "insertImage") {
  if (!files.length || locked.value || !editor.value) return;
  const target = editor.value;
  imageBusy.value = true;
  try {
    const nodes: JSONContent[] = [];
    for (const file of files) nodes.push(await embeddedImage(file, operation));
    target.chain().focus().insertContent(nodes).run();
  } catch (cause) {
    notify(visualNotice(cause, operation));
  } finally {
    imageBusy.value = false;
  }
}

function pickImages(event: Event) {
  const input = event.currentTarget as HTMLInputElement;
  void insertImages(Array.from(input.files ?? []), "insertImage");
  input.value = "";
}

// Use text labels and native selections so available formatting is discoverable from the keyboard.
function openLink() {
  linkTarget.value = editor.value?.getAttributes("link").href ?? "";
  linkError.value = "";
  linkDialog.value?.showModal();
}

function applyLink() {
  const href = linkTarget.value.trim();
  if (href && !/^(https?:\/\/|mailto:)/i.test(href)) {
    linkError.value = "Enter an HTTPS, HTTP, or mailto link.";
    return;
  }
  const chain = editor.value?.chain().focus().extendMarkRange("link");
  if (href) chain?.setLink({ href }).run();
  else chain?.unsetLink().run();
  linkDialog.value?.close();
}

const tableCommands = [
  { label: "Add row", run: addRowAfter },
  { label: "Add column", run: addColumnAfter },
  { label: "Delete row", run: deleteRow },
  { label: "Delete column", run: deleteColumn },
  { label: "Delete table" },
];
const selectionInTable = computed(() => {
  void transaction.value;
  return editor.value ? isInTable(editor.value.view.state) : false;
});

// Keep writing commands and block insertion on the same transaction as removing the typed query.
const blockCommands: { label: string; icon: string; apply: (chain: ChainedCommands) => void }[] = [
  { label: "Paragraph", icon: "¶", apply: (chain) => chain.setParagraph().run() },
  ...([1, 2, 3] as const).map((level) => ({
    label: `Heading ${level}`, icon: `H${level}`, apply: (chain: ChainedCommands) => chain.setHeading({ level }).run(),
  })),
  { label: "Bullet list", icon: "•", apply: (chain) => chain.toggleBulletList().run() },
  { label: "Numbered list", icon: "1.", apply: (chain) => chain.toggleOrderedList().run() },
  { label: "Checklist", icon: "✓", apply: (chain) => chain.toggleTaskList().run() },
  { label: "Quote", icon: "❝", apply: (chain) => chain.toggleBlockquote().run() },
  { label: "Code block", icon: "</>", apply: (chain) => chain.setCodeBlock().run() },
  { label: "Divider", icon: "―", apply: (chain) => chain.setHorizontalRule().run() },
  { label: "Image", icon: "▧", apply: (chain) => {
    if (chain.run()) imagePicker.value?.click();
  } },
  { label: "Table", icon: "▦", apply: (chain) => chain.insertContent(starterTable()).run() },
  { label: "Board", icon: "▣", apply: (chain) => insertBoard("board", chain) },
  { label: "Mind map", icon: "⑂", apply: (chain) => insertBoard("mindMap", chain) },
  { label: "Flowchart", icon: "◇", apply: (chain) => insertBoard("flowchart", chain) },
];
const commands = useSlashTrigger(() => selectionInTable.value ? [] : blockCommands);
const { slash, choices, activeOption } = commands;
const popup = ref<HTMLElement>();
const position = ref<{ left: number; top: number; maxHeight?: number }>();
const gutterTarget = shallowRef<Block>();
const gutterSearch = ref<HTMLInputElement>();
const gutterQuery = ref("");
const menuChoices = computed(() => gutterTarget.value
  ? blockCommands.filter(({ label }) => label.toLowerCase().includes(gutterQuery.value.trim().toLowerCase()))
  : choices.value);
const contextPosition = ref<{ left: number; top: number }>();
const contextMenu = ref<HTMLElement>();
const tableMenuOpen = ref(false);
let returningFromTableAction = false;
const textSelected = computed(() => {
  void transaction.value;
  const selection = editor.value?.state.selection;
  return selection instanceof TextSelection && !selection.empty;
});

function runBlock(item: (typeof blockCommands)[number]) {
  const current = editor.value;
  const range = slash.value;
  const target = gutterTarget.value;
  if (!current || (!range && !target) || locked.value) return;
  commands.dismiss();
  gutterTarget.value = undefined;
  const chain = current.chain();
  if (range) chain.deleteRange(range);
  if (target) {
    // Reuse a blank paragraph or insert below without transforming the source block.
    current.view.focus();
    const { doc } = current.view.state;
    if (doc.nodeAt(target.pos) !== target.node) return;
    if (target.node.type.name === "paragraph" && !target.node.content.size) {
      chain.setTextSelection(target.pos + 1);
    } else {
      const paragraph = current.schema.nodes.paragraph;
      let boundary = doc.resolve(target.pos + target.node.nodeSize);
      while (boundary.depth && !boundary.parent.canReplaceWith(boundary.index(), boundary.index(), paragraph)) {
        boundary = doc.resolve(boundary.after());
      }
      chain.insertContentAt(boundary.pos, { type: "paragraph" }, { updateSelection: false })
        .setTextSelection(boundary.pos + 1);
    }
  }
  item.apply(chain);
}

function slashKey(event: KeyboardEvent) {
  if ((!slash.value && !gutterTarget.value) || event.isComposing || editor.value?.view.composing) return false;
  const count = menuChoices.value.length;
  // Keep the slash in the document and let the editor create the next line.
  if (event.key === "Enter" && slash.value?.query === "") {
    commands.dismiss();
    return false;
  }
  if (event.key === "Escape") {
    commands.dismiss();
    if (gutterTarget.value) {
      gutterTarget.value = undefined;
      editor.value?.view.focus();
    }
  } else if (count && event.key === "Enter") runBlock(menuChoices.value[activeOption.value]);
  else if (count && ["ArrowDown", "ArrowUp"].includes(event.key)) {
    activeOption.value = (activeOption.value + (event.key === "ArrowDown" ? 1 : count - 1)) % count;
    void nextTick(() => popup.value?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" }));
  } else return false;
  event.preventDefault();
  return true;
}

// Anchor insertion to the caret and flip the results if the pane has more room above it.
function positionCommands() {
  const current = editor.value;
  const bounds = documentPane.value?.getBoundingClientRect();
  position.value = undefined;
  contextPosition.value = undefined;
  if (!props.active || activeBoardId.value || locked.value || !current || !bounds) return;
  if (gutterTarget.value) {
    const element = current.view.nodeDOM(gutterTarget.value.pos);
    if (element instanceof HTMLElement) {
      const { top, bottom, left } = element.getBoundingClientRect();
      positionInsertionMenu(bounds, { top, bottom: Math.min(bottom, top + 28), left });
    }
    return;
  }
  const inContext = tableMenuOpen.value || contextMenu.value?.contains(document.activeElement);
  if (!current.view.hasFocus() && !inContext) return;
  const { empty, from } = current.view.state.selection;
  if (!slash.value && (selectionInTable.value || textSelected.value)) {
    const anchor = current.view.coordsAtPos(from);
    if (anchor.bottom >= bounds.top && anchor.top <= bounds.bottom) {
      const width = contextMenu.value?.offsetWidth || (selectionInTable.value ? 144 : 184);
      contextPosition.value = {
        left: Math.max(bounds.left + 6, Math.min(anchor.left, bounds.right - width - 6)),
        top: anchor.top - bounds.top > 50 ? anchor.top - 46 : anchor.bottom + 6,
      };
    }
  }
  if (!empty || !slash.value) return;
  positionInsertionMenu(bounds, current.view.coordsAtPos(slash.value.from));
}

// Both entry points share the same popup geometry and viewport limits.
function positionInsertionMenu(bounds: DOMRect, caret: { top: number; bottom: number; left: number }) {
  if (caret.bottom < bounds.top || caret.top > bounds.bottom) return;
  const below = bounds.bottom - caret.bottom - 8;
  const above = caret.top - bounds.top - 8;
  const maxHeight = Math.max(0, Math.min(320, below < 210 && above > below ? above : below));
  position.value = {
    left: Math.max(bounds.left + 6, Math.min(caret.left, bounds.right - Math.min(254, bounds.width - 12))),
    top: below < 210 && above > below
      ? caret.top - 4 - Math.min(maxHeight, popup.value?.scrollHeight ?? maxHeight)
      : caret.bottom + 4,
    maxHeight,
  };
}

function openBlockMenu(block: Block) {
  const current = editor.value;
  if (!current?.isEditable || locked.value) return;
  commands.dismiss();
  gutterQuery.value = "";
  activeOption.value = 0;
  gutterTarget.value = block;
  positionCommands();
  void nextTick(() => gutterSearch.value?.focus());
}

// Recompute after Vue updates the selection toolbar's measured width.
watch([transaction, slash, gutterTarget, gutterQuery, locked, tableMenuOpen, activeBoardId, () => props.active], () => {
  positionCommands();
  if (slash.value || gutterTarget.value || contextPosition.value) void nextTick(positionCommands);
}, { flush: "post" });
watch([slash, activeOption, editor], () => {
  const dom = editor.value?.view.dom;
  if (slash.value && choices.value.length) {
    dom?.setAttribute("aria-controls", "visual-block-results");
    dom?.setAttribute("aria-activedescendant", `visual-block-option-${activeOption.value}`);
  } else {
    dom?.removeAttribute("aria-controls");
    dom?.removeAttribute("aria-activedescendant");
  }
});

// Share whole-table deletion with the block handle so a last table leaves a writable paragraph.
function editTable(command?: typeof addRowAfter) {
  const current = editor.value;
  if (!current || locked.value || !isInTable(current.view.state)) return;
  returningFromTableAction = true;
  tableMenuOpen.value = false;
  if (command) {
    command(current.view.state, current.view.dispatch);
  } else {
    const block = activeBlock(current.view.state.selection.$anchor);
    if (block?.node.type.spec.tableRole === "table") {
      blockError.value = editBlock(current, block, "delete", validateVisualBlocks) ?? "";
    }
  }
  void nextTick(() => {
    if (props.active && editor.value === current && !locked.value) current.view.focus();
  });
}

// Reka should return focus to its trigger on dismissal, and leave command-driven focus alone.
function tableMenuChanged(open: boolean) {
  tableMenuOpen.value = open;
  if (open) returningFromTableAction = false;
}

function restoreTableMenuFocus(event: Event) {
  if (returningFromTableAction) event.preventDefault();
}

// Keep picker scope Visual here. Editor home can dispatch either local file format.
async function openFile() {
  if (locked.value || !native) return;
  picking.value = true;
  try {
    const path = await visualEditor.pick(true);
    if (path) await session.open(path);
  } catch (cause) {
    notify(visualNotice(cause, "open"));
  } finally {
    picking.value = false;
  }
}

function shortcut(event: KeyboardEvent) {
  if (!props.active || !(event.ctrlKey || event.metaKey) || event.altKey || event.isComposing) return;
  const key = event.key.toLowerCase();
  if (!["s", "o", "n"].includes(key)) return;
  event.preventDefault();
  if (locked.value || linkDialog.value?.open) return;
  if (key === "s" && native) {
    canvasComponent.value?.finishEditing();
    void session.save(event.shiftKey);
  }
  else if (activeBoardId.value) return;
  else if (key === "o") void openFile();
  else if (key === "n") void session.open();
}

// Keep startup recovery ahead of the first open request and retain history across tool navigation.
let startup = Promise.resolve<unknown>(undefined);
let paneResize: ResizeObserver | undefined;
onMounted(() => {
  replaceContent(emptyVisualContent());
  startup = Promise.resolve(session.initialize());
  window.addEventListener("keydown", shortcut);
  // Follow the pane when the sidebar changes width without a window resize.
  if (documentPane.value) {
    paneResize = new ResizeObserver(positionCommands);
    paneResize.observe(documentPane.value);
  }
});
watch(locked, (value) => editor.value?.setEditable(!value, false));
watch([locked, activeBoardId, () => props.active], () => {
  if (locked.value || activeBoardId.value || !props.active) {
    hideCaret();
    gutterTarget.value = undefined;
  } else refreshCaret();
  blockError.value = "";
});
watch(() => props.active, (active) => {
  if (!active) {
    commands.dismiss();
    session.flush();
  }
});
onScopeDispose(() => {
  window.removeEventListener("keydown", shortcut);
  paneResize?.disconnect();
  editor.value?.destroy();
});

async function enter(path?: string, onOpened?: (path: string) => void) {
  await startup;
  const opened = await session.open(path, onOpened);
  if (opened && !pendingDraft.value) await nextTick(() => editor.value?.commands.focus());
  return opened;
}

defineExpose({
  enter,
  resumeDetails: computed(() => ({ name: name.value, modifiedAt: session.modifiedAt.value })),
  navigationBlocked: working,
  requestClose: () => {
    if (imageBusy.value || picking.value || printing.value || canvasComponent.value?.exporting) return Promise.resolve(false);
    canvasComponent.value?.finishEditing();
    return session.requestClose();
  },
  finishClose: session.finishClose,
});
</script>

<template>
  <main class="visual-document">
    <!-- Keep file commands separated from formatting so they remain visible at narrow widths. -->
    <header v-show="!activeBoard" class="visual-file-toolbar">
      <div class="visual-file-name">
        <strong :title="name">{{ name }}</strong>
        <small role="status">{{ working ? "Working…" : dirty ? "Unsaved changes" : "Visual document" }}</small>
      </div>
      <div class="visual-actions" role="group" aria-label="File actions">
        <button type="button" :disabled="locked" @click="session.open()">New</button>
        <button type="button" :disabled="locked || !native" @click="openFile">Open</button>
        <button type="button" class="primary-button" :disabled="locked || !native" @click="session.save()">Save</button>
        <button type="button" :disabled="locked || !native" @click="session.save(true)">Save As</button>
        <button type="button" :disabled="locked" @click="exportPdf">Print / PDF</button>
      </div>
    </header>
    <div v-if="pendingDraft || externalChange || recoveryError" class="visual-notices">
      <div v-if="pendingDraft" class="visual-actions">
        <p>Restore unsaved Visual document?</p>
        <button type="button" :disabled="working" @click="session.resolveDraft(false)">Discard draft</button>
        <button type="button" class="primary-button" :disabled="working" @click="session.resolveDraft(true)">Restore</button>
      </div>
      <div v-if="externalChange" class="visual-actions">
        <p>The original file changed. Save a copy to keep your edits.</p>
        <button type="button" :disabled="locked" @click="session.save(true)">Save As</button>
      </div>
      <p v-if="recoveryError" class="text-status-warning-text" role="status">{{ recoveryError }}</p>
    </div>

    <!-- Keep controls at the insertion point or selected text and out of the written document. -->
    <div
      v-show="!activeBoard"
      ref="writingPane"
      :inert="locked"
      class="visual-document-pane"
      :class="{ 'has-animated-caret': caret }"
      @focusin="refreshCaret"
    >
      <AppScrollArea
        ref="documentScroll"
        class="visual-document-scroll"
        orientation="both"
        fill
        @scroll="positionCommands"
      >
        <EditorContent v-if="editor" :editor="editor" class="visual-document-body editor-writing-surface" />
      </AppScrollArea>
      <EditorCaret :caret="caret" :trail="trail" />
      <VisualBlockControls
        v-if="active && !activeBoard && editor && writingPane && documentPane"
        :key="editor.instanceId"
        :editor="editor"
        :surface="writingPane"
        :scroll-pane="documentPane"
        :locked="locked"
        :validate="validateVisualBlocks"
        :copy-block="copyVisualBlock"
        @error="blockError = $event"
      >
        <template #before-handle="{ block }">
          <button
            type="button"
            class="visual-block-plus editor-gutter-button"
            aria-label="Insert block"
            title="Insert block (/)"
            @pointerdown.prevent
            @click="openBlockMenu(block)"
          >+</button>
        </template>
      </VisualBlockControls>
      <p v-if="blockError" class="visual-block-error" role="status">{{ blockError }}</p>
      <div
        v-if="position && (slash || gutterTarget)"
        ref="popup"
        class="visual-block-menu"
        :style="{ top: position.top + 'px', left: position.left + 'px', maxHeight: position.maxHeight + 'px' }"
      >
        <input
          v-if="gutterTarget"
          ref="gutterSearch"
          v-model="gutterQuery"
          class="visual-block-search"
          placeholder="Find a block"
          aria-label="Find a block"
          role="combobox"
          aria-expanded="true"
          aria-autocomplete="list"
          aria-controls="visual-block-results"
          :aria-activedescendant="menuChoices.length ? 'visual-block-option-' + activeOption : undefined"
          @input="activeOption = 0"
          @keydown="slashKey"
          @blur="gutterTarget = undefined"
        />
        <div v-else class="visual-block-menu-title">Insert block</div>
        <p v-if="!menuChoices.length" role="status">No matching blocks</p>
        <div id="visual-block-results" role="listbox" aria-label="Insert block" @mousedown.prevent>
          <div
            v-for="(item, index) in menuChoices"
            :id="'visual-block-option-' + index"
            :key="item.label"
            class="visual-block-option"
            role="option"
            :aria-selected="index === activeOption"
            @pointermove="activeOption = index"
            @click="runBlock(item)"
          >
            <span aria-hidden="true">{{ item.icon }}</span>{{ item.label }}
          </div>
        </div>
      </div>
      <div
        v-if="editor && contextPosition"
        ref="contextMenu"
        class="visual-context-toolbar"
        :style="{ top: contextPosition.top + 'px', left: contextPosition.left + 'px' }"
        role="group"
        aria-label="Selection actions"
      >
          <template v-if="textSelected">
            <button type="button" aria-label="Bold" :aria-pressed="editor.isActive('bold')" @mousedown.prevent @click="editor.chain().focus().toggleBold().run()"><strong>B</strong></button>
            <button type="button" aria-label="Italic" :aria-pressed="editor.isActive('italic')" @mousedown.prevent @click="editor.chain().focus().toggleItalic().run()"><em>I</em></button>
            <button type="button" aria-label="Inline code" :aria-pressed="editor.isActive('code')" @mousedown.prevent @click="editor.chain().focus().toggleCode().run()">&lt;/&gt;</button>
            <button type="button" @mousedown.prevent @click="openLink">Link</button>
          </template>
          <DropdownMenuRoot
            v-if="selectionInTable"
            :open="tableMenuOpen"
            :modal="false"
            @update:open="tableMenuChanged"
          >
            <DropdownMenuTrigger @mousedown.prevent>Table actions</DropdownMenuTrigger>
            <DropdownMenuPortal>
              <DropdownMenuContent class="editor-menu" @close-auto-focus="restoreTableMenuFocus">
                <DropdownMenuItem
                  v-for="command in tableCommands"
                  :key="command.label"
                  class="editor-menu-item"
                  :disabled="command.run ? !command.run(editor.view.state) : false"
                  @select="editTable(command.run)"
                >
                  {{ command.label }}
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenuPortal>
          </DropdownMenuRoot>
      </div>
      <input ref="imagePicker" type="file" hidden multiple accept="image/png,image/jpeg,image/gif,image/webp" @change="pickImages" />
    </div>
    <BoardCanvas
      v-if="activeBoard && activeHistory"
      :key="activeBoardId"
      ref="canvasComponent"
      :objects="activeBoard.objects"
      :history="activeHistory"
      :starter-object-id="starterObjectId"
      :document-name="name"
      :active="active"
      :inert="locked"
      @change="updateBoard"
      @close="closeBoard"
    />

    <dialog ref="linkDialog" aria-labelledby="visual-link-title">
      <form class="dialog-content" @submit.prevent="applyLink">
        <h2 id="visual-link-title">Edit link</h2>
        <label for="visual-link-target">URL</label>
        <input id="visual-link-target" v-model="linkTarget" :aria-invalid="Boolean(linkError)" aria-describedby="visual-link-error" />
        <p v-if="linkError" id="visual-link-error" role="alert">{{ linkError }}</p>
        <div class="dialog-actions">
          <button type="button" @click="linkDialog?.close()">Cancel</button>
          <button type="submit" class="primary-button">Apply</button>
        </div>
      </form>
    </dialog>
  </main>
</template>

<style scoped src="../../styles/editor/visual-document.css"></style>
