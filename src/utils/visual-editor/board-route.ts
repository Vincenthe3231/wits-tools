/** Routes flowchart connectors through shape ports and around obstacles. */
import type { PlacedNode, Point } from "./board";

const CLEARANCE = 18;
export type BoardRoutePin = { pin: Point; exit: Point };

// Port names persist independently of the shape's current position and dimensions.
export const BOARD_PORTS = [
  { name: "above", dx: 0, dy: -1, angle: -90 }, { name: "right", dx: 1, dy: 0, angle: 0 },
  { name: "below", dx: 0, dy: 1, angle: 90 }, { name: "left", dx: -1, dy: 0, angle: 180 },
] as const;
export type BoardPort = typeof BOARD_PORTS[number]["name"];

// Side midpoints land correctly on rectangles, diamonds, and rounded endpoints.
export function boardPorts(node: PlacedNode) {
  return BOARD_PORTS.map(({ name, dx, dy, angle }) => {
    const pin = { x: node.x + dx * node.width / 2, y: node.y + dy * node.height / 2 };
    return { name, dx, dy, angle, pin, exit: { x: pin.x + dx * CLEARANCE, y: pin.y + dy * CLEARANCE } };
  });
}

const distance = (a: Point, b: Point) => Math.abs(a.x - b.x) + Math.abs(a.y - b.y);

// Test the interior, leaving routes along the edge of a clearance box available.
function crosses(a: Point, b: Point, box: PlacedNode) {
  const left = box.x - box.width / 2 - 8;
  const right = box.x + box.width / 2 + 8;
  const top = box.y - box.height / 2 - 8;
  const bottom = box.y + box.height / 2 + 8;
  return a.x === b.x
    ? a.x > left && a.x < right && Math.max(a.y, b.y) > top && Math.min(a.y, b.y) < bottom
    : a.y > top && a.y < bottom && Math.max(a.x, b.x) > left && Math.min(a.x, b.x) < right;
}

// Remove duplicate and redundant vertices without changing the drawn path.
function simplify(points: Point[]) {
  const result: Point[] = [];
  for (const point of points) {
    const last = result[result.length - 1];
    if (last && !distance(last, point)) continue;
    const previous = result[result.length - 2];
    if (previous && last && distance(previous, point) === distance(previous, last) + distance(last, point) &&
        (previous.x === point.x || previous.y === point.y)) result.pop();
    result.push(point);
  }
  return result;
}

export function orthogonalRoute(source: Point | PlacedNode, target: Point | PlacedNode, nodes: PlacedNode[],
  bends?: Point[], fromPort?: BoardPort, toPort?: BoardPort, anchors?: { from?: BoardRoutePin; to?: BoardRoutePin }) {
  const ports = (point: Point | PlacedNode, port?: BoardPort) => "id" in point
    ? boardPorts(point).filter(({ name }) => !port || name === port) : [{ pin: point, exit: point }];
  const starts = anchors?.from ? [anchors.from] : ports(source, fromPort);
  const ends = anchors?.to ? [anchors.to] : ports(target, toPort);
  // Explicit waypoints are retained verbatim. Orthogonal segments bridge the saved points.
  if (bends?.length) {
    const nearest = (options: typeof starts, point: Point) =>
      options.reduce((best, next) => distance(best.pin, point) <= distance(next.pin, point) ? best : next);
    const from = nearest(starts, bends[0]);
    const to = nearest(ends, bends[bends.length - 1]);
    const all = [from.exit, ...bends, to.exit];
    const route: Point[] = [from.pin, all[0]];
    for (let index = 1; index < all.length; index += 1) {
      route.push({ x: all[index].x, y: all[index - 1].y }, all[index]);
    }
    return simplify([...route, to.pin]);
  }

  // Test elbows and lanes beside the nearest obstacles, then prefer a clear and short route.
  const obstacles = nodes.filter((node) => node !== source && node !== target);
  const startingObstacles = "id" in target ? [target, ...obstacles] : obstacles;
  const endingObstacles = "id" in source ? [source, ...obstacles] : obstacles;
  const middle = { x: (source.x + target.x) / 2, y: (source.y + target.y) / 2 };
  const boxes = [source, target, ...obstacles.slice().sort((a, b) => distance(a, middle) - distance(b, middle)).slice(0, 6)]
    .filter((point): point is PlacedNode => "id" in point);
  const xs = boxes.flatMap((box) => [box.x - box.width / 2 - CLEARANCE, box.x + box.width / 2 + CLEARANCE]);
  const ys = boxes.flatMap((box) => [box.y - box.height / 2 - CLEARANCE, box.y + box.height / 2 + CLEARANCE]);
  let best: Point[] = [];
  let score = Infinity;
  for (const from of starts) for (const to of ends) {
    const a = from.exit;
    const b = to.exit;
    const candidates = [
      ...[a.x, b.x, (a.x + b.x) / 2, ...xs].map((x) => [{ x, y: a.y }, { x, y: b.y }]),
      ...[(a.y + b.y) / 2, ...ys].map((y) => [{ x: a.x, y }, { x: b.x, y }]),
    ];
    for (const middle of candidates) {
      const route = [from.pin, a, ...middle, b, to.pin];
      let cost = 0;
      for (let index = 1; index < route.length; index += 1) {
        const p = route[index - 1];
        const q = route[index];
        if (!distance(p, q)) continue;
        const blockers = index === 1 ? startingObstacles : index === route.length - 1 ? endingObstacles : nodes;
        cost += distance(p, q);
        for (const box of blockers) {
          if (crosses(p, q, box)) cost += 100_000;
          if (cost >= score) break;
        }
        if (cost >= score) break;
      }
      if (cost >= score) continue;
      const compact = simplify(route);
      cost += compact.length * 10;
      if (cost < score) {
        best = compact;
        score = cost;
      }
    }
  }
  return best;
}
