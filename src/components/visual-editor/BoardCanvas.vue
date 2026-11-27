<!-- Provides focused Board editing with a fixed tool rail and contextual selection controls. -->
<script setup lang="ts">
import { computed, nextTick, onMounted, onScopeDispose, ref, watch } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { DropdownMenuContent, DropdownMenuItem, DropdownMenuPortal, DropdownMenuRoot, DropdownMenuTrigger } from "reka-ui";

import WorkspaceIcon from "../ui/WorkspaceIcon.vue";
import { visualEditor } from "../../api/visual-editor";
import { notify } from "../../composables/use-notifications";
import { visualNotice } from "../../const/visual-editor/errors";
import BoardScene from "./BoardScene.vue";
import { useBoardCanvas, type BoardHistory } from "../../composables/visual-editor/use-board-canvas";
import { FILLS, boardBounds, boardDescendants, boardViewBox, type BoardObject, type BoardShape, type Point } from "../../utils/visual-editor/board";
import { boardPngSizes, renderBoardPng, type BoardPngSize } from "../../utils/visual-editor/board-png";
import "../../styles/editor/board.css";

const props = defineProps<{ objects: BoardObject[]; history: BoardHistory; documentName: string; active: boolean; starterObjectId?: string }>();
const emit = defineEmits<{ change: [objects: BoardObject[]]; close: [] }>();
const canvas = useBoardCanvas(() => props.objects, props.history, (objects) => emit("change", objects));
const { svg, viewport, scene, selected, selectedObject, mode, connection, space, guides, dragging, canUndo, canRedo } = canvas;
const title = ref<HTMLButtonElement>();
const input = ref<HTMLTextAreaElement>();
const editing = ref<string>();
const draft = ref("");
const placement = ref<BoardShape>();
const connectorDrag = ref<{ id: number; from: string; origin: Point; end?: Point }>();
const dimensions = ref({ width: 640, height: 420 });
const pngSource = ref<SVGSVGElement>();
const exporting = ref(false);
const exportBounds = computed(() => boardBounds(scene.value));
const pngSizes = computed(() => boardPngSizes(exportBounds.value));
const native = isTauri();
let focusAfterObjectMenu = false;
const hasChildren = computed(() => props.objects.some((object) => object.kind === "topic" && object.parentId === selectedObject.value?.id));
const parents = computed(() => {
  const object = selectedObject.value;
  if (object?.kind !== "topic") return [];
  const excluded = boardDescendants(props.objects, [object.id]);
  return scene.value.nodes.filter((node) => node.kind === "topic" && !excluded.has(node.id) && node.id !== object.parentId);
});
const shapeChoices = [
  { kind: "start", title: "Start / end" },
  { kind: "process", title: "Process" },
  { kind: "decision", title: "Decision" },
] as const;

// Convert the same scene coordinates to the canvas overlay for editing and object handles.
function screenPoint(point: Point) {
  const { width, height } = dimensions.value;
  const frame = viewport.value;
  const scale = Math.min(width / frame.width, height / frame.height);
  return {
    scale,
    x: (width - frame.width * scale) / 2 + (point.x - frame.x) * scale,
    y: (height - frame.height * scale) / 2 + (point.y - frame.y) * scale,
  };
}

const selectedNode = computed(() => scene.value.nodes.find((entry) => entry.id === selectedObject.value?.id));
const labelStyle = computed(() => {
  const node = scene.value.nodes.find((entry) => entry.id === editing.value);
  const point = node ?? scene.value.links.find((entry) => entry.id === editing.value && !entry.branch)?.center;
  if (!point) return undefined;
  const { x, y, scale } = screenPoint(point);
  const width = node ? node.width * (node.kind === "decision" ? 0.58 : 0.83) : 160;
  return { left: x + "px", top: y + "px", width: (node ? Math.max(42, width * scale) : width) + "px",
    fontSize: Math.max(12, 14 * scale) + "px", maxHeight: Math.max(28, (node?.height ?? 48) * scale) + "px" };
});

// Position formatting close to the selected object and keep it within the stage.
const selectionStyle = computed(() => {
  const id = selectedObject.value?.id;
  const node = scene.value.nodes.find((entry) => entry.id === id);
  const link = scene.value.links.find((entry) => entry.id === id && !entry.branch);
  const point = node ?? link?.center;
  if (!point) return undefined;
  const { width, height } = dimensions.value;
  const { x, y } = screenPoint({ x: point.x, y: point.y - (node?.height ?? 0) / 2 });
  const panelWidth = selectedObject.value?.kind === "topic" ? 194 : 132;
  return {
    left: Math.min(Math.max(width > 420 ? 66 : 10, x - panelWidth / 2), Math.max(10, width - panelWidth - 10)) + "px",
    top: Math.min(Math.max(width > 420 ? 10 : 58, y - 48), Math.max(10, height - 52)) + "px",
  };
});
const scaleText = computed(() => Math.round(Math.min(dimensions.value.width / viewport.value.width,
  dimensions.value.height / viewport.value.height) * 100) + "%");

// Keep text editing a single history entry and restore access to keyboard canvas commands.
function editLabel(id = selectedObject.value?.id) {
  const entry = props.objects.find((object) => object.id === id);
  if (!entry) return;
  editing.value = entry.id;
  draft.value = entry.text;
  void nextTick(() => {
    input.value?.focus();
    input.value?.select();
  });
}

function endLabel(save: boolean, focus = true) {
  const id = editing.value;
  editing.value = undefined;
  if (id && save) canvas.changeText(id, draft.value.trim());
  if (focus) void nextTick(() => svg.value?.focus());
}

function labelKey(event: KeyboardEvent) {
  if (event.isComposing) return;
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    endLabel(false);
  } else if (event.key === "Enter" && !event.shiftKey) {
    event.preventDefault();
    event.stopPropagation();
    endLabel(true);
  }
}

function closeBoard() {
  canvas.cancelGesture();
  if (editing.value) endLabel(true, false);
  emit("close");
}

// Render the full Board in a separate SVG so viewport and selection never enter the PNG.
async function exportPng(size: BoardPngSize) {
  if (exporting.value || !scene.value.nodes.length) return;
  if (editing.value) endLabel(true, false);
  exporting.value = true;
  try {
    await nextTick();
    if (!pngSource.value) throw new Error("Board artwork is unavailable.");
    const bytes = await renderBoardPng(pngSource.value, exportBounds.value, size);
    if (await visualEditor.exportBoardPng(await bytes.arrayBuffer())) {
      notify({ severity: "success", title: "Board PNG exported" });
    }
  } catch (cause) {
    notify(visualNotice(cause, "exportBoard"));
  } finally {
    exporting.value = false;
    void nextTick(() => svg.value?.focus());
  }
}

function topic(sibling = false) {
  const current = selectedObject.value;
  if (current?.kind !== "topic") return;
  const parent = sibling ? current.parentId ?? current.id : current.id;
  const id = canvas.add("topic", parent);
  if (id) void nextTick(() => editLabel(id));
}

// Tools arm a placement and let the pointer choose the location on the canvas.
function armPlacement(kind: BoardShape) {
  placement.value = kind;
  canvas.pickMode("select");
  void nextTick(() => svg.value?.focus());
}

function stagePointerDown(event: PointerEvent) {
  const kind = placement.value;
  if (!kind || event.button !== 0 || space.value) {
    canvas.pointerDown(event);
    return;
  }
  event.preventDefault();
  place(kind, canvas.world({ x: event.clientX, y: event.clientY }));
}

function place(kind: BoardShape, point?: Point) {
  placement.value = undefined;
  const id = canvas.add(kind, undefined, point);
  if (id) void nextTick(() => editLabel(id));
}

// One quick-add handle can branch a topic or append a connected flowchart step.
const quickAdd = computed(() => {
  const node = selectedNode.value;
  if (!node || selected.value.length !== 1 || ["note", "text"].includes(node.kind)) return undefined;
  return screenPoint({ x: node.x + node.width / 2, y: node.y });
});

function addConnected() {
  const node = selectedNode.value;
  if (!node) return;
  if (node.kind === "topic") {
    topic();
    return;
  }
  const id = canvas.add(node.kind, undefined, { x: node.x + node.width + 82, y: node.y }, node.id);
  if (id) void nextTick(() => {
    canvas.select(id);
    void nextTick(() => editLabel(id));
  });
}

// Clicking the handle adds a step. Dragging it connects to a shape already on the Board.
function startConnector(event: PointerEvent) {
  const node = selectedNode.value;
  if (!node || event.button !== 0 || node.kind === "topic") return;
  (event.currentTarget as HTMLButtonElement).setPointerCapture(event.pointerId);
  connectorDrag.value = { id: event.pointerId, from: node.id, origin: { x: node.x + node.width / 2, y: node.y } };
}

function dragConnector(event: PointerEvent) {
  const drag = connectorDrag.value;
  if (!drag || drag.id !== event.pointerId) return;
  const end = canvas.world({ x: event.clientX, y: event.clientY });
  if (drag.end || Math.hypot(end.x - drag.origin.x, end.y - drag.origin.y) * screenPoint(end).scale > 24) {
    drag.end = end;
  }
}

function finishConnector(event: PointerEvent) {
  const drag = connectorDrag.value;
  if (!drag || drag.id !== event.pointerId) return;
  connectorDrag.value = undefined;
  if (!drag.end) {
    addConnected();
    return;
  }
  const target = canvas.targetObject(document.elementFromPoint(event.clientX, event.clientY));
  if (target && scene.value.nodes.some((node) => node.id === target)) {
    canvas.connect(drag.from, target);
    void nextTick(() => svg.value?.focus());
  }
}

// Let the selected object receive keyboard canvas commands after the menu closes.
function chooseObject(id: string) {
  focusAfterObjectMenu = true;
  canvas.select(id);
}

function finishObjectMenu(event: Event) {
  if (!focusAfterObjectMenu) return;
  focusAfterObjectMenu = false;
  event.preventDefault();
  svg.value?.focus();
}

function keepLabelFocus(event: Event) {
  if (editing.value || placement.value) event.preventDefault();
}

function doubleClick(event: MouseEvent) {
  if (mode.value === "select" && !placement.value) {
    const id = canvas.targetObject(event.target);
    if (id) {
      canvas.select(id);
      editLabel(id);
    }
  }
}

function scrollBoard(event: WheelEvent) {
  event.preventDefault();
  if (event.ctrlKey || event.metaKey) {
    canvas.zoom(event.deltaY < 0 ? 0.86 : 1.16, canvas.world({ x: event.clientX, y: event.clientY }));
  } else {
    const frame = viewport.value;
    const ratio = frame.width / dimensions.value.width;
    viewport.value = { ...frame, x: frame.x + event.deltaX * ratio, y: frame.y + event.deltaY * ratio };
  }
}

// Keyboard actions operate on the selected object without taking over label input or menus.
function keyboard(event: KeyboardEvent) {
  if (editing.value || event.isComposing || event.defaultPrevented || !props.active) return;
  if (event.key === "Escape") {
    if (connectorDrag.value) connectorDrag.value = undefined;
    else if (!canvas.cancelGesture()) {
      if (placement.value) placement.value = undefined;
      else if (mode.value !== "select") canvas.pickMode("select");
      else if (selected.value.length) selected.value = [];
      else closeBoard();
    }
  } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "z") {
    canvas.undo(event.shiftKey);
  } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "y") {
    canvas.undo(true);
  } else if (event.target !== svg.value) {
    return;
  } else if (event.code === "Space") {
    space.value = true;
  } else if (event.key === "Enter" && placement.value) {
    place(placement.value);
  } else if (event.key === "Delete" || event.key === "Backspace") {
    canvas.remove();
  } else if (event.key === "Tab" && selectedObject.value?.kind === "topic") {
    if (event.shiftKey) {
      const id = canvas.addParent(selectedObject.value.id);
      if (id) void nextTick(() => editLabel(id));
    } else topic();
  } else if (event.key === "Enter" && selectedObject.value?.kind === "topic") {
    topic(!event.altKey);
  } else if (event.key === "F2" || event.key === "Enter") {
    editLabel();
  } else if (event.key.toLowerCase() === "t" && !event.ctrlKey && !event.metaKey && !event.altKey) {
    armPlacement("text");
  } else if (event.key.startsWith("Arrow")) {
    const unit = event.shiftKey ? 20 : 5;
    canvas.nudge(event.key === "ArrowLeft" ? -unit : event.key === "ArrowRight" ? unit : 0,
      event.key === "ArrowUp" ? -unit : event.key === "ArrowDown" ? unit : 0);
  } else {
    return;
  }
  event.preventDefault();
}

// Resize tracking keeps placement consistent with a collapsed or expanded workspace sidebar.
let resize: ResizeObserver | undefined;
onMounted(() => {
  if (svg.value) {
    const sync = () => {
      if (!svg.value?.clientWidth || !svg.value.clientHeight) return;
      dimensions.value = { width: svg.value.clientWidth, height: svg.value.clientHeight };
    };
    sync();
    canvas.fit();
    resize = new ResizeObserver(sync);
    resize.observe(svg.value);
  }
  if (props.starterObjectId) {
    canvas.select(props.starterObjectId);
    void nextTick(() => editLabel(props.starterObjectId));
  } else title.value?.focus();
});
watch(() => props.active, (active) => {
  if (!active) {
    space.value = false;
    canvas.cancelGesture();
    if (editing.value) endLabel(true, false);
  }
});
onScopeDispose(() => resize?.disconnect());
defineExpose({ exporting, finishEditing: () => {
  canvas.cancelGesture();
  if (editing.value) endLabel(true, false);
} });
</script>

<template>
  <section class="board-workspace" aria-label="Board canvas" @keydown="keyboard">
    <header class="board-heading">
      <button ref="title" type="button" class="board-back" @click="closeBoard">
        <WorkspaceIcon name="arrow" />Back to document
      </button>
      <span class="board-document-name" :title="documentName">{{ documentName }}</span>
      <div class="board-history" role="group" aria-label="Board history">
        <button type="button" :disabled="!canUndo" @click="canvas.undo()">Undo</button>
        <button type="button" :disabled="!canRedo" @click="canvas.undo(true)">Redo</button>
      </div>
      <DropdownMenuRoot>
        <DropdownMenuTrigger :disabled="!native || exporting || !scene.nodes.length">Export PNG</DropdownMenuTrigger>
        <DropdownMenuPortal>
          <DropdownMenuContent class="editor-menu" align="end" :side-offset="5">
            <DropdownMenuItem v-for="size in pngSizes" :key="size.label" class="editor-menu-item" @select="exportPng(size)">
              {{ size.label }} · {{ size.width }} × {{ size.height }}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenuPortal>
      </DropdownMenuRoot>
    </header>

    <div class="board-stage">
      <!-- The compact rail stays within reach while the viewport moves underneath it. -->
      <div class="board-tools" role="group" aria-label="Board tools">
      <button type="button" title="Select" :aria-pressed="mode === 'select' && !placement" @click="placement = undefined; canvas.pickMode('select')"><WorkspaceIcon name="pointer" /><span class="sr-only">Select</span></button>
      <button type="button" title="Pan" :aria-pressed="mode === 'pan'" @click="placement = undefined; canvas.pickMode('pan')"><WorkspaceIcon name="pan" /><span class="sr-only">Pan</span></button>
      <button type="button" title="Sticky note" :aria-pressed="placement === 'note'" @click="armPlacement('note')"><WorkspaceIcon name="note" /><span class="sr-only">Sticky note</span></button>
      <button type="button" title="Text (T)" :aria-pressed="placement === 'text'" @click="armPlacement('text')"><WorkspaceIcon name="text" /><span class="sr-only">Text</span></button>
      <button type="button" title="Mind map" :aria-pressed="placement === 'topic'" @click="armPlacement('topic')"><WorkspaceIcon name="mind-map" /><span class="sr-only">Mind map</span></button>
      <DropdownMenuRoot>
        <DropdownMenuTrigger title="Flowchart shapes"><WorkspaceIcon name="flowchart" /><span class="sr-only">Flowchart shapes</span></DropdownMenuTrigger>
        <DropdownMenuPortal>
          <DropdownMenuContent class="editor-menu" align="start" :side-offset="5" @close-auto-focus="keepLabelFocus">
            <DropdownMenuItem v-for="shape in shapeChoices" :key="shape.kind" class="editor-menu-item" @select="armPlacement(shape.kind)">
              {{ shape.title }}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenuPortal>
      </DropdownMenuRoot>
      <button type="button" title="Connect" :aria-pressed="mode === 'connect'" @click="placement = undefined; canvas.pickMode(mode === 'connect' ? 'select' : 'connect')"><WorkspaceIcon name="connector" /><span class="sr-only">Connect</span></button>
      <DropdownMenuRoot>
        <DropdownMenuTrigger title="Objects" :disabled="!scene.nodes.length && !scene.links.length"><WorkspaceIcon name="list" /><span class="sr-only">Objects</span></DropdownMenuTrigger>
        <DropdownMenuPortal>
          <DropdownMenuContent class="editor-menu board-object-menu" align="end" :side-offset="5" @close-auto-focus="finishObjectMenu">
            <DropdownMenuItem v-for="node in scene.nodes" :key="node.id" class="editor-menu-item" @select="chooseObject(node.id)">
              {{ node.text || node.kind }}
            </DropdownMenuItem>
            <DropdownMenuItem v-for="link in scene.links.filter((entry) => !entry.branch && mode !== 'connect')" :key="link.id" class="editor-menu-item" @select="chooseObject(link.id)">
              {{ link.label || "Connector" }}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenuPortal>
      </DropdownMenuRoot>
      </div>
      <svg
        ref="svg"
        class="board-surface"
        :class="{ 'board-panning': mode === 'pan' || space, 'board-connecting': mode === 'connect' || placement }"
        :viewBox="boardViewBox(viewport)"
        tabindex="0"
        aria-label="Board. Use the Objects menu to select with the keyboard. Press F2 to edit, or Tab to add a child to a selected topic. Escape clears the selection."
        @pointerdown="stagePointerDown"
        @pointermove="canvas.movePointer"
        @pointerup="canvas.finishPointer"
        @pointercancel="(event) => canvas.finishPointer(event, true)"
        @lostpointercapture="(event) => canvas.finishPointer(event, true)"
        @dblclick="doubleClick"
        @wheel="scrollBoard"
        @keyup.space="space = false"
        @blur="space = false"
      >
        <BoardScene :scene="scene" :selection="selected" :editing="editing" />
        <line
          v-if="connectorDrag?.end"
          :x1="connectorDrag.origin.x"
          :y1="connectorDrag.origin.y"
          :x2="connectorDrag.end.x"
          :y2="connectorDrag.end.y"
          class="board-connector-draft"
        />
        <line v-if="guides.x !== undefined" :x1="guides.x" :x2="guides.x" :y1="viewport.y" :y2="viewport.y + viewport.height" class="board-alignment" />
        <line v-if="guides.y !== undefined" :x1="viewport.x" :x2="viewport.x + viewport.width" :y1="guides.y" :y2="guides.y" class="board-alignment" />
      </svg>

      <p v-if="placement || !scene.nodes.length || mode === 'connect'" class="board-stage-hint" role="status">
        {{ placement ? "Click to place, or press Enter to place near the center." : mode === "connect" ? (connection ? "Select the destination shape." : "Select the starting shape.") : "Choose a tool to add something to the Board." }}
      </p>

      <!-- Replace the artwork label in place while editing, including connector labels. -->
      <textarea
        v-if="editing && labelStyle"
        ref="input"
        v-model="draft"
        class="board-inline-label"
        :class="{ 'board-inline-connector': selectedObject?.kind === 'link' }"
        :style="labelStyle"
        aria-label="Edit object text"
        rows="1"
        maxlength="280"
        @keydown="labelKey"
        @blur="endLabel(true, false)"
      />
      <button
        v-if="quickAdd && !editing && !placement && !dragging && mode === 'select'"
        type="button"
        class="board-quick-add"
        :style="{ left: quickAdd.x + 'px', top: quickAdd.y + 'px' }"
        :title="selectedNode?.kind === 'topic' ? 'Add child topic' : 'Click to add a shape, drag to connect'"
        :aria-label="selectedNode?.kind === 'topic' ? 'Add child topic' : 'Add connected shape'"
        @pointerdown="startConnector"
        @pointermove="dragConnector"
        @pointerup="finishConnector"
        @pointercancel="connectorDrag = undefined"
        @lostpointercapture="connectorDrag = undefined"
        @click="(event) => { if (selectedNode?.kind === 'topic' || event.detail === 0) addConnected(); }"
      >+</button>
      <div
        v-if="!editing && selectedObject && selectionStyle && !placement && !dragging && mode === 'select'"
        class="board-selection-tools"
        :style="selectionStyle"
        role="group"
        aria-label="Selection actions"
      >
        <button type="button" aria-label="Edit text" title="Edit text (F2)" @click="editLabel()"><WorkspaceIcon name="text" /></button>
        <DropdownMenuRoot v-if="selectedObject.kind !== 'link'">
          <DropdownMenuTrigger>Fill</DropdownMenuTrigger>
          <DropdownMenuPortal>
            <DropdownMenuContent class="editor-menu" :side-offset="5">
              <DropdownMenuItem v-for="fill in FILLS" :key="fill" class="editor-menu-item" @select="canvas.fill(fill)">{{ fill }}</DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenuPortal>
        </DropdownMenuRoot>
        <DropdownMenuRoot v-if="selectedObject.kind === 'topic' && selected.length === 1">
          <DropdownMenuTrigger>Branch</DropdownMenuTrigger>
          <DropdownMenuPortal>
            <DropdownMenuContent class="editor-menu board-object-menu" :side-offset="5" @close-auto-focus="keepLabelFocus">
              <DropdownMenuItem class="editor-menu-item" @select="topic()">Add child</DropdownMenuItem>
              <DropdownMenuItem class="editor-menu-item" @select="topic(true)">Add sibling</DropdownMenuItem>
              <DropdownMenuItem v-if="hasChildren" class="editor-menu-item" @select="canvas.collapse()">
                {{ selectedObject.collapsed ? "Expand" : "Collapse" }}
              </DropdownMenuItem>
              <DropdownMenuItem v-if="selectedObject.parentId" class="editor-menu-item" @select="canvas.reparent(selectedObject!.id)">
                Move to top level
              </DropdownMenuItem>
              <DropdownMenuItem v-for="parent in parents" :key="parent.id" class="editor-menu-item" @select="canvas.reparent(selectedObject!.id, parent.id)">
                Move under {{ parent.text || "topic" }}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenuPortal>
        </DropdownMenuRoot>
        <button type="button" aria-label="Delete selected objects" title="Delete" @click="canvas.remove()"><WorkspaceIcon name="trash" /></button>
      </div>
      <div class="board-zoom" role="group" aria-label="Board zoom">
        <button type="button" aria-label="Zoom out" @click="canvas.zoom(1.2)">−</button>
        <output>{{ scaleText }}</output>
        <button type="button" aria-label="Zoom in" @click="canvas.zoom(0.83)">+</button>
        <button type="button" @click="canvas.fit()">Fit</button>
      </div>
    </div>
    <svg v-if="exporting" ref="pngSource" class="board-export-source" aria-hidden="true">
      <BoardScene :scene="scene" />
    </svg>
  </section>
</template>
