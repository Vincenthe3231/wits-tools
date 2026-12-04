<!-- A labeled switch with the workspace's shared stretch and slide motion. -->
<script setup lang="ts">
import { SwitchRoot, SwitchThumb } from "reka-ui";

defineProps<{ modelValue: boolean; label: string; disabled?: boolean }>();
const emit = defineEmits<{ "update:modelValue": [value: boolean] }>();
</script>

<template>
  <SwitchRoot
    type="button"
    class="app-switch"
    :model-value="modelValue"
    :disabled="disabled"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <span class="app-switch-track" aria-hidden="true">
      <SwitchThumb class="app-switch-thumb">
        <svg viewBox="0 0 100 100" width="14" height="14" fill="none" focusable="false">
          <path
            class="app-switch-mark"
            :d="modelValue ? 'M15 50 L40 70 M40 70 L85 20' : 'M20 20 L80 80 M20 80 L80 20'"
            stroke="currentColor"
            stroke-width="14"
            stroke-linecap="round"
          />
        </svg>
      </SwitchThumb>
    </span>
    <span>{{ label }}</span>
  </SwitchRoot>
</template>

<style scoped>
.app-switch {
  display: inline-flex;
  align-items: center;
  gap: var(--workspace-icon-gap, 0.5rem);
  min-height: 2.75rem;
  padding: 0.25rem;
  color: var(--text-primary);
  background: transparent;
  text-align: start;
}

.app-switch:hover:not(:disabled) {
  background: transparent;
}

.app-switch-track {
  --switch-track-width: 2.875rem;
  --switch-thumb-size: 1.375rem;
  --switch-inset: 0.125rem;
  position: relative;
  flex: none;
  width: var(--switch-track-width);
  height: calc(var(--switch-thumb-size) + 2 * var(--switch-inset));
  border-radius: 999px;
  background: var(--surface-selected);
  box-shadow: inset 0 0 0 1px var(--accent-strong);
}

.app-switch[data-state="checked"] .app-switch-track {
  background: var(--accent-strong);
}

.app-switch-thumb {
  position: absolute;
  top: var(--switch-inset);
  left: var(--switch-inset);
  display: grid;
  place-items: center;
  width: var(--switch-thumb-size);
  height: var(--switch-thumb-size);
  border-radius: 999px;
  background: var(--surface-editor);
  color: var(--text-primary);
  box-shadow: inset 0 0 0 1px var(--accent-strong);
  transform-origin: left;
}

.app-switch[data-state="checked"] .app-switch-thumb {
  translate: calc(var(--switch-track-width) - var(--switch-thumb-size) - 2 * var(--switch-inset));
  transform-origin: right;
}

.app-switch-mark {
  d: path("M20 20 L80 80 M20 80 L80 20");
}

.app-switch[data-state="checked"] .app-switch-mark {
  d: path("M15 50 L40 70 M40 70 L85 20");
}

@media (prefers-reduced-motion: no-preference) and (forced-colors: none) {
  .app-switch-track {
    transition: background-color var(--motion-switch-slide) var(--ease-switch-slide);
  }

  .app-switch-thumb {
    transition: translate var(--motion-switch-slide) var(--ease-switch-slide),
      scale var(--motion-switch-slide) var(--ease-switch-slide);
  }

  .app-switch-mark {
    transition: d var(--motion-switch-slide) var(--ease-switch-slide);
  }

  .app-switch:active:not(:disabled) .app-switch-thumb {
    scale: var(--scale-switch-press) 1;
  }

  .app-switch:active:not(:disabled) .app-switch-mark {
    d: path("M20 50 L50 50 M50 50 L80 50");
  }
}

@media (forced-colors: active) {
  .app-switch-track,
  .app-switch-thumb {
    outline: 1px solid ButtonText;
    outline-offset: -1px;
  }
}
</style>
