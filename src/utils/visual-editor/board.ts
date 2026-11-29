/** Owns persisted Board objects and the geometry shared by editing, previews, and exports. */
/// <reference lib="es2022.intl" />
import { BOARD_PORTS, orthogonalRoute, type BoardPort } from "./board-route";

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
  layout?: "right" | "balanced";
  width?: number;
  height?: number;
};
export type BoardLink = { id: string; kind: "link"; from: string; to: string; text: string; bends?: Point[]; fromPort?: BoardPort; toPort?: BoardPort };
export type BoardObject = BoardNode | BoardLink;
export type PlacedNode = BoardNode & Frame & { topicRole?: "root" | "branch" | "leaf"; topicLines?: string[]; topicSide?: -1 | 1 };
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
export function flowShape(kind: BoardShape) {
  return kind === "start" || kind === "process" || kind === "decision";
}

const validCoordinate = (value: unknown) => typeof value === "number" && Number.isFinite(value) && Math.abs(value) < 1_000_000;
const validDimension = (value: unknown) => typeof value === "number" && Number.isFinite(value) && value >= 56 && value <= 800;

// Optional geometry keeps existing Board files readable.
export function validBoardObjects(value: unknown): value is BoardObject[] {
  if (!Array.isArray(value) || value.length > 2000) return false;
  const ids = new Map<string, BoardObject>();
  for (const object of value) {
    if (!object || typeof object.id !== "string" || !object.id || object.id.length > 120 ||
        ids.has(object.id) || typeof object.text !== "string" || object.text.length > 280) return false;
    if (object.kind === "link") {
      if (typeof object.from !== "string" || typeof object.to !== "string" ||
          [object.fromPort, object.toPort].some((port) => port !== undefined && !BOARD_PORTS.some(({ name }) => name === port)) ||
          (object.bends !== undefined && (!Array.isArray(object.bends) || object.bends.length > 16 ||
            object.bends.some((point: Point) => !point || !validCoordinate(point.x) || !validCoordinate(point.y))))) return false;
    } else if (!SHAPES.includes(object.kind) || !FILLS.includes(object.fill) ||
        ![object.x, object.y].every(validCoordinate) ||
        (object.layout !== undefined && (object.kind !== "topic" || !["right", "balanced"].includes(object.layout))) ||
        ((object.width !== undefined || object.height !== undefined) && (!flowShape(object.kind) ||
          !validDimension(object.width) || !validDimension(object.height))) ||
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
  return { ...node, x, y, width: node.width ?? width, height: node.height ?? height };
}

const topicSegmenter = new Intl.Segmenter();

// Wrap at word boundaries where possible and keep combined characters intact in long words.
function wrapTopic(text: string) {
  return text.split("\n").flatMap((paragraph) => {
    const lines: string[] = [];
    let line: string[] = [];
    for (const word of paragraph.trim().split(/\s+/)) {
      const letters = [...topicSegmenter.segment(word)].map(({ segment }) => segment);
      if (line.length && line.length + 1 + letters.length > 15) {
        lines.push(line.join(""));
        line = [];
      }
      while (letters.length > 15) lines.push(letters.splice(0, 15).join(""));
      if (line.length) line.push(" ");
      line.push(...letters);
    }
    return [...lines, line.join("")];
  });
}

// Persist sibling order using the existing object order, preserving links and subtree membership.
export function moveTopicSibling(objects: BoardObject[], id: string, direction: -1 | 1) {
  const topic = objects.find((object) => object.id === id);
  if (topic?.kind !== "topic" || !topic.parentId) return;
  const siblings = objects.filter((object) => object.kind === "topic" && object.parentId === topic.parentId);
  const sibling = siblings[siblings.indexOf(topic) + direction];
  if (!sibling) return;
  return objects.map((object) => object === topic ? sibling : object === sibling ? topic : object);
}

// Drop onto a sibling edge to reorder it while leaving descendants attached by ID.
export function placeTopicBeside(objects: BoardObject[], id: string, siblingId: string, after: boolean) {
  const topic = objects.find((object) => object.id === id);
  if (topic?.kind !== "topic" || !topic.parentId || id === siblingId) return;
  const next = objects.filter((object) => object.id !== id);
  const target = next.findIndex((object) => object.id === siblingId && object.kind === "topic" && object.parentId === topic.parentId);
  if (target < 0) return;
  next.splice(target + Number(after), 0, topic);
  return next;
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
  const metrics = new Map<string, { shape: PlacedNode; span: number; childrenHeight: number }>();
  const gap = 26;
  function measure(node: BoardNode): number {
    const descendants = children.get(node.id) ?? [];
    const topicRole = !node.parentId ? "root" : descendants.length ? "branch" : "leaf";
    const topicLines = wrapTopic(node.text);
    const longest = Math.max(...topicLines.map((line) => [...topicSegmenter.segment(line)].length));
    const shape: PlacedNode = { ...node, topicRole, topicLines,
      width: Math.max(topicRole === "root" ? 188 : 144, 36 + longest * 15),
      height: Math.max(topicRole === "root" ? 64 : 46, 24 + topicLines.length * 16),
    };
    const visible = node.collapsed ? [] : descendants;
    const childrenHeight = visible.reduce((sum, child) => sum + measure(child), 0) + gap * Math.max(0, visible.length - 1);
    const span = Math.max(shape.height, childrenHeight);
    metrics.set(node.id, { shape, span, childrenHeight });
    return span;
  }
  // A balanced root splits primary branches while each subtree keeps a single direction.
  function placeTree(node: BoardNode, x: number, y: number, side: -1 | 1 = 1) {
    const { shape, childrenHeight } = metrics.get(node.id)!;
    nodes.set(node.id, { ...shape, x, y, topicSide: side });
    if (node.collapsed) return;
    const branches = children.get(node.id) ?? [];
    const split = !node.parentId && node.layout === "balanced" ? Math.ceil(branches.length / 2) : branches.length;
    for (const [index, group] of [branches.slice(0, split), branches.slice(split)].entries()) {
      const direction = index ? -1 : side;
      const total = split === branches.length ? childrenHeight :
        group.reduce((sum, child) => sum + metrics.get(child.id)!.span, 0) + gap * Math.max(0, group.length - 1);
      let cursor = y - total / 2;
      for (const child of group) {
        const { shape: childShape, span } = metrics.get(child.id)!;
        placeTree(child, x + direction * (shape.width / 2 + 64 + childShape.width / 2), cursor + span / 2, direction);
        cursor += span + gap;
      }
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
function placeLink(link: BoardLink, source: PlacedNode, target: PlacedNode, nodes: PlacedNode[]): PlacedLink {
  const { id, text: label } = link;
  if (link.bends?.length || link.fromPort || link.toPort || (source.id !== target.id && flowShape(source.kind) && flowShape(target.kind))) {
    const controls = orthogonalRoute(source, target, nodes, link.bends, link.fromPort, link.toPort);
    const index = controls.slice(1).reduce((best, point, index) => {
      const length = (a: Point, b: Point) => Math.abs(a.x - b.x) + Math.abs(a.y - b.y);
      return length(point, controls[index]) > length(controls[best], controls[best + 1]) ? index : best;
    }, 0);
    const a = controls[index];
    const b = controls[index + 1] ?? a;
    return { id, label, center: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 - 10 }, controls,
      path: controls.map(({ x, y }, index) => `${index ? "L" : "M"} ${x} ${y}`).join(" ") };
  }
  if (source.id === target.id) {
    const from = { x: source.x + source.width / 2, y: source.y };
    const to = { x: source.x, y: source.y - source.height / 2 };
    const first = { x: from.x + 90, y: from.y - 105 };
    const second = { x: to.x + 35, y: to.y - 105 };
    return { id, label, center: { x: first.x - 24, y: second.y + 38 }, controls: [from, first, second, to],
      path: `M ${from.x} ${from.y} C ${first.x} ${first.y} ${second.x} ${second.y} ${to.x} ${to.y}` };
  }
  const from = edgePort(source, target);
  const to = edgePort(target, source);
  const center = { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 - 10 };
  return { id, label, center, controls: [from, to], path: `M ${from.x} ${from.y} L ${to.x} ${to.y}` };
}

export function boardScene(objects: BoardObject[]) {
  const nodes = placeNodes(objects);
  const shapes = [...nodes.values()];
  const links: PlacedLink[] = [];
  for (const node of nodes.values()) {
    const parent = node.parentId && nodes.get(node.parentId);
    if (!parent) continue;
    const side = node.topicSide ?? 1;
    const from = parent.x + side * parent.width / 2;
    const to = node.x - side * node.width / 2;
    const mid = (from + to) / 2;
    links.push({ id: `branch:${node.id}`, branch: true, label: "", center: node, controls: [],
      path: `M ${from} ${parent.y} C ${mid} ${parent.y} ${mid} ${node.y} ${to} ${node.y}` });
  }
  for (const object of objects) {
    if (object.kind !== "link") continue;
    const source = nodes.get(object.from);
    const target = nodes.get(object.to);
    if (source && target) links.push(placeLink(object, source, target, shapes));
  }
  return { nodes: shapes, links };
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
