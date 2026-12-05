<!-- Displays the desktop gesture over the monitor where it was invoked. -->
<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { computed, nextTick, onMounted, onScopeDispose, ref, shallowRef } from "vue";

import TaskbarWindowPicker from "./TaskbarWindowPicker.vue";

type Wheel = { id: number; inset: number; separator: number; sectors: { name: string; count: number; overflow: boolean }[] };

const wheel = shallowRef<Wheel>();
const surface = ref<HTMLElement>();
const pointerSelection = ref<number | null>(null);
const keyboardSelection = ref<number | null>(null);
const selected = computed(() => keyboardSelection.value ?? pointerSelection.value);
const width = computed(() => 360 / (wheel.value?.sectors.length || 1));
const separator = computed(() => wheel.value?.separator ?? 0);
const sectors = computed(() => wheel.value?.sectors.map((sector, index) => {
  const radians = index * width.value * Math.PI / 180;
  return {
    ...sector,
    x: `${50 + 33 * Math.sin(radians)}%`,
    y: `${50 - 33 * Math.cos(radians)}%`,
  };
}) ?? []);
const ring = computed(() => ({
  "--wheel-inset": `${wheel.value?.inset ?? 0}%`,
  "--wheel-label-width": (wheel.value?.sectors.length ?? 0) > 3 ? "33%" : "43%",
  "--sector-start": `${(separator.value - width.value) / 2}deg`,
  "--sector-size": `${width.value}deg`,
  "--sector-fill": `${width.value - separator.value}deg`,
  "--selected-start": `${(selected.value ?? 0) * width.value + (separator.value - width.value) / 2}deg`,
}));

const unlisten: UnlistenFn[] = [];
let disposed = false;
onMounted(async () => {
  const host = getCurrentWebviewWindow();
  const listeners = await Promise.all([
    host.listen<Wheel>("taskbar-wheel-show", async ({ payload }) => {
      wheel.value = payload;
      pointerSelection.value = null;
      keyboardSelection.value = null;
      await nextTick();
      surface.value?.focus();
    }),
    host.listen<{ id: number; selected: number | null }>("taskbar-wheel-move", ({ payload }) => {
      if (wheel.value?.id === payload.id) {
        pointerSelection.value = payload.selected;
        keyboardSelection.value = null;
      }
    }),
    host.listen<number>("taskbar-wheel-hide", ({ payload }) => {
      if (wheel.value?.id === payload) wheel.value = undefined;
    }),
  ]);
  if (disposed) listeners.forEach((stop) => stop());
  else {
    unlisten.push(...listeners);
    window.addEventListener("blur", cancel);
    await invoke("taskbar_wheel_ready");
  }
});
onScopeDispose(() => {
  disposed = true;
  unlisten.forEach((stop) => stop());
  window.removeEventListener("blur", cancel);
});

function cancel() {
  if (wheel.value) void invoke("taskbar_wheel_cancel", { id: wheel.value.id }).catch(() => {});
}

function hidePicker() {
  void invoke("taskbar_wheel_dismiss").catch(() => {});
}

function choose(index: number) {
  if (wheel.value) void invoke("taskbar_wheel_choose", { id: wheel.value.id, index }).catch(() => {});
}

function navigate(event: KeyboardEvent) {
  if (event.key === "Escape") {
    event.preventDefault();
    cancel();
    return;
  }
  if (/^[1-9]$/.test(event.key) && !event.ctrlKey && !event.altKey && !event.metaKey) {
    const index = Number(event.key) - 1;
    if (index < sectors.value.length) {
      event.preventDefault();
      if (!event.repeat) choose(index);
    }
    return;
  }
  if (event.key === "Enter" && selected.value != null && event.target === surface.value) {
    event.preventDefault();
    choose(selected.value);
    return;
  }
  const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
  const count = sectors.value.length;
  if (!step || !count) return;
  event.preventDefault();
  const current = selected.value ?? (step > 0 ? -1 : 0);
  const index = (current + step + count) % count;
  keyboardSelection.value = index;
  surface.value?.querySelectorAll<HTMLButtonElement>(".wheel-project")[index]?.focus();
}
</script>

<template>
  <TaskbarWindowPicker desktop @dismissed="hidePicker" />
  <main
    v-if="wheel"
    ref="surface"
    class="wheel-surface"
    :style="ring"
    aria-label="Project wheel"
    tabindex="-1"
    @keydown="navigate"
    @contextmenu.prevent
  >
    <div class="wheel-radar" aria-hidden="true"></div>
    <div class="wheel-ring" aria-hidden="true"></div>
    <div v-if="selected != null" class="wheel-highlight" aria-hidden="true"></div>
    <div class="wheel-orbit" aria-hidden="true"></div>
    <div class="wheel-center" aria-hidden="true">Projects</div>
    <button
      v-for="(sector, index) in sectors"
      :key="index"
      type="button"
      class="wheel-project"
      :class="{ 'wheel-project-selected': selected === index }"
      :style="{ left: sector.x, top: sector.y }"
      :title="sector.name"
      :aria-keyshortcuts="String(index + 1)"
      @focus="keyboardSelection = index"
      @click="choose(index)"
    >
      <span class="wheel-project-label">
        <kbd class="wheel-shortcut" aria-hidden="true">{{ index + 1 }}</kbd>
        <span class="wheel-project-name">{{ sector.name }}</span>
      </span>
      <span class="wheel-count">
        {{ sector.count }} {{ sector.overflow ? "projects" : sector.count === 1 ? "window" : "windows" }}
      </span>
    </button>
  </main>
</template>

<style>
html.taskbar-wheel-window, html.taskbar-wheel-window body, html.taskbar-wheel-window #app {
  background: transparent;
  overflow: hidden;
  user-select: none;
}
</style>

<style scoped>
.wheel-surface {
  --wheel-text: #f1f7ee;
  position: fixed;
  inset: var(--wheel-inset);
  border: 1px solid #8cb19a80;
  border-radius: 50%;
  isolation: isolate;
  container-type: size;
  background: radial-gradient(circle at 42% 37%, #365e49f5, #20392ef8 54%, #142820 100%);
  box-shadow: 0 8px 21px #0b1b15a6, 0 0 18px #a4c6ad38, inset 0 0 18px #b0d2b421;
  color: var(--wheel-text);
  outline: none;
}

.wheel-ring,
.wheel-highlight,
.wheel-radar,
.wheel-orbit {
  position: absolute;
  inset: 0;
  border-radius: 50%;
  pointer-events: none;
}

.wheel-radar {
  background:
    linear-gradient(90deg, transparent calc(50% - 0.5px), #b3cdb333 50%, transparent calc(50% + 0.5px)),
    linear-gradient(transparent calc(50% - 0.5px), #b3cdb333 50%, transparent calc(50% + 0.5px)),
    radial-gradient(circle closest-side, transparent 57.8%, #def6d925 58.3%, transparent 58.8% 79.8%, #def6d920 80.3%, transparent 80.8%);
}

.wheel-orbit {
  inset: 4%;
  border: 1px solid #a4c6ad60;
  box-shadow: 0 0 9px #a4c6ad40, inset 0 0 0 8px #a4c6ad0d;
}

.wheel-highlight {
  mask-image: radial-gradient(circle closest-side, transparent 33%, #000 34% 96%, transparent 97%);
}

.wheel-ring {
  mask-image: radial-gradient(circle closest-side, transparent 37%, #000 42% 87%, transparent 93%);
  background: repeating-conic-gradient(from var(--sector-start), transparent 0deg var(--sector-fill), #9fc5a34d calc((var(--sector-fill) + var(--sector-size)) / 2), transparent var(--sector-size));
}

.wheel-highlight {
  background: conic-gradient(from var(--selected-start), #b9dc8866 0deg var(--sector-fill), transparent var(--sector-fill));
}

.wheel-center,
.wheel-project {
  position: absolute;
  transform: translate(-50%, -50%);
}

.wheel-center {
  inset: 50% auto auto 50%;
  display: grid;
  place-items: center;
  width: 30%;
  aspect-ratio: 1;
  border: 1px solid #a4c6ad80;
  background: #1b362ce8;
  box-shadow: 0 0 0 6px #a4c6ad12, 0 0 16px #c4e0aa21;
  border-radius: 50%;
  color: #b5c6bb;
  font-size: clamp(0.75rem, 4cqw, 0.875rem);
}

.wheel-project {
  display: grid;
  place-content: center;
  gap: 0.15rem;
  width: var(--wheel-label-width);
  min-height: 2.75rem;
  padding: 0.25rem 0.375rem;
  border: 1px solid transparent;
  border-radius: 0.5rem;
  background: transparent;
  color: var(--wheel-text);
  text-align: center;
  line-height: 1.2;
}

.wheel-project:is(:hover, :focus-visible, .wheel-project-selected) {
  border-color: #d5eb9eb0;
  background: #294838;
  color: var(--wheel-text);
  box-shadow: 0 0 16px #b9dc8840;
  outline-color: #eaf2eb;
}

.wheel-project-label {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 0.25rem;
}

.wheel-shortcut {
  flex: none;
  min-width: 1rem;
  padding: 0.1rem 0.2rem;
  border: 1px solid #a4c6ad80;
  border-radius: 0.25rem;
  color: inherit;
  font: 600 0.6875rem/1.1 var(--font-code);
}

.wheel-project-name {
  display: -webkit-box;
  overflow: hidden;
  overflow-wrap: anywhere;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  font-size: clamp(0.75rem, 4cqw, 0.875rem);
  font-weight: 650;
}

.wheel-count {
  font-size: clamp(0.6875rem, 3.6cqw, 0.8125rem);
  color: #c0d0c5;
}

@media (prefers-reduced-motion: no-preference) {
  .wheel-surface {
    animation: wheel-appear 140ms var(--ease-sweep);
  }

  @keyframes wheel-appear {
    from { opacity: 0; }
    to { opacity: 1; }
  }
}

@media (forced-colors: active) {
  .wheel-surface, .wheel-center, .wheel-project {
    border-color: CanvasText;
  }

  .wheel-project-selected {
    outline: 2px solid Highlight;
  }
}
</style>
