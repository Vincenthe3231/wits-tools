<!-- Lists live project members for switching or removing an assignment. -->
<script setup lang="ts">
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { computed, nextTick, onMounted, onScopeDispose, ref, shallowRef, useId, watch } from "vue";
import {
  DialogClose, DialogContent, DialogDescription, DialogOverlay, DialogPortal, DialogRoot, DialogTitle,
  TooltipContent, TooltipPortal, TooltipProvider, TooltipRoot, TooltipTrigger,
} from "reka-ui";

import { taskbarGrouping, type TaskbarProject, type TaskbarWindow } from "../../api/taskbar-grouping";
import { useTaskbarWindowPicker } from "../../composables/use-taskbar-window-picker";
import AppScrollArea from "../ui/AppScrollArea.vue";
import WorkspaceIcon from "../ui/WorkspaceIcon.vue";

const props = defineProps<{ desktop?: boolean }>();
const emit = defineEmits<{ dismissed: [] }>();
const { request, openPicker, closePicker } = useTaskbarWindowPicker();
const busy = ref(false);
const loading = ref(true);
const loadError = ref(false);
const actionError = ref("");
const removalStatus = ref("");
const windows = shallowRef<TaskbarWindow[]>([]);
const projects = shallowRef<TaskbarProject[]>([]);
const heading = ref<HTMLElement>();
const list = ref<HTMLElement>();
const headingId = useId();
const overflowGroup = ref<string>();
const activeGroup = computed(() => request.value?.groupId ?? overflowGroup.value);
const inOverflow = computed(() => !!request.value?.overflow?.length && !activeGroup.value);
const removing = computed(() => !!request.value?.remove);
let restoreFocus: HTMLElement | undefined;
let fallbackFocus: HTMLElement | undefined;
let windowRevision = 0;

const groups = computed(() => {
  const names = new Map(projects.value.map((project) => [project.id, project.name]));
  const byGroup = new Map<string, TaskbarWindow[]>();
  const overflow = request.value?.overflow;
  for (const window of windows.value) {
    if (!window.groupId) continue;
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
  })).sort((left, right) => left.name.localeCompare(right.name));
});
const title = computed(() =>
  projects.value.find((project) => project.id === activeGroup.value)?.name
    ?? (inOverflow.value ? "More projects" : "Switch project windows"),
);
// Number windows in the same order as keyboard traversal, including across projects.
const windowNumbers = computed(() => new Map(
  groups.value.flatMap((group) => group.members).map((member, index) => [member.id, index + 1]),
));

function windowShortcut(id: string) {
  const number = windowNumbers.value.get(id);
  return number && number <= 9 ? String(number) : undefined;
}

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

// A card can lose its removal control when the last assigned window is removed.
function restorePickerFocus() {
  (restoreFocus?.isConnected ? restoreFocus : fallbackFocus)?.focus();
}

watch(request, (opened, previous, onCleanup) => {
  if (!opened) {
    if (previous && props.desktop) emit("dismissed");
    return;
  }
  restoreFocus = opened.returnFocus;
  fallbackFocus = opened.fallbackFocus;
  overflowGroup.value = undefined;
  loading.value = true;
  loadError.value = false;
  busy.value = false;
  actionError.value = "";
  removalStatus.value = "";
  windows.value = [];
  projects.value = [];
  let readPending = false;
  let loadProjects = true;
  async function refresh() {
    if (readPending || busy.value) return;
    readPending = true;
    const revision = windowRevision;
    try {
      const [nextWindows, nextProjects] = await Promise.all([
        taskbarGrouping.listWindows(),
        loadProjects ? taskbarGrouping.listProjects().catch(() => undefined) : undefined,
      ]);
      if (request.value !== opened || busy.value || windowRevision !== revision) return;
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
      if (document.activeElement === heading.value && !removing.value) buttons[0]?.focus();
      else if (previousIndex !== -1 && active && !active.isConnected) {
        (buttons[Math.min(previousIndex, buttons.length - 1)] ?? heading.value)?.focus();
      }
    } catch {
      if (request.value === opened && windowRevision === revision) {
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
  // Numeric shortcuts switch windows only and work from anywhere in the dialog.
  if (!removing.value && !inOverflow.value && /^[1-9]$/.test(event.key)
    && !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey) {
    const button = buttons[Number(event.key) - 1];
    if (button) {
      event.preventDefault();
      if (!busy.value && !event.repeat) button.click();
    }
    return;
  }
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
  if (busy.value) return;
  const members = groups.value.find((group) => group.id === id)?.members;
  if (id && members?.length === 1) {
    await activate(id, members[0].id);
    return;
  }
  overflowGroup.value = id;
  actionError.value = "";
  await nextTick();
  (memberButtons()[0] ?? heading.value)?.focus();
}

async function activate(groupId: string, windowId: string) {
  const opened = request.value;
  if (!opened || busy.value) return;
  busy.value = true;
  actionError.value = "";
  try {
    await taskbarGrouping.activateMember(groupId, windowId);
    if (request.value === opened) {
      restoreFocus = undefined;
      closePicker();
    }
  } catch (error) {
    if (request.value !== opened) return;
    actionError.value = error === "taskbar_window_unavailable"
      ? "This window is no longer available in the project."
      : "Windows could not bring this window forward. Try again or use Alt+Tab.";
  } finally {
    if (request.value === opened) busy.value = false;
  }
}

// Keep the dialog open for further removals and restore focus to the next row.
async function remove(groupId: string, member: TaskbarWindow) {
  const opened = request.value;
  if (!opened?.remove || busy.value) return;
  const buttons = memberButtons();
  const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
  busy.value = true;
  windowRevision++;
  actionError.value = "";
  removalStatus.value = "";
  try {
    await taskbarGrouping.removeMember(groupId, member.id);
    if (request.value !== opened) return;
    windows.value = windows.value.filter((window) => window.id !== member.id);
    removalStatus.value = `Removed ${member.title} from the project.`;
    if (!groups.value.length) restoreFocus = undefined;
    await nextTick();
    if (request.value !== opened) return;
    const remaining = memberButtons();
    (remaining[Math.max(0, Math.min(index, remaining.length - 1))] ?? heading.value)?.focus();
  } catch (error) {
    if (request.value !== opened) return;
    actionError.value = error === "taskbar_window_unavailable"
      ? "This window is no longer in the project."
      : "Could not remove this window from the project. Try again.";
  } finally {
    if (request.value === opened) busy.value = false;
  }
}
</script>

<template>
  <DialogRoot :open="!!request" @update:open="(open) => { if (!open && (!removing || !busy)) closePicker(); }">
    <DialogPortal>
      <DialogOverlay v-if="!desktop" class="taskbar-member-overlay" />
      <DialogContent
        class="taskbar-member-dialog"
        :class="{ 'taskbar-member-desktop': desktop }"
        @keydown="navigate"
        @open-auto-focus.prevent="heading?.focus()"
        @close-auto-focus.prevent="restorePickerFocus"
      >
        <header class="taskbar-member-header">
          <div>
            <DialogTitle as-child>
              <h2 ref="heading" tabindex="-1" class="font-semibold">
                {{ removing ? `Remove windows from ${title}` : title }}
              </h2>
            </DialogTitle>
            <DialogDescription class="tool-card-description">
              {{ removing ? "Use the trash icon to remove a window from this project. The window stays open."
                : inOverflow ? "Choose a project." : "Press 1–9 to switch, or use the arrow keys and Enter." }}
            </DialogDescription>
          </div>
          <DialogClose as-child><button type="button" :disabled="removing && busy">Close</button></DialogClose>
        </header>
        <AppScrollArea class="taskbar-member-scroll">
          <div class="taskbar-member-body">
            <p v-if="actionError" class="taskbar-member-error" role="alert">{{ actionError }}</p>
            <p v-if="removing" class="sr-only" role="status">{{ removalStatus }}</p>
            <div v-if="overflowGroup">
              <button type="button" @click="chooseOverflowProject()">Back to projects</button>
            </div>
            <p v-if="loading" class="tool-card-description" role="status">Looking for project windows…</p>
            <p v-else-if="loadError" class="taskbar-member-error" role="alert">Could not read project windows. Retrying…</p>
            <div v-show="groups.length" ref="list" class="taskbar-member-list">
              <ul v-if="inOverflow">
                <li v-for="group in groups" :key="group.id">
                  <button type="button" data-taskbar-member @click="chooseOverflowProject(group.id)">
                    <span class="font-medium">{{ group.name }}</span>
                    <span class="tool-card-description">
                      {{ group.members.length }} {{ group.members.length === 1 ? "open window" : "open windows" }}
                    </span>
                  </button>
                </li>
              </ul>
              <section v-for="group in inOverflow ? [] : groups" :key="group.id" :aria-labelledby="`${headingId}-${group.id}`">
                <h3 :id="`${headingId}-${group.id}`" class="taskbar-member-group font-semibold">
                  <template v-if="!activeGroup">{{ group.name }} · </template>
                  {{ group.members.length }} {{ group.members.length === 1 ? "open window" : "open windows" }}
                </h3>
                <ul>
                  <li v-for="member in group.members" :key="member.id">
                    <div v-if="removing" class="taskbar-remove-row">
                      <div class="taskbar-remove-label">
                        <span class="font-medium">{{ member.title }}</span>
                        <span v-if="member.appName" class="tool-card-description">{{ member.appName }}</span>
                      </div>
                      <TooltipProvider :delay-duration="240">
                        <TooltipRoot>
                          <TooltipTrigger as-child>
                            <button
                              type="button"
                              class="taskbar-remove-button"
                              data-taskbar-member
                              :aria-label="`Remove ${member.title} from ${group.name}`"
                              :aria-disabled="busy || undefined"
                              @click="remove(group.id, member)"
                            >
                              <WorkspaceIcon name="trash" />
                            </button>
                          </TooltipTrigger>
                          <TooltipPortal>
                            <TooltipContent class="workspace-sidebar-tooltip taskbar-remove-tooltip" :side-offset="6">
                              Remove from project
                            </TooltipContent>
                          </TooltipPortal>
                        </TooltipRoot>
                      </TooltipProvider>
                    </div>
                    <button
                      v-else
                      type="button"
                      class="taskbar-numbered-window"
                      data-taskbar-member
                      :aria-disabled="busy || undefined"
                      :aria-keyshortcuts="windowShortcut(member.id)"
                      @click="activate(group.id, member.id)"
                    >
                      <kbd class="taskbar-window-index" aria-hidden="true">{{ windowNumbers.get(member.id) }}</kbd>
                      <span class="taskbar-window-name">
                        <span class="font-medium">{{ member.title }}</span>
                        <span v-if="member.appName" class="tool-card-description">{{ member.appName }}</span>
                      </span>
                    </button>
                  </li>
                </ul>
              </section>
            </div>
            <p v-if="!loading && !loadError && !groups.length" class="tool-card-description" role="status">
              {{ removing ? "This project has no assigned open windows." : "No project windows are currently available." }}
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

/* Keep the shortcut number visible alongside wrapped window titles. */
.taskbar-member-list .taskbar-numbered-window {
  grid-template-columns: auto minmax(0, 1fr);
  align-items: start;
  gap: 0.625rem;
}

.taskbar-window-index {
  min-width: 1.5rem;
  padding-inline: 0.25rem;
  border: 1px solid var(--text-muted);
  border-radius: 0.3rem;
  font-size: 0.75rem;
  text-align: center;
}

.taskbar-window-name {
  display: grid;
  gap: 0.125rem;
}

/* Keep the window name readable and the removal target aligned at the row end. */
.taskbar-remove-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  gap: 0.5rem;
  padding: 0.25rem 0.375rem 0.25rem 0.875rem;
  border-radius: 0.75rem;
  background: var(--surface-toolbar);
}

.taskbar-remove-label {
  display: grid;
  overflow-wrap: anywhere;
}

.taskbar-member-list .taskbar-remove-button {
  width: 44px;
  place-items: center;
  padding: 0;
  color: var(--status-error-text);
}

.taskbar-remove-button svg {
  width: 1.125rem;
  height: 1.125rem;
}

.taskbar-remove-button[aria-disabled="true"] {
  opacity: 0.5;
  cursor: default;
}

.taskbar-remove-tooltip {
  z-index: 72;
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
