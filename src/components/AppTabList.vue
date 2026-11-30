<!-- Shares the sliding selection indicator across tab lists and grouped view switches. -->
<script setup lang="ts">
import { onBeforeUnmount, onMounted, shallowRef, useTemplateRef, type CSSProperties } from "vue";

// A tab with a separate close button can mark its wrapper as the indicator target.
const selected = '[aria-selected="true"], [aria-pressed="true"], [data-tab-selected="true"]';
const list = useTemplateRef<HTMLDivElement>("list");
const thumb = useTemplateRef<HTMLSpanElement>("thumb");
const thumbStyle = shallowRef<CSSProperties>();
let resizeObserver: ResizeObserver | undefined;
let mutationObserver: MutationObserver | undefined;

// Measure within the list so the indicator follows wrapped rows and scrolls with its tab.
function updateIndicator() {
  const tab = Array.from(list.value?.children ?? []).find((child) => child.matches(selected));
  if (!(tab instanceof HTMLElement) || !tab.offsetWidth) {
    thumbStyle.value = undefined;
    return;
  }

  thumbStyle.value = {
    width: `${tab.offsetWidth}px`,
    height: `${tab.offsetHeight}px`,
    translate: `${tab.offsetLeft}px ${tab.offsetTop}px`,
  };
}

// Watch every tab since resizing an inactive label can move the active one.
function observeLayout(element: HTMLDivElement) {
  resizeObserver?.disconnect();
  resizeObserver?.observe(element);
  for (const child of element.children) {
    if (child !== thumb.value) resizeObserver?.observe(child, { box: "border-box" });
  }
  updateIndicator();
}

// Read selection after Reka or the owning view updates its rendered controls.
onMounted(() => {
  const element = list.value;
  if (!element) return;

  resizeObserver = new ResizeObserver(updateIndicator);
  observeLayout(element);

  mutationObserver = new MutationObserver((records) => {
    if (records.some((record) => record.type === "childList" && record.target === element)) {
      observeLayout(element);
    } else if (records.some((record) => record.target.parentNode === element)) {
      updateIndicator();
    }
  });
  mutationObserver.observe(element, {
    childList: true,
    subtree: true,
    attributeFilter: ["aria-selected", "aria-pressed", "data-tab-selected"],
  });
});

onBeforeUnmount(() => {
  resizeObserver?.disconnect();
  mutationObserver?.disconnect();
});
</script>

<template>
  <!-- Keep interactive controls in the caller's tab or button group. -->
  <div ref="list" class="app-tab-list relative isolate flex gap-1">
    <slot />
    <span
      v-show="thumbStyle"
      ref="thumb"
      class="app-tab-thumb"
      :style="thumbStyle"
      aria-hidden="true"
    />
  </div>
</template>

<style scoped>
/* Keep the thumb behind the labels and prevent it from intercepting pointer input. */
.app-tab-thumb {
  position: absolute;
  z-index: -1;
  top: 0;
  left: 0;
  border-radius: 0.75rem;
  background-color: var(--tab-indicator-fill, var(--surface-selected));
  box-shadow: inset 0 -2px var(--accent-strong);
  transform-origin: right;
  pointer-events: none;
}

.app-tab-list > :deep(button:is([aria-selected="true"], [aria-pressed="true"])) {
  border-bottom-width: 1px;
  background-color: transparent;
  color: var(--text-primary);
}

/* Stretch from the selected end during a press and ease to the next tab on selection. */
@media (prefers-reduced-motion: no-preference) and (forced-colors: none) {
  .app-tab-thumb {
    transition: translate var(--motion-switch-slide) var(--ease-switch-slide),
      width var(--motion-switch-slide) var(--ease-switch-slide),
      scale var(--motion-switch-slide) var(--ease-switch-slide),
      transform-origin var(--motion-switch-slide) var(--ease-switch-slide);
  }

  .app-tab-list:has(> :is([aria-selected="true"], [aria-pressed="true"], [data-tab-selected="true"]):first-child) .app-tab-thumb {
    transform-origin: left;
  }

  .app-tab-list:has(:is([role="tab"], button[aria-pressed]):active:not(:disabled)) .app-tab-thumb {
    scale: var(--scale-switch-press) 1;
  }
}

/* Draw selection on the control when the system supplies the palette. */
@media (forced-colors: active) {
  .app-tab-thumb {
    display: none;
  }

  .app-tab-list > :deep(:is([aria-selected="true"], [aria-pressed="true"], [data-tab-selected="true"]):not(:focus-visible)) {
    outline: 1px solid Highlight;
    outline-offset: -1px;
  }
}
</style>
