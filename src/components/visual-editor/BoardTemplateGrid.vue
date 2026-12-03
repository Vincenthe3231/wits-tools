<!-- Shares diagram previews between the full gallery and tool overlays. -->
<script setup lang="ts">
import { computed } from "vue";
import { boardBounds, boardScene, boardViewBox } from "../../utils/visual-editor/board";
import type { BoardTemplate } from "../../utils/visual-editor/board-templates";
import BoardScene from "./BoardScene.vue";

const props = defineProps<{ templates: readonly BoardTemplate[] }>();
const emit = defineEmits<{ choose: [template: BoardTemplate] }>();
const cards = computed(() => props.templates.map((template) => {
  const scene = boardScene(template.build());
  return { template, scene, viewBox: boardViewBox(boardBounds(scene)) };
}));
</script>

<template>
  <div class="board-template-grid">
    <button
      v-for="{ template, scene, viewBox } in cards"
      :key="template.id"
      type="button"
      class="board-template-card"
      @click="emit('choose', template)"
    >
      <svg :viewBox="viewBox" aria-hidden="true"><BoardScene :scene="scene" /></svg>
      <span>{{ template.title }}</span>
    </button>
  </div>
</template>
