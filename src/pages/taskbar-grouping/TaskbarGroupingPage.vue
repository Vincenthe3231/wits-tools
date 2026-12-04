<!-- Lets users save named projects, choose their windows, and restore active groups. -->
<script setup lang="ts">
import { computed, nextTick, onActivated, onDeactivated, ref, shallowRef } from "vue";

import { supportsTaskbarGrouping, taskbarGrouping, type TaskbarProject, type TaskbarWindow } from "../../api/taskbar-grouping";
import AppSwitch from "../../components/ui/AppSwitch.vue";
import Card from "../../components/ui/Card.vue";
import CardContent from "../../components/ui/CardContent.vue";
import CardHeader from "../../components/ui/CardHeader.vue";
import ToolFieldCard from "../../components/ui/ToolFieldCard.vue";
import WorkspaceIcon from "../../components/ui/WorkspaceIcon.vue";
import { useActiveToolCard } from "../../composables/use-active-tool-card";
import { notify } from "../../composables/use-notifications";
import { useTaskbarWindowPicker } from "../../composables/use-taskbar-window-picker";

// Keep the draft selection on navigation. Refresh native assignments when
// the page is opened again so restoration controls reflect the current windows.
defineOptions({ name: "TaskbarGroupingPage" });
const supported = supportsTaskbarGrouping();
const workspace = ref<HTMLElement>();
const { openPicker } = useTaskbarWindowPicker();
useActiveToolCard(workspace);

const availableHeading = ref<HTMLHeadingElement>();
const groupedHeading = ref<HTMLHeadingElement>();
const projects = shallowRef<TaskbarProject[]>([]);
const windows = shallowRef<TaskbarWindow[]>([]);
const projectName = ref("");
const selectedProjectId = ref<string>();
const selectedIds = ref<string[]>([]);
const pending = ref<"refresh" | "create" | "group" | "restore" | null>(null);
const refreshError = ref(false);
const projectRefreshError = ref(false);
const wheelEnabled = ref(false);
const wheelBusy = ref(false);
const wheelError = ref("");
const nameError = ref("");
const actionError = ref<{ action: "group" | "restore"; message: string }>();
let visible = false;
let liveRefresh: ReturnType<typeof setInterval> | undefined;
let liveReadPending = false;
let windowsRead = 0;
let projectsRead = 0;

// Already grouped windows stay visible in their current group and cannot be
// selected for a second one. Sort by title to keep refreshes predictable.
const availableWindows = computed(() => windows.value.filter((window) => !window.groupId));

// Include saved projects even when there are no live members. Retain restore
// controls for anonymous groups that may have been created through older callers.
const projectGroups = computed(() => {
  const groups = new Map(projects.value.map((project) =>
    [project.id, { ...project, members: [] as TaskbarWindow[] }]
  ));
  for (const window of windows.value) {
    if (!window.groupId) continue;
    const group = groups.get(window.groupId) ?? {
      id: window.groupId,
      name: "Untitled group",
      active: window.grouped,
      members: [],
    };
    group.members.push(window);
    group.active ||= window.grouped;
    groups.set(group.id, group);
  }
  return Array.from(groups.values());
});
const selectedProject = computed(() => projectGroups.value.find((project) =>
  project.id === selectedProjectId.value
));
const singleAssignment = computed(() => !selectedProject.value?.members.length && selectedIds.value.length === 1);
const canApplySelection = computed(() => !!selectedProject.value
  && pending.value === null && !refreshError.value && !projectRefreshError.value && selectedIds.value.length > 0);

// Keep selections that still exist after a refresh. Leave the last view
// visible on failure, but gate grouping until the window list is current.
async function loadWindows() {
  const request = ++windowsRead;
  try {
    const snapshot = await taskbarGrouping.listWindows();
    if (request !== windowsRead) return;
    windows.value = snapshot.sort(
      (left, right) => left.title.localeCompare(right.title)
        || (left.appName ?? "").localeCompare(right.appName ?? ""),
    );
    const availableIds = new Set(availableWindows.value.filter((window) => !window.elevated).map((window) => window.id));
    selectedIds.value = selectedIds.value.filter((id) => availableIds.has(id));
    refreshError.value = false;
  } catch {
    if (request === windowsRead) refreshError.value = true;
  }
}

// Load project names and live windows independently so a storage failure
// leaves the native restoration controls usable.
async function loadProjects() {
  const request = ++projectsRead;
  try {
    const snapshot = await taskbarGrouping.listProjects();
    if (request !== projectsRead) return;
    projects.value = snapshot.sort(
      (left, right) => left.name.localeCompare(right.name),
    );
    projectRefreshError.value = false;
  } catch {
    if (request === projectsRead) projectRefreshError.value = true;
  }
}

// Background reads leave the controls interactive. Mutations invalidate
// outstanding reads and fetch a fresh snapshot of the committed state.
async function readLiveWindows() {
  if (pending.value || liveReadPending || document.hidden) return;
  liveReadPending = true;
  try {
    await Promise.all([loadWindows(), loadProjects()]);
  } finally {
    liveReadPending = false;
  }
}

// Serialize refresh, grouping, and restoration so a draft cannot be applied twice.
async function refresh() {
  if (!supported || pending.value) return;
  pending.value = "refresh";
  await Promise.all([loadWindows(), loadProjects()]);
  pending.value = null;
}

async function updateWheel(enabled?: boolean) {
  if (wheelBusy.value) return;
  wheelBusy.value = true;
  wheelError.value = "";
  try {
    wheelEnabled.value = await taskbarGrouping.wheelSetting(enabled);
  } catch {
    wheelError.value = "Could not update the project wheel setting.";
  } finally {
    wheelBusy.value = false;
  }
}

onActivated(() => {
  visible = true;
  if (!supported) return;
  void refresh();
  void updateWheel();
  liveRefresh = setInterval(() => { void readLiveWindows(); }, 500);
});
onDeactivated(() => {
  visible = false;
  clearInterval(liveRefresh);
});

// Move focus only after a successful change whose controls may have disappeared.
async function changeGroups(
  action: "group" | "restore",
  operation: () => Promise<void>,
  success: string,
  failure: string,
) {
  if (!supported || pending.value) return;
  pending.value = action;
  windowsRead++;
  projectsRead++;
  actionError.value = undefined;
  let changed = false;
  try {
    await operation();
    changed = true;
    notify({ severity: "success", title: success });
  } catch (error) {
    let message = failure;
    if (error === "taskbar_recovery_peer_running") {
      message = "Another WITS Tools process may still own a selected window’s taskbar override. Try again once that process exits.";
    } else if (error === "taskbar_recovery_identity_still_owned") {
      message = "WITS Tools could not verify that a selected window’s taskbar override was safe to clear.";
    } else if (error === "taskbar_window_elevated") {
      message = "A selected window is running with higher Windows privileges than WITS Tools. Choose another window.";
    }
    actionError.value = { action, message };
  }
  await Promise.all([loadWindows(), loadProjects()]);
  pending.value = null;
  await nextTick();
  if (changed && visible) {
    (action === "group" ? groupedHeading.value ?? availableHeading.value : availableHeading.value)?.focus();
  }
}

// A window draft belongs to the currently chosen project. Switching projects
// clears the previous choices so they cannot be applied to the wrong group.
function chooseProject(id: string) {
  if (selectedProjectId.value !== id) selectedIds.value = [];
  selectedProjectId.value = id;
  availableHeading.value?.focus();
}

// Save the project before asking for windows, so an empty project can be reused.
async function createProject() {
  if (!supported || pending.value || projectRefreshError.value || !projectName.value.trim()) return;
  pending.value = "create";
  projectsRead++;
  nameError.value = "";
  let createdId: string | undefined;
  try {
    createdId = await taskbarGrouping.createProject(projectName.value);
    projectName.value = "";
    await loadProjects();
    notify({ severity: "success", title: "Project saved" });
  } catch (error) {
    nameError.value = error === "duplicate_project_name"
      ? "A project with this name already exists."
      : error === "invalid_project_name"
        ? "Enter a project name between 1 and 80 characters."
        : "Could not save the project. Try again.";
  } finally {
    pending.value = null;
  }
  if (createdId && visible) chooseProject(createdId);
}

// The backend revalidates the chosen windows before changing their taskbar IDs.
function groupSelected() {
  const project = selectedProject.value;
  if (!project || !canApplySelection.value) return;
  const ids = [...selectedIds.value];
  const assigning = singleAssignment.value;
  return changeGroups(
    "group",
    async () => {
      await taskbarGrouping.applyGroup(ids, project.id);
      selectedIds.value = [];
      selectedProjectId.value = undefined;
    },
    assigning
      ? `Assigned one window to ${project.name}`
      : project.active
      ? `Added ${ids.length} ${ids.length === 1 ? "window" : "windows"} to ${project.name}`
      : `Grouped ${ids.length + project.members.length} windows in ${project.name}`,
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
        <ToolFieldCard
          v-else
          title="Project wheel"
          description="Hold the right mouse button still for a quarter second, then point to a project and release."
        >
          <AppSwitch
            label="Enable desktop gesture"
            :model-value="wheelEnabled"
            :disabled="wheelBusy"
            :aria-describedby="wheelError ? 'taskbar-wheel-setting-error' : undefined"
            @update:model-value="updateWheel"
          />
          <p v-if="wheelError" id="taskbar-wheel-setting-error" class="taskbar-error" role="alert">
            {{ wheelError }}
          </p>
        </ToolFieldCard>
        <p
          v-if="actionError?.action === 'restore'"
          role="alert"
          class="taskbar-error"
        >
          {{ actionError.message }}
        </p>
      </Card>

      <!-- Saved names stay available between grouping sessions. -->
      <Card v-if="supported" as="section" aria-labelledby="taskbar-grouped-heading">
        <CardHeader>
          <h2 id="taskbar-grouped-heading" ref="groupedHeading" tabindex="-1" class="font-semibold">
            Projects
          </h2>
        </CardHeader>
        <CardContent class="taskbar-picker">
          <p v-if="projectRefreshError" role="alert" class="taskbar-error">
            Could not read saved projects. Refresh windows to try again.
          </p>
          <form @submit.prevent="createProject">
            <ToolFieldCard
              title="New project"
              description="Save a name so you can choose windows again later."
              label-for="taskbar-project-name"
            >
              <div class="taskbar-project-form">
                <input
                  id="taskbar-project-name"
                  v-model="projectName"
                  type="text"
                  maxlength="80"
                  required
                  :aria-invalid="nameError ? 'true' : undefined"
                  :aria-describedby="nameError ? 'taskbar-project-error' : undefined"
                  :disabled="pending !== null || projectRefreshError"
                  @input="nameError = ''"
                />
                <button type="submit" :disabled="pending !== null || projectRefreshError || !projectName.trim()">
                  {{ pending === "create" ? "Saving…" : "Save project" }}
                </button>
              </div>
              <p v-if="nameError" id="taskbar-project-error" role="alert" class="taskbar-error">
                {{ nameError }}
              </p>
            </ToolFieldCard>
          </form>
          <ul v-if="projectGroups.length" class="tool-card-children">
            <Card
              v-for="group in projectGroups"
              :key="group.id"
              as="li"
              variant="child"
              class="taskbar-heading"
            >
              <div class="taskbar-group-members">
                <h3 class="font-semibold">{{ group.name }}</h3>
                <p v-if="group.members.length" class="tool-card-description">
                  {{ group.members.length }} {{ group.members.length === 1 ? "open window" : "open windows" }}
                </p>
                <p v-if="group.members.length === 1 && !group.active" class="tool-card-description">
                  Uses its normal taskbar button
                </p>
                <ul v-if="group.members.length" class="tool-card-description">
                  <li v-for="member in group.members" :key="member.id">
                    {{ member.title }}<template v-if="member.appName"> ({{ member.appName }})</template>
                  </li>
                </ul>
                <p v-else class="tool-card-description">
                  {{ group.active ? "Windows are grouped" : "No windows grouped" }}
                </p>
              </div>
              <div class="flex flex-wrap gap-2">
                <button
                  v-if="group.active && group.members.length >= 2"
                  type="button"
                  aria-haspopup="dialog"
                  :aria-label="`Switch windows in ${group.name}`"
                  @click="openPicker(group.id, $event.currentTarget as HTMLButtonElement)"
                >
                  Switch windows
                </button>
                <button
                  type="button"
                  :aria-label="group.active ? `Add windows to ${group.name}` : `Choose windows for ${group.name}`"
                  :aria-pressed="selectedProjectId === group.id"
                  :disabled="pending !== null || projectRefreshError"
                  @click="chooseProject(group.id)"
                >
                  {{ selectedProjectId === group.id ? "Choosing windows" : group.active ? "Add windows" : "Choose windows" }}
                </button>
                <button
                  v-if="group.active || group.members.length"
                  type="button"
                  :disabled="pending !== null"
                  @click="restore(group.id)"
                >
                  {{ group.active ? "Restore group" : "Clear assignment" }}
                </button>
              </div>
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
              <p id="taskbar-selection-hint" class="tool-card-description">
                {{ selectedProject
                  ? selectedProject.members.length
                    ? `Select at least one more window for ${selectedProject.name}.`
                    : `Select windows for ${selectedProject.name}. One window keeps its normal taskbar button.`
                  : "Choose a saved project to select windows." }}
              </p>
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
              Open another app window or restore a group.
            </p>

            <fieldset
              v-if="availableWindows.length"
              class="min-w-0"
              :disabled="!selectedProject || pending !== null || refreshError || projectRefreshError"
              aria-describedby="taskbar-selection-hint"
            >
              <legend class="sr-only">Windows to group</legend>
              <ul class="tool-card-children taskbar-options">
                <Card v-for="window in availableWindows" :key="window.id" as="li" variant="child" class="taskbar-option">
                  <label>
                    <input v-model="selectedIds" type="checkbox" :value="window.id" :disabled="window.elevated" />
                    <span class="taskbar-window-label">
                      <span>{{ window.title }}</span>
                      <span v-if="window.appName" class="tool-card-description">{{ window.appName }}</span>
                      <span v-if="window.elevated" class="tool-card-description">
                        Unavailable. Runs with higher Windows privileges than WITS Tools.
                      </span>
                    </span>
                  </label>
                </Card>
              </ul>
            </fieldset>

            <!-- Put grouping failures next to the action, even in a long window list. -->
            <p v-if="actionError?.action === 'group'" role="alert" class="taskbar-error">
              {{ actionError.message }}
            </p>

            <!-- The count stays visible and reports selection changes without moving focus. -->
            <div v-if="selectedProject" class="taskbar-heading">
              <p role="status" aria-atomic="true" class="tool-card-description">
                {{ selectedIds.length }} {{ selectedIds.length === 1 ? "window selected" : "windows selected" }}
              </p>
              <button
                type="submit"
                class="primary-button"
                :disabled="!canApplySelection"
              >
                {{ selectedProject.active
                  ? pending === "group" ? "Adding…" : "Add selected windows"
                  : singleAssignment
                    ? pending === "group" ? "Assigning…" : "Assign selected window"
                    : pending === "group" ? "Grouping…" : "Group selected windows" }}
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

.taskbar-project-form {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.5rem;
}

.taskbar-project-form input {
  flex: 1 1 12rem;
  min-width: 0;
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
