<!-- Gives both rich-text editors in-canvas code controls while ProseMirror owns the code text. -->
<script setup lang="ts">
import { computed, ref, useId } from "vue";
import { NodeViewContent, NodeViewWrapper, nodeViewProps } from "@tiptap/vue-3";

import { codeLanguageOptions } from "../../const/markdown-editor/code-languages";
import { notify } from "../../composables/use-notifications";
import WorkspaceIcon from "../ui/WorkspaceIcon.vue";
import AppScrollArea from "../ui/AppScrollArea.vue";
import AppSearchDropdown from "../ui/AppSearchDropdown.vue";

const props = defineProps(nodeViewProps);
const bodyId = useId();
const expanded = ref(true);
const wrap = ref(false);

// Keep arbitrary Markdown language tags and any metadata from the original fence.
const info = computed(() => String(props.node.attrs.language ?? ""));
const language = computed(() => info.value.split(/\s+/, 1)[0] || "plaintext");
const title = computed(() => String(props.node.attrs.title ?? ""));
const locked = computed(() => props.extension.options.isReadOnly?.() ?? !props.editor.isEditable);
const choices = computed(() => codeLanguageOptions.some((option) => option.value === language.value)
  ? codeLanguageOptions
  : [{ value: language.value, label: language.value, search: language.value.toLowerCase() }, ...codeLanguageOptions]);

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
const lineCount = computed(() => props.node.textContent.split("\n").length);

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
        <AppSearchDropdown
          :model-value="language"
          :options="choices"
          :disabled="locked"
          label="Code block language"
          @update:model-value="chooseLanguage"
        />
        <button type="button" :aria-pressed="wrap" @click="wrap = !wrap">Wrap</button>
        <button type="button" aria-label="Copy code" @click="copyCode">Copy</button>
      </div>
    </div>

    <!-- Keep the content DOM mounted when the code is collapsed. -->
    <div v-show="expanded" :id="bodyId" class="code-block-body" :class="{ 'code-block-wrapped': wrap }">
      <div v-if="!wrap" class="code-line-numbers" contenteditable="false" aria-hidden="true">
        <div v-for="number in lineCount" :key="number">{{ number }}</div>
      </div>
      <AppScrollArea class="code-body-scroll" orientation="horizontal" :disabled="wrap">
        <pre><NodeViewContent as="code" :class="'language-' + language" /></pre>
      </AppScrollArea>
    </div>
  </NodeViewWrapper>
</template>

<style scoped>
.markdown-code-block {
  --code-keyword: light-dark(#6b276e, #e2a7ed);
  --code-type: light-dark(#24558a, #a2cbff);
  --code-name: light-dark(#185755, #8bdbd4);
  --code-string: light-dark(#3e5c23, #b9d88a);
  --code-literal: light-dark(#873d19, #ffbe90);
  --code-operator: light-dark(#495477, #bdc8f4);
  min-width: 0;
  border: 1px solid var(--workspace-edge, var(--text-muted));
  border-radius: 0.65rem;
  background: var(--surface-toolbar);
  color: var(--text-primary);
}

/* Let the header wrap on narrow canvases while keeping language and actions beside the name. */
.code-block-header,
.code-block-actions {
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
  --field-focus-fill-override: transparent;
  --field-focus-text-override: var(--text-primary);
  flex: 1 1 10rem;
  min-width: 6rem;
  padding: 0.25rem 0.35rem;
  color: var(--text-primary);
  font-size: 0.875rem;
}

.code-block-name::placeholder {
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
  text-align: end;
  user-select: none;
}

.code-body-scroll {
  flex: 1;
  min-width: 0;
}

.code-body-scroll :deep(.app-scroll-viewport:focus) {
  outline: none;
}

.code-block-body pre {
  width: max-content;
  min-width: 100%;
  white-space: pre;
  font: inherit;
}

.code-block-body:not(.code-block-wrapped) pre {
  padding-block-end: 0.5rem;
}

.code-block-body code {
  display: block;
  min-height: 1lh;
  white-space: inherit !important;
  overflow-wrap: inherit;
}

.code-block-body :deep(.code-token-keyword) { color: var(--code-keyword); }
.code-block-body :deep(.code-token-type) { color: var(--code-type); }
.code-block-body :deep(.code-token-name) { color: var(--code-name); }
.code-block-body :deep(.code-token-string) { color: var(--code-string); }
.code-block-body :deep(.code-token-literal) { color: var(--code-literal); }
.code-block-body :deep(.code-token-operator) { color: var(--code-operator); }
.code-block-body :deep(.code-token-comment) { color: var(--text-muted); }

.code-block-wrapped pre {
  width: auto;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
</style>
