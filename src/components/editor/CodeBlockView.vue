<!-- Gives both rich-text editors in-canvas code controls while ProseMirror owns the code text. -->
<script setup lang="ts">
import { computed, ref, useId, watch } from "vue";
import { NodeViewContent, NodeViewWrapper, nodeViewProps } from "@tiptap/vue-3";
import {
  ComboboxAnchor, ComboboxContent, ComboboxEmpty, ComboboxInput,
  ComboboxItem, ComboboxItemIndicator, ComboboxPortal, ComboboxRoot, ComboboxTrigger, ComboboxViewport,
} from "reka-ui";

import { codeLanguageOptions } from "../../const/markdown-editor/code-languages";
import { notify } from "../../composables/use-notifications";
import WorkspaceIcon from "../ui/WorkspaceIcon.vue";

const props = defineProps(nodeViewProps);
const bodyId = useId();
const expanded = ref(true);
const wrap = ref(false);
const pickerOpen = ref(false);
const query = ref("");

// Keep arbitrary Markdown language tags and any metadata from the original fence.
const info = computed(() => String(props.node.attrs.language ?? ""));
const language = computed(() => info.value.split(/\s+/, 1)[0] || "plaintext");
const title = computed(() => String(props.node.attrs.title ?? ""));
const locked = computed(() => props.extension.options.isReadOnly?.() ?? !props.editor.isEditable);
const choices = computed(() => codeLanguageOptions.some((option) => option.value === language.value)
  ? codeLanguageOptions
  : [{ value: language.value, label: language.value, search: language.value.toLowerCase() }, ...codeLanguageOptions]);
const filtered = computed(() => {
  const words = query.value.toLowerCase().trim().split(/\s+/).map((word) => word.replace(/^\./, ""));
  return choices.value.filter((option) => words.every((word) => option.search.includes(word) || option.value.includes(word)));
});
const languageLabel = computed(() => choices.value.find((option) => option.value === language.value)?.label ?? language.value);

watch(pickerOpen, (open) => {
  if (open) query.value = "";
});

function chooseLanguage(value: unknown) {
  if (typeof value !== "string" || locked.value || value === language.value) return;
  const extras = info.value.replace(/^\S+/, "");
  props.updateAttributes({ language: value + extras });
}

function commitTitle(event: Event) {
  const value = (event.target as HTMLInputElement).value.trim();
  if (!locked.value && value !== title.value) props.updateAttributes({ title: value });
}

// Line numbers live beside the editable code so they never become part of a selection or copy.
const lineNumbers = computed(() => props.node.textContent.split("\n").map((_, index) => index + 1).join("\n"));

async function copyCode() {
  try {
    await navigator.clipboard.writeText(props.node.textContent);
    notify({ severity: "success", title: "Code copied" });
  } catch {
    notify({ severity: "error", title: "Couldn’t copy the code" });
  }
}
</script>

<template>
  <NodeViewWrapper class="markdown-code-block">
    <!-- Keep toolbar inputs separate from the editable code body. -->
    <div class="code-block-header" contenteditable="false">
      <button
        type="button"
        class="code-block-disclosure"
        :aria-expanded="expanded"
        :aria-controls="bodyId"
        :aria-label="expanded ? 'Collapse code block' : 'Expand code block'"
        @click="expanded = !expanded"
      >
        <WorkspaceIcon name="chevron" />
      </button>
      <input
        class="code-block-name"
        type="text"
        aria-label="Code block name"
        placeholder="Code block name"
        :value="title"
        :readonly="locked"
        @change="commitTitle"
        @keydown.enter.prevent.stop="($event.target as HTMLInputElement).blur()"
      />

      <div class="code-block-actions" role="group" aria-label="Code block actions">
        <ComboboxRoot
          v-model:open="pickerOpen"
          :model-value="language"
          :disabled="locked"
          ignore-filter
          open-on-click
          open-on-focus
          @update:model-value="chooseLanguage"
        >
          <ComboboxAnchor class="code-language-anchor">
            <ComboboxInput
              :model-value="pickerOpen ? query : languageLabel"
              :placeholder="pickerOpen ? 'Search languages…' : languageLabel"
              :display-value="() => languageLabel"
              aria-label="Code block language"
              @input="query = ($event.target as HTMLInputElement).value"
            />
            <ComboboxTrigger as-child>
              <button type="button" tabindex="-1" aria-label="Show code languages"><WorkspaceIcon name="chevron" /></button>
            </ComboboxTrigger>
          </ComboboxAnchor>
          <ComboboxPortal>
            <ComboboxContent class="app-dropdown code-language-popup" position="popper" align="end" :side-offset="5">
              <ComboboxViewport>
                <ComboboxEmpty class="code-language-empty">No matching languages</ComboboxEmpty>
                <ComboboxItem v-for="option in filtered" :key="option.value" class="app-dropdown-item" :value="option.value">
                  {{ option.label }}
                  <ComboboxItemIndicator aria-hidden="true">✓</ComboboxItemIndicator>
                </ComboboxItem>
              </ComboboxViewport>
            </ComboboxContent>
          </ComboboxPortal>
        </ComboboxRoot>
        <button type="button" :aria-pressed="wrap" @click="wrap = !wrap">Wrap</button>
        <button type="button" aria-label="Copy code" @click="copyCode">Copy</button>
      </div>
    </div>

    <!-- Keep the content DOM mounted when the code is collapsed. -->
    <div v-show="expanded" :id="bodyId" class="code-block-body" :class="{ 'code-block-wrapped': wrap }">
      <span v-if="!wrap" class="code-line-numbers" contenteditable="false" aria-hidden="true">{{ lineNumbers }}</span>
      <pre><NodeViewContent as="code" :class="'language-' + language" /></pre>
    </div>
  </NodeViewWrapper>
</template>

<style scoped>
.markdown-code-block {
  min-width: 0;
  border: 1px solid var(--workspace-edge, var(--text-muted));
  border-radius: 0.65rem;
  background: var(--surface-toolbar);
  color: var(--text-primary);
}

/* Let the header wrap on narrow canvases while keeping language and actions beside the name. */
.code-block-header,
.code-block-actions,
.code-language-anchor {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.25rem;
}

.code-block-header {
  padding: 0.25rem 0.5rem;
  border-bottom: 1px solid var(--workspace-edge, var(--surface-selected));
}

.code-block-name {
  flex: 1 1 10rem;
  min-width: 6rem;
  padding: 0.25rem 0.35rem;
  color: var(--text-primary);
  font-size: 0.875rem;
}

.code-block-name::placeholder,
.code-language-anchor input::placeholder {
  color: var(--text-muted);
}

.code-block-disclosure {
  padding-inline: 0.3rem;
}

.code-block-header svg {
  width: 0.85rem;
  height: 0.85rem;
}

.code-block-disclosure[aria-expanded="false"] svg {
  transform: rotate(-90deg);
}

.code-language-anchor {
  flex-wrap: nowrap;
  border-radius: 0.35rem;
}

.code-language-anchor input {
  width: 10.5rem;
  min-height: 2rem;
  padding-inline: 0.4rem;
  text-overflow: ellipsis;
  font-size: 0.875rem;
}

.code-language-anchor button {
  padding-inline: 0.25rem;
}

/* Portal the results so they can extend beyond the document canvas. */
.code-language-popup {
  min-width: min(12rem, calc(100vw - 1rem));
  max-height: min(17rem, var(--reka-combobox-content-available-height, 17rem));
  transform-origin: var(--reka-combobox-content-transform-origin);
}

.code-language-empty {
  padding: 0.4rem 0.55rem;
  color: var(--text-muted);
}

/* Align numbers and code by line height. Wrapped code uses the full width for text. */
.code-block-body {
  display: flex;
  min-width: 0;
  gap: 0.75rem;
  padding: 0.5rem 0.75rem 0.75rem;
  font: 0.875rem/1.6 var(--font-code);
}

.code-line-numbers {
  flex: none;
  color: var(--text-muted);
  white-space: pre;
  text-align: end;
  user-select: none;
}

.code-block-body pre {
  flex: 1;
  min-width: 0;
  overflow-x: auto;
  white-space: pre;
  font: inherit;
}

.code-block-body code {
  display: block;
  min-height: 1lh;
  white-space: inherit !important;
  overflow-wrap: inherit;
}

.code-block-wrapped pre {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
</style>
