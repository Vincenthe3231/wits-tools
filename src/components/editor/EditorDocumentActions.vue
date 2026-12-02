<!-- Shares the shortcut menu across Recent, Grid, and the pinned sidebar. -->
<script setup lang="ts">
import { isTauri } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { DropdownMenuContent, DropdownMenuItem, DropdownMenuPortal, DropdownMenuRoot, DropdownMenuTrigger } from "reka-ui";

import type { EditorShortcut } from "../../composables/editor/use-editor-library";
import { notify } from "../../composables/use-notifications";
import WorkspaceIcon from "../ui/WorkspaceIcon.vue";

const props = defineProps<{ entry: EditorShortcut }>();
const emit = defineEmits<{ locate: [path: string]; pin: [path: string]; remove: [path: string] }>();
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
  <DropdownMenuRoot>
    <DropdownMenuTrigger class="editor-shortcut-menu" :aria-label="`Actions for ${entry.name}`">
      <WorkspaceIcon name="more" />
    </DropdownMenuTrigger>
    <DropdownMenuPortal>
      <DropdownMenuContent class="editor-menu" align="end" :side-offset="5">
        <DropdownMenuItem v-if="native && !entry.missing" class="editor-menu-item" @select="revealFile">
          Open in File Explorer
        </DropdownMenuItem>
        <DropdownMenuItem class="editor-menu-item" @select="copyPath">
          Copy as path
        </DropdownMenuItem>
        <DropdownMenuItem class="editor-menu-item" @select="emit('pin', entry.path)">
          {{ entry.pinned ? "Unpin" : "Pin" }}
        </DropdownMenuItem>
        <DropdownMenuItem v-if="entry.missing" class="editor-menu-item" @select="emit('locate', entry.path)">
          Locate file
        </DropdownMenuItem>
        <DropdownMenuItem class="editor-menu-item" @select="emit('remove', entry.path)">
          Remove shortcut
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenuPortal>
  </DropdownMenuRoot>
</template>
