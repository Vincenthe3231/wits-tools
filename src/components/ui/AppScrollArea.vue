<!-- Provides a reusable arrowless scrollbar through the Reka ScrollArea primitives. -->
<script setup lang="ts">
import { ScrollAreaRoot, ScrollAreaScrollbar, ScrollAreaThumb, ScrollAreaViewport } from "reka-ui";

withDefaults(defineProps<{ orientation?: "vertical" | "horizontal"; maxHeight?: string; disabled?: boolean }>(), {
  orientation: "vertical",
});
</script>

<template>
  <ScrollAreaRoot class="app-scroll-area" type="auto">
    <ScrollAreaViewport class="app-scroll-viewport" :style="{ maxHeight }">
      <slot />
    </ScrollAreaViewport>
    <ScrollAreaScrollbar v-if="!disabled" class="app-scrollbar" :orientation="orientation" contenteditable="false">
      <ScrollAreaThumb class="app-scroll-thumb" />
    </ScrollAreaScrollbar>
  </ScrollAreaRoot>
</template>

<style>
/* The viewport handles scrolling while the custom track draws only a draggable thumb. */
.app-scroll-area {
  position: relative;
  min-width: 0;
  overflow: hidden;
}

.app-scroll-viewport {
  width: 100%;
}

.app-scrollbar {
  display: flex;
  border-radius: 999px;
  background: var(--surface-selected);
  touch-action: none;
  user-select: none;
}

.app-scrollbar[data-orientation="vertical"] {
  width: 0.5rem;
}

.app-scrollbar[data-orientation="horizontal"] {
  height: 0.5rem;
}

.app-scroll-thumb {
  /* Keep the proportional width or height calculated by Reka. */
  flex: none;
  border-radius: 999px;
  background: var(--accent-strong);
  cursor: grab;
}

.app-scroll-thumb:active {
  cursor: grabbing;
}

.app-scroll-thumb[data-state="hidden"] {
  visibility: hidden;
}

@media (forced-colors: active) {
  .app-scrollbar {
    border: 1px solid CanvasText;
  }

  .app-scroll-thumb {
    background: CanvasText;
  }
}
</style>
