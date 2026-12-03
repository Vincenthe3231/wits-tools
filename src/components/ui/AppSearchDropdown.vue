<!-- A compact value trigger with search and a scrollable selection list in its popup. -->
<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  ComboboxContent, ComboboxEmpty, ComboboxInput, ComboboxItem, ComboboxItemIndicator, ComboboxRoot,
  PopoverContent, PopoverPortal, PopoverRoot, PopoverTrigger,
} from "reka-ui";

import AppScrollArea from "./AppScrollArea.vue";
import WorkspaceIcon from "./WorkspaceIcon.vue";

const props = defineProps<{
  modelValue: string;
  options: readonly { value: string; label: string; search?: string }[];
  label: string;
  disabled?: boolean;
}>();
const emit = defineEmits<{ "update:modelValue": [value: string] }>();
const open = ref(false);
const query = ref("");
const searchRow = ref<HTMLElement>();
const selected = computed(() => props.options.find((option) => option.value === props.modelValue)?.label ?? props.modelValue);
const results = computed(() => {
  const terms = query.value.toLowerCase().trim().split(/[\s.]+/);
  return props.options.filter((option) => {
    const text = [option.label, option.value, option.search].join(" ").toLowerCase();
    return terms.every((term) => text.includes(term));
  });
});

// Start each search with the full list and close after choosing a value.
watch(open, () => { query.value = ""; });

function choose(value: unknown) {
  if (typeof value !== "string" || props.disabled) return;
  emit("update:modelValue", value);
  open.value = false;
}
</script>

<template>
  <PopoverRoot v-model:open="open">
    <PopoverTrigger
      class="search-dropdown-trigger"
      :disabled="disabled"
      :aria-label="label + ': ' + selected"
      @keydown.enter.prevent.stop="open = !open"
      @keydown.space.prevent.stop="open = !open"
    >
      <span>{{ selected }}</span>
      <WorkspaceIcon name="chevron" />
    </PopoverTrigger>
    <PopoverPortal>
      <PopoverContent
        class="search-dropdown-panel"
        align="start"
        :side-offset="5"
        :collision-padding="8"
        :aria-label="label"
        @open-auto-focus.prevent="searchRow?.querySelector('input')?.focus()"
      >
        <ComboboxRoot :open="true" :model-value="modelValue" ignore-filter @update:model-value="choose">
          <div ref="searchRow" class="search-dropdown-search">
            <WorkspaceIcon name="search" />
            <ComboboxInput
              :model-value="query"
              placeholder="Search"
              :aria-label="'Search ' + label.toLowerCase()"
              @input="query = ($event.target as HTMLInputElement).value"
            />
          </div>
          <ComboboxContent :hide-when-empty="false" @escape-key-down="open = false">
            <AppScrollArea max-height="min(12rem, 36dvh)">
              <ComboboxEmpty class="search-dropdown-empty">No matches</ComboboxEmpty>
              <ComboboxItem v-for="option in results" :key="option.value" class="search-dropdown-option" :value="option.value">
                <span>{{ option.label }}</span>
                <ComboboxItemIndicator aria-hidden="true">✓</ComboboxItemIndicator>
              </ComboboxItem>
            </AppScrollArea>
          </ComboboxContent>
        </ComboboxRoot>
      </PopoverContent>
    </PopoverPortal>
  </PopoverRoot>
</template>

<style>
/* Keep the trigger small and the search pinned above the scrollable results. */
.search-dropdown-trigger,
.search-dropdown-search,
.search-dropdown-option {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}

.search-dropdown-trigger {
  max-width: 9rem;
  background: var(--surface-selected);
}

.search-dropdown-trigger span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.search-dropdown-panel {
  z-index: 20;
  width: min(14rem, calc(100vw - 1rem));
  border: 1px solid var(--workspace-edge, var(--text-muted));
  border-radius: 0.55rem;
  background: var(--surface-editor);
  color: var(--text-primary);
  box-shadow: 0 0.4rem 1.1rem var(--workspace-shadow, transparent);
  font-size: 0.875rem;
}

.search-dropdown-search {
  padding: 0.55rem 0.65rem;
  border-bottom: 1px solid var(--workspace-edge, var(--text-muted));
  color: var(--text-muted);
}

.search-dropdown-search svg {
  flex: none;
  width: 0.9rem;
  height: 0.9rem;
}

.search-dropdown-search input {
  --field-focus-fill-override: transparent;
  --field-focus-text-override: var(--text-primary);
  width: 100%;
  min-width: 0;
}

.search-dropdown-option {
  justify-content: space-between;
  min-height: 2rem;
  margin-inline-end: 0.5rem;
  padding: 0.35rem 0.65rem;
  overflow-wrap: anywhere;
  cursor: pointer;
}

.search-dropdown-option[data-highlighted] {
  background: var(--surface-selected);
}

.search-dropdown-option[aria-selected="true"] {
  color: var(--accent-strong);
  font-weight: 650;
}

.search-dropdown-empty {
  padding: 0.55rem 0.65rem;
  color: var(--text-muted);
}
</style>
