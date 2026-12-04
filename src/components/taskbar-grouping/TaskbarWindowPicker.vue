<!-- Lists live project members and lets the user bring one window forward. -->
<script setup lang="ts">
import { listen } from "@tauri-apps/api/event";
import { computed, nextTick, onMounted, onScopeDispose, ref, shallowRef, useId, watch } from "vue";
import { DialogClose, DialogContent, DialogDescription, DialogOverlay, DialogPortal, DialogRoot, DialogTitle } from "reka-ui";

import { taskbarGrouping, type TaskbarProject, type TaskbarWindow } from "../../api/taskbar-grouping";
import { useTaskbarWindowPicker } from "../../composables/use-taskbar-window-picker";

const { request, openPicker, closePicker } = useTaskbarWindowPicker();
const busy = ref(false);
const loading = ref(true);
const loadError = ref(false);
const activationError = ref("");
const windows = shallowRef<TaskbarWindow[]>([]);
const projects = shallowRef<TaskbarProject[]>([]);
const heading = ref<HTMLElement>();
const list = ref<HTMLElement>();
const headingId = useId();
let restoreFocus: HTMLElement | undefined;

const groups = computed(() => {
  const names = new Map(projects.value.map((project) => [project.id, project.name]));
  const byGroup = new Map<string, TaskbarWindow[]>();
  for (const window of windows.value) {
    if (!window.grouped || !window.groupId) continue;
    if (request.value?.groupId && request.value.groupId !== window.groupId) continue;
    const members = byGroup.get(window.groupId) ?? [];
    members.push(window);
    byGroup.set(window.groupId, members);
  }
  return Array.from(byGroup, ([id, members]) => ({
    id,
    name: names.get(id) ?? "Untitled group",
    members: members.sort((left, right) => left.title.localeCompare(right.title)
      || (left.appName ?? "").localeCompare(right.appName ?? "")
      || left.id.localeCompare(right.id)),
  })).filter((group) => group.members.length >= 2)
    .sort((left, right) => left.name.localeCompare(right.name));
});
const title = computed(() =>
  projects.value.find((project) => project.id === request.value?.groupId)?.name ?? "Switch project windows",
);

let disposed = false;
let unlisten: (() => void) | undefined;
onMounted(async () => {
  unlisten = await listen("taskbar-pick-windows", () => openPicker()).catch(() => undefined);
  if (disposed) unlisten?.();
});
onScopeDispose(() => {
  disposed = true;
  unlisten?.();
});

function memberButtons() {
  return Array.from(list.value?.querySelectorAll<HTMLButtonElement>("[data-taskbar-member]") ?? []);
}

watch(request, (opened, _previous, onCleanup) => {
  if (!opened) return;
  restoreFocus = opened.returnFocus;
  loading.value = true;
  loadError.value = false;
  busy.value = false;
  activationError.value = "";
  windows.value = [];
  projects.value = [];
  let readPending = false;
  let loadProjects = true;
  async function refresh() {
    if (readPending || busy.value) return;
    readPending = true;
    try {
      const [nextWindows, nextProjects] = await Promise.all([
        taskbarGrouping.listWindows(),
        loadProjects ? taskbarGrouping.listProjects().catch(() => undefined) : undefined,
      ]);
      if (request.value !== opened || busy.value) return;
      const active = document.activeElement;
      const previousIndex = memberButtons().findIndex((button) => button === active);
      windows.value = nextWindows;
      if (nextProjects) {
        projects.value = nextProjects;
        loadProjects = false;
      }
      loadError.value = false;
      loading.value = false;
      await nextTick();
      if (request.value !== opened) return;
      const buttons = memberButtons();
      if (document.activeElement === heading.value) buttons[0]?.focus();
      else if (previousIndex !== -1 && active && !active.isConnected) {
        (buttons[Math.min(previousIndex, buttons.length - 1)] ?? heading.value)?.focus();
      }
    } catch {
      if (request.value === opened) {
        loadError.value = true;
        loading.value = false;
      }
    } finally {
      readPending = false;
    }
  }
  void refresh();
  const timer = setInterval(() => void refresh(), 500);
  onCleanup(() => clearInterval(timer));
}, { immediate: true });

function navigate(event: KeyboardEvent) {
  const buttons = memberButtons();
  const index = buttons.findIndex((button) => button === event.target);
  if (index === -1) return;
  const target = {
    ArrowDown: Math.min(index + 1, buttons.length - 1),
    ArrowUp: Math.max(index - 1, 0),
    Home: 0,
    End: buttons.length - 1,
  }[event.key];
  if (target === undefined) return;
  event.preventDefault();
  buttons[target]?.focus();
}

async function activate(groupId: string, windowId: string) {
  const opened = request.value;
  if (!opened || busy.value) return;
  busy.value = true;
  activationError.value = "";
  try {
    await taskbarGrouping.activateMember(groupId, windowId);
    if (request.value === opened) {
      restoreFocus = undefined;
      closePicker();
    }
  } catch (error) {
    if (request.value !== opened) return;
    activationError.value = error === "taskbar_window_unavailable"
      ? "This window is no longer available in the project. Choose another window."
      : "Windows could not bring this window forward. Try again or use Alt+Tab.";
  } finally {
    if (request.value === opened) busy.value = false;
  }
}
</script>

<template>
  <DialogRoot :open="!!request" @update:open="(open) => { if (!open) closePicker(); }">
    <DialogPortal>
      <DialogOverlay class="taskbar-member-overlay" />
      <DialogContent
        class="taskbar-member-dialog"
        @open-auto-focus.prevent="heading?.focus()"
        @close-auto-focus.prevent="restoreFocus?.focus()"
      >
        <header class="taskbar-member-header">
          <div>
            <DialogTitle as-child>
              <h2 ref="heading" tabindex="-1" class="font-semibold">{{ title }}</h2>
            </DialogTitle>
            <DialogDescription class="tool-card-description">
              Choose a window to bring forward.
            </DialogDescription>
          </div>
          <DialogClose as-child><button type="button">Close</button></DialogClose>
        </header>
        <p v-if="activationError" class="taskbar-member-error" role="alert">{{ activationError }}</p>
        <p v-if="loading" class="tool-card-description" role="status">Looking for project windows…</p>
        <p v-else-if="loadError" class="taskbar-member-error" role="alert">Could not read project windows. Retrying…</p>
        <div v-show="groups.length" ref="list" class="taskbar-member-list" @keydown="navigate">
          <section v-for="group in groups" :key="group.id" :aria-labelledby="`${headingId}-${group.id}`">
            <h3 :id="`${headingId}-${group.id}`" class="taskbar-member-group font-semibold">
              <template v-if="!request?.groupId">{{ group.name }} · </template>
              {{ group.members.length }} open windows
            </h3>
            <ul>
              <li v-for="member in group.members" :key="member.id">
                <button
                  type="button"
                  data-taskbar-member
                  :aria-disabled="busy || undefined"
                  @click="activate(group.id, member.id)"
                >
                  <span class="font-medium">{{ member.title }}</span>
                  <span v-if="member.appName" class="tool-card-description">{{ member.appName }}</span>
                </button>
              </li>
            </ul>
          </section>
        </div>
        <p v-if="!loading && !loadError && !groups.length" class="tool-card-description" role="status">
          No projects with two or more open windows.
        </p>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>

<style scoped>
.taskbar-member-overlay {
  position: fixed;
  inset: 0;
  z-index: 70;
  background: rgb(12 23 18 / 0.48);
}

.taskbar-member-dialog {
  position: fixed;
  inset: 50% auto auto 50%;
  z-index: 71;
  display: grid;
  gap: 1rem;
  transform: translate(-50%, -50%);
  width: min(30rem, calc(100% - 2rem));
  max-height: calc(100dvh - 2rem);
  overflow-y: auto;
  border: 1px solid var(--surface-selected);
  border-radius: 1rem;
  padding: 1rem;
  background: var(--surface-editor);
  color: var(--text-primary);
  box-shadow: 0 1.25rem 5rem rgb(0 0 0 / 0.22);
}

.taskbar-member-header {
  display: flex;
  align-items: start;
  justify-content: space-between;
  gap: 1rem;
}

.taskbar-member-header h2 {
  overflow-wrap: anywhere;
}

.taskbar-member-dialog .tool-card-description {
  color: var(--text-muted);
}

.taskbar-member-header button,
.taskbar-member-list button {
  min-height: 2.75rem;
}

.taskbar-member-list,
.taskbar-member-list ul {
  display: grid;
  gap: 0.5rem;
}

.taskbar-member-group {
  margin-block: 0.5rem;
}

.taskbar-member-list button {
  width: 100%;
  display: grid;
  gap: 0.125rem;
  border-radius: 0.75rem;
  padding: 0.625rem 0.875rem;
  background: var(--surface-toolbar);
  text-align: start;
  overflow-wrap: anywhere;
}

.taskbar-member-list button:is(:hover, :focus-visible) {
  background: var(--surface-selected);
}

.taskbar-member-error {
  background: var(--status-error-surface);
  color: var(--status-error-text);
  border-inline-start: 2px solid var(--status-error-indicator);
  border-radius: 0.5rem;
  padding: 0.625rem 0.875rem;
}

@media (forced-colors: active) {
  .taskbar-member-dialog {
    border: 1px solid CanvasText;
  }
}
</style>
