<!-- Shows built-in Board examples and inserts a fresh copy of the selected one. -->
<script setup lang="ts">
import { computed, ref, useId } from "vue";
import { DialogClose, DialogContent, DialogDescription, DialogOverlay, DialogPortal, DialogRoot, DialogTitle } from "reka-ui";

import BoardScene from "./BoardScene.vue";
import { boardBounds, boardScene, boardViewBox } from "../../utils/visual-editor/board";
import { boardTemplates, type BoardTemplate } from "../../utils/visual-editor/board-templates";

const open = defineModel<boolean>("open", { required: true });
const emit = defineEmits<{ insert: [template: BoardTemplate]; closed: [] }>();
const searchId = useId();
const query = ref("");
const category = ref("All");
const preview = ref<BoardTemplate["id"]>();
const categories = ["All", "Mind maps", "Flowcharts"];
// Defer drawing previews until the gallery is first shown.
const entries = computed(() => open.value ? boardTemplates.map((template) => {
  const scene = boardScene(template.build());
  return { template, scene, viewBox: boardViewBox(boardBounds(scene)) };
}) : []);
const filtered = computed(() => entries.value.filter(({ template }) =>
  (category.value === "All" || template.category === category.value) && template.title.toLowerCase().includes(query.value.trim().toLowerCase())));
const selected = computed(() => entries.value.find(({ template }) => template.id === preview.value));

// An opened gallery starts at the catalog so every entry point has the same navigation.
function close(opened: boolean) {
  open.value = opened;
  if (!opened) {
    preview.value = undefined;
    query.value = "";
    category.value = "All";
  }
}
</script>

<template>
  <DialogRoot :open="open" @update:open="close">
    <DialogPortal>
      <DialogOverlay class="board-template-overlay" />
      <DialogContent class="board-template-dialog" @close-auto-focus.prevent="emit('closed')">
        <header class="board-template-header">
          <div>
            <DialogTitle>{{ selected?.template.title ?? "Board templates" }}</DialogTitle>
            <DialogDescription>{{ selected ? selected.template.category : "Choose a starting point to edit on your Board." }}</DialogDescription>
          </div>
          <DialogClose as-child><button type="button" aria-label="Close templates">×</button></DialogClose>
        </header>
        <template v-if="selected">
          <svg class="board-template-detail" :viewBox="selected.viewBox" role="img" :aria-label="selected.template.title">
            <BoardScene :scene="selected.scene" />
          </svg>
          <footer class="board-template-footer">
            <button type="button" @click="preview = undefined">Back to templates</button>
            <button type="button" class="board-template-use" @click="emit('insert', selected.template); close(false)">Use template</button>
          </footer>
        </template>
        <template v-else>
          <div class="board-template-filters">
            <label class="sr-only" :for="searchId">Search templates</label>
            <input :id="searchId" v-model="query" type="search" placeholder="Search templates" />
            <div role="group" aria-label="Template category">
              <button v-for="item in categories" :key="item" type="button" :aria-pressed="category === item" @click="category = item">{{ item }}</button>
            </div>
          </div>
          <div v-if="filtered.length" class="board-template-grid">
            <button
              v-for="{ template, scene, viewBox } in filtered"
              :key="template.id"
              type="button"
              class="board-template-card"
              @click="preview = template.id"
            >
              <svg :viewBox="viewBox" aria-hidden="true"><BoardScene :scene="scene" /></svg>
              <span>{{ template.title }}</span>
            </button>
          </div>
          <p v-else role="status">No templates match your search.</p>
        </template>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>
