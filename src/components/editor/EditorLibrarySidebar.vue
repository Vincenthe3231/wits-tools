<!-- Adds compact pinned shortcuts to the Editor navigation. -->
<script setup lang="ts">
import { TooltipContent, TooltipPortal, TooltipProvider, TooltipRoot, TooltipTrigger } from "reka-ui";

import type { EditorShortcut } from "../../composables/editor/use-editor-library";
import { documentIcon, documentTitle } from "../../utils/editor/document-labels";
import WorkspaceIcon from "../ui/WorkspaceIcon.vue";
import EditorDocumentActions from "./EditorDocumentActions.vue";

defineProps<{ pinned: EditorShortcut[]; compact: boolean }>();
const emit = defineEmits<{ open: [path: string]; locate: [path: string]; pin: [path: string]; remove: [path: string] }>();
</script>

<template>
  <!-- Keep Home at the top and reserve the bottom link for leaving the Editor workspace. -->
  <TooltipProvider :delay-duration="240">
    <nav class="editor-navigation" aria-label="Editor">
      <TooltipRoot :disabled="!compact">
        <TooltipTrigger as-child>
          <RouterLink class="workspace-link editor-home-link" :to="{ name: 'editor' }">
            <WorkspaceIcon name="house" />
            <span :class="{ 'sr-only': compact }">Home</span>
          </RouterLink>
        </TooltipTrigger>
        <TooltipPortal v-if="compact">
          <TooltipContent class="workspace-sidebar-tooltip" side="right" :side-offset="5">Home</TooltipContent>
        </TooltipPortal>
      </TooltipRoot>

      <!-- Keep pinned files beside Recent and share the same file actions. -->
      <section class="editor-pinned" aria-labelledby="editor-pinned-title">
        <h2 id="editor-pinned-title" :class="{ 'sr-only': compact }">Pinned</h2>
        <ul v-if="pinned.length">
          <li v-for="entry in pinned" :key="entry.path">
            <button
              v-if="!compact"
              type="button"
              class="editor-pinned-file"
              :title="entry.folder + entry.name"
              :aria-label="entry.name"
              @click="entry.missing ? emit('locate', entry.path) : emit('open', entry.path)"
            >
              <WorkspaceIcon :name="documentIcon(entry.name)" />
              <span>{{ documentTitle(entry.name) }}</span>
            </button>
            <EditorDocumentActions
              :entry="entry"
              :compact="compact"
              @open="emit('open', $event)"
              @locate="emit('locate', $event)"
              @pin="emit('pin', $event)"
              @remove="emit('remove', $event)"
            />
          </li>
        </ul>
        <p v-else :class="{ 'sr-only': compact }">Pin files from Recent.</p>
      </section>

      <TooltipRoot :disabled="!compact">
        <TooltipTrigger as-child>
          <RouterLink class="workspace-link editor-all-tools" :to="{ name: 'dashboard' }">
            <WorkspaceIcon name="home" />
            <span :class="{ 'sr-only': compact }">All tools</span>
          </RouterLink>
        </TooltipTrigger>
        <TooltipPortal v-if="compact">
          <TooltipContent class="workspace-sidebar-tooltip" side="right" :side-offset="5">All tools</TooltipContent>
        </TooltipPortal>
      </TooltipRoot>
    </nav>
  </TooltipProvider>
</template>
