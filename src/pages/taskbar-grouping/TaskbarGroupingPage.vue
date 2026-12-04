<!-- Lets users select specific Windows taskbar windows and restore active groups. -->
<script setup lang="ts">
import { isTauri } from "@tauri-apps/api/core";
import { computed, nextTick, onActivated, onDeactivated, ref, shallowRef } from "vue";

import { taskbarGrouping, type TaskbarWindow } from "../../api/taskbar-grouping";
import Card from "../../components/ui/Card.vue";
import CardContent from "../../components/ui/CardContent.vue";
import CardHeader from "../../components/ui/CardHeader.vue";
import WorkspaceIcon from "../../components/ui/WorkspaceIcon.vue";
import { useActiveToolCard } from "../../composables/use-active-tool-card";
import { notify } from "../../composables/use-notifications";

// Keep the draft selection on navigation. Refresh native assignments when
// the page is opened again so restoration controls reflect the current windows.
defineOptions({ name: "TaskbarGroupingPage" });
const supported = isTauri() && /Windows/i.test(navigator.userAgent);
const workspace = ref<HTMLElement>();
useActiveToolCard(workspace);

const availableHeading = ref<HTMLHeadingElement>();
const groupedHeading = ref<HTMLHeadingElement>();
const windows = shallowRef<TaskbarWindow[]>([]);
const selectedIds = ref<string[]>([]);
const pending = ref<"refresh" | "group" | "restore" | null>(null);
const refreshError = ref(false);
const actionError = ref("");
let visible = false;

// Already grouped windows stay visible in their current group and cannot be
// selected for a second one. Sort by title to keep refreshes predictable.
const availableWindows = computed(() => windows.value.filter((window) => !window.groupId));
const activeGroups = computed(() => {
  const groups = new Map<string, TaskbarWindow[]>();
  for (const window of windows.value) {
    if (!window.groupId) continue;
    const members = groups.get(window.groupId) ?? [];
    members.push(window);
    groups.set(window.groupId, members);
  }
  return Array.from(groups, ([id, members]) => ({ id, members }));
});

// Keep selections that still exist after a refresh. Leave the last view
// visible on failure, but gate grouping until the window list is current.
async function loadWindows() {
  try {
    windows.value = (await taskbarGrouping.listWindows()).sort(
      (left, right) => left.title.localeCompare(right.title)
        || (left.appName ?? "").localeCompare(right.appName ?? ""),
    );
    const availableIds = new Set(availableWindows.value.map((window) => window.id));
    selectedIds.value = selectedIds.value.filter((id) => availableIds.has(id));
    refreshError.value = false;
  } catch {
    refreshError.value = true;
  }
}

// Serialize refresh, grouping, and restoration so a draft cannot be applied twice.
async function refresh() {
  if (!supported || pending.value) return;
  pending.value = "refresh";
  await loadWindows();
  pending.value = null;
}

onActivated(() => {
  visible = true;
  void refresh();
});
onDeactivated(() => { visible = false; });

// Move focus only after a successful change whose controls may have disappeared.
async function changeGroups(
  action: "group" | "restore",
  operation: () => Promise<void>,
  success: string,
  failure: string,
) {
  if (!supported || pending.value) return;
  pending.value = action;
  actionError.value = "";
  let changed = false;
  try {
    await operation();
    changed = true;
    notify({ severity: "success", title: success });
  } catch {
    actionError.value = failure;
  }
  await loadWindows();
  pending.value = null;
  await nextTick();
  if (changed && visible) {
    (action === "group" ? groupedHeading.value ?? availableHeading.value : availableHeading.value)?.focus();
  }
}

// The backend revalidates the chosen windows before changing their taskbar IDs.
function groupSelected() {
  if (refreshError.value || selectedIds.value.length < 2) return;
  const ids = [...selectedIds.value];
  return changeGroups(
    "group",
    async () => {
      await taskbarGrouping.applyGroup(ids);
      selectedIds.value = [];
    },
    `Grouped ${ids.length} windows`,
    "Could not group the selected windows. Check that they are still open and try again. Use Restore all taskbar buttons if any buttons changed.",
  );
}

// Keep bulk restoration available even if a group could only be partly applied.
function restore(groupId?: string) {
  return changeGroups(
    "restore",
    () => groupId ? taskbarGrouping.restoreGroup(groupId) : taskbarGrouping.restoreAll(),
    groupId ? "Taskbar group restored" : "Taskbar buttons restored",
    "Could not restore every taskbar button. Try Restore all taskbar buttons again.",
  );
}
</script>

<template>
  <main ref="workspace" class="taskbar-workspace tool-workspace">
    <div class="taskbar-content">
      <!-- Keep recovery within reach even when Windows cannot list the open windows. -->
      <Card as="section" aria-labelledby="taskbar-title">
        <CardHeader class="taskbar-heading">
          <div>
            <h1 id="taskbar-title" class="text-xl font-semibold">Taskbar Groups</h1>
            <p class="tool-card-description">Choose windows to share one button on the Windows taskbar.</p>
          </div>
          <button v-if="supported" type="button" :disabled="pending !== null" @click="restore()">
            Restore all taskbar buttons
          </button>
        </CardHeader>
        <p v-if="!supported" class="tool-card-description">
          Open WITS Tools on Windows to manage taskbar groups.
        </p>
        <p
          v-if="actionError"
          role="alert"
          class="taskbar-error"
        >
          {{ actionError }}
        </p>
      </Card>

      <!-- Use the actual window titles to identify each active group. -->
      <Card v-if="activeGroups.length" as="section" aria-labelledby="taskbar-grouped-heading">
        <CardHeader>
          <h2 id="taskbar-grouped-heading" ref="groupedHeading" tabindex="-1" class="font-semibold">
            Active groups
          </h2>
        </CardHeader>
        <CardContent>
          <ul class="tool-card-children">
            <Card
              v-for="group in activeGroups"
              :key="group.id"
              as="li"
              variant="child"
              class="taskbar-heading"
            >
              <div class="taskbar-group-members">
                <h3 class="font-semibold">Group with {{ group.members.length }} {{ group.members.length === 1 ? "open window" : "open windows" }}</h3>
                <ul class="tool-card-description">
                  <li v-for="member in group.members" :key="member.id">
                    {{ member.title }}<template v-if="member.appName"> ({{ member.appName }})</template>
                  </li>
                </ul>
              </div>
              <button type="button" :disabled="pending !== null" @click="restore(group.id)">
                Restore group
              </button>
            </Card>
          </ul>
        </CardContent>
      </Card>

      <!-- Native checkboxes provide the same mouse and Space-key behavior as other tools. -->
      <form v-if="supported" @submit.prevent="groupSelected">
        <Card as="section" aria-labelledby="taskbar-available-heading">
          <CardHeader class="taskbar-heading">
            <div>
              <h2 id="taskbar-available-heading" ref="availableHeading" tabindex="-1" class="font-semibold">
                Open windows
              </h2>
              <p id="taskbar-selection-hint" class="tool-card-description">Select at least two windows.</p>
            </div>
            <button type="button" class="taskbar-refresh" :disabled="pending !== null" @click="refresh">
              <WorkspaceIcon name="reload" />
              Refresh windows
            </button>
          </CardHeader>
          <CardContent class="taskbar-picker">
            <p v-if="refreshError" role="alert" class="taskbar-error">
              Could not read the open windows. Refresh windows to try again.
            </p>
            <p v-else-if="pending === 'refresh' && !windows.length" role="status" class="tool-card-description">
              Looking for open windows…
            </p>
            <p v-else-if="!availableWindows.length" class="tool-card-description">
              Open another app window or restore a group, then refresh.
            </p>

            <fieldset
              v-if="availableWindows.length"
              class="min-w-0"
              :disabled="pending !== null || refreshError"
              aria-describedby="taskbar-selection-hint"
            >
              <legend class="sr-only">Windows to group</legend>
              <ul class="tool-card-children taskbar-options">
                <Card v-for="window in availableWindows" :key="window.id" as="li" variant="child" class="taskbar-option">
                  <label>
                    <input v-model="selectedIds" type="checkbox" :value="window.id" />
                    <span class="taskbar-window-label">
                      <span>{{ window.title }}</span>
                      <span v-if="window.appName" class="tool-card-description">{{ window.appName }}</span>
                    </span>
                  </label>
                </Card>
              </ul>
            </fieldset>

            <!-- The count stays visible and reports selection changes without moving focus. -->
            <div class="taskbar-heading">
              <p role="status" aria-atomic="true" class="tool-card-description">
                {{ selectedIds.length }} {{ selectedIds.length === 1 ? "window selected" : "windows selected" }}
              </p>
              <button
                type="submit"
                class="primary-button"
                :disabled="pending !== null || refreshError || selectedIds.length < 2"
              >
                {{ pending === "group" ? "Grouping…" : "Group selected windows" }}
              </button>
            </div>
          </CardContent>
        </Card>
      </form>
    </div>
  </main>
</template>

<style scoped>
/* Match the neighboring tool pages' scroll area and card width. */
.taskbar-workspace {
  height: 100%;
  min-width: 0;
  overflow: auto;
  padding: clamp(0.75rem, 3vw, 1.75rem);
}

.taskbar-content {
  display: grid;
  gap: 1rem;
  max-width: 64rem;
  margin-inline: auto;
}

.taskbar-heading {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem 1rem;
}

.taskbar-picker {
  display: grid;
  gap: 0.75rem;
}

.taskbar-refresh {
  display: inline-flex;
  align-items: center;
  gap: var(--workspace-icon-gap);
}

.taskbar-refresh svg {
  width: var(--workspace-direction-icon-size);
  height: var(--workspace-direction-icon-size);
}

/* Wrap long native titles, and make the full row a checkbox label. */
.taskbar-window-label,
.taskbar-group-members {
  display: grid;
  gap: 0.125rem;
  min-width: 0;
  overflow-wrap: anywhere;
}

.taskbar-options .taskbar-option {
  padding: 0;
}

.taskbar-option label {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  align-items: center;
  gap: 0.75rem;
  min-height: 44px;
  padding: 0.5rem 0.75rem;
  border-radius: inherit;
  cursor: pointer;
}

.taskbar-option label:has(:disabled) {
  cursor: default;
}

.taskbar-option label:has(:checked) {
  background: var(--surface-selected);
}

.taskbar-option input {
  width: 1rem;
  height: 1rem;
  accent-color: var(--accent-strong);
}

.taskbar-option label:has(:focus-visible) {
  outline: 2px solid var(--accent-strong);
  outline-offset: -2px;
}

@container tool-workspace (min-width: 44rem) {
  .taskbar-options {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

.taskbar-error {
  padding: 0.5rem 0.75rem;
  border-inline-start: 2px solid var(--status-error-indicator);
  border-radius: 0.375rem;
  background: var(--status-error-surface);
  color: var(--status-error-text);
}

@media (forced-colors: active) {
  .taskbar-option label:has(:focus-visible) {
    outline-color: Highlight;
  }
}
</style>
