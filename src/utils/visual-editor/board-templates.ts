/** Builds independent, editable examples from the same objects used by the Board canvas. */
import { boardBounds, boardLink, boardNode, boardScene, type BoardObject, type BoardShape, type Point } from "./board";

type Topic = [label: string, children?: Topic[]];
type Step = [kind: BoardShape, label: string, x: number, y: number];
type Edge = [from: number, to: number, label?: string];

// Generate fresh IDs for every application, including internal branch and connector references.
function mindMap(label: string, branches: Topic[], balanced = false) {
  const root = { ...boardNode("topic", { x: 0, y: 0 }, label), layout: balanced ? "balanced" as const : "right" as const };
  const objects: BoardObject[] = [root];
  function add(nodes: Topic[], parentId: string) {
    for (const [label, children] of nodes) {
      const branch = { ...boardNode("topic", { x: 0, y: 0 }, label), parentId,
        fill: children ? "mist" as const : "paper" as const };
      objects.push(branch);
      if (children) add(children, branch.id);
    }
  }
  add(branches, root.id);
  return objects;
}

function flowchart(steps: Step[], edges: Edge[]) {
  const nodes = steps.map(([kind, label, x, y]) => boardNode(kind, { x, y }, label));
  return [...nodes, ...edges.map(([from, to, label]) => ({ ...boardLink(nodes[from].id, nodes[to].id), text: label ?? "" }))];
}

// Each seed has original labels that users can edit directly after inserting it.
export const boardTemplates = [
  { id: "brainstorm", title: "Brainstorming", category: "Mind maps", build: () => mindMap("Explore an idea", [
    ["Context", [["Who is affected?"], ["What changed?"]]], ["Possibilities", [["Quick win"], ["Longer-term idea"]]],
    ["Follow-up", [["Choose a test"], ["Assign an owner"]]],
  ], true) },
  { id: "project", title: "Project planning", category: "Mind maps", build: () => mindMap("Project kickoff", [
    ["Scope", [["Objective"], ["Deliverables"]]], ["Schedule", [["Milestones"], ["Dependencies"]]],
    ["Delivery", [["Owners"], ["Risks"]]],
  ]) },
  { id: "event", title: "Event planning", category: "Mind maps", build: () => mindMap("Plan an event", [
    ["Logistics", [["Venue", [["Capacity"], ["Accessibility"]]], ["Catering"]]],
    ["Audience", [["Invitations"], ["Registration"]]], ["Programme", [["Speakers"], ["Rehearsal"]]],
  ]) },
  { id: "okr", title: "Objectives and key results", category: "Mind maps", build: () => mindMap("Quarterly objectives", [
    ["Improve onboarding", [["Time to first success"], ["Activation rate"]]],
    ["Improve retention", [["Repeat usage"], ["Feedback sessions"]]],
    ["Initiatives", [["Prototype"], ["Measure impact"]]],
  ], true) },
  { id: "process", title: "Step-by-step process", category: "Flowcharts", build: () => flowchart([
    ["start", "Start", 0, 0], ["process", "Gather inputs", 250, 0],
    ["process", "Complete work", 500, 0], ["start", "Finish", 750, 0],
  ], [[0, 1], [1, 2], [2, 3]]) },
  { id: "approval", title: "Approval with rework", category: "Flowcharts", build: () => flowchart([
    ["start", "Submit request", 0, 0], ["process", "Review", 245, 0],
    ["decision", "Approved?", 490, 0], ["start", "Publish", 735, 0], ["process", "Revise", 490, 210],
  ], [[0, 1], [1, 2], [2, 3, "Yes"], [2, 4, "No"], [4, 1, "Resubmit"]]) },
] as const;

export type BoardTemplate = typeof boardTemplates[number];

// Position a template from its visible bounds, including left-facing branches and routes.
export function placeBoardTemplate(template: BoardTemplate, point: Point) {
  const objects = template.build();
  const bounds = boardBounds(boardScene(objects));
  const dx = point.x - bounds.x;
  const dy = point.y - bounds.y;
  return objects.map((object) => object.kind === "link" ? object : { ...object, x: object.x + dx, y: object.y + dy });
}
