/** Keeps transient canvas gestures and the Board's history separate from prose editing. */
import { computed, nextTick, ref, shallowRef } from "vue";

import {
  boardBounds, boardDescendants, boardLink, boardNode, boardScene, removeBoardObjects, validBoardObjects,
  type BoardFill, type BoardObject, type BoardShape, type Frame, type PlacedNode, type Point,
} from "../../utils/visual-editor/board";

export type BoardHistory = { past: BoardObject[][]; future: BoardObject[][] };

type Gesture = {
  pointer: number;
  start: Point;
  view: Frame;
  pan: boolean;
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
  const connection = ref<string>();
  const space = ref(false);
  const version = ref(0);
  const preview = shallowRef<BoardObject[]>();
  const guides = shallowRef<{ x?: number; y?: number }>({});
  const dragging = ref(false);
  let gesture: Gesture | undefined;
  const scene = computed(() => boardScene(preview.value ?? objects()));
  const selectedObject = computed(() => objects().find((object) => object.id === selected.value[0]));
  const canUndo = computed(() => (version.value, history.past.length > 0));
  const canRedo = computed(() => (version.value, history.future.length > 0));

  // Commit whole Board changes one at a time, so a drag or reparent is one undo step.
  function commit(next: BoardObject[]) {
    const previous = objects();
    if (!validBoardObjects(next) ||
        (next.length === previous.length && next.every((entry, index) => entry === previous[index]))) return false;
    history.past.push(previous);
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
    to.push(objects());
    update(entry);
    selected.value = selected.value.filter((id) => entry.some((object) => object.id === id));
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
    connection.value = undefined;
    mode.value = next;
  }

  function targetObject(target: EventTarget | null) {
    return target instanceof Element ? target.closest("[data-board-object]")?.getAttribute("data-board-object") ?? undefined : undefined;
  }

  // Pointer capture keeps a drag intact when it crosses a shape or the canvas edge.
  function pointerDown(event: PointerEvent) {
    if (event.button !== 0 && event.button !== 1) return;
    event.preventDefault();
    svg.value?.focus();
    const id = targetObject(event.target);
    const source = scene.value.nodes.find((node) => node.id === id);
    const pan = event.button === 1 || mode.value === "pan" || space.value;
    if (!pan && mode.value === "connect") {
      if (source) chooseEndpoint(source.id);
      return;
    }
    if (!pan) {
      if (!id) selected.value = [];
      else if (event.shiftKey) {
        selected.value = selected.value.includes(id)
          ? selected.value.filter((item) => item !== id) : [...selected.value, id];
      } else if (!selected.value.includes(id)) selected.value = [id];
    }
    if (!pan && (!source || event.shiftKey)) return;
    gesture = { pointer: event.pointerId, start: { x: event.clientX, y: event.clientY }, view: viewport.value,
      pan, source, selected: [...selected.value], moved: false };
    svg.value?.setPointerCapture(event.pointerId);
  }

  function chooseEndpoint(id: string) {
    if (!connection.value) {
      connection.value = id;
      selected.value = [id];
      return;
    }
    connect(connection.value, id);
    pickMode("select");
  }

  // Share link creation between keyboard selection and a pointer dropped on a shape.
  function connect(from: string, to: string) {
    const link = boardLink(from, to);
    if (commit([...objects(), link])) selected.value = [link.id];
  }

  // Snap by object centers and display alignment guides while the gesture is active.
  function movePointer(event: PointerEvent) {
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
    if (!source) return;
    const moving = boardDescendants(objects(), gesture.selected);
    const resting = boardScene(objects()).nodes.filter((node) => !moving.has(node.id));
    const threshold = 7 * ratio;
    const x = resting.find((node) => Math.abs(node.x - source.x - dx) < threshold)?.x;
    const y = resting.find((node) => Math.abs(node.y - source.y - dy) < threshold)?.y;
    guides.value = { x, y };
    if (x !== undefined) dx = x - source.x;
    if (y !== undefined) dy = y - source.y;
    preview.value = objects().map((object) => {
      if (object.kind === "link" || !gesture?.selected.includes(object.id)) return object;
      if (object.parentId) {
        return object.id === source.id && gesture.selected.length === 1
          ? { ...object, parentId: undefined, x: source.x + dx, y: source.y + dy } : object;
      }
      return { ...object, x: object.x + dx, y: object.y + dy };
    });
  }

  function finishPointer(event: PointerEvent, cancel = false) {
    if (!gesture || gesture.pointer !== event.pointerId) return;
    const { source, selected: moving, moved, pan, view } = gesture;
    const final = preview.value;
    gesture = undefined;
    guides.value = {};
    preview.value = undefined;
    dragging.value = false;
    if (cancel && pan) viewport.value = view;
    if (cancel || !moved || !final) return;
    if (source?.kind === "topic" && moving.length === 1) {
      const excluded = boardDescendants(objects(), [source.id]);
      const point = world({ x: event.clientX, y: event.clientY });
      const target = [...boardScene(objects()).nodes].reverse().find((node) => node.kind === "topic" &&
        !excluded.has(node.id) && Math.abs(node.x - point.x) < node.width / 2 &&
        Math.abs(node.y - point.y) < node.height / 2);
      if (target) {
        reparent(source.id, target.id);
        return;
      }
    }
    commit(final);
  }

  function cancelGesture() {
    if (!gesture) return false;
    const { pointer, pan, view } = gesture;
    gesture = undefined;
    if (svg.value?.hasPointerCapture(pointer)) svg.value.releasePointerCapture(pointer);
    if (pan) viewport.value = view;
    preview.value = undefined;
    guides.value = {};
    dragging.value = false;
    return true;
  }

  // Honor the clicked point for placement tools and an atomic connector for quick add.
  function add(kind: BoardShape, parent?: string, location?: Point, source?: string) {
    const frame = viewport.value;
    const offset = (objects().length % 7) * 23;
    const point = location ?? { x: frame.x + frame.width / 2 + offset, y: frame.y + frame.height / 2 + offset };
    const child = boardNode(kind, point, parent ? "New topic" : undefined);
    const next = [...objects().map((object) => object.kind === "topic" && object.id === parent
      ? { ...object, collapsed: false } : object), { ...child, parentId: parent }];
    const entries = source ? [...next, boardLink(source, child.id)] : next;
    if (commit(entries)) {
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

  // Insert a topic above the selection in one history entry and preserve the whole subtree.
  function addParent(id: string) {
    const node = scene.value.nodes.find((entry) => entry.id === id && entry.kind === "topic");
    if (!node) return undefined;
    const parent = { ...boardNode("topic", { x: node.x, y: node.y }, "New topic"), parentId: node.parentId };
    const next = objects().map((entry) => entry.id === id ? { ...entry, parentId: parent.id } : entry);
    if (!commit([...next, parent])) return undefined;
    selected.value = [parent.id];
    void nextTick(() => reveal(parent.id));
    return parent.id;
  }

  function reparent(id: string, parent?: string) {
    const node = scene.value.nodes.find((object) => object.id === id);
    if (!node || node.kind !== "topic" || parent === node.parentId) return;
    const next = objects().map((object) => {
      if (object.kind !== "topic") return object;
      if (object.id === id) return { ...object, parentId: parent, x: node.x, y: node.y };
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

  function collapse() {
    const topic = selectedObject.value;
    if (topic?.kind !== "topic") return;
    commit(objects().map((object) => object.kind === "topic" && object.id === topic.id
      ? { ...object, collapsed: !object.collapsed } : object));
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
    const movable = objects().filter((item) => item.kind !== "link" && !item.parentId && selected.value.includes(item.id));
    if (!movable.length) {
      const frame = viewport.value;
      if (!selected.value.length) viewport.value = { ...frame, x: frame.x + dx * 4, y: frame.y + dy * 4 };
      return;
    }
    commit(objects().map((item) => item.kind !== "link" && movable.includes(item)
      ? { ...item, x: item.x + dx, y: item.y + dy } : item));
  }

  return {
    svg, viewport, selected, selectedObject, mode, connection, space, scene, dragging, guides,
    canUndo, canRedo, fit, zoom, world, pickMode, pointerDown, movePointer, finishPointer, cancelGesture,
    add, addParent, connect, reparent, changeText, fill, collapse, remove, select, undo, nudge, targetObject,
  };
}
