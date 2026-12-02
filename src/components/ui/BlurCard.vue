<!-- Shares the workspace's translucent card surface across linked and static content. -->
<script setup lang="ts">
import { RouterLink, type RouteLocationRaw } from "vue-router";

// Let a whole card be a native link when it represents a single destination.
withDefaults(defineProps<{ as?: "div" | "section"; to?: RouteLocationRaw }>(), { as: "div" });
</script>

<template>
  <component :is="to ? RouterLink : as" v-bind="to ? { to } : {}" class="workspace-blur-card">
    <slot />
  </component>
</template>

<style scoped>
/* Give the glass a fine rim and a readable solid surface when blur is unavailable. */
.workspace-blur-card {
  border: 1px solid color-mix(in srgb, var(--workspace-highlight) 58%, var(--workspace-edge));
  border-radius: var(--blur-card-radius, 1rem);
  background: var(--surface-toolbar);
  color: var(--text-primary);
  box-shadow: inset 0 1px color-mix(in srgb, var(--workspace-highlight) 55%, transparent),
    var(--blur-card-shadow, 0 0.4rem 1.1rem var(--workspace-shadow));
}

/* Let the backdrop color show through the pane, with a small reflection along its top. */
@supports (backdrop-filter: blur(1px)) {
  .workspace-blur-card {
    background: linear-gradient(
      155deg,
      color-mix(in srgb, var(--surface-toolbar) 54%, transparent),
      color-mix(in srgb, var(--surface-editor) 33%, transparent) 52%,
      color-mix(in srgb, var(--surface-editor) 47%, transparent)
    );
    backdrop-filter: blur(32px) saturate(1.22);
  }
}

@media (prefers-reduced-transparency: reduce) {
  .workspace-blur-card {
    background: var(--surface-toolbar);
    backdrop-filter: none;
  }
}

@media (forced-colors: active) {
  .workspace-blur-card {
    border-color: CanvasText;
    background: Canvas;
    backdrop-filter: none;
    box-shadow: none;
  }
}
</style>
