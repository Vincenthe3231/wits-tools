<!-- Draws shared Board artwork for both the focused canvas and document previews. -->
<script setup lang="ts">
import { computed, useId } from "vue";

import { boardNodeRadius, type PlacedNode, type boardScene } from "../../utils/visual-editor/board";

const props = defineProps<{ scene: ReturnType<typeof boardScene>; selection?: readonly string[]; editing?: string; resizeEdges?: boolean; branchControls?: boolean; branchMotion?: boolean }>();
const arrow = useId();

// Bound text to each shape and keep a readable line count at normal zoom.
function lines(node: PlacedNode) {
  const columns = node.kind === "decision" ? 13 : 19;
  const limit = node.kind === "note" ? 5 : 3;
  const result: string[] = [];
  for (const paragraph of node.text.split("\n")) {
    let line = "";
    for (const word of paragraph.trim().split(/\s+/)) {
      if (line && line.length + word.length + 1 > columns) {
        result.push(line);
        line = "";
      }
      const letters = Array.from(word);
      while (letters.length > columns) {
        result.push(letters.splice(0, columns).join(""));
      }
      line += (line ? " " : "") + letters.join("");
    }
    result.push(line);
  }
  if (result.length > limit || result.some((line) => line.length > columns)) {
    return result.slice(0, limit).map((line, index) => index === limit - 1 || line.length > columns
      ? line.slice(0, columns - 1) + "…" : line);
  }
  return result;
}

// Use the same wrapped topic lines that determine layout and export bounds.
const pieces = computed(() => props.scene.nodes.map((node) => ({ node, label: node.topicLines ?? lines(node) })));
const diamond = ({ width, height }: PlacedNode) =>
  `0,${-height / 2} ${width / 2},0 0,${height / 2} ${-width / 2},0`;
</script>

<template>
  <TransitionGroup tag="g" class="board-artwork" name="disclosure" :css="branchMotion">
    <!-- IDs remain unique when several boards appear in the same document. -->
    <defs key="definitions">
      <marker :id="arrow" markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto" viewBox="0 0 8 8">
        <path class="board-arrowhead" d="M0 0 8 4 0 8 2 4Z" />
      </marker>
    </defs>
    <g v-for="link in scene.links" :key="link.id" :data-board-object="link.branch ? undefined : link.id">
      <path v-if="!link.branch" :d="link.path" class="board-link-hit" />
      <path v-if="branchControls && link.branch" :d="link.path" class="board-branch-hit" :data-branch-parent="link.branchParentId" />
      <path
        :d="link.path"
        class="board-link"
        :class="{ 'board-link-selected': selection?.includes(link.id), 'board-branch': link.branch }"
        :marker-end="link.arrow === false || (link.branch && !link.arrow) ? undefined : `url(#${arrow})`"
      />
      <text v-if="link.label && editing !== link.id" :x="link.center.x" :y="link.center.y" class="board-link-label">
        {{ link.label.length > 44 ? link.label.slice(0, 43) + "…" : link.label }}
      </text>
    </g>
    <g
      v-for="{ node, label } in pieces"
      :key="node.id"
      :transform="`translate(${node.x} ${node.y})`"
      :data-board-object="node.id"
      :data-topic-role="node.topicRole"
      :class="['board-piece', `board-piece-${node.kind}`, `board-fill-${node.fill}`, { 'board-piece-selected': selection?.includes(node.id) }]"
    >
      <title>{{ node.text || "Empty text" }}</title>
      <polygon v-if="node.kind === 'decision'" :points="diamond(node)" class="board-piece-outline" />
      <rect
        v-else
        :x="-node.width / 2"
        :y="-node.height / 2"
        :width="node.width"
        :height="node.height"
        :rx="boardNodeRadius(node)"
        class="board-piece-outline"
      />
      <template v-if="editing !== node.id">
        <text
          v-for="(line, index) in label"
          :key="index"
          class="board-piece-label"
          :y="(index - (label.length - 1) / 2) * 16 + 5"
        >{{ line }}</text>
      </template>
      <text v-if="node.collapsed && !branchControls" :x="node.width / 2 - 10" y="5" class="board-collapsed">+</text>
      <!-- The transparent stroke follows the actual outline, including diamonds and rounded ends. -->
      <template v-if="resizeEdges && ['start', 'process', 'decision'].includes(node.kind)">
        <polygon v-if="node.kind === 'decision'" :points="diamond(node)" class="board-resize-edge" />
        <rect
          v-else
          :x="-node.width / 2"
          :y="-node.height / 2"
          :width="node.width"
          :height="node.height"
          :rx="node.kind === 'start' ? node.height / 2 : 9"
          class="board-resize-edge"
        />
      </template>
    </g>
  </TransitionGroup>
</template>
