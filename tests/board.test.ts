/** Covers the mixed Board geometry and the integrity of its persisted graph. */
import { expect, test } from "bun:test";

import { boardBounds, boardLink, boardNode, boardScene, removeBoardObjects, validBoardObjects } from "../src/utils/visual-editor/board";
import { boardPngSizes } from "../src/utils/visual-editor/board-png";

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
  expect(boardScene([{ ...root, collapsed: true }, child, sibling, flow]).nodes).toHaveLength(2);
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
