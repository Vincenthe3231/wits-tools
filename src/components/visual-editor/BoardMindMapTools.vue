<!-- Opens reusable template previews beside the Mind map tool. -->
<script setup lang="ts">
import { nextTick, onScopeDispose, ref, useId } from "vue";
import { PopoverAnchor, PopoverContent, PopoverPortal, PopoverRoot } from "reka-ui";

import { boardTemplates, type BoardTemplate } from "../../utils/visual-editor/board-templates";
import AppScrollArea from "../ui/AppScrollArea.vue";
import WorkspaceIcon from "../ui/WorkspaceIcon.vue";
import BoardTemplateGrid from "./BoardTemplateGrid.vue";

defineProps<{ placing: boolean }>();
const emit = defineEmits<{ blank: []; insert: [template: BoardTemplate] }>();
const templates = boardTemplates.filter((template) => template.category === "Mind maps");
const id = useId();
const open = ref(false);
const pinned = ref(false);
const trigger = ref<HTMLButtonElement>();
const panel = ref<HTMLElement>();
let closeTimer: ReturnType<typeof setTimeout> | undefined;

function stopClose() {
  if (closeTimer !== undefined) clearTimeout(closeTimer);
  closeTimer = undefined;
}

function setOpen(value: boolean) {
  stopClose();
  open.value = value;
  if (!value) pinned.value = false;
}

function enter(event: PointerEvent) {
  if (event.pointerType === "mouse") setOpen(true);
}

function leave(event: PointerEvent) {
  if (event.pointerType !== "mouse" || pinned.value || panel.value?.contains(document.activeElement)) return;
  stopClose();
  closeTimer = setTimeout(() => setOpen(false), 180);
}

async function toggle() {
  if (pinned.value) {
    setOpen(false);
    return;
  }
  pinned.value = true;
  setOpen(true);
  await nextTick();
  panel.value?.querySelector<HTMLButtonElement>(".board-template-card")?.focus();
}

function dismiss(event: KeyboardEvent) {
  event.preventDefault();
  event.stopPropagation();
  const restoreFocus = pinned.value || panel.value?.contains(document.activeElement);
  setOpen(false);
  if (restoreFocus) trigger.value?.focus({ preventScroll: true });
}

function keepTrigger(event: Event) {
  if (event.target instanceof Node && trigger.value?.contains(event.target)) event.preventDefault();
}

function choose(template: BoardTemplate) {
  setOpen(false);
  emit("insert", template);
}

function blank() {
  setOpen(false);
  emit("blank");
}

onScopeDispose(stopClose);
</script>

<template>
  <PopoverRoot :open="open" @update:open="setOpen">
    <PopoverAnchor as-child>
      <button
        ref="trigger"
        type="button"
        title="Mind map"
        aria-label="Mind map templates"
        aria-haspopup="dialog"
        :aria-controls="open ? id : undefined"
        :aria-expanded="open"
        :aria-pressed="placing"
        @pointerenter="enter"
        @pointerleave="leave"
        @click="toggle"
      ><WorkspaceIcon name="mind-map" /></button>
    </PopoverAnchor>
    <PopoverPortal>
      <PopoverContent
        :id="id"
        class="board-mind-map-popover"
        side="right"
        align="start"
        :side-offset="8"
        :collision-padding="8"
        :aria-labelledby="id + '-title'"
        @pointerenter="enter"
        @pointerleave="leave"
        @focusin="stopClose"
        @open-auto-focus.prevent
        @close-auto-focus.prevent
        @escape-key-down="dismiss"
        @interact-outside="keepTrigger"
      >
        <div ref="panel">
          <h2 :id="id + '-title'" class="board-mind-map-title">Mind map templates</h2>
          <AppScrollArea max-height="min(14rem, max(3.5rem, calc(var(--reka-popover-content-available-height, 60dvh) - 5rem)))">
            <BoardTemplateGrid :templates="templates" @choose="choose" />
          </AppScrollArea>
          <button type="button" class="board-mind-map-blank" @click="blank">Blank mind map</button>
        </div>
      </PopoverContent>
    </PopoverPortal>
  </PopoverRoot>
</template>
