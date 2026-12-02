<!-- Provides the Editor launcher and locally saved document shortcuts. -->
<script setup lang="ts">
import { computed, onActivated, ref } from "vue";
import { RouterLink } from "vue-router";
import { isTauri } from "@tauri-apps/api/core";
import { DropdownMenuContent, DropdownMenuItem, DropdownMenuPortal, DropdownMenuRoot, DropdownMenuTrigger } from "reka-ui";

import EditorDocumentList from "../../components/editor/EditorDocumentList.vue";
import EditorLibrarySearch from "../../components/editor/EditorLibrarySearch.vue";
import WorkspaceIcon from "../../components/ui/WorkspaceIcon.vue";
import type { EditorShortcut } from "../../composables/editor/use-editor-library";
import { isVisualDocument } from "../../utils/editor/document-labels";

type ResumeDetails = { name: string; modifiedAt: number | null };

const props = defineProps<{
  entries: EditorShortcut[];
  storageError: boolean;
  enterMarkdown: (action: "new" | "open", path?: string, repair?: string) => Promise<void>;
  enterVisual: () => Promise<void>;
  openDocument: (path?: string, repair?: string) => Promise<void>;
  pickingDocument: boolean;
  markdownResume?: ResumeDetails;
  visualResume?: ResumeDetails;
  togglePin: (path: string) => void;
  remove: (path: string) => void;
}>();

// Keep the query when navigating between Home and a document.
const query = defineModel<string>("query", { required: true });
const layout = ref<"list" | "grid">("list");
const native = isTauri();
const page = ref<HTMLElement>();

// Prefer the live editor and fall back to the most recent available file of that format.
const changeTime = new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
const recent = computed(() => [...props.entries].sort((first, second) => second.opened - first.opened));
const resumeActions = computed(() => ([
  { label: "Resume Markdown", icon: "document", route: "markdown-editor", live: props.markdownResume, visual: false },
  { label: "Resume Visual", icon: "visual-document", route: "visual-editor", live: props.visualResume, visual: true },
] as const).flatMap(({ live, visual, ...action }) => {
  const file = native && !live
    ? recent.value.find((entry) => !entry.missing && isVisualDocument(entry.name) === visual)
    : undefined;
  const details = live ?? (file && { name: file.name, modifiedAt: file.opened });
  return details ? [{ ...action, name: details.name, time: details.modifiedAt, path: file?.path }] : [];
}));
// Put focus on the page when returning from a document, including a cancelled picker.
onActivated(() => page.value?.focus({ preventScroll: true }));
const filtered = computed(() => {
  const words = query.value.toLowerCase().trim().split(/\s+/);
  return recent.value.filter((entry) => {
    const format = isVisualDocument(entry.name) ? "Visual" : "Markdown";
    const searchable = `${entry.name} ${entry.folder} ${format}`.toLowerCase();
    return words.every((word) => searchable.includes(word));
  });
});
</script>

<template>
  <main ref="page" class="editor-home" tabindex="-1">
    <!-- Keep document search between file creation and the resume shortcuts. -->
    <header class="editor-home-heading"><h1>Home</h1></header>
    <div class="editor-home-actions">
      <div class="editor-action-group" role="group" aria-label="File actions">
        <DropdownMenuRoot>
          <DropdownMenuTrigger class="editor-home-action editor-home-action-primary">
            <WorkspaceIcon name="new-document" />
            <strong>New</strong>
            <WorkspaceIcon name="chevron" />
          </DropdownMenuTrigger>
          <DropdownMenuPortal>
            <DropdownMenuContent class="editor-menu" align="start" :side-offset="5">
              <DropdownMenuItem class="editor-menu-item" @select="enterMarkdown('new')">
                Markdown Editor
              </DropdownMenuItem>
              <DropdownMenuItem class="editor-menu-item" @select="enterVisual()">
                Visual Editor
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenuPortal>
        </DropdownMenuRoot>
        <button class="editor-home-action" type="button" :disabled="!native || pickingDocument" @click="openDocument()">
          <WorkspaceIcon name="folder" /><strong>Open file</strong>
        </button>
      </div>
      <EditorLibrarySearch v-model="query" />
      <div v-if="resumeActions.length" class="editor-action-group" role="group" aria-label="Resume editing">
        <component
          :is="path ? 'button' : RouterLink"
          v-for="{ label, icon, route, name, time, path } in resumeActions"
          :key="route"
          class="editor-home-action"
          v-bind="path ? { type: 'button' } : { to: { name: route } }"
          @click="path && openDocument(path)"
        >
          <WorkspaceIcon :name="icon" />
          <span class="editor-resume-details">
            <strong>{{ label }}</strong>
            <span class="editor-resume-filename" :title="name">{{ name }}</span>
            <time v-if="time !== null" :datetime="new Date(time).toISOString()">
              <span class="sr-only">{{ path ? "Last opened " : "Last changed " }}</span>{{ changeTime.format(time) }}
            </time>
            <span v-else>{{ name === "Untitled" ? "No edits yet" : "Change time unavailable" }}</span>
          </span>
        </component>
      </div>
    </div>

    <!-- List and Grid share one Recent region. -->
    <section class="editor-home-group" aria-labelledby="editor-recent-title">
      <div class="editor-recent-toolbar">
        <h2 id="editor-recent-title">Recent</h2>
        <div class="editor-layout-switch" role="group" aria-label="Document layout">
          <button type="button" aria-label="List view" title="List view" :aria-pressed="layout === 'list'" @click="layout = 'list'"><WorkspaceIcon name="list" /></button>
          <button type="button" aria-label="Grid view" title="Grid view" :aria-pressed="layout === 'grid'" @click="layout = 'grid'"><WorkspaceIcon name="grid" /></button>
        </div>
      </div>
      <p v-if="storageError" class="text-status-warning-text" role="status">Document shortcuts could not be saved.</p>
      <EditorDocumentList
        v-if="layout === 'list' || filtered.length"
        :entries="filtered"
        :layout="layout"
        @open="(path) => openDocument(path)"
        @locate="(path) => openDocument(undefined, path)"
        @pin="togglePin"
        @remove="remove"
      />
      <div v-if="!filtered.length" class="editor-home-empty" role="status">
        <WorkspaceIcon :name="query.trim() ? 'search' : 'document'" />
        <strong>{{ query.trim() ? "No matching documents" : "No recent documents" }}</strong>
        <span>{{ query.trim() ? "Try a different name or folder." : "Create a document or open a file to get started." }}</span>
      </div>
    </section>
  </main>
</template>
