/** Covers the mixed Board geometry and the integrity of its persisted graph. */
import { expect, test } from "bun:test";

import { BOARD_LINE_STYLES, boardAttachment, boardBounds, boardDescendants, boardLink, boardNode, boardScene, moveBoardSelection, moveTopicSibling, removeBoardObjects, validBoardObjects } from "../src/utils/visual-editor/board";
import { boardPngSizes } from "../src/utils/visual-editor/board-png";
import { boardTemplates, placeBoardTemplate } from "../src/utils/visual-editor/board-templates";

// Tree layout only changes its own branches and collapses them without removing their data.
test("reflows and collapses a mind map without moving neighbouring freeform objects", () => {
  const root = boardNode("topic", { x: 0, y: 0 });
  const child = { ...boardNode("topic", { x: 0, y: 0 }), parentId: root.id };
  const sibling = { ...boardNode("topic", { x: 0, y: 0 }), parentId: root.id };
  const flow = boardNode("decision", { x: -160, y: 130 });
  const initial = boardScene([root, child, flow]);
  const expanded = boardScene([root, child, sibling, flow]);
  expect(expanded.nodes.find((node) => node.id === child.id)?.y).not.toBe(initial.nodes.find((node) => node.id === child.id)?.y);
  expect(expanded.nodes.find((node) => node.id === flow.id)).toEqual(initial.nodes.find((node) => node.id === flow.id));
  expect(expanded.links.map((link) => link.branchParentId)).toEqual([root.id, root.id]);
  const collapsed = boardScene([{ ...root, collapsed: true }, child, sibling, flow]);
  expect(collapsed.nodes).toHaveLength(2);
  expect(collapsed.links).toHaveLength(0);
});

test("counts descendants across sibling branches and excludes the parent and other trees", () => {
  const root = boardNode("topic", { x: 0, y: 0 });
  const otherRoot = boardNode("topic", { x: 0, y: 0 });
  const child = (parentId: string) => ({ ...boardNode("topic", { x: 0, y: 0 }), parentId });
  const branches = [child(root.id), child(root.id), child(root.id)];
  const leaves = branches.flatMap((branch) => [child(branch.id), child(branch.id)]);
  const objects = [root, otherRoot, ...branches, ...leaves, child(otherRoot.id)];
  expect(boardDescendants(objects, [root.id]).size - 1).toBe(9);
  expect(boardDescendants(objects, [branches[0].id]).size - 1).toBe(2);
});

test("dragging a child topic moves its subtree without detaching it", () => {
  const root = boardNode("topic", { x: 0, y: 0 });
  const child = { ...boardNode("topic", { x: 0, y: 0 }), parentId: root.id };
  const grandchild = { ...boardNode("topic", { x: 0, y: 0 }), parentId: child.id };
  const start = [root, child, grandchild];
  const moved = moveBoardSelection(start, [child.id, grandchild.id], { x: 10, y: -14 });
  expect(moved[1]).toMatchObject({ parentId: root.id, topicOffset: { x: 10, y: -14 } });
  expect(moved[2]).toBe(grandchild);
  const saved = JSON.parse(JSON.stringify(moved));
  expect(validBoardObjects(saved)).toBe(true);
  const before = boardScene(start);
  const after = boardScene(saved);
  expect(after.links.map((link) => link.branchParentId)).toEqual([root.id, child.id]);
  for (const index of [1, 2]) {
    expect(after.nodes[index].x - before.nodes[index].x).toBe(10);
    expect(after.nodes[index].y - before.nodes[index].y).toBe(-14);
  }
});

test("round-trips the four line styles on free connectors and mind map branches", () => {
  const source = boardNode("process", { x: 0, y: 0 });
  const target = boardNode("process", { x: 450, y: 200 });
  const root = boardNode("topic", { x: 0, y: 400 });
  const child = { ...boardNode("topic", { x: 0, y: 0 }), parentId: root.id, topicOffset: { x: 0, y: 40 } };
  for (const { value } of BOARD_LINE_STYLES) {
    const link = { ...boardLink(source.id, target.id), lineStyle: value };
    const saved = JSON.parse(JSON.stringify([source, target, root, { ...child, lineStyle: value }, link]));
    expect(validBoardObjects(saved)).toBe(true);
    const [branch, connector] = boardScene(saved).links;
    expect(branch.arrow).toBe(value !== "line");
    expect(connector.arrow).toBe(value !== "line");
    if (value === "curve") {
      expect(branch.path).toContain(" C ");
      expect(connector.path).toContain(" C ");
    } else if (value === "elbow") {
      expect(branch.path).toContain(" V ");
      expect(connector.controls.length).toBeGreaterThan(2);
    } else {
      expect(branch.path).toContain(" L ");
      expect(connector.controls).toHaveLength(2);
    }
  }
});

test("keeps free and attached endpoints distinct through all four line styles and a save round trip", () => {
  const start = { x: 13, y: 29 };
  const end = { x: 230, y: 170 };
  const node = boardNode("process", { x: 460, y: 270 });
  for (const { value } of BOARD_LINE_STYLES) {
    const free = { ...boardLink(start, end), lineStyle: value };
    const outgoing = { ...boardLink(node.id, end), lineStyle: value };
    const incoming = { ...boardLink(start, node.id), lineStyle: value };
    const saved = JSON.parse(JSON.stringify([node, free, outgoing, incoming]));
    expect(validBoardObjects(saved)).toBe(true);
    const [freeLine, outgoingLine, incomingLine] = boardScene(saved).links;
    expect(freeLine.controls[0]).toEqual(start);
    expect(freeLine.controls.at(-1)).toEqual(end);
    expect(outgoingLine.controls.at(-1)).toEqual(end);
    expect(incomingLine.controls[0]).toEqual(start);
    expect(removeBoardObjects(saved, [node.id])).toEqual([free]);
  }
  expect(validBoardObjects([boardLink({ x: Infinity, y: 0 }, end)])).toBe(false);
});

test("keeps off-center node attachments through style changes, moves, resizing and reload", () => {
  const source = { ...boardNode("process", { x: 100, y: 100 }), width: 200, height: 100 };
  const target = { ...boardNode("process", { x: 440, y: 360 }), width: 200, height: 100 };
  const [first, second] = boardScene([source, target]).nodes;
  const start = { x: 143, y: 50 };
  const end = { x: 340, y: 383 };
  const from = boardAttachment(first, { x: start.x, y: start.y - 4 });
  const to = boardAttachment(second, { x: end.x + 4, y: end.y });
  for (const { value } of BOARD_LINE_STYLES) {
    const link = { ...boardLink(from, to), lineStyle: value };
    const saved = JSON.parse(JSON.stringify([source, target, link]));
    expect(validBoardObjects(saved)).toBe(true);
    expect(boardScene(saved).links[0].controls[0]).toEqual(start);
    expect(boardScene(saved).links[0].controls.at(-1)).toEqual(end);
    const changed = boardScene([{ ...source, x: 120, y: 110, width: 400 }, target, link]).links[0];
    expect(changed.controls[0]).toEqual({ x: 206, y: 60 });
    expect(changed.controls.at(-1)).toEqual(end);
    expect(removeBoardObjects(saved, [source.id])).toEqual([target]);
  }
});

// Saved ports stay fixed to the selected sides when nodes move or the route grows bends.
test("pins a connector to its chosen sides across moves and manual bends", () => {
  const source = boardNode("topic", { x: 100, y: 100 });
  const target = { ...boardNode("process", { x: 400, y: 300 }), width: 200, height: 120 };
  const link = { ...boardLink(source.id, target.id), fromPort: "above" as const, toPort: "right" as const };
  const first = boardScene([source, target, link]);
  const start = first.nodes[0];
  expect(first.links[0].controls[0]).toEqual({ x: 100, y: 100 - start.height / 2 });
  expect(first.links[0].controls.slice(-1)[0]).toEqual({ x: 500, y: 300 });
  const persisted = JSON.parse(JSON.stringify([source, { ...target, y: 460 }, { ...link, bends: [{ x: 620, y: 45 }] }]));
  expect(validBoardObjects(persisted)).toBe(true);
  expect(boardScene(persisted).links[0].controls.slice(-1)[0]).toEqual({ x: 500, y: 460 });
  expect(validBoardObjects([source, target, { ...link, toPort: "center" }])).toBe(false);
});

// A blocked route must remain orthogonal and keep its manual points across a document round trip.
test("routes around resized flowchart obstacles and retains explicit bends", () => {
  const start = boardNode("start", { x: 0, y: 0 });
  const end = boardNode("start", { x: 600, y: 0 });
  const obstacle = { ...boardNode("process", { x: 300, y: 0 }), width: 200, height: 130 };
  const link = boardLink(start.id, end.id);
  const automatic = boardScene([start, end, obstacle, link]).links[0];
  expect(automatic.controls.some((point) => Math.abs(point.y) > 65)).toBe(true);
  expect(automatic.controls.slice(1).every((point, index) =>
    point.x === automatic.controls[index].x || point.y === automatic.controls[index].y)).toBe(true);
  const saved = [start, end, obstacle, { ...link, bends: [{ x: 272, y: -165 }, { x: 395, y: -185 }] }];
  const loaded = JSON.parse(JSON.stringify(saved));
  expect(validBoardObjects(loaded)).toBe(true);
  expect(boardScene(loaded).links[0].path).toEqual(boardScene(saved).links[0].path);
  expect(boardScene(loaded).links[0].controls).toContainEqual({ x: 272, y: -165 });
});

// Each gallery insertion has fresh IDs, with references contained inside its own copy.
test("inserts independent and valid copies of every Board template", () => {
  for (const template of boardTemplates) {
    const first = placeBoardTemplate(template, { x: 0, y: 0 });
    const second = placeBoardTemplate(template, { x: 1600, y: 10 });
    expect(validBoardObjects([...first, ...second])).toBe(true);
    expect(validBoardObjects(first)).toBe(true);
    expect(validBoardObjects(second)).toBe(true);
    expect(boardBounds(boardScene(second)).x).toBeGreaterThan(1500);
  }
});

// Long descendants determine branch spacing and stay intact when a sibling branch moves.
test("lays out long topic labels and reorders a branch with its descendants", () => {
  const root = boardNode("topic", { x: 80, y: 180 });
  const first = { ...boardNode("topic", { x: 0, y: 0 }, "First"), parentId: root.id };
  const second = { ...boardNode("topic", { x: 0, y: 0 }, "Second"), parentId: root.id };
  const long = "需求整理与团队协作".repeat(20);
  const leaf = { ...boardNode("topic", { x: 0, y: 0 }, long), parentId: first.id };
  const other = { ...boardNode("topic", { x: 0, y: 0 }, long), parentId: second.id };
  const objects = [root, first, second, leaf, other];
  const [main, branch, a, , b] = boardScene(objects).nodes;
  expect([main.topicRole, branch.topicRole, a.topicRole]).toEqual(["root", "branch", "leaf"]);
  expect(a.topicLines?.join("")).toBe(long);
  expect(a.y + a.height / 2).toBeLessThan(b.y - b.height / 2);
  const reordered = moveTopicSibling(objects, first.id, 1)!;
  expect(validBoardObjects(reordered)).toBe(true);
  expect(boardScene(reordered).nodes.map(({ id }) => id)).toEqual([root.id, second.id, other.id, first.id, leaf.id]);
  const folded = boardScene(reordered.map((node) => node.id === first.id ? { ...node, collapsed: true } : node));
  expect(folded.nodes.some(({ id }) => id === leaf.id)).toBe(false);
});

// Explicit flowchart loops are valid, while cyclic trees and dangling connectors are invalid.
test("validates cycles by diagram kind and includes an offscreen loop in fit bounds", () => {
  const start = boardNode("start", { x: -240, y: -110 });
  const loop = boardLink(start.id, start.id);
  expect(validBoardObjects([start, loop])).toBe(true);
  expect(boardBounds(boardScene([start, loop])).y).toBeLessThan(-220);
  expect(validBoardObjects([loop])).toBe(false);
  const root = boardNode("topic", { x: 0, y: 0 });
  const child = { ...boardNode("topic", { x: 0, y: 0 }), parentId: root.id };
  expect(validBoardObjects([{ ...root, parentId: child.id }, child])).toBe(false);
  expect(removeBoardObjects([root, child, start, boardLink(child.id, start.id)], [root.id])).toEqual([start]);
});

// Larger Boards still get a whole-scene export within the canvas pixel budget.
test("offers four-times PNG density and caps overlarge dimensions", () => {
  expect(boardPngSizes({ x: 0, y: 0, width: 800, height: 600 }).map(({ width, height }) => [width, height]))
    .toEqual([[800, 600], [3200, 2400]]);
  const [largest] = boardPngSizes({ x: -2000, y: 0, width: 12000, height: 9000 });
  expect(largest.width).toBeLessThanOrEqual(8192);
  expect(largest.width * largest.height).toBeLessThanOrEqual(32_000_000);
});
