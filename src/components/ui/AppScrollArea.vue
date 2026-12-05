<!-- Provides a reusable arrowless scrollbar through the Reka ScrollArea primitives. -->
<script setup lang="ts">
import { computed, useTemplateRef } from "vue";
import { ScrollAreaRoot, ScrollAreaScrollbar, ScrollAreaThumb, ScrollAreaViewport } from "reka-ui";

withDefaults(defineProps<{ orientation?: "vertical" | "horizontal" | "both"; maxHeight?: string; disabled?: boolean; fill?: boolean }>(), {
  orientation: "vertical",
});

// Expose the scrolling element for editor overlays and scroll position restoration.
const emit = defineEmits<{ scroll: [event: Event] }>();
const viewport = useTemplateRef<InstanceType<typeof ScrollAreaViewport>>("viewport");
const viewportElement = computed(() => viewport.value?.viewportElement as HTMLElement | undefined);
defineExpose({ viewportElement });
</script>

<template>
  <ScrollAreaRoot class="app-scroll-area" type="auto">
    <ScrollAreaViewport
      ref="viewport"
      class="app-scroll-viewport"
      :class="{ 'app-scroll-viewport-fill': fill }"
      :style="{ maxHeight, height: fill ? '100%' : undefined }"
      @scroll="emit('scroll', $event)"
    >
      <slot />
    </ScrollAreaViewport>
    <!-- Keep wide tables and long documents navigable when both axes can overflow. -->
    <template v-if="!disabled">
      <ScrollAreaScrollbar v-if="orientation !== 'horizontal'" class="app-scrollbar" orientation="vertical" contenteditable="false">
        <ScrollAreaThumb class="app-scroll-thumb" />
      </ScrollAreaScrollbar>
      <ScrollAreaScrollbar v-if="orientation !== 'vertical'" class="app-scrollbar" orientation="horizontal" contenteditable="false">
        <ScrollAreaThumb class="app-scroll-thumb" />
      </ScrollAreaScrollbar>
    </template>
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

/* Stretch short documents to fill a pane while letting long content size the thumb. */
.app-scroll-viewport-fill > div {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  min-height: 100%;
  /* Override Reka's horizontal content sizing so prose still wraps to the pane. */
  min-width: 0 !important;
}

.app-scrollbar {
  display: flex;
  touch-action: none;
  user-select: none;
}

.app-scrollbar[data-orientation="vertical"] {
  flex-direction: column;
  width: 0.5rem;
}

.app-scrollbar[data-orientation="horizontal"] {
  height: 0.5rem;
}

.app-scroll-thumb {
  /* Keep the proportional width or height calculated by Reka. */
  flex: none;
  border-radius: 999px;
  background: light-dark(var(--surface-selected), var(--accent-strong));
  cursor: grab;
}

.app-scroll-thumb:active {
  cursor: grabbing;
}

.app-scroll-thumb[data-state="hidden"] {
  visibility: hidden;
}

@media (forced-colors: active) {
  .app-scroll-thumb {
    background: CanvasText;
  }
}
</style>
