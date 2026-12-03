<!-- Uses the shared dropdown surface and motion for menus that invoke commands. -->
<script setup lang="ts">
import { DropdownMenuContent, DropdownMenuPortal, DropdownMenuRoot, DropdownMenuTrigger } from "reka-ui";

withDefaults(defineProps<{ align?: "start" | "end" }>(), { align: "end" });
const emit = defineEmits<{ closeAutoFocus: [event: Event] }>();
</script>

<template>
  <!-- Let Reka own the trigger state, keyboard navigation, and focus return. -->
  <DropdownMenuRoot>
    <DropdownMenuTrigger as-child><slot name="trigger" /></DropdownMenuTrigger>
    <DropdownMenuPortal>
      <DropdownMenuContent
        class="app-dropdown app-action-menu"
        :align="align"
        :side-offset="5"
        @close-auto-focus="emit('closeAutoFocus', $event)"
      >
        <slot />
      </DropdownMenuContent>
    </DropdownMenuPortal>
  </DropdownMenuRoot>
</template>

<style scoped>
/* Use the command menu's geometry from the same collision-aware positioning engine. */
.app-action-menu {
  min-width: max(9rem, var(--reka-dropdown-menu-trigger-width, 0px));
  max-height: var(--reka-dropdown-menu-content-available-height);
  transform-origin: var(--reka-dropdown-menu-content-transform-origin);
}
</style>
