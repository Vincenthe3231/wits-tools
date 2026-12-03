<!-- Shows a non-editing Board preview and opens its focused canvas. -->
<script setup lang="ts">
import { computed } from "vue";
import { NodeViewWrapper, nodeViewProps } from "@tiptap/vue-3";

import BoardScene from "./BoardScene.vue";
import { boardBounds, boardScene, boardViewBox, type BoardObject } from "../../utils/visual-editor/board";

const props = defineProps(nodeViewProps);
const objects = computed(() => props.node.attrs.objects as BoardObject[]);
const scene = computed(() => boardScene(objects.value));
const view = computed(() => boardViewBox(boardBounds(scene.value)));
const hasArtwork = computed(() => Boolean(scene.value.nodes.length || scene.value.links.length));
</script>

<template>
  <!-- Double-click the drawing or use its keyboard-accessible edit action. -->
  <NodeViewWrapper
    class="board-preview"
    :class="{ 'board-preview-blank': !hasArtwork }"
    :data-board-preview="node.attrs.id"
    contenteditable="false"
    @dblclick="extension.options.openBoard(node.attrs.id)"
  >
    <svg v-if="hasArtwork" class="board-preview-art" :viewBox="view" role="img" aria-label="Board diagram">
      <BoardScene :scene="scene" />
    </svg>
    <button type="button" class="board-edit-button" @click="extension.options.openBoard(node.attrs.id)">
      {{ hasArtwork ? "Edit board" : "Open board" }}
    </button>
  </NodeViewWrapper>
</template>
