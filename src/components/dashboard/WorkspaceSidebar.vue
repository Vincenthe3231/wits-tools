<!-- Shows persistent dashboard and tool navigation. -->
<script setup lang="ts">
import { computed } from "vue";
import { useRoute } from "vue-router";
import { TooltipContent, TooltipPortal, TooltipProvider, TooltipRoot, TooltipTrigger } from "reka-ui";

import { tools } from "../../const/dashboard/tools";
import WorkspaceIcon from "../ui/WorkspaceIcon.vue";

// List only live tools so every shortcut leads to a working page.
defineProps<{ editor?: boolean; compact: boolean }>();
const destinations = [{ routeName: "dashboard", name: "Dashboard", icon: "home" }, ...tools] as const;

// The Editor shortcut represents both document views as well as the library.
const route = useRoute();
const editorDocumentOpen = computed(() => route.name === "markdown-editor" || route.name === "visual-editor");
</script>

<template>
  <aside class="workspace-sidebar">
    <TooltipProvider :delay-duration="240">
      <!-- The brand link stays available as an icon when the workspace collapses. -->
      <div v-if="editor" class="workspace-brand">
        <WorkspaceIcon name="brand" />
        <span>Editor</span>
      </div>
      <TooltipRoot v-else :disabled="!compact">
        <TooltipTrigger as-child>
          <RouterLink class="workspace-brand" :to="{ name: 'dashboard' }" aria-label="WITS Tools home">
            <WorkspaceIcon name="brand" />
            <span>WITS Tools</span>
          </RouterLink>
        </TooltipTrigger>
        <TooltipPortal v-if="compact">
          <TooltipContent class="workspace-sidebar-tooltip" side="right" :side-offset="5">WITS Tools home</TooltipContent>
        </TooltipPortal>
      </TooltipRoot>

      <!-- Use the same destinations in the full menu and the compact icon rail. -->
      <slot v-if="editor" />
      <nav v-else class="workspace-navigation" aria-label="Workspace">
        <TooltipRoot v-for="tool in destinations" :key="tool.routeName" :disabled="!compact">
          <TooltipTrigger as-child>
            <RouterLink
              class="workspace-link"
              :aria-current="tool.routeName === route.name ? 'page' : tool.routeName === 'editor' && editorDocumentOpen ? 'location' : undefined"
              :to="{ name: tool.routeName }"
            >
              <WorkspaceIcon :name="tool.icon" />
              <span :class="{ 'sr-only': compact }">{{ tool.name }}</span>
            </RouterLink>
          </TooltipTrigger>
          <TooltipPortal v-if="compact">
            <TooltipContent class="workspace-sidebar-tooltip" side="right" :side-offset="5">{{ tool.name }}</TooltipContent>
          </TooltipPortal>
        </TooltipRoot>
      </nav>
    </TooltipProvider>
  </aside>
</template>
