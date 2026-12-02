<!-- Shares the shortcut menu across Recent, Grid, and the pinned sidebar. -->
<script setup lang="ts">
import { isTauri } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { DropdownMenuItem, TooltipContent, TooltipPortal, TooltipProvider, TooltipRoot, TooltipTrigger } from "reka-ui";

import AppActionMenu from "../AppActionMenu.vue";
import type { EditorShortcut } from "../../composables/editor/use-editor-library";
import { notify } from "../../composables/use-notifications";
import { documentIcon } from "../../utils/editor/document-labels";
import WorkspaceIcon from "../ui/WorkspaceIcon.vue";

const props = defineProps<{ entry: EditorShortcut; compact?: boolean }>();
const emit = defineEmits<{ open: [path: string]; locate: [path: string]; pin: [path: string]; remove: [path: string] }>();
const native = isTauri();

// Reveal the actual file and copy the same display path the library shows.
async function revealFile() {
  try {
    await revealItemInDir(props.entry.path);
  } catch {
    notify({ severity: "error", title: "Couldn’t open in File Explorer", description: "Check that the file is still available." });
  }
}

async function copyPath() {
  try {
    await navigator.clipboard.writeText(props.entry.folder + props.entry.name);
    notify({ severity: "success", title: "File path copied" });
  } catch {
    notify({ severity: "error", title: "Couldn’t copy the file path" });
  }
}
</script>

<template>
  <!-- In the rail one icon keeps both the pinned document and its commands reachable. -->
  <TooltipProvider :delay-duration="240">
    <TooltipRoot :disabled="!compact">
      <AppActionMenu>
        <template #trigger>
          <TooltipTrigger as-child>
            <button class="editor-shortcut-menu" type="button" :aria-label="`Actions for ${entry.name}`">
              <WorkspaceIcon :name="compact ? documentIcon(entry.name) : 'more'" />
            </button>
          </TooltipTrigger>
        </template>
        <DropdownMenuItem v-if="compact && !entry.missing" class="app-dropdown-item" @select="emit('open', entry.path)">
          Open file
        </DropdownMenuItem>
        <DropdownMenuItem v-if="native && !entry.missing" class="app-dropdown-item" @select="revealFile">
          Open in File Explorer
        </DropdownMenuItem>
        <DropdownMenuItem class="app-dropdown-item" @select="copyPath">
          Copy as path
        </DropdownMenuItem>
        <DropdownMenuItem class="app-dropdown-item" @select="emit('pin', entry.path)">
          {{ entry.pinned ? "Unpin" : "Pin" }}
        </DropdownMenuItem>
        <DropdownMenuItem v-if="entry.missing" class="app-dropdown-item" @select="emit('locate', entry.path)">
          Locate file
        </DropdownMenuItem>
        <DropdownMenuItem class="app-dropdown-item" @select="emit('remove', entry.path)">
          Remove shortcut
        </DropdownMenuItem>
      </AppActionMenu>
      <TooltipPortal v-if="compact">
        <TooltipContent class="workspace-sidebar-tooltip" side="right" :side-offset="5">{{ entry.name }}</TooltipContent>
      </TooltipPortal>
    </TooltipRoot>
  </TooltipProvider>
</template>
