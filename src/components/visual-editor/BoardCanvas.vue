<!-- Provides focused Board editing with a fixed tool rail and contextual selection controls. -->
<script setup lang="ts">
import { computed, nextTick, onMounted, onScopeDispose, ref, shallowRef, useId, watch } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { DropdownMenuContent, DropdownMenuItem, DropdownMenuPortal, DropdownMenuRoot, DropdownMenuTrigger, TooltipContent, TooltipPortal, TooltipProvider, TooltipRoot, TooltipTrigger } from "reka-ui";

import WorkspaceIcon from "../ui/WorkspaceIcon.vue";
import { visualEditor } from "../../api/visual-editor";
import { notify } from "../../composables/use-notifications";
import { visualNotice } from "../../const/visual-editor/errors";
import BoardScene from "./BoardScene.vue";
import BoardMindMapTools from "./BoardMindMapTools.vue";
import BoardTemplateGallery from "./BoardTemplateGallery.vue";
import { useBoardCanvas, type BoardHistory } from "../../composables/visual-editor/use-board-canvas";
import { BOARD_LINE_STYLES, FILLS, boardAttachment, boardBounds, boardDescendants, boardViewBox, endpointNodeId, flowShape, isFreeEndpoint, placeBoardLink, type BoardAttachment, type BoardEndpoint, type BoardLineStyle, type BoardObject, type BoardShape, type PlacedNode, type Point } from "../../utils/visual-editor/board";
import { boardPngSizes, renderBoardPng, type BoardPngSize } from "../../utils/visual-editor/board-png";
import { placeBoardTemplate, type BoardTemplate } from "../../utils/visual-editor/board-templates";
import { boardPorts, type BoardPort } from "../../utils/visual-editor/board-route";
import "../../styles/editor/board.css";

const props = defineProps<{ objects: BoardObject[]; history: BoardHistory; documentName: string; active: boolean; starterObjectId?: string }>();
const emit = defineEmits<{ change: [objects: BoardObject[]]; close: [] }>();
const canvas = useBoardCanvas(() => props.objects, props.history, (objects) => emit("change", objects));
const { svg, viewport, scene, selected, selectedObject, mode, connection, lineStyle, lineDraft, space, guides, dragging, marquee, canUndo, canRedo } = canvas;
const lineTool = computed(() => BOARD_LINE_STYLES.find(({ value }) => value === lineStyle.value));
const editableLine = computed(() => {
  const object = selectedObject.value;
  return mode.value === "select" && !placement.value && !editing.value && selected.value.length === 1 &&
    (object?.kind === "link" || (object?.kind === "topic" && object.parentId))
    ? object : undefined;
});
const lineToolsId = useId();
const lineToolsShown = computed(() => mode.value === "connect" || Boolean(editableLine.value));
const canEditBends = computed(() => selectedObject.value?.kind === "link" &&
  (!selectedObject.value.lineStyle || selectedObject.value.lineStyle === "elbow"));
const title = ref<HTMLButtonElement>();
const input = ref<HTMLTextAreaElement>();
const editing = ref<string>();
const draft = ref("");
const placement = ref<BoardShape>();
type QuickPort = { name: BoardPort; dx: number; dy: number; angle: number; label: string; origin: Point };
const connectorDrag = ref<{ id: number; from: BoardAttachment; port: QuickPort; start: Point; end?: BoardEndpoint }>();
const branchPort = ref<QuickPort["name"]>();
const hoveredBranch = shallowRef<{ id: string; side: -1 | 1 }>();
const focusedBranch = ref<string>();
const branchMotion = ref(false);
const dimensions = ref({ width: 640, height: 420 });
const pngSource = ref<SVGSVGElement>();
const exporting = ref(false);
const templatesOpen = ref(false);
let templateLauncher: HTMLElement | undefined;
const exportBounds = computed(() => boardBounds(scene.value));
const pngSizes = computed(() => boardPngSizes(exportBounds.value));
const native = isTauri();
let focusAfterObjectMenu = false;
const hasChildren = computed(() => props.objects.some((object) => object.kind === "topic" && object.parentId === selectedObject.value?.id));
// Use the persisted sibling order to enable only available branch moves.
const siblingPosition = computed(() => {
  const topic = selectedObject.value;
  if (topic?.kind !== "topic" || !topic.parentId) return { up: false, down: false };
  const siblings = props.objects.filter((object) => object.kind === "topic" && object.parentId === topic.parentId);
  const index = siblings.findIndex((object) => object.id === topic.id);
  return { up: index > 0, down: index >= 0 && index < siblings.length - 1 };
});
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
const selectedLink = computed(() => scene.value.links.find((entry) => !entry.branch && entry.id === selectedObject.value?.id));

type GeometryHandle = "size" | "from" | "to" | number;
type ResizeEdge = { x: number; y: number };
type GeometryEdit = { pointer: number; handle: GeometryHandle; original: BoardObject; shape?: PlacedNode; edge?: ResizeEdge; origin: Point; draft?: BoardObject };
const geometry = shallowRef<GeometryEdit>();
const resizeCursor = ref("");

// Handles derive from the same geometry that draws the shape and its connector.
const geometryHandles = computed(() => {
  const object = selectedObject.value;
  const link = selectedLink.value;
  if (editing.value || placement.value || dragging.value || selected.value.length !== 1 || mode.value !== "select") return [];
  const handles: { id: GeometryHandle; point: Point; label: string }[] = [];
  if (object?.kind === "link" && link?.controls.length) {
    handles.push({ id: "from", point: link.controls[0], label: "Reconnect start" },
      { id: "to", point: link.controls[link.controls.length - 1], label: "Reconnect end" });
    if (canEditBends.value) {
      object.bends?.forEach((point, index) => handles.push({ id: index, point, label: `Move bend ${index + 1}` }));
    }
  }
  return handles;
});

function handleStyle(point: Point) {
  const { x, y } = screenPoint(point);
  return { left: x + "px", top: y + "px" };
}

// Capture the gesture on the stage so moving handles never lose the pointer.
function beginGeometry(event: PointerEvent, handle: GeometryHandle, shape?: PlacedNode, edge?: ResizeEdge) {
  const original = shape ?? selectedObject.value;
  if (!original || event.button !== 0) return;
  event.preventDefault();
  svg.value?.parentElement?.setPointerCapture(event.pointerId);
  geometry.value = {
    pointer: event.pointerId, handle, original, shape, edge,
    origin: canvas.world({ x: event.clientX, y: event.clientY }),
  };
}

// Keep the opposite edge fixed. Shift resizes proportionally around the active edge.
function resized(node: PlacedNode, dx: number, dy: number, lock: boolean, edge: ResizeEdge = { x: 1, y: 1 }) {
  const horizontal = edge.x * dx / node.width;
  const vertical = edge.y * dy / node.height;
  const change = Math.abs(horizontal) >= Math.abs(vertical) ? horizontal : vertical;
  const scale = Math.max(56 / Math.min(node.width, node.height),
    Math.min(800 / Math.max(node.width, node.height), 1 + change));
  const clamp = (value: number) => Math.max(56, Math.min(800, Math.round(value)));
  const width = clamp(lock ? node.width * scale : node.width * (1 + horizontal));
  const height = clamp(lock ? node.height * scale : node.height * (1 + vertical));
  return { ...node, width, height, x: node.x + edge.x * (width - node.width) / 2, y: node.y + edge.y * (height - node.height) / 2 };
}

// Infer the side or corner from the outline hit and the node's center.
function edgeAt(event: PointerEvent) {
  if (geometry.value || dragging.value || editing.value || mode.value !== "select" || space.value || placement.value ||
      !(event.target instanceof SVGElement) || !event.target.classList.contains("board-resize-edge")) return;
  const node = scene.value.nodes.find((entry) => entry.id === canvas.targetObject(event.target));
  if (!node) return;
  const point = canvas.world({ x: event.clientX, y: event.clientY });
  const x = (point.x - node.x) / (node.width / 2);
  const y = (point.y - node.y) / (node.height / 2);
  const limit = node.kind === "decision" ? 0.23 : 0.73;
  const edge = { x: Math.abs(x) > limit ? Math.sign(x) : 0, y: Math.abs(y) > limit ? Math.sign(y) : 0 };
  if (!edge.x && !edge.y) return;
  return { node, edge };
}

function stagePointerMove(event: PointerEvent) {
  const branch = event.target instanceof SVGPathElement ? event.target : undefined;
  const id = branch?.dataset.branchParent;
  if (id && branch && canToggleBranches.value) {
    const node = scene.value.nodes.find((entry) => entry.id === id);
    if (node) {
      const side = branch.getPointAtLength(0).x < node.x ? -1 : 1;
      if (hoveredBranch.value?.id !== id || hoveredBranch.value.side !== side) {
        hoveredBranch.value = { id, side };
      }
    }
  } else {
    hoveredBranch.value = undefined;
  }
  const hit = edgeAt(event);
  const edge = hit?.edge;
  resizeCursor.value = edge ? edge.x && edge.y ? (edge.x === edge.y ? "nwse-resize" : "nesw-resize") :
    edge.x ? "ew-resize" : "ns-resize" : "";
  canvas.movePointer(event);
}

function moveGeometry(event: PointerEvent) {
  const edit = geometry.value;
  if (!edit || edit.pointer !== event.pointerId) return;
  const point = canvas.world({ x: event.clientX, y: event.clientY });
  const dx = point.x - edit.origin.x;
  const dy = point.y - edit.origin.y;
  const object = edit.original;
  if (!edit.draft && Math.hypot(dx, dy) * screenPoint(point).scale < 3) return;
  if (edit.handle === "size" && edit.shape) {
    edit.draft = resized(edit.shape, dx, dy, event.shiftKey, edit.edge);
  } else if (object.kind === "link") {
    if (typeof edit.handle === "number") {
      const bends = [...(object.bends ?? [])];
      bends[edit.handle] = point;
      edit.draft = { ...object, bends };
    } else if (edit.handle === "from" || edit.handle === "to") {
      const endpoint = edit.handle;
      const portKey = endpoint === "from" ? "fromPort" : "toPort";
      edit.draft = { ...object, [endpoint]: canvas.endpointAt(event), [portKey]: undefined };
    }
  }
  canvas.previewObject(edit.draft);
}

function endGeometry(event?: PointerEvent, cancel = false) {
  const edit = geometry.value;
  if (!edit || (event && edit.pointer !== event.pointerId)) return;
  if (event && !cancel) moveGeometry(event);
  geometry.value = undefined;
  canvas.previewObject();
  if (edit.draft && !cancel) canvas.updateObject(edit.draft);
}

// Keyboard users can adjust geometry without dragging the handle.
function handleKeys(event: KeyboardEvent, handle: GeometryHandle) {
  const object = selectedObject.value;
  if (!object) return;
  const step = event.shiftKey ? 15 : 3;
  const dx = event.key === "ArrowRight" ? step : event.key === "ArrowLeft" ? -step : 0;
  const dy = event.key === "ArrowDown" ? step : event.key === "ArrowUp" ? -step : 0;
  if (!dx && !dy) return;
  if (object.kind === "link" && (handle === "from" || handle === "to")) {
    const endpoint = object[handle];
    if (isFreeEndpoint(endpoint)) {
      canvas.updateObject({ ...object, [handle]: { x: endpoint.x + dx, y: endpoint.y + dy } });
    }
  } else if (object.kind === "link" && typeof handle === "number" && object.bends?.[handle]) {
    canvas.updateObject({ ...object, bends: object.bends.map((point, index) =>
      index === handle ? { x: point.x + dx, y: point.y + dy } : point) });
  }
  event.preventDefault();
}

function changeBends(reset = false) {
  const object = selectedObject.value;
  const link = selectedLink.value;
  if (object?.kind !== "link" || !link || (!reset && (object.bends?.length ?? 0) >= 16)) return;
  canvas.updateObject({ ...object, bends: reset ? undefined : [...(object.bends ?? []), { x: link.center.x, y: link.center.y }] });
}

function toggleLineTools() {
  placement.value = undefined;
  if (mode.value === "connect") canvas.pickMode("select");
  else {
    lineStyle.value ??= "elbow";
    canvas.pickMode("connect");
  }
}

function chooseLineStyle(style: BoardLineStyle) {
  if (editableLine.value) {
    canvas.updateObject({ ...editableLine.value, lineStyle: style });
    return;
  }
  lineStyle.value = style;
  svg.value?.focus({ preventScroll: true });
}

function reconnect(handle: "from" | "to", id: string) {
  const object = selectedObject.value;
  const portKey = handle === "from" ? "fromPort" : "toPort";
  if (object?.kind === "link" && endpointNodeId(object[handle]) !== id) {
    canvas.updateObject({ ...object, [handle]: id, [portKey]: undefined });
  }
}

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
    top: Math.min(Math.max(width > 420 ? 10 : 58, y - 62), Math.max(10, height - 52)) + "px",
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
    const field = input.value;
    if (!field || editing.value !== entry.id) return;
    field.focus({ preventScroll: true });
    field.setSelectionRange(0, field.value.length);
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
  const id = canvas.add("topic", parent, undefined, sibling && current.parentId ? current.id : undefined);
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
  const hit = event.button === 0 && !event.shiftKey ? edgeAt(event) : undefined;
  if (hit) {
    selected.value = [hit.node.id];
    beginGeometry(event, "size", hit.node, hit.edge);
    return;
  }
  if (!kind || event.button !== 0 || space.value) {
    canvas.pointerDown(event);
    return;
  }
  event.preventDefault();
  place(kind, canvas.world({ x: event.clientX, y: event.clientY }));
}

// Right-drag pans even from a node or an overlay control.
function stageRightPointerDown(event: PointerEvent) {
  if (event.button !== 2 || geometry.value || connectorDrag.value) return;
  event.stopPropagation();
  branchPort.value = undefined;
  canvas.pointerDown(event);
}

function place(kind: BoardShape, point?: Point) {
  placement.value = undefined;
  const id = canvas.add(kind, undefined, point);
  if (id) void nextTick(() => editLabel(id));
}

// Topic and flowchart arrows share the same geometry and gesture handling.
const quickPorts = computed<QuickPort[]>(() => {
  const node = selectedNode.value;
  if (!node || selected.value.length !== 1 || (node.kind !== "topic" && !flowShape(node.kind))) return [];
  return boardPorts(node).map((port) => {
    const label = `Duplicate node ${port.name}`;
    return { ...port, label, origin: port.pin };
  });
});

const connectorDraft = computed(() => {
  const drag = connectorDrag.value;
  return lineDraft.value ?? (drag?.end ? placeBoardLink({
    id: "draft", kind: "link", text: "", from: drag.from, to: drag.end,
    lineStyle: lineStyle.value,
  }, scene.value.nodes) : undefined);
});

function portStyle(port: QuickPort) {
  const { x, y } = screenPoint(port.origin);
  return { left: x + port.dx * 16 + "px", top: y + port.dy * 16 + "px", "--port-angle": port.angle + "deg",
    "--branch-menu-left": x > dimensions.value.width / 2 ? "auto" : "100%",
    "--branch-menu-right": x > dimensions.value.width / 2 ? "100%" : "auto",
  };
}

const canToggleBranches = computed(() => mode.value === "select" && !space.value &&
  !editing.value && !dragging.value && !placement.value);
const branchToggles = computed(() => {
  if (!canToggleBranches.value) return [];
  const parents = new Set<string>();
  for (const object of props.objects) {
    if (object.kind === "topic" && object.parentId) {
      parents.add(object.parentId);
    }
  }
  return scene.value.nodes.flatMap((node) => {
    if (node.kind !== "topic" || !parents.has(node.id)) return [];
    const hover = hoveredBranch.value?.id === node.id ? hoveredBranch.value : undefined;
    const selected = selectedNode.value?.id === node.id;
    if (!node.collapsed && !hover && !selected && focusedBranch.value !== node.id) return [];
    const count = boardDescendants(props.objects, [node.id]).size - 1;
    const side = hover?.side ?? node.topicSide ?? 1;
    // Sibling curves diverge vertically. Anchor their shared control to the parent.
    const point = screenPoint({ x: node.x + side * node.width / 2, y: node.y });
    const style = { left: (point.x + side * (selected ? 46 : 19)) + "px", top: point.y + "px" };
    return [{ node, count, side, style, selected }];
  });
});

function toggleBranch(id?: string) {
  branchMotion.value = true;
  canvas.collapse(id);
  void nextTick(() => { branchMotion.value = false; });
}

function changeLayout(layout: "right" | "balanced") {
  const object = selectedObject.value;
  if (object?.kind !== "topic" || object.parentId || (object.layout ?? "right") === layout) return;
  canvas.updateObject({ ...object, layout });
  void nextTick(canvas.fit);
}

// Insert beside existing artwork as a single undoable edit, then bring it into view.
function insertTemplate(template: BoardTemplate) {
  const bounds = boardBounds(scene.value);
  const origin = scene.value.nodes.length ? { x: bounds.x + bounds.width + 36, y: bounds.y } : { x: 0, y: 0 };
  const entries = placeBoardTemplate(template, origin);
  if (canvas.insertObjects(entries)) void nextTick(canvas.fit);
  else notify({ severity: "error", title: "Template could not be inserted", description: "This Board is at its object or canvas size limit." });
}

function insertMindMap(template: BoardTemplate) {
  placement.value = undefined;
  canvas.pickMode("select");
  insertTemplate(template);
  svg.value?.focus({ preventScroll: true });
}

// Restore a logical keyboard target even if inserting a template removes the blank action.
function openTemplates(event: MouseEvent) {
  templateLauncher = event.currentTarget as HTMLElement;
  templatesOpen.value = true;
}

function focusAfterTemplates() {
  if (templateLauncher?.isConnected) templateLauncher.focus();
  else svg.value?.focus();
  templateLauncher = undefined;
}

function addBranch(port: QuickPort, sibling: boolean) {
  const node = selectedNode.value;
  if (node?.kind !== "topic") return;
  const parent = sibling ? node.parentId : node.id;
  const point = sibling && !parent
    ? { x: node.x + port.dx * (node.width + 96), y: node.y + port.dy * (node.height + 64) } : undefined;
  branchPort.value = undefined;
  const id = canvas.add("topic", parent, point, sibling ? node.id : undefined, port.dy < 0);
  if (id) void nextTick(() => editLabel(id));
}

function duplicateFromPort(port: QuickPort) {
  const node = selectedNode.value;
  if (!node) return;
  branchPort.value = undefined;
  canvas.duplicateNode(node, {
    x: node.x + port.dx * (node.width + 82), y: node.y + port.dy * (node.height + 82),
  }, port.dy < 0);
  svg.value?.focus();
}

// Click to duplicate. Drag to add a connector while preserving each node's hierarchy.
function startConnector(event: PointerEvent, port: QuickPort) {
  const node = selectedNode.value;
  if (!node || event.button !== 0) return;
  (event.currentTarget as HTMLButtonElement).setPointerCapture(event.pointerId);
  connectorDrag.value = { id: event.pointerId, from: boardAttachment(node, port.origin), port,
    start: { x: event.clientX, y: event.clientY } };
}

function dragConnector(event: PointerEvent) {
  const drag = connectorDrag.value;
  if (!drag || drag.id !== event.pointerId) return;
  if (drag.end || Math.hypot(event.clientX - drag.start.x, event.clientY - drag.start.y) > 5) {
    branchPort.value = undefined;
    drag.end = canvas.endpointAt(event);
  }
}

function finishConnector(event: PointerEvent) {
  const drag = connectorDrag.value;
  if (!drag || drag.id !== event.pointerId) return;
  connectorDrag.value = undefined;
  if (!drag.end) {
    duplicateFromPort(drag.port);
    return;
  }
  canvas.connect(drag.from, canvas.endpointAt(event));
  void nextTick(() => svg.value?.focus());
}

// Keep the two choices open while the pointer moves from the arrow into the panel.
function leaveBranch(port: QuickPort, group: HTMLElement) {
  if (branchPort.value === port.name && !group.contains(document.activeElement)) branchPort.value = undefined;
}

function closeBranchOnBlur(event: FocusEvent, port: QuickPort) {
  if (!(event.currentTarget as HTMLElement).contains(event.relatedTarget as Node | null) && branchPort.value === port.name) {
    branchPort.value = undefined;
  }
}

watch(selectedNode, (node, prior) => {
  if (node?.id !== prior?.id) branchPort.value = undefined;
});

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
    event.preventDefault();
    // Pointer capture can retarget the click to the SVG surface itself.
    const id = canvas.targetObject(event.target) ?? document.elementsFromPoint(event.clientX, event.clientY)
      .filter((element) => svg.value?.contains(element)).map(canvas.targetObject).find(Boolean);
    if (id) {
      canvas.select(id);
      editLabel(id);
    }
  }
}

function scrollBoard(event: WheelEvent) {
  if (!event.ctrlKey && !event.metaKey && event.target === input.value) return;
  event.preventDefault();
  if (event.ctrlKey || event.metaKey) {
    if (!event.deltaY) return;
    canvas.zoom(event.deltaY < 0 ? 0.86 : 1.16, canvas.world({ x: event.clientX, y: event.clientY }));
  } else {
    const frame = viewport.value;
    const ratio = frame.width / dimensions.value.width;
    viewport.value = { ...frame, x: frame.x + event.deltaX * ratio, y: frame.y + event.deltaY * ratio };
  }
}

// A disabled toolbar button can lose focus after Undo. Return focus to the canvas for the next shortcut.
async function runHistory(redo = false) {
  if (editing.value) {
    endLabel(true, false);
    await nextTick();
  }
  endGeometry(undefined, true);
  canvas.cancelGesture();
  connectorDrag.value = undefined;
  branchPort.value = undefined;
  canvas.undo(redo);
  void nextTick(() => svg.value?.focus({ preventScroll: true }));
}

// Keyboard actions operate on the selected object without taking over label input or menus.
function keyboard(event: KeyboardEvent) {
  if (editing.value || event.isComposing || event.defaultPrevented || !props.active) return;
  if (event.key === "Escape") {
    if (branchPort.value) {
      branchPort.value = undefined;
      svg.value?.focus();
    } else if (geometry.value) endGeometry(undefined, true);
    else if (connectorDrag.value) connectorDrag.value = undefined;
    else if (!canvas.cancelGesture()) {
      if (placement.value) placement.value = undefined;
      else if (mode.value !== "select") canvas.pickMode("select");
      else if (selected.value.length) selected.value = [];
      else closeBoard();
    }
  } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "z") {
    runHistory(event.shiftKey);
  } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "y") {
    runHistory(true);
  } else if (event.key === "Delete" || event.key === "Backspace") {
    // A Board control can retain focus after a selection. Text fields still own their editing keys.
    if (!selected.value.length || (event.target instanceof Element &&
        event.target.closest("input, textarea, [contenteditable]"))) return;
    canvas.remove();
    svg.value?.focus({ preventScroll: true });
  } else if (event.target !== svg.value) {
    return;
  } else if (event.code === "Space") {
    space.value = true;
  } else if (event.key === "Enter" && placement.value) {
    place(placement.value);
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
  } else if (event.ctrlKey && event.shiftKey && event.key.startsWith("Arrow") && selected.value.length === 1 &&
      selectedNode.value && flowShape(selectedNode.value.kind)) {
    const dx = event.key === "ArrowRight" ? 5 : event.key === "ArrowLeft" ? -5 : 0;
    const dy = event.key === "ArrowDown" ? 5 : event.key === "ArrowUp" ? -5 : 0;
    canvas.updateObject(resized(selectedNode.value, dx, dy, false));
  } else if (event.altKey && event.key.startsWith("Arrow")) {
    const direction = { ArrowUp: "above", ArrowRight: "right", ArrowDown: "below", ArrowLeft: "left" }[event.key];
    const port = quickPorts.value.find((port) => port.name === direction);
    if (!port || mode.value !== "select" || placement.value) return;
    duplicateFromPort(port);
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
    endGeometry(undefined, true);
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
        <button type="button" :disabled="!canUndo" @click="runHistory()">Undo</button>
        <button type="button" :disabled="!canRedo" @click="runHistory(true)">Redo</button>
      </div>
      <DropdownMenuRoot>
        <DropdownMenuTrigger :disabled="!native || exporting || (!scene.nodes.length && !scene.links.length)">Export PNG</DropdownMenuTrigger>
        <DropdownMenuPortal>
          <DropdownMenuContent class="editor-menu" align="end" :side-offset="5">
            <DropdownMenuItem v-for="size in pngSizes" :key="size.label" class="editor-menu-item" @select="exportPng(size)">
              {{ size.label }} · {{ size.width }} × {{ size.height }}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenuPortal>
      </DropdownMenuRoot>
    </header>

    <div
      class="board-stage"
      @pointerleave="hoveredBranch = undefined"
      @pointerdown.capture="stageRightPointerDown"
      @pointermove="moveGeometry"
      @pointerup="endGeometry($event)"
      @pointercancel="endGeometry($event, true)"
      @lostpointercapture="endGeometry($event, true)"
      @wheel="scrollBoard"
      @contextmenu.prevent
    >
      <!-- The compact rail stays within reach while the viewport moves underneath it. -->
      <div class="board-tools" role="group" aria-label="Board tools">
      <button type="button" title="Templates" @click="openTemplates"><WorkspaceIcon name="grid" /><span class="sr-only">Templates</span></button>
      <button type="button" title="Select" :aria-pressed="mode === 'select' && !placement" @click="placement = undefined; canvas.pickMode('select')"><WorkspaceIcon name="pointer" /><span class="sr-only">Select</span></button>
      <button type="button" title="Pan" :aria-pressed="mode === 'pan'" @click="placement = undefined; canvas.pickMode('pan')"><WorkspaceIcon name="pan" /><span class="sr-only">Pan</span></button>
      <button type="button" title="Sticky note" :aria-pressed="placement === 'note'" @click="armPlacement('note')"><WorkspaceIcon name="note" /><span class="sr-only">Sticky note</span></button>
      <button type="button" title="Text (T)" :aria-pressed="placement === 'text'" @click="armPlacement('text')"><WorkspaceIcon name="text" /><span class="sr-only">Text</span></button>
      <BoardMindMapTools :placing="placement === 'topic'" @blank="armPlacement('topic')" @insert="insertMindMap" />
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
      <div class="board-line-tool">
        <button type="button" title="Connect" aria-label="Connect" :aria-expanded="lineToolsShown" :aria-controls="lineToolsId" :aria-pressed="mode === 'connect'" @click="toggleLineTools">
          <WorkspaceIcon :name="lineTool?.icon ?? 'elbow-connector'" />
        </button>
        <div v-show="lineToolsShown" :id="lineToolsId" class="board-line-tools" role="group" aria-label="Line styles">
          <button
            v-for="style in BOARD_LINE_STYLES"
            :key="style.value"
            type="button"
            :title="style.label"
            :aria-label="style.label"
            :aria-pressed="(editableLine ? editableLine.lineStyle : lineStyle) === style.value"
            @click="chooseLineStyle(style.value)"
          ><WorkspaceIcon :name="style.icon" /></button>
        </div>
      </div>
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
        :style="{ '--board-resize-cursor': resizeCursor || 'default' }"
        :class="{ 'board-panning': mode === 'pan' || space, 'board-connecting': mode === 'connect' || placement }"
        :viewBox="boardViewBox(viewport)"
        tabindex="0"
        aria-label="Board. Use the Objects menu to select with the keyboard. Press F2 to edit, or Tab to add a child to a selected topic. Escape clears the selection."
        @pointerdown="stagePointerDown"
        @pointermove="stagePointerMove"
        @pointerup="canvas.finishPointer"
        @pointercancel="(event) => canvas.finishPointer(event, true)"
        @lostpointercapture="(event) => canvas.finishPointer(event, true)"
        @dblclick="doubleClick"
        @keyup.space="space = false"
        @blur="space = false"
      >
        <BoardScene :scene="scene" :selection="selected" :editing="editing" :branch-controls="canToggleBranches" :branch-motion="branchMotion" :resize-edges="mode === 'select' && !space && !placement && !editing" />
        <rect v-if="marquee" v-bind="marquee" class="board-marquee" />
        <path v-if="connectorDraft" :d="connectorDraft.path" class="board-connector-draft" aria-hidden="true" />
        <line v-if="guides.x !== undefined" :x1="guides.x" :x2="guides.x" :y1="viewport.y" :y2="viewport.y + viewport.height" class="board-alignment" />
        <line v-if="guides.y !== undefined" :x1="viewport.x" :x2="viewport.x + viewport.width" :y1="guides.y" :y2="guides.y" class="board-alignment" />
      </svg>

      <p v-if="placement || mode === 'connect'" class="board-stage-hint" role="status">
        {{ placement ? "Click to place, or press Enter to place near the center." : mode === "connect" ? (connection ? "Select the destination shape." : "Drag from any point to draw a line.") : "Choose a tool to add something to the Board." }}
      </p>
      <div v-if="!scene.nodes.length && !scene.links.length && !placement && mode === 'select'" class="board-blank-actions">
        <button type="button" @click="openTemplates">Browse templates</button>
      </div>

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
      <!-- Keep the glyph small and its focusable hit area separate from the node. -->
      <TooltipProvider v-if="!editing && !placement && !dragging && !geometry && mode === 'select'" :delay-duration="240">
        <template v-for="port in quickPorts" :key="port.name">
        <div
          v-if="selectedNode?.kind === 'topic'"
          class="board-branch-port"
          :class="{ 'board-branch-port-open': branchPort === port.name && !connectorDrag?.end }"
          :style="portStyle(port)"
          @pointerleave="leaveBranch(port, $event.currentTarget as HTMLElement)"
          @focusout="closeBranchOnBlur($event, port)"
        >
          <button
            type="button"
            class="board-quick-add"
            :aria-label="port.label"
            :aria-expanded="branchPort === port.name && !connectorDrag?.end"
            :data-direction="port.name"
            @pointerenter="branchPort = port.name"
            @focus="branchPort = port.name"
            @pointerdown="startConnector($event, port)"
            @pointermove="dragConnector"
            @pointerup="finishConnector"
            @pointercancel="connectorDrag = undefined; branchPort = undefined"
            @lostpointercapture="connectorDrag = undefined"
            @click="(event) => { if (event.detail === 0) duplicateFromPort(port); }"
          ><WorkspaceIcon name="arrow" /></button>
          <div v-if="branchPort === port.name && !connectorDrag?.end" class="board-branch-choices">
            <div role="group" aria-label="Add a mind map branch">
              <button type="button" @click="addBranch(port, false)">Add child topic</button>
              <button type="button" @click="addBranch(port, true)">Add sibling topic</button>
            </div>
          </div>
        </div>
        <TooltipRoot v-else>
          <TooltipTrigger as-child>
            <button
              type="button"
              class="board-quick-add"
              :style="portStyle(port)"
              :aria-label="port.label"
              :aria-keyshortcuts="'Alt+Arrow' + ({ above: 'Up', right: 'Right', below: 'Down', left: 'Left' }[port.name])"
              :data-direction="port.name"
              @pointerdown="startConnector($event, port)"
              @pointermove="dragConnector"
              @pointerup="finishConnector"
              @pointercancel="connectorDrag = undefined"
              @lostpointercapture="connectorDrag = undefined"
              @click="(event) => { if (event.detail === 0) duplicateFromPort(port); }"
            ><WorkspaceIcon name="arrow" /></button>
          </TooltipTrigger>
          <TooltipPortal>
            <TooltipContent class="board-port-tooltip" :side-offset="5">{{ port.label }}</TooltipContent>
          </TooltipPortal>
        </TooltipRoot>
        </template>
      </TooltipProvider>
      <div
        v-if="!editing && selectedObject && selectionStyle && !placement && !dragging && mode === 'select'"
        class="board-selection-tools"
        :style="selectionStyle"
        role="group"
        aria-label="Selection actions"
      >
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
              <DropdownMenuItem v-if="!selectedObject.parentId" class="editor-menu-item" @select="changeLayout(selectedObject.layout === 'balanced' ? 'right' : 'balanced')">
                {{ selectedObject.layout === 'balanced' ? "Branch to the right" : "Balance branches on both sides" }}
              </DropdownMenuItem>
              <DropdownMenuItem v-if="selectedObject.parentId" class="editor-menu-item" :disabled="!siblingPosition.up" @select="canvas.reorder(selectedObject!.id, -1)">Move branch up</DropdownMenuItem>
              <DropdownMenuItem v-if="selectedObject.parentId" class="editor-menu-item" :disabled="!siblingPosition.down" @select="canvas.reorder(selectedObject!.id, 1)">Move branch down</DropdownMenuItem>
              <DropdownMenuItem v-if="hasChildren" class="editor-menu-item" @select="toggleBranch()">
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
        <DropdownMenuRoot v-if="selectedObject.kind === 'link' && selected.length === 1">
          <DropdownMenuTrigger>Route</DropdownMenuTrigger>
          <DropdownMenuPortal>
            <DropdownMenuContent class="editor-menu board-object-menu" :side-offset="5">
              <DropdownMenuItem v-if="canEditBends" class="editor-menu-item" :disabled="(selectedObject.bends?.length ?? 0) >= 16" @select="changeBends()">Add bend</DropdownMenuItem>
              <DropdownMenuItem v-if="canEditBends" class="editor-menu-item" :disabled="!selectedObject.bends?.length" @select="changeBends(true)">Reset to automatic</DropdownMenuItem>
              <DropdownMenuItem v-for="node in scene.nodes" :key="'from:' + node.id" class="editor-menu-item" :disabled="endpointNodeId(selectedObject.from) === node.id" @select="reconnect('from', node.id)">Start at {{ node.text || node.kind }}</DropdownMenuItem>
              <DropdownMenuItem v-for="node in scene.nodes" :key="'to:' + node.id" class="editor-menu-item" :disabled="endpointNodeId(selectedObject.to) === node.id" @select="reconnect('to', node.id)">End at {{ node.text || node.kind }}</DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenuPortal>
        </DropdownMenuRoot>
        <button type="button" aria-label="Delete selected objects" title="Delete" @click="canvas.remove()"><WorkspaceIcon name="trash" /></button>
      </div>
      <button
        v-for="{ node, count, side, style, selected: selectedBranch } in branchToggles"
        :key="node.id"
        type="button"
        class="board-node-handle board-branch-toggle"
        :style="style"
        :tabindex="node.collapsed || selectedBranch ? 0 : -1"
        :aria-expanded="!node.collapsed"
        :aria-label="(node.collapsed ? 'Expand' : 'Collapse') + ' branch for ' + (node.text || 'untitled topic') + ' (' + count + (count === 1 ? ' descendant)' : ' descendants)')"
        @focus="focusedBranch = node.id"
        @blur="focusedBranch = undefined"
        @click="toggleBranch(node.id)"
      >
        <span v-if="node.collapsed" aria-hidden="true">{{ count }}</span>
        <WorkspaceIcon v-else name="chevron" :style="{ rotate: side < 0 ? '-90deg' : '90deg' }" />
      </button>
      <button
        v-for="handle in geometryHandles"
        :key="handle.id"
        type="button"
        class="board-node-handle"
        :style="handleStyle(handle.point)"
        :title="handle.label"
        :aria-label="handle.label"
        @pointerdown="beginGeometry($event, handle.id)"
        @keydown="handleKeys($event, handle.id)"
      />
      <div class="board-zoom" role="group" aria-label="Board zoom">
        <button type="button" aria-label="Zoom out" @click="canvas.zoom(1.2)">−</button>
        <output>{{ scaleText }}</output>
        <button type="button" aria-label="Zoom in" @click="canvas.zoom(0.83)">+</button>
        <button type="button" @click="canvas.fit()">Fit</button>
      </div>
    </div>
    <BoardTemplateGallery v-model:open="templatesOpen" @insert="insertTemplate" @closed="focusAfterTemplates" />
    <svg v-if="exporting" ref="pngSource" class="board-export-source" aria-hidden="true">
      <BoardScene :scene="scene" />
    </svg>
  </section>
</template>
