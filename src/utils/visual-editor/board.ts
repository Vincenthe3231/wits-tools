/** Owns persisted Board objects and the geometry shared by editing, previews, and exports. */
export const SHAPES = ["note", "text", "start", "process", "decision", "topic"] as const;
export const FILLS = ["paper", "sage", "mist"] as const;

export type BoardShape = typeof SHAPES[number];
export type BoardFill = typeof FILLS[number];
export type BoardStarter = "board" | "mindMap" | "flowchart";
export type Point = { x: number; y: number };
export type Frame = Point & { width: number; height: number };
export type BoardNode = Point & {
  id: string;
  kind: BoardShape;
  text: string;
  fill: BoardFill;
  parentId?: string;
  collapsed?: boolean;
};
export type BoardLink = { id: string; kind: "link"; from: string; to: string; text: string };
export type BoardObject = BoardNode | BoardLink;
export type PlacedNode = BoardNode & Frame;
export type PlacedLink = { id: string; path: string; label: string; center: Point; branch?: boolean; controls: Point[] };

const SIZE: Record<BoardShape, [number, number]> = {
  note: [152, 106], text: [164, 62], start: [126, 56], process: [154, 70],
  decision: [156, 102], topic: [150, 54],
};
const LABELS: Record<BoardShape, string> = {
  note: "Sticky note", text: "Text", start: "Start", process: "Process",
  decision: "Decision?", topic: "Central topic",
};

// Shape IDs and Board IDs are independent so copies can preserve their internal connections.
export function boardId() {
  return globalThis.crypto.randomUUID();
}

export function boardNode(kind: BoardShape, point: Point, text = LABELS[kind]): BoardNode {
  return { id: boardId(), kind, text, fill: kind === "note" || kind === "topic" ? "sage" : "paper", ...point };
}

export function boardStarter(kind: BoardStarter, point: Point = { x: 240, y: 160 }): BoardObject[] {
  if (kind === "mindMap") return [boardNode("topic", point)];
  if (kind === "flowchart") return [boardNode("start", point)];
  return [];
}

export function boardLink(from: string, to: string): BoardLink {
  return { id: boardId(), kind: "link", from, to, text: "" };
}

// Check references and tree topology before the document adopts stored content.
export function validBoardObjects(value: unknown): value is BoardObject[] {
  if (!Array.isArray(value) || value.length > 2000) return false;
  const ids = new Map<string, BoardObject>();
  for (const object of value) {
    if (!object || typeof object.id !== "string" || !object.id || object.id.length > 120 ||
        ids.has(object.id) || typeof object.text !== "string" || object.text.length > 280) return false;
    if (object.kind === "link") {
      if (typeof object.from !== "string" || typeof object.to !== "string") return false;
    } else if (!SHAPES.includes(object.kind) || !FILLS.includes(object.fill) ||
        ![object.x, object.y].every((coordinate) => Number.isFinite(coordinate) && Math.abs(coordinate) < 1_000_000) ||
        (object.parentId !== undefined && (typeof object.parentId !== "string" || !object.parentId || object.kind !== "topic")) ||
        (object.collapsed !== undefined && (object.kind !== "topic" || typeof object.collapsed !== "boolean"))) {
      return false;
    }
    ids.set(object.id, object);
  }
  for (const object of ids.values()) {
    if (object.kind === "link") {
      if (![object.from, object.to].every((id) => {
        const node = ids.get(id);
        return node && node.kind !== "link";
      })) return false;
      continue;
    }
    const visited = new Set([object.id]);
    let ancestor = object.parentId;
    while (ancestor) {
      const parent = ids.get(ancestor);
      if (visited.has(ancestor) || parent?.kind !== "topic" || visited.size >= 80) return false;
      visited.add(ancestor);
      ancestor = parent.parentId;
    }
  }
  return true;
}

export function boardDescendants(objects: BoardObject[], roots: Iterable<string>) {
  const selected = new Set(roots);
  const children = new Map<string, string[]>();
  for (const object of objects) {
    if (object.kind !== "topic" || !object.parentId) continue;
    const siblings = children.get(object.parentId) ?? [];
    siblings.push(object.id);
    children.set(object.parentId, siblings);
  }
  for (const id of selected) for (const child of children.get(id) ?? []) selected.add(child);
  return selected;
}

// Deleting a branch removes its descendants and any connector with a missing endpoint.
export function removeBoardObjects(objects: BoardObject[], selection: string[]) {
  const removed = boardDescendants(objects, selection);
  return objects.filter((object) => !removed.has(object.id) &&
    (object.kind !== "link" || (!removed.has(object.from) && !removed.has(object.to))));
}

function placed(node: BoardNode, x = node.x, y = node.y): PlacedNode {
  const [width, height] = SIZE[node.kind];
  return { ...node, x, y, width, height };
}

// Lay out one tree from its root anchor. Freeform objects keep their original coordinates.
function placeNodes(objects: BoardObject[]) {
  const nodes = new Map<string, PlacedNode>();
  const children = new Map<string, BoardNode[]>();
  for (const object of objects) {
    if (object.kind === "link" || !object.parentId) continue;
    const siblings = children.get(object.parentId) ?? [];
    siblings.push(object);
    children.set(object.parentId, siblings);
  }
  const rowSpan = new Map<string, number>();
  function measure(node: BoardNode): number {
    const span = node.collapsed ? 1 : (children.get(node.id) ?? []).reduce((sum, child) => sum + measure(child), 0);
    rowSpan.set(node.id, span || 1);
    return span || 1;
  }
  function placeTree(node: BoardNode, x: number, y: number) {
    nodes.set(node.id, placed(node, x, y));
    if (node.collapsed) return;
    let cursor = y - ((rowSpan.get(node.id) ?? 1) * 82) / 2;
    for (const child of children.get(node.id) ?? []) {
      const height = (rowSpan.get(child.id) ?? 1) * 82;
      placeTree(child, x + 202, cursor + height / 2);
      cursor += height;
    }
  }
  for (const object of objects) {
    if (object.kind === "link" || object.parentId) continue;
    if (object.kind === "topic") {
      measure(object);
      placeTree(object, object.x, object.y);
    } else {
      nodes.set(object.id, placed(object));
    }
  }
  return nodes;
}

function edgePort(node: PlacedNode, toward: Point): Point {
  const dx = toward.x - node.x;
  const dy = toward.y - node.y;
  if (!dx && !dy) return { x: node.x + node.width / 2, y: node.y };
  const ratio = node.kind === "decision"
    ? 1 / (Math.abs(dx) / (node.width / 2) + Math.abs(dy) / (node.height / 2))
    : Math.min(node.width / 2 / Math.abs(dx), node.height / 2 / Math.abs(dy));
  return { x: node.x + dx * ratio, y: node.y + dy * ratio };
}

// Anchor arrows to the shape perimeter and route self-loops outside the shape.
function placeLink(link: BoardLink, source: PlacedNode, target: PlacedNode): PlacedLink {
  const { id, text: label } = link;
  if (source.id === target.id) {
    const from = { x: source.x + source.width / 2, y: source.y };
    const to = { x: source.x, y: source.y - source.height / 2 };
    const first = { x: from.x + 90, y: from.y - 105 };
    const second = { x: to.x + 35, y: to.y - 105 };
    return { id, label, center: { x: first.x - 24, y: second.y + 38 }, controls: [first, second, from, to],
      path: `M ${from.x} ${from.y} C ${first.x} ${first.y} ${second.x} ${second.y} ${to.x} ${to.y}` };
  }
  const from = edgePort(source, target);
  const to = edgePort(target, source);
  const center = { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 - 10 };
  return { id, label, center, controls: [from, to], path: `M ${from.x} ${from.y} L ${to.x} ${to.y}` };
}

export function boardScene(objects: BoardObject[]) {
  const nodes = placeNodes(objects);
  const links: PlacedLink[] = [];
  for (const node of nodes.values()) {
    const parent = node.parentId && nodes.get(node.parentId);
    if (!parent) continue;
    const from = parent.x + parent.width / 2;
    const to = node.x - node.width / 2;
    const mid = (from + to) / 2;
    links.push({ id: `branch:${node.id}`, branch: true, label: "", center: node, controls: [],
      path: `M ${from} ${parent.y} C ${mid} ${parent.y} ${mid} ${node.y} ${to} ${node.y}` });
  }
  for (const object of objects) {
    if (object.kind !== "link") continue;
    const source = nodes.get(object.from);
    const target = nodes.get(object.to);
    if (source && target) links.push(placeLink(object, source, target));
  }
  return { nodes: [...nodes.values()], links };
}

// Include offscreen shapes, connector controls, and text when fitting or exporting.
export function boardBounds(scene: ReturnType<typeof boardScene>): Frame {
  const points = scene.nodes.flatMap(({ x, y, width, height }) => [
    { x: x - width / 2, y: y - height / 2 }, { x: x + width / 2, y: y + height / 2 },
  ]);
  for (const link of scene.links) {
    points.push(...link.controls);
    if (link.label) {
      const half = Math.min(link.label.length, 44) * 4;
      points.push({ x: link.center.x - half, y: link.center.y - 18 }, { x: link.center.x + half, y: link.center.y + 10 });
    }
  }
  if (!points.length) return { x: 0, y: 0, width: 640, height: 400 };
  const left = Math.min(...points.map((point) => point.x));
  const top = Math.min(...points.map((point) => point.y));
  const right = Math.max(...points.map((point) => point.x));
  const bottom = Math.max(...points.map((point) => point.y));
  return { x: left - 32, y: top - 32, width: right - left + 64, height: bottom - top + 64 };
}

export function boardViewBox(frame: Frame) {
  return [frame.x, frame.y, frame.width, frame.height].join(" ");
}
