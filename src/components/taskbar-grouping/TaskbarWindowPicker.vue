<!-- Lists live project members and lets the user bring one window forward. -->
<script setup lang="ts">
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { computed, nextTick, onMounted, onScopeDispose, ref, shallowRef, useId, watch } from "vue";
import { DialogClose, DialogContent, DialogDescription, DialogOverlay, DialogPortal, DialogRoot, DialogTitle } from "reka-ui";

import { taskbarGrouping, type TaskbarProject, type TaskbarWindow } from "../../api/taskbar-grouping";
import { useTaskbarWindowPicker } from "../../composables/use-taskbar-window-picker";
import AppScrollArea from "../ui/AppScrollArea.vue";

const props = defineProps<{ desktop?: boolean }>();
const emit = defineEmits<{ dismissed: [] }>();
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
const overflowGroup = ref<string>();
const activeGroup = computed(() => request.value?.groupId ?? overflowGroup.value);
const inOverflow = computed(() => !!request.value?.overflow?.length && !activeGroup.value);
let restoreFocus: HTMLElement | undefined;

const groups = computed(() => {
  const names = new Map(projects.value.map((project) => [project.id, project.name]));
  const byGroup = new Map<string, TaskbarWindow[]>();
  const overflow = request.value?.overflow;
  for (const window of windows.value) {
    if (!window.grouped || !window.groupId) continue;
    if (activeGroup.value && activeGroup.value !== window.groupId) continue;
    if (overflow?.length && !overflow.includes(window.groupId)) continue;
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
  projects.value.find((project) => project.id === activeGroup.value)?.name
    ?? (inOverflow.value ? "More projects" : "Switch project windows"),
);

let disposed = false;
let unlisten: (() => void) | undefined;
onMounted(async () => {
  const host = getCurrentWebviewWindow();
  const listener = props.desktop
    ? host.listen<{ groupId: string | null; overflow: string[] }>("taskbar-wheel-pick-windows", ({ payload }) =>
      openPicker(payload.groupId ?? undefined, undefined, payload.overflow))
    : host.listen("taskbar-tray-pick-windows", () => openPicker());
  unlisten = await listener.catch(() => undefined);
  if (disposed) unlisten?.();
  else if (props.desktop) window.addEventListener("blur", dismissOnBlur);
});
onScopeDispose(() => {
  disposed = true;
  unlisten?.();
  window.removeEventListener("blur", dismissOnBlur);
});

function dismissOnBlur() {
  if (request.value && !busy.value) closePicker();
}

function memberButtons() {
  return Array.from(list.value?.querySelectorAll<HTMLButtonElement>("[data-taskbar-member]") ?? []);
}

watch(request, (opened, previous, onCleanup) => {
  if (!opened) {
    if (previous && props.desktop) emit("dismissed");
    return;
  }
  restoreFocus = opened.returnFocus;
  overflowGroup.value = undefined;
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

async function chooseOverflowProject(id?: string) {
  overflowGroup.value = id;
  activationError.value = "";
  await nextTick();
  (memberButtons()[0] ?? heading.value)?.focus();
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
      <DialogOverlay v-if="!desktop" class="taskbar-member-overlay" />
      <DialogContent
        class="taskbar-member-dialog"
        :class="{ 'taskbar-member-desktop': desktop }"
        @open-auto-focus.prevent="heading?.focus()"
        @close-auto-focus.prevent="restoreFocus?.focus()"
      >
        <header class="taskbar-member-header">
          <div>
            <DialogTitle as-child>
              <h2 ref="heading" tabindex="-1" class="font-semibold">{{ title }}</h2>
            </DialogTitle>
            <DialogDescription class="tool-card-description">
              {{ inOverflow ? "Choose a project." : "Choose a window to bring forward." }}
            </DialogDescription>
          </div>
          <DialogClose as-child><button type="button">Close</button></DialogClose>
        </header>
        <AppScrollArea class="taskbar-member-scroll">
          <div class="taskbar-member-body">
            <p v-if="activationError" class="taskbar-member-error" role="alert">{{ activationError }}</p>
            <div v-if="overflowGroup">
              <button type="button" @click="chooseOverflowProject()">Back to projects</button>
            </div>
            <p v-if="loading" class="tool-card-description" role="status">Looking for project windows…</p>
            <p v-else-if="loadError" class="taskbar-member-error" role="alert">Could not read project windows. Retrying…</p>
            <div v-show="groups.length" ref="list" class="taskbar-member-list" @keydown="navigate">
              <ul v-if="inOverflow">
                <li v-for="group in groups" :key="group.id">
                  <button type="button" data-taskbar-member @click="chooseOverflowProject(group.id)">
                    <span class="font-medium">{{ group.name }}</span>
                    <span class="tool-card-description">{{ group.members.length }} open windows</span>
                  </button>
                </li>
              </ul>
              <section v-for="group in inOverflow ? [] : groups" :key="group.id" :aria-labelledby="`${headingId}-${group.id}`">
                <h3 :id="`${headingId}-${group.id}`" class="taskbar-member-group font-semibold">
                  <template v-if="!activeGroup">{{ group.name }} · </template>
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
          </div>
        </AppScrollArea>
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
  grid-template-rows: auto minmax(0, 1fr);
  gap: 1rem;
  transform: translate(-50%, -50%);
  width: min(30rem, calc(100% - 2rem));
  max-height: calc(100dvh - 2rem);
  border: 1px solid var(--surface-selected);
  border-radius: 1rem;
  padding: 1rem;
  background: var(--surface-editor);
  color: var(--text-primary);
  box-shadow: 0 1.25rem 5rem rgb(0 0 0 / 0.22);
}

.taskbar-member-desktop {
  width: calc(100% - 2.75rem);
  max-height: calc(100dvh - 2.75rem);
  border-color: #658578;
  background: #17211d;
  color: #eaf2eb;
  color-scheme: dark;
  --text-primary: #eaf2eb;
  --text-muted: #b5c6bb;
  --surface-toolbar: #202e28;
  --surface-selected: #344a3f;
  --accent-strong: #a9d3ba;
  box-shadow: 0 10px 22px #091b15a6, 0 5px 22px #a4c6ad26;
}

.taskbar-member-header {
  display: flex;
  align-items: start;
  justify-content: space-between;
  gap: 1rem;
}

.taskbar-member-scroll {
  min-height: 0;
}

.taskbar-member-scroll :deep(.app-scroll-viewport) {
  height: 100%;
}

/* Keep the scrollbar and keyboard focus outlines clear of the window rows. */
.taskbar-member-body {
  display: grid;
  gap: 0.5rem;
  padding: 0.25rem 0.875rem 0.25rem 0.25rem;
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
