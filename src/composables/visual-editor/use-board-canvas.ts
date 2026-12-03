/** Keeps transient canvas gestures and the Board's history separate from prose editing. */
import { computed, nextTick, ref, shallowRef } from "vue";

import {
  boardAttachment, boardAttachmentPoint, boardBounds, boardDescendants, boardId, boardLink, boardNode, boardScene, endpointNodeId, isFreeEndpoint, moveBoardSelection, moveTopicSibling, placeBoardLink, placeTopicBeside, removeBoardObjects, validBoardObjects,
  type BoardEndpoint, type BoardFill, type BoardLineStyle, type BoardObject, type BoardShape, type Frame, type PlacedNode, type Point,
} from "../../utils/visual-editor/board";

type HistoryEntry = { objects: BoardObject[]; selection: string[] };
export type BoardHistory = { past: HistoryEntry[]; future: HistoryEntry[] };

type Gesture = {
  pointer: number;
  start: Point;
  view: Frame;
  pan: boolean;
  areaStart?: Point;
  source?: PlacedNode;
  selected: string[];
  moved: boolean;
};

export function useBoardCanvas(
  objects: () => BoardObject[],
  history: BoardHistory,
  update: (objects: BoardObject[]) => void,
) {
  const svg = ref<SVGSVGElement>();
  const viewport = shallowRef<Frame>({ x: 0, y: 0, width: 640, height: 420 });
  const selected = ref<string[]>([]);
  const mode = ref<"select" | "pan" | "connect">("select");
  const connection = ref<BoardEndpoint>();
  const lineStyle = ref<BoardLineStyle>();
  const lineDrag = shallowRef<{ pointer: number; start: Point; from: BoardEndpoint; to?: BoardEndpoint }>();
  const space = ref(false);
  const version = ref(0);
  const preview = shallowRef<BoardObject[]>();
  const guides = shallowRef<{ x?: number; y?: number }>({});
  const dragging = ref(false);
  const marquee = shallowRef<Frame>();
  let gesture: Gesture | undefined;
  const scene = computed(() => boardScene(preview.value ?? objects()));
  const lineDraft = computed(() => {
    const drag = lineDrag.value;
    if (!drag?.to) return;
    return placeBoardLink({ id: "draft", kind: "link", text: "", from: drag.from, to: drag.to,
      lineStyle: lineStyle.value }, scene.value.nodes);
  });
  const selectedObject = computed(() => objects().find((object) => object.id === selected.value[0]));
  const canUndo = computed(() => (version.value, history.past.length > 0));
  const canRedo = computed(() => (version.value, history.future.length > 0));

  // Preserve selection with each board snapshot. Skip gestures that leave the same persisted data.
  function snapshot(): HistoryEntry {
    return { objects: objects(), selection: [...selected.value] };
  }

  function commit(next: BoardObject[]) {
    const previous = objects();
    if (!validBoardObjects(next) ||
        (next.length === previous.length && next.every((entry, index) =>
          entry === previous[index] || JSON.stringify(entry) === JSON.stringify(previous[index])))) return false;
    history.past.push(snapshot());
    if (history.past.length > 80) history.past.shift();
    history.future.length = 0;
    version.value += 1;
    update(next);
    return true;
  }

  function undo(redo = false) {
    const from = redo ? history.future : history.past;
    const to = redo ? history.past : history.future;
    const entry = from.pop();
    if (!entry) return;
    to.push(snapshot());
    update(entry.objects);
    selected.value = entry.selection.filter((id) => entry.objects.some((object) => object.id === id));
    version.value += 1;
  }

  // Fit geometry to the visible area with a comfortable maximum scale for small boards.
  function fit() {
    const bounds = boardBounds(scene.value);
    const width = svg.value?.clientWidth || 640;
    const height = svg.value?.clientHeight || 420;
    const rail = width > 420 ? 55 : 0;
    const top = width <= 420 ? 50 : 0;
    const scale = Math.min(1.1, (width - rail) / bounds.width, Math.max(1, height - top) / bounds.height);
    viewport.value = {
      x: bounds.x + (bounds.width - (width + rail) / scale) / 2,
      y: bounds.y + (bounds.height - (height + top) / scale) / 2,
      width: width / scale,
      height: height / scale,
    };
  }

  function zoom(factor: number, point?: Point) {
    const frame = viewport.value;
    const x = point?.x ?? frame.x + frame.width / 2;
    const y = point?.y ?? frame.y + frame.height / 2;
    const screenWidth = svg.value?.clientWidth || 640;
    const width = Math.min(Math.max(frame.width * factor, screenWidth / 3), Math.max(screenWidth * 10, frame.width));
    const actual = width / frame.width;
    viewport.value = { x: x + (frame.x - x) * actual, y: y + (frame.y - y) * actual,
      width, height: frame.height * actual };
  }

  function world(client: Point) {
    const matrix = svg.value?.getScreenCTM()?.inverse();
    if (!matrix) return client;
    const point = new DOMPoint(client.x, client.y).matrixTransform(matrix);
    return { x: point.x, y: point.y };
  }

  function pickMode(next: typeof mode.value) {
    const pointer = lineDrag.value?.pointer;
    lineDrag.value = undefined;
    if (pointer !== undefined && svg.value?.hasPointerCapture(pointer)) svg.value.releasePointerCapture(pointer);
    connection.value = undefined;
    mode.value = next;
  }

  function targetObject(target: EventTarget | null) {
    return target instanceof Element ? target.closest("[data-board-object]")?.getAttribute("data-board-object") ?? undefined : undefined;
  }

  function endpointAt(event: PointerEvent, hit = document.elementsFromPoint(event.clientX, event.clientY)) {
    const point = world({ x: event.clientX, y: event.clientY });
    for (const element of hit) {
      if (!svg.value?.contains(element)) continue;
      const id = targetObject(element);
      const node = id && scene.value.nodes.find((entry) => entry.id === id);
      if (node) return boardAttachment(node, point);
    }
    const matrix = svg.value?.getScreenCTM();
    let distance = 8 / (matrix ? Math.hypot(matrix.a, matrix.b) : 1);
    let endpoint: BoardEndpoint = point;
    for (const node of scene.value.nodes) {
      if (Math.abs(point.x - node.x) > node.width / 2 + distance ||
          Math.abs(point.y - node.y) > node.height / 2 + distance) continue;
      const attachment = boardAttachment(node, point);
      const pin = boardAttachmentPoint(node, attachment);
      const gap = Math.hypot(pin.x - point.x, pin.y - point.y);
      if (gap < distance) {
        endpoint = attachment;
        distance = gap;
      }
    }
    return endpoint;
  }

  // Pointer capture keeps a drag intact when it crosses a shape or the canvas edge.
  function pointerDown(event: PointerEvent) {
    if (event.button < 0 || event.button > 2) return;
    event.preventDefault();
    svg.value?.focus();
    const id = targetObject(event.target);
    const source = scene.value.nodes.find((node) => node.id === id);
    const pan = event.button !== 0 || mode.value === "pan" || space.value;
    if (!pan && mode.value === "connect") {
      const start = { x: event.clientX, y: event.clientY };
      lineDrag.value = { pointer: event.pointerId, start, from: endpointAt(event) };
      svg.value?.setPointerCapture(event.pointerId);
      return;
    }
    if (!pan) {
      if (!id) {
        if (!event.shiftKey) selected.value = [];
      } else if (event.shiftKey) {
        selected.value = selected.value.includes(id)
          ? selected.value.filter((item) => item !== id) : [...selected.value, id];
      } else if (!selected.value.includes(id)) selected.value = [id];
    }
    if (!pan && id && (!source || event.shiftKey)) return;
    gesture = { pointer: event.pointerId, start: { x: event.clientX, y: event.clientY }, view: viewport.value,
      pan, source, areaStart: !id && !pan ? world({ x: event.clientX, y: event.clientY }) : undefined,
      selected: [...selected.value], moved: false };
    svg.value?.setPointerCapture(event.pointerId);
  }

  function chooseEndpoint(endpoint: BoardEndpoint) {
    if (!connection.value) {
      connection.value = endpoint;
      const id = endpointNodeId(endpoint);
      selected.value = id ? [id] : [];
      return;
    }
    connect(connection.value, endpoint);
    pickMode("select");
  }

  // Share link creation between keyboard selection and a pointer dropped on a shape.
  function connect(from: BoardEndpoint, to: BoardEndpoint) {
    if (isFreeEndpoint(from) && isFreeEndpoint(to) && from.x === to.x && from.y === to.y) return;
    const link = { ...boardLink(from, to), lineStyle: lineStyle.value };
    if (commit([...objects(), link])) selected.value = [link.id];
  }

  // Snap by object centers and display alignment guides while the gesture is active.
  function movePointer(event: PointerEvent) {
    const drag = lineDrag.value;
    if (drag?.pointer === event.pointerId) {
      if (drag.to || Math.hypot(event.clientX - drag.start.x, event.clientY - drag.start.y) >= 4) {
        lineDrag.value = { ...drag, to: endpointAt(event) };
      }
      return;
    }
    if (!gesture || gesture.pointer !== event.pointerId) return;
    const { start, view, pan, source } = gesture;
    const dxPixels = event.clientX - start.x;
    const dyPixels = event.clientY - start.y;
    if (!gesture.moved && Math.hypot(dxPixels, dyPixels) < 4) return;
    gesture.moved = dragging.value = true;
    const ratio = Math.max(view.width / (svg.value?.clientWidth || 640), view.height / (svg.value?.clientHeight || 420));
    let dx = dxPixels * ratio;
    let dy = dyPixels * ratio;
    if (pan) {
      viewport.value = { ...view, x: view.x - dx, y: view.y - dy };
      return;
    }
    // Select every visible node touched by the marquee, in any drag direction.
    if (gesture.areaStart) {
      const a = gesture.areaStart;
      const b = world({ x: event.clientX, y: event.clientY });
      const x = Math.min(a.x, b.x);
      const y = Math.min(a.y, b.y);
      const right = Math.max(a.x, b.x);
      const bottom = Math.max(a.y, b.y);
      marquee.value = { x, y, width: right - x, height: bottom - y };
      const touched = scene.value.nodes.filter((node) => node.x + node.width / 2 >= x &&
        node.x - node.width / 2 <= right && node.y + node.height / 2 >= y && node.y - node.height / 2 <= bottom);
      selected.value = [...new Set([...gesture.selected, ...touched.map((node) => node.id)])];
      return;
    }
    if (!source) return;
    const moving = boardDescendants(objects(), gesture.selected);
    const original = boardScene(objects()).nodes;
    const resting = original.filter((node) => !moving.has(node.id));
    const threshold = 7 * ratio;
    const x = resting.find((node) => Math.abs(node.x - source.x - dx) < threshold)?.x;
    const y = resting.find((node) => Math.abs(node.y - source.y - dy) < threshold)?.y;
    guides.value = { x, y };
    if (x !== undefined) dx = x - source.x;
    if (y !== undefined) dy = y - source.y;
    preview.value = moveBoardSelection(objects(), gesture.selected, { x: dx, y: dy });
  }

  function finishPointer(event: PointerEvent, cancel = false) {
    const drag = lineDrag.value;
    if (drag?.pointer === event.pointerId) {
      lineDrag.value = undefined;
      if (cancel) return;
      if (drag.to || Math.hypot(event.clientX - drag.start.x, event.clientY - drag.start.y) >= 4) {
        connect(drag.from, endpointAt(event));
        pickMode("select");
      } else if (!isFreeEndpoint(drag.from)) {
        chooseEndpoint(drag.from);
      }
      return;
    }
    if (!gesture || gesture.pointer !== event.pointerId) return;
    const { source, selected: moving, moved, pan, view, areaStart } = gesture;
    const final = preview.value;
    gesture = undefined;
    guides.value = {};
    preview.value = undefined;
    dragging.value = false;
    marquee.value = undefined;
    if (cancel && areaStart) selected.value = moving;
    if (cancel && pan) viewport.value = view;
    // Restore the keyboard target when the selection drag ends over an overlay or outside the SVG.
    if (!cancel && areaStart && moved) svg.value?.focus({ preventScroll: true });
    if (cancel || !moved || !final) return;
    if (source?.kind === "topic" && moving.length === 1) {
      const excluded = boardDescendants(objects(), [source.id]);
      const point = world({ x: event.clientX, y: event.clientY });
      const contains = (node: PlacedNode) =>
        Math.abs(node.x - point.x) < node.width / 2 && Math.abs(node.y - point.y) < node.height / 2;
      const target = contains(source) ? undefined : [...boardScene(objects()).nodes].reverse().find((node) =>
        node.kind === "topic" && !excluded.has(node.id) && contains(node));
      if (target) {
        // Use a sibling's upper and lower edges for order changes, with its center reserved for reparenting.
        const offset = point.y - target.y;
        const ordered = Math.abs(offset) >= target.height / 4
          ? placeTopicBeside(objects(), source.id, target.id, offset > 0) : undefined;
        if (ordered) commit(ordered);
        else reparent(source.id, target.id);
        return;
      }
    }
    commit(final);
  }

  function cancelGesture() {
    if (lineDrag.value) {
      const pointer = lineDrag.value.pointer;
      lineDrag.value = undefined;
      if (svg.value?.hasPointerCapture(pointer)) svg.value.releasePointerCapture(pointer);
      return true;
    }
    if (!gesture) return false;
    const { pointer, pan, view, areaStart, selected: previous } = gesture;
    gesture = undefined;
    if (svg.value?.hasPointerCapture(pointer)) svg.value.releasePointerCapture(pointer);
    if (pan) viewport.value = view;
    if (areaStart) selected.value = previous;
    marquee.value = undefined;
    preview.value = undefined;
    guides.value = {};
    dragging.value = false;
    return true;
  }

  // Honor the clicked point for placement tools and the insertion order for branches.
  function add(kind: BoardShape, parent?: string, location?: Point, sibling?: string, before = false) {
    const frame = viewport.value;
    const offset = (objects().length % 7) * 23;
    const point = location ?? { x: frame.x + frame.width / 2 + offset, y: frame.y + frame.height / 2 + offset };
    const child = boardNode(kind, point, parent ? "New topic" : undefined);
    const next = objects().map((object) => object.kind === "topic" && object.id === parent
      ? { ...object, collapsed: false } : object);
    // Add siblings next to the selection, leaving unrelated branches in their original order.
    const anchor = sibling ? next.findIndex((object) => object.id === sibling) :
      before ? next.findIndex((object) => object.kind === "topic" && object.parentId === parent) : -1;
    next.splice(anchor < 0 ? next.length : anchor + Number(!before), 0, { ...child, parentId: parent });
    if (commit(next)) {
      selected.value = [child.id];
      if (parent) void nextTick(() => reveal(child.id));
      pickMode("select");
      return child.id;
    }
    pickMode("select");
    return undefined;
  }

  function reveal(id: string) {
    const node = scene.value.nodes.find((entry) => entry.id === id);
    const frame = viewport.value;
    if (!node) return;
    if (node.x + node.width / 2 > frame.x + frame.width || node.x - node.width / 2 < frame.x ||
        node.y + node.height / 2 > frame.y + frame.height || node.y - node.height / 2 < frame.y) {
      viewport.value = { ...frame, x: node.x - frame.width / 2, y: node.y - frame.height / 2 };
    }
  }

  // Copy just the node, keeping its content, style, dimensions, and existing hierarchy level.
  function duplicateNode(node: PlacedNode, location: Point, before: boolean) {
    const entries = objects();
    const index = entries.findIndex((entry) => entry.id === node.id);
    const original = entries[index];
    if (!original || original.kind === "link") return;
    const copy = { ...original, ...location, id: boardId(), collapsed: undefined };
    const next = entries.slice();
    next.splice(index + Number(!before), 0, copy);
    if (commit(next)) {
      selected.value = [copy.id];
      void nextTick(() => reveal(copy.id));
    }
  }

  // Insert a topic above the selection in one history entry and preserve the whole subtree.
  function addParent(id: string) {
    const node = scene.value.nodes.find((entry) => entry.id === id && entry.kind === "topic");
    if (!node) return undefined;
    const parent = { ...boardNode("topic", { x: node.x, y: node.y }, "New topic"), parentId: node.parentId };
    const next = objects().flatMap((entry) => entry.id === id ? [parent, { ...entry, parentId: parent.id }] : [entry]);
    if (!commit(next)) return undefined;
    selected.value = [parent.id];
    void nextTick(() => reveal(parent.id));
    return parent.id;
  }

  // Reorder an entire branch at its current level and record one undo step.
  function reorder(id: string, direction: -1 | 1) {
    const next = moveTopicSibling(objects(), id, direction);
    if (next && commit(next)) void nextTick(() => reveal(id));
  }

  // Live geometry previews share the renderer. Release records exactly one history entry.
  function previewObject(object?: BoardObject) {
    preview.value = object ? objects().map((entry) => entry.id === object.id ? object : entry) : undefined;
  }

  function updateObject(object: BoardObject) {
    previewObject();
    if (objects().some((entry) => entry.id === object.id)) {
      commit(objects().map((entry) => entry.id === object.id ? object : entry));
    }
  }

  function reparent(id: string, parent?: string) {
    const node = scene.value.nodes.find((object) => object.id === id);
    if (!node || node.kind !== "topic" || parent === node.parentId ||
        (parent && boardDescendants(objects(), [id]).has(parent))) return;
    const next = objects().map((object) => {
      if (object.kind !== "topic") return object;
      if (object.id === id) return { ...object, parentId: parent, topicOffset: undefined, x: node.x, y: node.y };
      return object.id === parent ? { ...object, collapsed: false } : object;
    });
    if (commit(next)) void nextTick(() => reveal(id));
  }

  function changeText(id: string, text: string) {
    if (objects().find((object) => object.id === id)?.text === text) return;
    commit(objects().map((object) => object.id === id ? { ...object, text } : object));
  }

  function fill(fill: BoardFill) {
    commit(objects().map((object) => object.kind !== "link" && selected.value.includes(object.id) &&
      object.fill !== fill ? { ...object, fill } : object));
  }

  function collapse(id = selectedObject.value?.id) {
    const topic = objects().find((object) => object.id === id);
    if (topic?.kind !== "topic") return;
    const next = objects().map((object) => object.kind === "topic" && object.id === topic.id
      ? { ...object, collapsed: !object.collapsed } : object);
    if (commit(next) && !topic.collapsed && selected.value.length) {
      const visible = boardScene(next);
      const ids = new Set([...visible.nodes, ...visible.links].map((entry) => entry.id));
      selected.value = selected.value.filter((entry) => ids.has(entry));
    }
  }

  function remove() {
    if (!selected.value.length) return;
    if (commit(removeBoardObjects(objects(), selected.value))) selected.value = [];
  }

  function select(id: string) {
    if (mode.value === "connect" && scene.value.nodes.some((node) => node.id === id)) chooseEndpoint(id);
    else {
      selected.value = [id];
      reveal(id);
    }
    void nextTick(() => svg.value?.focus());
  }

  function nudge(dx: number, dy: number) {
    const movable = objects().filter((item) => selected.value.includes(item.id) &&
      (item.kind !== "link" || isFreeEndpoint(item.from) || isFreeEndpoint(item.to)));
    if (!movable.length) {
      const frame = viewport.value;
      if (!selected.value.length) viewport.value = { ...frame, x: frame.x + dx * 4, y: frame.y + dy * 4 };
      return;
    }
    commit(moveBoardSelection(objects(), movable.map((item) => item.id), { x: dx, y: dy }));
  }

  return {
    svg, viewport, selected, selectedObject, mode, connection, lineStyle, lineDraft, space, scene, dragging, guides, marquee,
    canUndo, canRedo, fit, zoom, world, pickMode, pointerDown, movePointer, finishPointer, cancelGesture,
    add, addParent, connect, reorder, reparent, changeText, fill, collapse, remove, select, undo, nudge, targetObject, endpointAt,
    previewObject, updateObject, duplicateNode, insertObjects: (entries: BoardObject[]) => commit([...objects(), ...entries]),
  };
}
